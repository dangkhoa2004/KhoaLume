//! Nhúng icon, thông tin phiên bản từ `apps/installer/khoalume-setup.res`, manifest `asInvoker`, và bật cờ
//! `khoalume_bundle` khi có đủ hai biến môi trường `KHOALUME_EXE` và `KHOALUME_CLEAN_EXE`.

use std::path::Path;

fn main() {
    let dir = env!("CARGO_MANIFEST_DIR");
    let app_res = Path::new(dir).join("khoalume-setup.res");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=setup.manifest");
    println!("cargo:rerun-if-changed={}", app_res.display());
    println!("cargo:rerun-if-env-changed=KHOALUME_EXE");
    println!("cargo:rerun-if-env-changed=KHOALUME_CLEAN_EXE");
    println!("cargo:rustc-check-cfg=cfg(khoalume_bundle)");

    if let (Ok(exe), Ok(clean)) = (std::env::var("KHOALUME_EXE"), std::env::var("KHOALUME_CLEAN_EXE"))
        && !exe.is_empty()
        && !clean.is_empty()
    {
        println!("cargo:rerun-if-changed={exe}");
        println!("cargo:rerun-if-changed={clean}");
        println!("cargo:rustc-cfg=khoalume_bundle");
    }

    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    println!("cargo:rustc-link-arg-bins={}", app_res.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{dir}/setup.manifest");
}
