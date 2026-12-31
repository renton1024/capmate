//! Emit runtime library search paths for the bundled CrispASR native library.
//!
//! `crispasr-sys` links `libcrispasr` via `CRISPASR_LIB_DIR`, but its legacy
//! prebuilt path does not emit an rpath. We add both the build-time directory
//! (for local `cargo run` / `cargo test`) and the bundled relative location
//! (for `.app/Contents/Frameworks` and portable `<dir>/../lib`).

use std::{env, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=CRISPASR_LIB_DIR");
    let dir = env::var("CRISPASR_LIB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/lib"));

    if dir.is_dir() {
        println!("cargo:rustc-link-search=native={}", dir.display());
    }

    match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => {
            println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
            println!("cargo:rustc-link-arg=-Wl,-rpath,@loader_path/../Frameworks");
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
        }
        Ok("linux") => {
            println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/../lib");
            println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dir.display());
        }
        _ => {}
    }
}
