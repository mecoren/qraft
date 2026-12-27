//! 构建脚本：把品牌 `.ico` 嵌入 exe（Windows 任务栏/资源管理器图标）。
//!
//! GPUI 的 `WindowOptions` 没有 icon 字段，平台层按资源 id 1 从 exe 加载
//! 窗口图标；未嵌入资源时任务栏显示系统占位图标。图标源与 Tauri/移动端
//! 同一枚（`apps/desktop-tauri/src-tauri/icons/icon.ico`）。

// 构建脚本在环境缺失或资源编译失败时必须立刻让构建失败，panic 是预期行为。
#![allow(clippy::unwrap_used, clippy::panic)]

fn main() {
    let icon = std::path::Path::new("../desktop-tauri/src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());

    // embed-resource 只在 Windows target 的 build-dependencies 里：用 cfg 隔离，
    // 否则非 Windows 目标上 build script 会因 unresolved crate 直接失败。
    #[cfg(target_os = "windows")]
    {
        let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let icon_path = manifest_dir.join(icon);
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let rc_path = out_dir.join("qraft.rc");
        // RC 预处理器会把反斜杠当转义（如 `\a` 丢失），统一用正斜杠。
        let icon_path_str = icon_path.display().to_string().replace('\\', "/");
        let rc = format!("1 ICON \"{icon_path_str}\"\n");
        if let Err(error) = std::fs::write(&rc_path, rc) {
            panic!("write Windows resource script failed: {error}");
        }
        if let Err(error) =
            embed_resource::compile(&rc_path, embed_resource::NONE).manifest_required()
        {
            panic!("embed Windows icon failed: {error}");
        }
    }
}
