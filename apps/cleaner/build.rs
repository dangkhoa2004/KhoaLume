fn main() {
    println!("cargo:rerun-if-changed=khoalume-clean.res");
    // Giới hạn DLL phụ thuộc ngay khi Windows nạp ảnh PE, trước cả main.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=khoalume-clean=/DEPENDENTLOADFLAG:0x800");
        let dir = env!("CARGO_MANIFEST_DIR");
        println!("cargo:rustc-link-arg-bin=khoalume-clean={dir}/khoalume-clean.res");
        // Có manifest nhúng thì Windows không đọc file `.manifest` đặt cạnh, chỗ người khác có thể chèn DLL lạ.
        println!("cargo:rustc-link-arg-bin=khoalume-clean=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bin=khoalume-clean=/MANIFESTINPUT:{dir}/../installer/setup.manifest");
    }
}
