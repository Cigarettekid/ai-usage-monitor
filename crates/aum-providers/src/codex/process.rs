//! Child-process transport for `codex app-server` (stdio JSONL).
//!
//! Launch rules (SECURITY.md "Executable substitution"): absolute path to a native
//! `codex.exe`, no shell, app-owned neutral working directory, allowlisted
//! environment, no console window, stderr discarded, bounded line length, and the
//! child is always reaped. Windows checks use a single-process job.
//! Authenticode verification remains an I-002 qualification item.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::client::Transport;
use super::protocol::{self, MAX_FRAME_BYTES};

/// Environment variables passed through to the child. Everything else is dropped.
const ENV_ALLOWLIST: &[&str] = &[
    "SystemRoot",
    "SystemDrive",
    "windir",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "LOCALAPPDATA",
    "APPDATA",
    "TEMP",
    "TMP",
    "PROGRAMDATA",
    "CODEX_HOME",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
    "https_proxy",
    "http_proxy",
    "no_proxy",
    "SSL_CERT_FILE",
    "PATHEXT",
    "COMPUTERNAME",
    "USERNAME",
    "PROCESSOR_ARCHITECTURE",
];

pub struct ProcessTransport {
    child: Child,
    #[cfg(windows)]
    _job: std::os::windows::io::OwnedHandle,
    stdin: Option<ChildStdin>,
    lines: Receiver<std::io::Result<String>>,
    pub peak_line_bytes: usize,
}

impl ProcessTransport {
    /// Spawns `<exe> app-server` in `workdir` (created if missing).
    pub fn spawn(exe: &Path, workdir: &Path) -> std::io::Result<Self> {
        if !exe.is_absolute()
            || !exe
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "codex executable must be an absolute .exe path",
            ));
        }
        std::fs::create_dir_all(workdir)?;
        let mut cmd = Command::new(exe);
        cmd.arg("app-server")
            .current_dir(workdir)
            .env_clear()
            .envs(
                ENV_ALLOWLIST
                    .iter()
                    .filter_map(|k| std::env::var_os(k).map(|v| (*k, v))),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        let (mut child, _job) = crate::silent::spawn(&mut cmd, 0)?;
        #[cfg(not(windows))]
        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| std::io::Error::other("no stdout"))?;
        let (tx, rx) = mpsc::sync_channel(16);
        std::thread::Builder::new()
            .name("codex-stdout".into())
            .spawn(move || {
                let mut r = BufReader::with_capacity(64 * 1024, stdout);
                loop {
                    let item = read_bounded_line(&mut r);
                    let stop = item.is_err();
                    if tx.send(item).is_err() || stop {
                        break;
                    }
                }
            })?;
        Ok(ProcessTransport {
            child,
            #[cfg(windows)]
            _job,
            stdin,
            lines: rx,
            peak_line_bytes: 0,
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Closes stdin, waits up to `grace` for a clean exit, then kills. Returns true
    /// if the server exited on its own.
    pub fn shutdown(mut self, grace: Duration) -> bool {
        self.close(grace)
    }

    fn close(&mut self, grace: Duration) -> bool {
        drop(self.stdin.take());
        let end = Instant::now() + grace;
        while Instant::now() < end {
            match self.child.try_wait() {
                Ok(Some(_)) => return true,
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(_) => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        false
    }
}

impl Drop for ProcessTransport {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            self.close(Duration::from_millis(500));
        }
    }
}

impl Transport for ProcessTransport {
    fn send_line(&mut self, line: &str) -> std::io::Result<()> {
        let v: serde_json::Value =
            serde_json::from_str(line).map_err(|_| std::io::ErrorKind::InvalidData)?;
        if !protocol::is_allowed_outbound(v["method"].as_str().unwrap_or_default()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "method not allowlisted",
            ));
        }
        let stdin = self.stdin.as_mut().ok_or(std::io::ErrorKind::BrokenPipe)?;
        stdin.write_all(line.as_bytes())?;
        stdin.write_all(b"\n")?;
        stdin.flush()
    }

    fn recv_line(&mut self, timeout: Duration) -> std::io::Result<Option<String>> {
        match self.lines.recv_timeout(timeout) {
            Ok(Ok(line)) => {
                self.peak_line_bytes = self.peak_line_bytes.max(line.len());
                Ok(Some(line))
            }
            Ok(Err(e)) => Err(e),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(std::io::ErrorKind::UnexpectedEof.into()),
        }
    }
}

/// Reads one `\n`-terminated line of at most `MAX_FRAME_BYTES`. An overlong line is
/// consumed and reported as an oversized frame so the caller can fail closed.
fn read_bounded_line<R: BufRead>(r: &mut R) -> std::io::Result<String> {
    let mut buf = Vec::new();
    let n = r
        .by_ref()
        .take(MAX_FRAME_BYTES as u64 + 1)
        .read_until(b'\n', &mut buf)?;
    if n == 0 {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    if buf.last() != Some(&b'\n') && buf.len() > MAX_FRAME_BYTES {
        // Oversized: surface it as a frame the classifier rejects as TooLarge.
        return Ok("x".repeat(MAX_FRAME_BYTES + 1));
    }
    while matches!(buf.last(), Some(b'\n' | b'\r')) {
        buf.pop();
    }
    String::from_utf8(buf).map_err(|_| std::io::ErrorKind::InvalidData.into())
}

/// App-owned neutral working directory for helper launches.
pub fn default_workdir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("AIUsageMonitor").join("codex-workdir")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_line_reader() {
        let mut r = BufReader::new(&b"{\"a\":1}\r\nsecond\n"[..]);
        assert_eq!(read_bounded_line(&mut r).unwrap(), "{\"a\":1}");
        assert_eq!(read_bounded_line(&mut r).unwrap(), "second");
        assert_eq!(
            read_bounded_line(&mut r).unwrap_err().kind(),
            std::io::ErrorKind::UnexpectedEof
        );
        let big = vec![b'a'; MAX_FRAME_BYTES + 10];
        let mut r = BufReader::new(&big[..]);
        assert_eq!(
            read_bounded_line(&mut r).unwrap().len(),
            MAX_FRAME_BYTES + 1
        );
    }

    #[test]
    fn spawn_rejects_relative_or_script_paths() {
        let wd = std::env::temp_dir();
        for p in ["codex.exe", "C:/tools/codex.cmd", "C:/tools/codex.ps1"] {
            assert!(ProcessTransport::spawn(Path::new(p), &wd).is_err(), "{p}");
        }
    }
}
