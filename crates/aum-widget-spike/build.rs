//! Embeds the gauge icon and file details into the executable. The resource
//! script is generated here so the file version always equals the workspace
//! version in Cargo.toml; `AUM_RELEASE_LABEL` (e.g. `preview`) is appended to
//! the product version. Uses the Windows SDK resource compiler; no extra crates.
//! If rc.exe cannot be found the build still succeeds, only without an icon.

use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc() -> Option<PathBuf> {
    if let Some(rc) = std::env::var_os("RC") {
        return Some(rc.into());
    }
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };
    let root = std::env::var_os("ProgramFiles(x86)")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
        .join(r"Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(&root)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join(arch).join("rc.exe").is_file())
        .collect();
    versions.sort();
    versions.pop().map(|v| v.join(arch).join("rc.exe"))
}

fn resource_script(icon: &Path) -> String {
    let v = |k: &str| std::env::var(k).unwrap_or_else(|_| "0".into());
    let (major, minor, patch) = (
        v("CARGO_PKG_VERSION_MAJOR"),
        v("CARGO_PKG_VERSION_MINOR"),
        v("CARGO_PKG_VERSION_PATCH"),
    );
    let version = v("CARGO_PKG_VERSION");
    let product = match std::env::var("AUM_RELEASE_LABEL") {
        Ok(label) if !label.trim().is_empty() => format!("{version} {}", label.trim()),
        _ => version.clone(),
    };
    let icon = icon.display().to_string().replace('\\', "\\\\");
    format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "FileDescription", "AI Usage Monitor"
      VALUE "ProductName", "AI Usage Monitor"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{product}"
      VALUE "OriginalFilename", "AI Usage Monitor.exe"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}

fn main() {
    println!("cargo:rerun-if-changed=icon/app.ico");
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-env-changed=AUM_RELEASE_LABEL");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe not found; building without the app icon");
        return;
    };
    let icon = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("icon")
        .join("app.ico");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let script = out.join("app.rc");
    let res = out.join("app.res");
    if std::fs::write(&script, resource_script(&icon)).is_err() {
        println!("cargo:warning=could not write the resource script; no app icon");
        return;
    }
    let ok = Command::new(&rc)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res)
        .arg(&script)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!("cargo:warning=rc.exe failed; building without the app icon");
    }
}
