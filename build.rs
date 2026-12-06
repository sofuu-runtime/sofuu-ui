//! Compile the canonical MSL source into a `.metallib` for Apple targets.
//!
//! Hosts used to hand `newLibraryWithSource:` the source at every launch.
//! That requires the Metal runtime compiler XPC service, which is absent in
//! some sandboxed/CI macOS sessions (and costs launch time everywhere else).
//! Precompiling here keeps `shaders/msl/ui_shaders.metal` the single source of
//! truth: this script only produces the same library the runtime would.
//!
//! When the toolchain is unavailable (Linux host, CLT-only Mac, cross build)
//! the output is empty and `shaders.rs` exposes an empty slice; the native
//! shim then falls back to `newLibraryWithSource:`.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=shaders/msl/ui_shaders.metal");

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out.join("ui_shaders.metallib");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let simulator = target_env == "sim";
    let sdk = match target_os.as_str() {
        "macos" => Some("macosx"),
        "ios" if simulator => Some("iphonesimulator"),
        "ios" => Some("iphoneos"),
        "tvos" if simulator => Some("appletvsimulator"),
        "tvos" => Some("appletvos"),
        "watchos" if simulator => Some("watchsimulator"),
        "watchos" => Some("watchos"),
        _ => None,
    };
    // Create an empty placeholder first so `include_bytes!` always resolves,
    // even when the compiler is unavailable.
    let _ = std::fs::write(&dest, b"");
    let Some(sdk) = sdk else {
        return;
    };
    let src = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"))
        .join("shaders/msl/ui_shaders.metal");
    let status = Command::new("xcrun")
        .args([
            "-sdk",
            sdk,
            "metal",
            src.to_str().expect("utf-8 path"),
            "-o",
            dest.to_str().expect("utf-8 path"),
        ])
        .status();
    match status {
        Ok(s) if s.success() => {}
        _ => {
            // Leave the placeholder in place; native code compiles from source.
            let _ = std::fs::write(&dest, b"");
        }
    }
}
