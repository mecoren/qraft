// Qraft Tauri 命令与壳层
//
// 声明 Tauri 侧业务模块:IPC Command、AppState、存储适配、媒体/网络/正则实验室。
// 工具引擎(Tool trait、Registry、Executor、错误体系与全部后端工具)已抽成独立
// crate `qraft-core`(Tauri-free),本 crate 经 `pub use qraft_core::{core, tools}`
// 再导出,既有 `crate::core::*` 路径不变。Tauri 应用装配（插件、setup、
// invoke_handler、窗口事件）在 `apps/desktop-tauri/src-tauri/src/main.rs`。
// 各模块职责:
//   - store:   持久化存储(ConfigStore、HistoryStore)
//   - shell:   Shell 层(AppState、CommandResponse 包络、HistorySink 实现)
//   - commands:IPC Command 实现(tool/config/history/clipboard/fs/app)
//
// 注意:`commands` 和 `shell` 模块依赖 Tauri 运行时,在 `cargo test` 下
// 条件编译排除,避免测试二进制链接 WebView2 等 native DLL 导致运行失败。

// 测试代码允许使用 unwrap/expect/panic:这些是测试中惯用的失败快速触发方式,
// 在生产代码中仍按 Cargo.toml 中 lints.clippy 配置保持 warn 级别。
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
// `#[tauri::command] async fn` 包装器必须保持 async 供 generate_handler! 调度,
// 函数体内只是同步转发到 `*_inner`;clippy::unused_async 对其无意义。
#![allow(clippy::unused_async)]

// 工具引擎已抽成独立 crate `qraft-core`(不依赖 Tauri):这里仅做再导出,
// 保持 `crate::core::*` / `qraft_tauri::core::*` 的既有路径与 API 不变。
pub use qraft_core::{core, tools};

pub mod media;
pub mod net;
pub mod regex_lab;
pub mod store;

// Tauri 依赖模块:仅在非测试编译下包含
// `commands` 模块使用 `#[tauri::command]` 宏与 Tauri 运行时 trait,需要完整运行时
// `shell` 模块本身仅 `state` 子模块依赖运行时(见 shell/mod.rs),`response` 子模块
// 仅依赖 serde,可在测试下编译供集成测试断言 CommandResponse 包络
#[cfg(not(test))]
pub mod commands;
pub mod shell;

// 重导出 Core 层关键类型,方便外部使用(来源:qraft-core)
pub use qraft_core::{
    Alert, AlertLevel, AppError, EngineError, HistoryEntry, HistorySink, OutputMeta, StreamEvent,
    StreamingEntry, StreamingTool, Tool, ToolCategory, ToolContext, ToolEntry, ToolError,
    ToolExecutor, ToolInput, ToolMetadata, ToolOutput, ToolRegistry,
};

// 注册宏 register_tool / register_stream_tool 现位于 qraft-core crate 根
// (`qraft_core::register_tool!`);后端工具已在 qraft-core 内部完成注册,本 crate 不再使用。

// 重导出 Store 层
pub use store::config::{GeneralConfig, ShortcutBinding, ThemeConfig, ThemeMode, UserConfig};
#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn test_tool_error_reexport() {
        let err = ToolError::InvalidInput("test".into());
        assert_eq!(err.code(), "ERR_INVALID_INPUT");
    }

    #[test]
    fn test_tool_input_reexport() {
        let input = ToolInput::default();
        assert!(input.text.is_none());
    }

    #[test]
    fn test_tool_output_reexport() {
        let out = ToolOutput::default();
        assert_eq!(out.text, "");
    }

    #[test]
    fn test_tool_registry_reexport() {
        let _registry = ToolRegistry::global();
    }

    #[test]
    fn test_config_store_reexport() {
        // 仅验证 ThemeMode 已重导出可访问,无需绑定变量
        let _ = ThemeMode::Dark;
    }

    #[test]
    fn test_history_store_reexport() {
        let entry = HistoryEntry::default();
        assert_eq!(entry.tool_id, "");
    }
}
