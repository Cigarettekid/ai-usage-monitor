//! Embeds the gauge icon and file details (icon/app.rc) into the executable.
//! Uses the Windows SDK resource compiler; no extra crates. If rc.exe cannot be
//! found the build still succeeds, only without an icon.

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

fn main() {
    println!("cargo:rerun-if-changed=icon/app.rc");
    println!("cargo:rerun-if-changed=icon/app.ico");
    println!("cargo:rerun-if-env-changed=RC");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let Some(rc) = find_rc() else {
        println!("cargo:warning=rc.exe not found; building without the app icon");
        return;
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("icon");
    let res = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("app.res");
    let ok = Command::new(&rc)
        .arg("/nologo")
        .arg("/I")
        .arg(&dir)
        .arg("/fo")
        .arg(&res)
        .arg(dir.join("app.rc"))
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!("cargo:warning=rc.exe failed; building without the app icon");
    }
}
