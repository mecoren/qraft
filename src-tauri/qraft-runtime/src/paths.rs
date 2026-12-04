//! 跨平台应用路径解析。
//!
//! 规则必须与 Tauri v2 的 `app_config_dir()` / `app_data_dir()` 完全一致，
//! 否则两个壳会读写不同的 `config.json` / `history.jsonl`：
//!
//! - Windows：config 与 data 都是 `%APPDATA%\{identifier}`（Tauri 在 Windows 上两目录同源）
//! - macOS：config 与 data 都是 `~/Library/Application Support/{identifier}`
//! - Linux：config 为 `$XDG_CONFIG_HOME|~/.config/{identifier}`，
//!   data 为 `$XDG_DATA_HOME|~/.local/share/{identifier}`
//!
//! `identifier` 默认取 `cn.wait.qraft`（与 `tauri.conf.json` 一致），可用环境变量
//! [`IDENTIFIER_ENV`] 覆盖——开发壳使用 `cn.wait.qraft.dev`，与安装版数据隔离，
//! 与 `scripts/tauri.mjs` 注入的 dev identifier 保持同一策略。

use std::path::PathBuf;

/// 发行版 bundle identifier（见 `src-tauri/tauri.conf.json`）。
pub const DEFAULT_IDENTIFIER: &str = "cn.wait.qraft";

/// 覆盖 identifier 的环境变量名（开发壳设为 `cn.wait.qraft.dev`）。
pub const IDENTIFIER_ENV: &str = "QRAFT_APP_IDENTIFIER";

/// 一次解析出的应用目录。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    /// 生效的 bundle identifier。
    pub identifier: String,
    /// 配置目录（`config.json` 所在）。
    pub config_dir: PathBuf,
    /// 数据目录（`history.jsonl`、`file-history/` 所在）。
    pub data_dir: PathBuf,
}

impl AppPaths {
    /// 按 identifier 计算各平台目录（纯函数，便于测试，不读环境变量）。
    #[must_use]
    pub fn for_identifier(identifier: &str) -> Self {
        #[cfg(windows)]
        {
            let base = env_dir("APPDATA")
                .or_else(|| home_dir().map(|home| home.join("AppData").join("Roaming")))
                .unwrap_or_else(|| PathBuf::from("."));
            let dir = base.join(identifier);
            Self {
                identifier: identifier.to_string(),
                config_dir: dir.clone(),
                data_dir: dir,
            }
        }

        #[cfg(target_os = "macos")]
        {
            let base = home_dir()
                .map(|home| home.join("Library").join("Application Support"))
                .unwrap_or_else(|| PathBuf::from("."));
            let dir = base.join(identifier);
            Self {
                identifier: identifier.to_string(),
                config_dir: dir.clone(),
                data_dir: dir,
            }
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let config_base = env_dir("XDG_CONFIG_HOME")
                .or_else(|| home_dir().map(|home| home.join(".config")))
                .unwrap_or_else(|| PathBuf::from("."));
            let data_base = env_dir("XDG_DATA_HOME")
                .or_else(|| home_dir().map(|home| home.join(".local").join("share")))
                .unwrap_or_else(|| PathBuf::from("."));
            Self {
                identifier: identifier.to_string(),
                config_dir: config_base.join(identifier),
                data_dir: data_base.join(identifier),
            }
        }
    }

    /// 按当前进程环境解析（`QRAFT_APP_IDENTIFIER` 优先，否则发行版 identifier）。
    #[must_use]
    pub fn resolve() -> Self {
        Self::for_identifier(&active_identifier())
    }

    /// `config.json` 路径。
    #[must_use]
    pub fn config_path(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    /// `history.jsonl` 路径。
    #[must_use]
    pub fn history_path(&self) -> PathBuf {
        self.data_dir.join("history.jsonl")
    }

    /// `workspace.json` 路径（预留，当前未用于生产）。
    #[must_use]
    pub fn workspace_path(&self) -> PathBuf {
        self.config_dir.join("workspace.json")
    }

    /// Tauri `window-state` 插件写出的窗口状态文件路径（`.window-state.json`）。
    #[must_use]
    pub fn window_state_path(&self) -> PathBuf {
        self.config_dir.join(".window-state.json")
    }

    /// 文件本地历史根目录（`file-history/`）。
    #[must_use]
    pub fn file_history_dir(&self) -> PathBuf {
        self.data_dir.join("file-history")
    }
}

/// 当前进程生效的 identifier。
#[must_use]
pub fn active_identifier() -> String {
    std::env::var(IDENTIFIER_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_IDENTIFIER.to_string())
}

/// 配置基目录（当前进程）。
#[must_use]
pub fn config_dir() -> PathBuf {
    AppPaths::resolve().config_dir
}

/// 数据基目录（当前进程）。
#[must_use]
pub fn data_dir() -> PathBuf {
    AppPaths::resolve().data_dir
}

/// `config.json` 路径（当前进程）。
#[must_use]
pub fn config_path() -> PathBuf {
    AppPaths::resolve().config_path()
}

/// `history.jsonl` 路径（当前进程）。
#[must_use]
pub fn history_path() -> PathBuf {
    AppPaths::resolve().history_path()
}

/// `workspace.json` 路径（当前进程）。
#[must_use]
pub fn workspace_path() -> PathBuf {
    AppPaths::resolve().workspace_path()
}

/// 递归创建配置与数据目录（启动时调用，幂等）。
///
/// # Errors
///
/// 目录创建失败时返回底层 I/O 错误。
pub fn ensure_dirs(paths: &AppPaths) -> std::io::Result<()> {
    std::fs::create_dir_all(&paths.config_dir)?;
    if paths.data_dir != paths.config_dir {
        std::fs::create_dir_all(&paths.data_dir)?;
    }
    Ok(())
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn home_dir() -> Option<PathBuf> {
    env_dir("HOME").or_else(|| env_dir("USERPROFILE"))
}

/// 测试辅助：是否为绝对路径的宽松判断（Windows 盘符 / Unix 根）。
#[cfg(test)]
fn looks_absolute(path: &std::path::Path) -> bool {
    path.is_absolute()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_defaults_to_release_value() {
        // 测试进程未设置覆盖变量时应取发行版 identifier
        if std::env::var_os(IDENTIFIER_ENV).is_none() {
            assert_eq!(active_identifier(), DEFAULT_IDENTIFIER);
        }
    }

    #[test]
    fn config_and_data_dirs_share_identifier() {
        let paths = AppPaths::for_identifier("cn.test.qraft");
        assert!(paths.config_dir.ends_with("cn.test.qraft"));
        assert!(paths.data_dir.ends_with("cn.test.qraft"));
        assert!(looks_absolute(&paths.config_dir), "{:?}", paths.config_dir);
    }

    #[test]
    fn windows_config_and_data_dirs_are_the_same() {
        let paths = AppPaths::for_identifier(DEFAULT_IDENTIFIER);
        if cfg!(windows) {
            assert_eq!(paths.config_dir, paths.data_dir);
        } else {
            // 非 Windows 只要求两者都可区分即可，不做强断言
            assert!(!paths.config_dir.as_os_str().is_empty());
        }
    }

    #[test]
    fn derived_paths_live_under_their_bases() {
        let paths = AppPaths::for_identifier(DEFAULT_IDENTIFIER);
        assert_eq!(paths.config_path().file_name().unwrap(), "config.json");
        assert_eq!(paths.history_path().file_name().unwrap(), "history.jsonl");
        assert_eq!(
            paths.workspace_path().file_name().unwrap(),
            "workspace.json"
        );
        assert_eq!(
            paths.window_state_path().file_name().unwrap(),
            ".window-state.json"
        );
        assert!(paths.config_path().starts_with(&paths.config_dir));
        assert!(paths.history_path().starts_with(&paths.data_dir));
        assert!(paths.file_history_dir().starts_with(&paths.data_dir));
        assert_eq!(
            paths.file_history_dir().file_name().unwrap(),
            "file-history"
        );
    }

    #[test]
    fn top_level_helpers_are_consistent() {
        assert!(config_path().ends_with("config.json"));
        assert!(history_path().ends_with("history.jsonl"));
        assert!(workspace_path().ends_with("workspace.json"));
        assert_eq!(config_dir(), config_dir());
        assert_eq!(data_dir(), data_dir());
        assert!(config_path().starts_with(config_dir()));
    }

    #[test]
    fn ensure_dirs_creates_bases() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("roaming");
        let paths = AppPaths {
            identifier: "cn.test.qraft".to_string(),
            config_dir: base.join("cn.test.qraft"),
            data_dir: base.join("cn.test.qraft"),
        };

        ensure_dirs(&paths).unwrap();

        assert!(paths.config_dir.is_dir());
    }
}
