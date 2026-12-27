//! Run the installed Antigravity CLI's quota report, safely and without a window.
//!
//! `agy usage --output-format json` is a local command: no agent turn, no prompt.
//! Before every run the executable is opened with writes and deletes denied, so it
//! cannot be swapped between the checks and the launch. While that handle is held:
//! - it must be a regular file (no link) in `%USERPROFILE%\.gemini\bin`;
//! - its Authenticode signature must be valid and signed by Google LLC (checked
//!   offline, cached until its size or modified time changes);
//! - `agy --version` must be 1.5.22 or newer (cached the same way).
//!
//! The child gets a temp working folder, a short allowlisted environment (no API
//! keys), no stdin, no stderr, stdout capped at 64 KB, below-normal priority, a
//! 15 s limit and a kill-on-close job object, so nothing it starts outlives a check.
//! A reply that is not a plain usage check pauses all reads until the CLI changes.

use std::fs::File;
use std::io::Read;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aum_domain::UtcMillis;
use aum_providers::antigravity::{
    self, FailKind, MAX_OUTPUT_BYTES, UsageError, parse_version, supports_usage,
};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::{CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW};
use windows::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE,
    WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvSignerFromChain,
    WTHelperProvDataFromStateData, WinVerifyTrust,
};

use crate::model::Feed;

const SIGNER: &str = "Google LLC";
const RUN_LIMIT: Duration = Duration::from_secs(15);
const VERSION_LIMIT: Duration = Duration::from_secs(5);
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
const FILE_SHARE_READ: u32 = 0x1;
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

/// Environment the CLI may see: Windows basics, the profile folders it signs in
/// from, and proxy settings. Everything else, including API keys, is dropped.
const ENV_ALLOW: [&str; 24] = [
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "USERPROFILE",
    "USERNAME",
    "USERDOMAIN",
    "COMPUTERNAME",
    "HOMEDRIVE",
    "HOMEPATH",
    "APPDATA",
    "LOCALAPPDATA",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "CommonProgramFiles",
    "TEMP",
    "TMP",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "NO_PROXY",
];

/// The installed CLI, if present.
pub fn exe_path() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let exe = home.join(".gemini").join("bin").join("agy.exe");
    exe.is_absolute().then_some(exe)
}

/// Cheap startup check: the ring is hidden when Antigravity is not installed.
pub fn installed() -> bool {
    exe_path()
        .and_then(|p| std::fs::symlink_metadata(p).ok())
        .is_some_and(|m| m.is_file())
}

/// Identity of the executable as last checked.
type Key = (u64, u64);

#[derive(Default)]
pub struct Launcher {
    /// Signature and version verdict for one executable state.
    verdict: Option<(Key, Result<[u32; 3], Verdict>)>,
    /// Executable state that produced an unsafe reply.
    paused: Option<Key>,
}

#[derive(Clone, Debug, PartialEq)]
enum Verdict {
    Untrusted,
    TooOld([u32; 3]),
    NoVersion,
}

impl Launcher {
    /// One check. Never retries; the caller schedules the next.
    pub fn read(&mut self, now: impl Fn() -> UtcMillis) -> Feed {
        let Some(exe) = exe_path() else {
            return Feed::Unavailable("Antigravity not found on this PC".into());
        };
        // Deny writes and deletes while checking and launching.
        let Ok(file) = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&exe)
        else {
            return Feed::Unavailable("Antigravity not found on this PC".into());
        };
        let Ok(meta) = file.metadata() else {
            return Feed::Failed("Antigravity CLI could not be read".into());
        };
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Feed::Unavailable("Antigravity CLI is not a regular file".into());
        }
        let key: Key = (meta.file_size(), meta.last_write_time());
        if self.paused == Some(key) {
            return paused();
        }
        if self.verdict.as_ref().map(|(k, _)| *k) != Some(key) {
            let verdict = if !signed_by(&file, &exe, SIGNER) {
                Err(Verdict::Untrusted)
            } else {
                match run(&exe, &["--version"], 256, VERSION_LIMIT)
                    .ok()
                    .and_then(|o| o.stdout)
                    .and_then(|b| parse_version(&String::from_utf8_lossy(&b)))
                {
                    Some(v) if supports_usage(v) => Ok(v),
                    Some(v) => Err(Verdict::TooOld(v)),
                    None => Err(Verdict::NoVersion),
                }
            };
            self.verdict = Some((key, verdict));
        }
        let version = match &self.verdict {
            Some((_, Ok(v))) => *v,
            Some((_, Err(Verdict::Untrusted))) => {
                return Feed::Unavailable("Antigravity CLI signature not trusted".into());
            }
            Some((_, Err(Verdict::TooOld(v)))) => {
                return Feed::Unavailable(format!(
                    "Antigravity CLI {}.{}.{} is too old; update Antigravity",
                    v[0], v[1], v[2]
                ));
            }
            _ => return Feed::Failed("Antigravity CLI version unknown".into()),
        };
        let out = match run(
            &exe,
            &["usage", "--output-format", "json"],
            MAX_OUTPUT_BYTES,
            RUN_LIMIT,
        ) {
            Err(_) => return Feed::Failed("Antigravity CLI could not be started".into()),
            Ok(o) => o,
        };
        drop(file);
        if out.timed_out {
            return Feed::Failed("Antigravity CLI timed out".into());
        }
        let Some(bytes) = out.stdout else {
            return Feed::Failed("Antigravity CLI reply too large".into());
        };
        match antigravity::parse(&bytes, now()) {
            Ok(r) => Feed::Checked {
                observation: r.observation,
                unavailable: r.unavailable,
                untested: (!antigravity::qualified(version))
                    .then(|| format!("{}.{}.{}", version[0], version[1], version[2])),
            },
            Err(UsageError::Unsafe(_)) => {
                self.paused = Some(key);
                paused()
            }
            Err(UsageError::Failed(FailKind::SignIn)) => {
                Feed::Unavailable("Sign in to Antigravity".into())
            }
            Err(UsageError::Failed(FailKind::ApiKey)) => {
                Feed::Unavailable("Quota needs a Google sign-in, not an API key".into())
            }
            Err(UsageError::Failed(FailKind::Other)) => {
                Feed::Failed("Antigravity reported an error".into())
            }
            Err(UsageError::TooLarge | UsageError::Malformed) => {
                Feed::Failed("Unexpected reply from the Antigravity CLI".into())
            }
        }
    }
}

fn paused() -> Feed {
    Feed::Unavailable("Paused: CLI reply was not a plain usage check".into())
}

struct Output {
    /// `None` when the reply exceeded the cap.
    stdout: Option<Vec<u8>>,
    timed_out: bool,
}

fn run(exe: &Path, args: &[&str], cap: usize, limit: Duration) -> std::io::Result<Output> {
    let mut command = Command::new(exe);
    command
        .args(args)
        .current_dir(std::env::temp_dir())
        .env_clear()
        .env("AGY_CLI_DISABLE_AUTO_UPDATE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for key in ENV_ALLOW {
        if let Some(v) = std::env::var_os(key) {
            command.env(key, v);
        }
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        let root = PathBuf::from(root);
        if let Ok(path) = std::env::join_paths([root.join("System32"), root]) {
            command.env("PATH", path);
        }
    }
    let (mut child, job) = aum_providers::silent::spawn(&mut command, BELOW_NORMAL_PRIORITY_CLASS)?;
    let mut pipe = child.stdout.take().expect("piped stdout");
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let ok = (&mut pipe)
            .take(cap as u64 + 1)
            .read_to_end(&mut buf)
            .is_ok();
        (ok && buf.len() <= cap).then_some(buf)
    });
    let start = Instant::now();
    let mut timed_out = true;
    while start.elapsed() < limit {
        if child.try_wait()?.is_some() {
            timed_out = false;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    if timed_out {
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(job);
    let stdout = reader.join().ok().flatten();
    Ok(Output { stdout, timed_out })
}

/// Valid Authenticode signature (offline, no revocation fetch) whose signing
/// certificate's display name is `signer`.
fn signed_by(file: &File, path: &Path, signer: &str) -> bool {
    let mut info = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        hFile: HANDLE(file.as_raw_handle()),
        ..Default::default()
    };
    // A path is still required by the provider; the handle is what gets hashed.
    let path: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain([0])
        .collect();
    info.pcwszFilePath = windows::core::PCWSTR(path.as_ptr());
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_NONE | WTD_CACHE_ONLY_URL_RETRIEVAL,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    // SAFETY: `data`, `info` and `path` outlive both calls; the state is closed below.
    unsafe {
        let status = WinVerifyTrust(
            HWND(-1isize as *mut _),
            &mut action,
            &mut data as *mut _ as *mut _,
        );
        let mut ok = false;
        if status == 0 {
            let prov = WTHelperProvDataFromStateData(data.hWVTStateData);
            if !prov.is_null() {
                let sgnr = WTHelperGetProvSignerFromChain(prov, 0, false, 0);
                if !sgnr.is_null() && (*sgnr).csCertChain > 0 && !(*sgnr).pasCertChain.is_null() {
                    let cert = (*(*sgnr).pasCertChain).pCert;
                    if !cert.is_null() {
                        let mut name = [0u16; 256];
                        let n = CertGetNameStringW(
                            cert,
                            CERT_NAME_SIMPLE_DISPLAY_TYPE,
                            0,
                            None,
                            Some(&mut name),
                        ) as usize;
                        let got = String::from_utf16_lossy(&name[..n.saturating_sub(1)]);
                        ok = got == signer;
                    }
                }
            }
        }
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            HWND(-1isize as *mut _),
            &mut action,
            &mut data as *mut _ as *mut _,
        );
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aum_domain::Clock;
    use aum_domain::SystemClock;

    #[test]
    #[ignore = "runs the installed Antigravity CLI quota report (no model turn)"]
    fn installed_usage_report() {
        let clock = SystemClock::new();
        let mut l = Launcher::default();
        let t = Instant::now();
        let feed = l.read(|| clock.now_utc());
        let first = t.elapsed();
        assert!(matches!(feed, Feed::Checked { .. }));
        let t = Instant::now();
        let feed = l.read(|| clock.now_utc());
        let second = t.elapsed();
        assert!(matches!(feed, Feed::Checked { .. }));
        // Signature and version are cached: the second check is the CLI run only.
        assert!(second < first, "first {first:?}, cached {second:?}");
        // Report timings in the failure output only when asked.
        assert!(
            std::env::var_os("AUM_SHOW").is_none(),
            "first {first:?}, cached {second:?}"
        );
    }

    #[test]
    fn unsigned_files_are_rejected() {
        // This test binary is not signed by Google.
        let me = std::env::current_exe().unwrap();
        let f = File::open(&me).unwrap();
        assert!(!signed_by(&f, &me, SIGNER));
    }
}
