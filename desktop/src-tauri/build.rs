fn main() {
    use std::{path::Path, process::Command};

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    println!("cargo:rerun-if-changed=../../frontend/desktop");
    println!("cargo:rerun-if-changed=../../frontend/scripts/build-desktop.mjs");
    println!("cargo:rerun-if-changed=../../package-lock.json");
    let status = Command::new("node")
        .arg(root.join("frontend/scripts/build-desktop.mjs"))
        .status()
        .expect("Desktop frontend build requires Node.js and npm ci at the repository root");
    assert!(status.success(), "Could not build the desktop frontend");
    tauri_build::build();
}
