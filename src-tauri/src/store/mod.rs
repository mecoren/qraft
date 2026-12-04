//! 配置 / 历史持久化兼容层。
//!
//! 实现在 `qraft-runtime`（Tauri-free），Tauri 壳与 GPUI 壳共用同一份代码与
//! 同一套数据契约；这里只保留原有模块路径，避免命令层与集成测试大范围改动。

pub use qraft_runtime::store::{config, file_history, history};
pub use qraft_runtime::store::{config_dir, config_path, history_path, workspace_path};
