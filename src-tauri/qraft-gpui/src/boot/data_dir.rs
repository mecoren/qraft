//! 数据目录解析。
//!
//! 与 Tauri 壳共用同一套路径规则（`qraft-runtime::paths`），GPUI 只负责在
//! 启动时创建目录并记录路径，不重新推导 `%APPDATA%` 组织名。

use std::path::PathBuf;

use qraft_runtime::paths::AppPaths;

/// 启动期解析出的应用目录。
pub struct AppData {
    pub paths: AppPaths,
}

impl AppData {
    /// 解析并确保配置/数据目录存在。
    ///
    /// # Errors
    ///
    /// 目录创建失败时返回底层 I/O 错误。
    pub fn init() -> std::io::Result<Self> {
        let paths = AppPaths::resolve();
        qraft_runtime::paths::ensure_dirs(&paths)?;
        Ok(Self { paths })
    }

    pub fn config_path(&self) -> PathBuf {
        self.paths.config_path()
    }

    pub fn history_path(&self) -> PathBuf {
        self.paths.history_path()
    }
}
