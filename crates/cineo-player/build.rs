use std::path::PathBuf;

fn main() -> Result<(), String> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=CINEO_LIBMPV_STATIC");
    if std::env::var_os("CARGO_FEATURE_STATIC_LIBMPV").is_none() {
        return Ok(());
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return Err("static-libmpv is for Linux only".into());
    }
    let dir = std::env::var_os("CINEO_LIBMPV_STATIC")
        .map(PathBuf::from)
        .ok_or(
            "set CINEO_LIBMPV_STATIC to the folder scripts/build-libmpv-linux.sh put libmpv.a in",
        )?;
    let archive = dir.join("libmpv.a");
    if !archive.is_file() {
        return Err(format!("{} does not exist", archive.display()));
    }
    println!("cargo:rerun-if-changed={}", archive.display());
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static:-bundle=mpv");
    println!("cargo:rustc-link-lib=m");
    Ok(())
}
