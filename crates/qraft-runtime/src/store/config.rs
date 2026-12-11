use async_trait::async_trait;
use atomicwrites::{AtomicFile, OverwriteBehavior};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;

use crate::paths::config_path as default_config_path;
use qraft_core::ToolError;

/// 配置访问接口(异步,便于未来扩展)
#[async_trait]
pub trait ConfigStore: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<Value>, ToolError>;
    async fn set(&self, key: &str, value: Value) -> Result<(), ToolError>;
    async fn get_all(&self) -> Result<UserConfig, ToolError>;
    async fn reset(&self, key: &str) -> Result<(), ToolError>;
}

/// 用户配置根结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserConfig {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub theme: ThemeConfig,
    #[serde(default)]
    pub shortcuts: ShortcutBinding,
    #[serde(default)]
    pub tool_prefs: HashMap<String, Value>,
    #[serde(default)]
    pub editor: EditorConfig,
    /// 未知/未来字段原样保留：双壳共用 config.json，任一版本写回时不得丢掉
    /// 另一版本新增的键。`flatten` 让它们与已知字段同级序列化。
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            version: 1,
            general: GeneralConfig::default(),
            theme: ThemeConfig::default(),
            shortcuts: ShortcutBinding::default(),
            tool_prefs: HashMap::new(),
            editor: EditorConfig::default(),
            extra: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorConfig {
    #[serde(default)]
    pub naming_convention: NamingConventionConfig,
    #[serde(default)]
    pub display: EditorDisplayConfig,
}

/// 编辑器展示配置(键名与前端 `types/config.ts` 的 `EditorDisplayConfig` 严格一致)
///
/// 布尔项是 Monaco 展示开关的自然映射,字段与前端一一对应,不接受合并或位压缩。
/// 默认值与前端 `DEFAULT_EDITOR_DISPLAY` 一致(全开、13px、2 空格):旧 config.json
/// 缺键时回填同一观感,不能落在 `bool::default() = false` 上。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[allow(clippy::struct_excessive_bools)]
pub struct EditorDisplayConfig {
    pub bracket_pair_colorization: bool,
    pub sticky_scroll: bool,
    pub indentation_guides: bool,
    pub word_wrap: bool,
    pub minimap: bool,
    pub font_size: u32,
    pub tab_size: u32,
    /// 缩进字符 true=空格 / false=Tab
    pub insert_spaces: bool,
}

impl Default for EditorDisplayConfig {
    fn default() -> Self {
        Self {
            bracket_pair_colorization: true,
            sticky_scroll: true,
            indentation_guides: true,
            word_wrap: true,
            minimap: true,
            font_size: 13,
            tab_size: 2,
            insert_spaces: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NamingConventionConfig {
    pub enabled: Vec<String>,
    pub order: Vec<String>,
}

impl Default for NamingConventionConfig {
    fn default() -> Self {
        Self {
            enabled: ["SNAKE_CASE", "CamelCase", "camelCase", "snake_case"]
                .map(ToString::to_string)
                .to_vec(),
            order: [
                "snake_case",
                "camelCase",
                "SNAKE_CASE",
                "CamelCase",
                "kebab-case",
                "space case",
                "Camel Case",
            ]
            .map(ToString::to_string)
            .to_vec(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub language: String,
    pub font_size: u32,
    pub max_history: usize,
    pub confirm_on_clear: bool,
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            language: default_language(),
            font_size: 14,
            max_history: 100,
            confirm_on_clear: true,
        }
    }
}

/// 界面语言默认值:与前端 `DEFAULT_USER_CONFIG` 对齐(zh-CN 优先现状)
fn default_language() -> String {
    "zh-CN".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub mode: ThemeMode,
    pub accent_color: String,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            mode: ThemeMode::Dark,
            accent_color: "#3B82F6".to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutBinding {
    #[serde(default)]
    pub open_command_palette: String,
    #[serde(default)]
    pub toggle_sidebar: String,
    #[serde(default)]
    pub execute_tool: String,
    #[serde(default)]
    pub clear_input: String,
    #[serde(default)]
    pub copy_output: String,
    #[serde(default)]
    pub toggle_settings: String,
    #[serde(default)]
    pub switch_tool: String,
    #[serde(default)]
    pub open_history: String,
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub close_panel: String,
    #[serde(default)]
    pub save_file: String,
    #[serde(default)]
    pub global_search: String,
    #[serde(default)]
    pub cycle_naming_case: String,
    #[serde(default)]
    pub toggle_case: String,
    #[serde(default)]
    pub new_file: String,
    #[serde(default)]
    pub open_file: String,
    #[serde(default)]
    pub save_all: String,
    #[serde(default)]
    pub close_editor: String,
    #[serde(default)]
    pub close_all_editors: String,
    #[serde(default)]
    pub toggle_editor_sidebar: String,
    #[serde(default)]
    pub next_tab: String,
    #[serde(default)]
    pub previous_tab: String,
    #[serde(default)]
    pub reopen_closed_tab: String,
    #[serde(default)]
    pub navigate_edit_back: String,
    #[serde(default)]
    pub navigate_edit_forward: String,
    #[serde(default)]
    pub diff_prev_change: String,
    #[serde(default)]
    pub diff_next_change: String,
}

impl Default for ShortcutBinding {
    fn default() -> Self {
        Self {
            open_command_palette: "Ctrl+K".into(),
            toggle_sidebar: "Ctrl+B".into(),
            execute_tool: "Ctrl+Enter".into(),
            clear_input: "Ctrl+L".into(),
            copy_output: "Ctrl+Shift+C".into(),
            toggle_settings: "Ctrl+,".into(),
            switch_tool: "Ctrl+P".into(),
            open_history: "Ctrl+H".into(),
            search: "Ctrl+F".into(),
            close_panel: "Esc".into(),
            save_file: "Ctrl+S".into(),
            global_search: "Ctrl+Shift+F".into(),
            cycle_naming_case: "Ctrl+Shift+U".into(),
            toggle_case: "Ctrl+Shift+L".into(),
            new_file: "Ctrl+N".into(),
            open_file: "Ctrl+O".into(),
            save_all: "Ctrl+Shift+S".into(),
            close_editor: "Ctrl+W".into(),
            close_all_editors: "Ctrl+Shift+W".into(),
            toggle_editor_sidebar: "Ctrl+B".into(),
            next_tab: "Ctrl+Tab".into(),
            previous_tab: "Ctrl+Shift+Tab".into(),
            reopen_closed_tab: "Ctrl+Shift+T".into(),
            navigate_edit_back: "Alt+Left".into(),
            navigate_edit_forward: "Alt+Right".into(),
            diff_prev_change: "F7".into(),
            diff_next_change: "Shift+F7".into(),
        }
    }
}

/// JSON 文件实现的 `ConfigStore`
///
/// 内存中维护 `UserConfig` 副本,通过 `RwLock` 保护并发读;
/// 写入时先更新内存再原子写入磁盘(atomicwrites),避免半写损坏。
pub struct JsonConfigStore {
    config: RwLock<UserConfig>,
    path: PathBuf,
}

impl JsonConfigStore {
    /// 用指定路径构造(测试用)
    ///
    /// 若文件存在则读取并解析;解析失败回退到默认配置(避免损坏文件阻塞启动)。
    #[must_use]
    #[allow(clippy::unwrap_used)]
    pub fn new(path: PathBuf) -> Self {
        let config = if path.exists() {
            let json = std::fs::read_to_string(&path).unwrap_or_default();
            serde_json::from_str(&json).unwrap_or_default()
        } else {
            UserConfig::default()
        };
        Self {
            config: RwLock::new(config),
            path,
        }
    }

    /// 用默认路径加载
    #[must_use]
    pub fn load() -> Self {
        Self::new(default_config_path())
    }

    /// 将内存中的配置原子写入磁盘
    ///
    /// atomicwrites 保证写入要么完整成功要么文件保持原状,避免崩溃导致半写。
    fn persist(&self) -> Result<(), ToolError> {
        let config = self.config.read().clone();
        let json = serde_json::to_string_pretty(&config)
            .map_err(|e| ToolError::Internal(format!("serialize config: {e}")))?;

        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| ToolError::Internal(format!("create config dir: {e}")))?;
        }

        let af = AtomicFile::new(&self.path, OverwriteBehavior::AllowOverwrite);
        af.write(|f| f.write_all(json.as_bytes()))
            .map_err(|e| ToolError::Internal(format!("atomic write config: {e}")))
    }
}

#[async_trait]
impl ConfigStore for JsonConfigStore {
    async fn get(&self, key: &str) -> Result<Option<Value>, ToolError> {
        let config = self.config.read().clone();
        let mut value = serde_json::to_value(&config)
            .map_err(|e| ToolError::Internal(format!("serialize config: {e}")))?;
        // 按点号路径逐级下钻,任一段缺失即返回 None
        for segment in key.split('.') {
            if segment.is_empty() {
                continue;
            }
            match value.get(segment) {
                Some(v) => value = v.clone(),
                None => return Ok(None),
            }
        }
        if value.is_null() {
            Ok(None)
        } else {
            Ok(Some(value))
        }
    }

    async fn set(&self, key: &str, value: Value) -> Result<(), ToolError> {
        let segments: Vec<&str> = key.split('.').filter(|s| !s.is_empty()).collect();
        if segments.is_empty() {
            return Err(ToolError::InvalidInput("empty config key".into()));
        }

        {
            let mut config = self.config.write();
            // 工具会话缓存热路径:`tool_prefs.<name>` 单次载荷可达数 MB,直接落到
            // HashMap,避免为改一个键把整份配置(含其它工具的大载荷)序列化再
            // 反序列化两轮。更深的路径(tool_prefs.a.b)仍走通用分支
            if segments.len() == 2 && segments[0] == "tool_prefs" {
                config.tool_prefs.insert(segments[1].to_string(), value);
            } else {
                let mut root = serde_json::to_value(&*config)
                    .map_err(|e| ToolError::Internal(format!("serialize config: {e}")))?;

                // 遍历到倒数第二段,每段必须存在且为对象
                let mut current = &mut root;
                for seg in &segments[..segments.len() - 1] {
                    current = current.get_mut(*seg).ok_or_else(|| {
                        ToolError::InvalidInput(format!("invalid config path: {key}"))
                    })?;
                }
                // segments 已在上方 is_empty 检查中保证非空,直接取末位元素
                let last = segments[segments.len() - 1];
                if let Some(obj) = current.as_object_mut() {
                    obj.insert(last.to_string(), value);
                } else {
                    return Err(ToolError::InvalidInput(format!(
                        "config path not an object: {key}"
                    )));
                }

                *config = serde_json::from_value(root)
                    .map_err(|e| ToolError::Internal(format!("deserialize config: {e}")))?;
            }
        }
        self.persist()
    }

    async fn get_all(&self) -> Result<UserConfig, ToolError> {
        Ok(self.config.read().clone())
    }

    async fn reset(&self, key: &str) -> Result<(), ToolError> {
        // 取默认配置中对应路径的值,再 set 回当前配置
        let default_config = UserConfig::default();
        let default_value = serde_json::to_value(&default_config)
            .map_err(|e| ToolError::Internal(format!("serialize default: {e}")))?;
        let mut value = default_value;
        for segment in key.split('.') {
            if segment.is_empty() {
                continue;
            }
            value = value.get(segment).cloned().unwrap_or(Value::Null);
        }
        self.set(key, value).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tempfile::TempDir;

    fn temp_config_path() -> (TempDir, PathBuf) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        (dir, path)
    }

    #[tokio::test]
    async fn test_get_nonexistent_key_returns_none() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        let result = store.get("nonexistent.key").await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_set_and_get_top_level() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        store
            .set("theme", json!({"mode": "dark", "accent_color": "#3b82f6"}))
            .await
            .unwrap();
        let val = store.get("theme").await.unwrap().unwrap();
        assert_eq!(val["mode"], "dark");
    }

    #[tokio::test]
    async fn test_set_and_get_nested_path() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        store.set("theme.mode", json!("light")).await.unwrap();
        let val = store.get("theme.mode").await.unwrap().unwrap();
        assert_eq!(val, "light");
    }

    /// `tool_prefs.<name>` 是工具会话缓存的写入键(编辑器工作区、Markdown 文档等),
    /// 走 `HashMap` 直写快路径:覆盖写只替换目标键,且与其它工具的载荷互不影响
    #[tokio::test]
    async fn test_tool_prefs_blob_replaces_only_its_own_key() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path.clone());
        store
            .set("tool_prefs.editor_workspace_v1", json!({"tabs": [1, 2, 3]}))
            .await
            .unwrap();
        store
            .set("tool_prefs.markdown_preview_docs_v1", json!({"docs": []}))
            .await
            .unwrap();
        store
            .set("tool_prefs.editor_workspace_v1", json!({"tabs": []}))
            .await
            .unwrap();

        let overwritten = store
            .get("tool_prefs.editor_workspace_v1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(overwritten, json!({"tabs": []}));
        let untouched = store
            .get("tool_prefs.markdown_preview_docs_v1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(untouched, json!({"docs": []}));

        // 快路径同样落盘:新实例可从同一文件还原
        let reopened = JsonConfigStore::new(path);
        let restored = reopened
            .get("tool_prefs.markdown_preview_docs_v1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restored, json!({"docs": []}));
    }

    /// 更深的 `tool_prefs.a.b` 路径不进快路径,仍由通用分支逐层下钻写入
    #[tokio::test]
    async fn test_tool_prefs_deeper_path_nests_via_generic_route() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        store
            .set("tool_prefs.json_formatter", json!({"values": {}}))
            .await
            .unwrap();
        store
            .set("tool_prefs.json_formatter.values.indent", json!(4))
            .await
            .unwrap();
        let val = store
            .get("tool_prefs.json_formatter.values.indent")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(val, 4);
    }

    #[tokio::test]
    async fn test_get_all_default() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        let config = store.get_all().await.unwrap();
        assert_eq!(config.version, 1);
        assert_eq!(config.general.font_size, 14);
        assert_eq!(config.general.max_history, 100);
        assert_eq!(config.general.language, "zh-CN");
        assert!(config.general.confirm_on_clear);
        assert_eq!(config.theme.accent_color, "#3B82F6");
    }

    /// 缺字段的 config.json(旧版/前端只写部分键)必须回填与 Tauri
    /// `DEFAULT_EDITOR_DISPLAY` 完全一致的观感,而不是 serde 的 false/0。
    #[test]
    fn test_missing_fields_fall_back_to_tauri_defaults() {
        let config: UserConfig = serde_json::from_str("{}").unwrap();
        let display = &config.editor.display;
        assert!(display.bracket_pair_colorization);
        assert!(display.sticky_scroll);
        assert!(display.indentation_guides);
        assert!(display.word_wrap);
        assert!(display.minimap);
        assert_eq!(display.font_size, 13);
        assert_eq!(display.tab_size, 2);
        assert!(display.insert_spaces);
        assert_eq!(
            config.editor.naming_convention.enabled,
            ["SNAKE_CASE", "CamelCase", "camelCase", "snake_case"]
        );
        assert_eq!(
            config.editor.naming_convention.order.first().unwrap(),
            "snake_case"
        );

        let partial: UserConfig =
            serde_json::from_str(r#"{"editor":{"display":{"fontSize":20}}}"#).unwrap();
        assert_eq!(partial.editor.display.font_size, 20);
        assert!(partial.editor.display.bracket_pair_colorization);
        assert_eq!(partial.editor.display.tab_size, 2);
    }

    #[tokio::test]
    async fn test_reset_to_default() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        store.set("theme.mode", json!("light")).await.unwrap();
        assert!(store.get("theme.mode").await.unwrap().is_some());
        store.reset("theme.mode").await.unwrap();
        // reset 后 theme.mode 回到默认(ThemeMode::default() = Dark,序列化为 "dark")
        let val = store.get("theme.mode").await.unwrap().unwrap();
        assert_eq!(val, json!("dark"));
    }

    #[tokio::test]
    async fn test_persist_across_instances() {
        let (_tmp, path) = temp_config_path();
        {
            let store = JsonConfigStore::new(path.clone());
            store.set("general.language", json!("zh")).await.unwrap();
        }
        // 新实例加载同一文件
        let store2 = JsonConfigStore::new(path);
        let val = store2.get("general.language").await.unwrap().unwrap();
        assert_eq!(val, "zh");
    }

    #[tokio::test]
    async fn test_concurrent_set_safe() {
        let (_tmp, path) = temp_config_path();
        let store = std::sync::Arc::new(JsonConfigStore::new(path));
        let mut handles = vec![];
        for i in 0..5 {
            let s = store.clone();
            handles.push(tokio::spawn(async move {
                s.set("general.font_size", json!(i)).await
            }));
        }
        for h in handles {
            h.await.unwrap().unwrap();
        }
        // 文件应可读且为有效 JSON
        let val = store.get("general.font_size").await.unwrap().unwrap();
        assert!(val.is_number());
    }

    #[tokio::test]
    async fn test_editor_display_roundtrip() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        // camelCase 键名与前端 setConfig('editor.display.xxx') 严格一致,
        // 反序列化回 UserConfig 后不能被 serde 静默丢弃
        store
            .set(
                "editor.display",
                json!({
                    "bracketPairColorization": false,
                    "stickyScroll": true,
                    "indentationGuides": false,
                    "wordWrap": false,
                    "minimap": false,
                    "fontSize": 16,
                    "tabSize": 4
                }),
            )
            .await
            .unwrap();
        let config = store.get_all().await.unwrap();
        let display = &config.editor.display;
        assert!(!display.bracket_pair_colorization);
        assert!(display.sticky_scroll);
        assert!(!display.indentation_guides);
        assert!(!display.word_wrap);
        assert!(!display.minimap);
        assert_eq!(display.font_size, 16);
        assert_eq!(display.tab_size, 4);
        // 单字段路径写入同样存活
        store
            .set("editor.display.fontSize", json!(20))
            .await
            .unwrap();
        assert_eq!(store.get_all().await.unwrap().editor.display.font_size, 20);
    }

    #[tokio::test]
    async fn test_legacy_config_without_editor_display() {
        let (_tmp, path) = temp_config_path();
        // 模拟旧版本持久化数据:editor 只有 namingConvention,无 display
        std::fs::write(
            &path,
            json!({
                "version": 1,
                "editor": {
                    "namingConvention": { "enabled": ["snake_case"], "order": ["snake_case"] }
                }
            })
            .to_string(),
        )
        .unwrap();
        let store = JsonConfigStore::new(path);
        // 旧数据读取不 panic;新写入 display 正常合并,不影响既有 namingConvention
        store
            .set("editor.display.minimap", json!(false))
            .await
            .unwrap();
        let config = store.get_all().await.unwrap();
        assert!(!config.editor.display.minimap);
        assert_eq!(
            config.editor.naming_convention.enabled,
            vec!["snake_case".to_string()]
        );
    }

    /// 旧版本持久化数据无 `insertSpaces` 键:serde 缺省必须回填 true(空格),
    /// 不能用 `#[serde(default)]` 翻成 false(Tab)
    #[tokio::test]
    async fn test_legacy_display_without_insert_spaces_defaults_to_spaces() {
        let (_tmp, path) = temp_config_path();
        std::fs::write(
            &path,
            json!({
                "version": 1,
                "editor": { "display": { "tabSize": 4 } }
            })
            .to_string(),
        )
        .unwrap();
        let store = JsonConfigStore::new(path);
        let config = store.get_all().await.unwrap();
        assert!(config.editor.display.insert_spaces);
        assert_eq!(config.editor.display.tab_size, 4);
    }

    /// 用户显式选 Tab(insertSpaces:false)经 set 写入后透传不改写
    #[tokio::test]
    async fn test_insert_spaces_explicit_false_roundtrip() {
        let (_tmp, path) = temp_config_path();
        let store = JsonConfigStore::new(path);
        store
            .set("editor.display.insertSpaces", json!(false))
            .await
            .unwrap();
        assert!(!store.get_all().await.unwrap().editor.display.insert_spaces);
    }

    /// 双壳共用 config.json：任一版本新增的未知字段在另一版本写回时必须保留，
    /// 不能被 serde 静默丢弃。
    #[tokio::test]
    async fn test_unknown_fields_survive_roundtrip() {
        let (_tmp, path) = temp_config_path();
        std::fs::write(
            &path,
            json!({
                "version": 1,
                "general": { "language": "zh-CN" },
                "futureSection": { "enabled": true, "level": 3 }
            })
            .to_string(),
        )
        .unwrap();

        let store = JsonConfigStore::new(path.clone());
        store.set("general.font_size", json!(15)).await.unwrap();

        let raw = std::fs::read_to_string(&path).unwrap();
        let written: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(written["futureSection"]["enabled"], json!(true));
        assert_eq!(written["futureSection"]["level"], json!(3));
        assert_eq!(written["general"]["font_size"], json!(15));
    }
}
