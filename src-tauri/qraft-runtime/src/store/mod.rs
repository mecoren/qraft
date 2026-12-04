//! 配置 / 历史持久化（从 Tauri 壳下沉，Tauri-free）。
//!
//! 数据契约是已发布的，两个壳必须共用同一实现：
//! - `config.json`：用户配置（版本化 schema，见 [`config::UserConfig`]）
//! - `history.jsonl`：一行一条执行历史（见 [`history::JsonlHistoryStore`]）
//! - `file-history/`：编辑器本地文件快照（见 [`file_history::FileHistoryStore`]）

pub mod config;
pub mod file_history;
pub mod history;

pub use crate::paths::{config_dir, config_path, history_path, workspace_path};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_paths_point_into_config_dir() {
        let base = config_dir();
        assert!(config_path().starts_with(&base));
        assert!(
            history_path().starts_with(&base)
                || history_path().starts_with(crate::paths::data_dir())
        );
        assert!(workspace_path().starts_with(&base));
    }
}
