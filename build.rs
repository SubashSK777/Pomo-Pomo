use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/gdrive-oauth.json");
    println!("cargo:rerun-if-changed=assets/gdrive-oauth.example.json");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));

    // Embed local OAuth credentials if present; otherwise fall back to empty example
    let oauth_src = if Path::new("assets/gdrive-oauth.json").exists() {
        "assets/gdrive-oauth.json"
    } else {
        "assets/gdrive-oauth.example.json"
    };
    fs::copy(oauth_src, out_dir.join("bundled_oauth.json"))
        .expect("Failed staging bundled_oauth.json");

    let res_obj = out_dir.join("app_res.o");
    let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());
    let status = Command::new(&windres)
        .args([
            "-I",
            "assets",
            "assets/app.rc",
            "-O",
            "coff",
            "-o",
            res_obj.to_str().unwrap(),
        ])
        .status()
        .expect("Failed to invoke windres for Windows icon & version resource");

    if !status.success() {
        panic!("windres failed with status {status}");
    }

    println!("cargo:rustc-link-arg-bins={}", res_obj.display());
    println!("cargo:rustc-link-arg-bins=-static-libgcc");
    println!("cargo:rustc-link-arg-bins=-Wl,-Bstatic,-lwinpthread,-Bdynamic");
}
