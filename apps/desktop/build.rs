//! Bản canh chừng dùng chung file chạy với thanh nhưng không vẽ gì. Nạp trễ các DLL đồ hoạ để nó chỉ tốn
//! vài MB RAM: DLL nào chưa gọi tới thì chưa nằm trong bộ nhớ.

const LAZY: [&str; 12] = [
    "d2d1", "d3d11", "dwrite", "dxgi", "dcomp", "dwmapi", "imm32", "winmm", "mmdevapi", "wlanapi", "iphlpapi",
    "secur32",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=khoalume.res");
    println!("cargo:rerun-if-changed=khoalume.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    // Icon và tên hiện trong Alt+Tab, Task Manager. Tạo bằng `node tools/resources.mjs`.
    println!("cargo:rustc-link-arg-bins={}/khoalume.res", env!("CARGO_MANIFEST_DIR"));
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}/khoalume.manifest",
        env!("CARGO_MANIFEST_DIR")
    );
    println!("cargo:rustc-link-lib=delayimp");
    for dll in LAZY {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
    }
    // Không báo khi một DLL trong danh sách không được dùng tới.
    println!("cargo:rustc-link-arg-bins=/IGNORE:4199");
}
