//! Locates the Codex executable bundled with the OpenAI VS Code extension.
//!
//! I-000 found Codex only inside versioned extension folders
//! (`~/.vscode/extensions/openai.chatgpt-<version>-win32-x64/bin/windows-x86_64/codex.exe`),
//! often with several versions installed side by side. The newest valid version wins.
//! Authenticode verification is an I-002 item (P16) and is not implemented here.

use std::path::{Path, PathBuf};

const PREFIX: &str = "openai.chatgpt-";
const REL_EXE: &[&str] = &["bin", "windows-x86_64", "codex.exe"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexInstall {
    pub exe: PathBuf,
    /// Extension version components, e.g. `[26, 1209, 32027]`.
    pub version: Vec<u64>,
}

/// Default extension roots: stable VS Code and Insiders.
pub fn default_roots() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        home.join(".vscode").join("extensions"),
        home.join(".vscode-insiders").join("extensions"),
    ]
}

/// Scans `roots` and returns installs sorted newest first.
pub fn find_installs(roots: &[PathBuf]) -> Vec<CodexInstall> {
    let mut found = Vec::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for e in entries.flatten() {
            let name = e.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(version) = parse_folder_version(name) else {
                continue;
            };
            let exe = REL_EXE.iter().fold(e.path(), |p, s| p.join(s));
            if is_regular_file(&exe) {
                found.push(CodexInstall { exe, version });
            }
        }
    }
    found.sort_by(|a, b| b.version.cmp(&a.version));
    found
}

fn is_regular_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p)
        .map(|m| m.file_type().is_file())
        .unwrap_or(false)
}

/// `openai.chatgpt-26.1209.32027-win32-x64` → `[26, 1209, 32027]`. Only win32-x64 builds.
pub fn parse_folder_version(name: &str) -> Option<Vec<u64>> {
    let rest = name.strip_prefix(PREFIX)?;
    let ver = rest.strip_suffix("-win32-x64")?;
    let parts: Option<Vec<u64>> = ver.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|v| !v.is_empty() && v.len() <= 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions_and_rejects_others() {
        assert_eq!(
            parse_folder_version("openai.chatgpt-26.1209.32027-win32-x64"),
            Some(vec![26, 1209, 32027])
        );
        assert_eq!(
            parse_folder_version("openai.chatgpt-26.1209.22210-win32-x64"),
            Some(vec![26, 1209, 22210])
        );
        for bad in [
            "openai.codex-audio-26.1209.32027",
            "openai.chatgpt-26.x-win32-x64",
            "openai.chatgpt-26.1-linux-x64",
            "evil.chatgpt-1-win32-x64",
        ] {
            assert_eq!(parse_folder_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn picks_newest_install_with_an_executable() {
        let root = std::env::temp_dir().join(format!("aum-discovery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (v, with_exe) in [
            ("26.1209.22210", true),
            ("26.1209.32027", true),
            ("26.1300.1", false),
        ] {
            let dir = root
                .join(format!("openai.chatgpt-{v}-win32-x64"))
                .join("bin")
                .join("windows-x86_64");
            std::fs::create_dir_all(&dir).unwrap();
            if with_exe {
                std::fs::write(dir.join("codex.exe"), b"stub").unwrap();
            }
        }
        let found = find_installs(std::slice::from_ref(&root));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].version, vec![26, 1209, 32027]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
