//! Windows VERSIONINFO：让 exe 的「属性 → 详细信息」显示与 `Cargo.toml` 一致的版本，
//! 打包脚本据此拒绝「旧 exe + 新版本号」的错配产物。
#![allow(clippy::expect_used)] // 构建脚本：资源编译失败必须中止构建
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set("FileDescription", "Qraft");
        resource.set("ProductName", "Qraft");
        resource.set("FileVersion", env!("CARGO_PKG_VERSION"));
        resource.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        resource.set("LegalCopyright", "MIT License · Qraft Team");
        resource.set_icon("../desktop/src-tauri/icons/icon.ico");
        resource
            .compile()
            .expect("compile Windows VERSIONINFO/icon resources");
    }
}
