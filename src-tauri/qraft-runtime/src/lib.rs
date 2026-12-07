//! Qraft 共享运行时（Tauri-free）。
//!
//! 供两个桌面壳共用：`qraft`（Tauri v2）与 `qraft-gpui`（GPUI）。
//! 这里只放与 UI 框架无关的基础设施——路径解析、配置/历史持久化、原子 I/O；
//! 任何需要 `tauri` 或 `gpui` 类型的能力都必须留在各自壳内。
//!
//! 模块边界：
//! - [`paths`]：跨平台应用目录，规则与 Tauri v2 的 `app_config_dir` / `app_data_dir` 一致
//! - [`store`]：`config.json` / `history.jsonl` / `file-history/` 的已发布数据契约实现
//! - [`media`]：壳层共用的纯 I/O 原语（原子写盘、文本编码、大文件流式读取）
//! - [`net`]：登记白名单内的网络查询（IP 归属地），只在用户显式触发时调用

pub mod media;
pub mod net;
pub mod paths;
pub mod store;
