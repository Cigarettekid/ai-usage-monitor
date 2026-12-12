//! Run the installed Claude Code client's local /usage command, without a terminal.
//! The client owns the cache. Never manufacture a new fetch time on command exit.
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aum_providers::codex::discovery::default_roots;

pub const INTERVAL_MS: u32 = 5 * 60 * 1000;

fn version(folder: &str) -> Option<[u32; 3]> {
    let mut parts = folder
        .strip_prefix("anthropic.claude-code-")?
        .strip_suffix("-win32-x64")?
        .split('.');
    let parsed = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(parsed)
}

fn installed_cli() -> Option<PathBuf> {
    default_roots()
        .into_iter()
        .filter(|root| root.is_absolute())
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let version = version(entry.file_name().to_str()?)?;
            let exe = entry.path().join("resources/native-binary/claude.exe");
            exe.is_file().then_some((version, exe))
        })
        .max_by_key(|(version, _)| *version)
        .map(|(_, exe)| exe)
}

pub fn run() -> std::io::Result<bool> {
    let Some(exe) = installed_cli() else {
        return Ok(false);
    };
    let dir = std::env::temp_dir();
    let mut command = Command::new(exe);
    command
        .args([
            "--safe-mode",
            "--no-session-persistence",
            "--tools",
            "",
            "--output-format",
            "json",
            "-p",
            "/usage",
        ])
        .current_dir(dir)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for key in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "ANTHROPIC_BASE_URL",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "CLAUDE_CONFIG_DIR",
    ] {
        command.env_remove(key);
    }
    let mut child = command.spawn()?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(15) {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    child.wait()?;
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "invokes the installed Claude Code /usage command"]
    fn installed_usage_command() {
        assert!(run().unwrap());
    }

    #[test]
    fn discover_numeric_extension_versions() {
        assert!(
            version("anthropic.claude-code-2.1.346-win32-x64")
                > version("anthropic.claude-code-2.1.99-win32-x64")
        );
        assert_eq!(version("anthropic.claude-code-test-win32-x64"), None);
        assert_eq!(version("other-2.1.346-win32-x64"), None);
    }
}
