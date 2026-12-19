use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/soon-player.ico");

    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let ico = manifest.join("assets").join("icons").join("soon-player.ico");
    if !ico.is_file() {
        return;
    }
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc_path = out_dir.join("soon-player.rc");
    let ico_escaped = ico.to_string_lossy().replace('\\', "/");
    if fs::write(&rc_path, format!("1 ICON \"{ico_escaped}\"\n")).is_err() {
        return;
    }

    match env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => embed_msvc(&rc_path, &out_dir),
        Ok("gnu") => embed_gnu(&rc_path, &out_dir),
        _ => {}
    }
}

fn embed_msvc(rc_path: &Path, out_dir: &Path) {
    let Some(rc) = find_rc_exe() else {
        println!("cargo:warning=rc.exe not found; skipping Windows icon resource");
        return;
    };
    let res_path = out_dir.join("soon-player.res");
    let status = Command::new(rc)
        .arg("/nologo")
        .arg(format!("/fo{}", res_path.display()))
        .arg(rc_path)
        .status();
    if status.is_ok_and(|s| s.success()) && res_path.is_file() {
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    }
}

fn embed_gnu(rc_path: &Path, out_dir: &Path) {
    let obj_path = out_dir.join("soon-player-res.o");
    for tool in ["x86_64-w64-mingw32-windres", "windres"] {
        let status = Command::new(tool)
            .args([rc_path.to_str().unwrap_or_default(), "-O", "coff", "-o"])
            .arg(&obj_path)
            .status();
        if status.is_ok_and(|s| s.success()) && obj_path.is_file() {
            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
            return;
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86") => "x86",
        _ => "x64",
    };
    let mut candidates = Vec::new();
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(root) = env::var_os(var) {
            let bin = PathBuf::from(root).join("Windows Kits").join("10").join("bin");
            if let Ok(entries) = fs::read_dir(bin) {
                for entry in entries.flatten() {
                    let rc = entry.path().join(arch).join("rc.exe");
                    if rc.is_file() {
                        candidates.push(rc);
                    }
                }
            }
        }
    }
    candidates.sort();
    candidates.pop()
}
