use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(pm_crypto_linked)");
    println!("cargo:rerun-if-env-changed=PM_CRYPTO_LIB_DIR");
    println!("cargo:rerun-if-changed=../../crypto-zig/src/root.zig");
    println!("cargo:rerun-if-changed=../../zig-out/lib/libpm_crypto.a");

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_arch != "wasm32" {
        return;
    }

    let lib_dir = match env::var("PM_CRYPTO_LIB_DIR") {
        Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => match env::var("CARGO_MANIFEST_DIR") {
            Ok(manifest) => PathBuf::from(manifest).join("../../zig-out/lib"),
            Err(_) => return,
        },
    };

    let archive = lib_dir.join("libpm_crypto.a");
    if archive.exists()
        && let Some(dir_str) = lib_dir.to_str()
    {
        println!("cargo:rustc-link-search=native={dir_str}");
        println!("cargo:rustc-link-lib=static=pm_crypto");
        println!("cargo:rustc-cfg=pm_crypto_linked");
    }
}
