//! 壳层偏好与共享配置持久化：`prefs.json` ↔ `config.json.tool_prefs.shell_ui`。
//!
//! 复用 GPUI `PrefsStore`（`#[path]` 单一源），保持最后写入者胜出与未知字段保留；
//! nsh 专属偏好（强调色 / 减少动效）写入 `config.json.tool_prefs.nsh_ui`；
//! Markdown 持久化使用 `config.json.tool_prefs.<key>`。

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use crate::i18n::Lang;
use crate::prefs::PrefsStore;

fn store_slot() -> &'static Mutex<Option<PrefsStore>> {
    static STORE: OnceLock<Mutex<Option<PrefsStore>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(None))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// `prefs.json` 路径：默认与 GPUI 共用配置目录，测试可用 `QRAFT_NSH_PREFS` 隔离。
pub fn prefs_path() -> PathBuf {
    if let Ok(path) = std::env::var("QRAFT_NSH_PREFS") {
        return PathBuf::from(path);
    }
    qraft_runtime::paths::config_dir().join("prefs.json")
}

/// 共享配置文件路径（测试可用 `QRAFT_NSH_CONFIG` 隔离）。
pub fn shared_config_path() -> PathBuf {
    if let Ok(path) = std::env::var("QRAFT_NSH_CONFIG") {
        return PathBuf::from(path);
    }
    qraft_runtime::paths::config_path()
}

/// 数据目录三元组（设置页展示）：配置目录、历史文件、偏好文件。
pub fn data_paths() -> (String, String, String) {
    (
        qraft_runtime::paths::config_dir().display().to_string(),
        qraft_runtime::paths::history_path().display().to_string(),
        prefs_path().display().to_string(),
    )
}

fn unix_millis_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

/// 启动加载偏好：读取 `prefs.json` 与共享快照（谁新用谁）并同步语言标志。
/// 共享配置路径走本壳的 `QRAFT_NSH_CONFIG` 隔离口径，避免测试/多档案串读生产 config.json。
pub fn init_store() -> Value {
    let loaded = PrefsStore::load_with_config(prefs_path(), Some(shared_config_path()));
    let data = loaded.data().clone();
    crate::i18n::set_language_flag(Lang::parse(&data.language));
    let (accent, animations) = load_nsh_ui();
    *lock(store_slot()) = Some(loaded);
    prefs_json(&data, &accent, animations)
}

/// 快捷键默认绑定（与 Tauri `DEFAULT_SHORTCUTS` 逐项一致，27 项）。
pub const SHORTCUT_DEFAULTS: &[(&str, &str)] = &[
    ("open_command_palette", "Ctrl+K"),
    ("toggle_sidebar", "Ctrl+B"),
    ("execute_tool", "Ctrl+Enter"),
    ("clear_input", "Ctrl+L"),
    ("copy_output", "Ctrl+Shift+C"),
    ("toggle_settings", "Ctrl+,"),
    ("switch_tool", "Ctrl+P"),
    ("open_history", "Ctrl+H"),
    ("search", "Ctrl+F"),
    ("close_panel", "Esc"),
    ("save_file", "Ctrl+S"),
    ("global_search", "Ctrl+Shift+F"),
    ("cycle_naming_case", "Ctrl+Shift+U"),
    ("toggle_case", "Ctrl+Shift+L"),
    ("new_file", "Ctrl+N"),
    ("open_file", "Ctrl+O"),
    ("save_all", "Ctrl+Shift+S"),
    ("close_editor", "Ctrl+W"),
    ("close_all_editors", "Ctrl+Shift+W"),
    ("toggle_editor_sidebar", "Ctrl+B"),
    ("next_tab", "Ctrl+Tab"),
    ("previous_tab", "Ctrl+Shift+Tab"),
    ("reopen_closed_tab", "Ctrl+Shift+T"),
    ("navigate_edit_back", "Alt+Left"),
    ("navigate_edit_forward", "Alt+Right"),
    ("diff_prev_change", "F7"),
    ("diff_next_change", "Shift+F7"),
];

/// 编辑器展示默认值（与 Tauri `DEFAULT_EDITOR_DISPLAY` 一致）。
pub fn default_editor_display() -> Value {
    json!({
        "bracketPairColorization": true,
        "stickyScroll": true,
        "indentationGuides": true,
        "wordWrap": true,
        "minimap": true,
        "fontSize": 13,
        "tabSize": 2,
        "insertSpaces": true,
    })
}

/// 命名风格默认配置（与 Tauri `DEFAULT_EDITOR_CONFIG.namingConvention` 一致）。
pub fn default_naming_convention() -> Value {
    json!({
        "enabled": ["SNAKE_CASE", "CamelCase", "camelCase", "snake_case"],
        "order": [
            "snake_case",
            "camelCase",
            "SNAKE_CASE",
            "CamelCase",
            "kebab-case",
            "space case",
            "Camel Case"
        ],
    })
}

/// 默认快捷键表（全部 27 项）。
pub fn default_shortcuts() -> Value {
    let mut map = serde_json::Map::new();
    for (key, value) in SHORTCUT_DEFAULTS {
        map.insert((*key).to_owned(), Value::String((*value).to_owned()));
    }
    Value::Object(map)
}

fn get_path<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut cursor = root;
    for segment in path.split('.') {
        cursor = cursor.get(segment)?;
    }
    if cursor.is_null() { None } else { Some(cursor) }
}

fn ensure_object_path<'a>(
    root: &'a mut Value,
    segments: &[&str],
) -> Option<&'a mut serde_json::Map<String, Value>> {
    if !root.is_object() {
        *root = json!({});
    }
    let mut cursor = root.as_object_mut()?;
    for segment in segments {
        let entry = cursor
            .entry((*segment).to_owned())
            .or_insert_with(|| json!({}));
        if !entry.is_object() {
            *entry = json!({});
        }
        cursor = entry.as_object_mut()?;
    }
    Some(cursor)
}

fn set_path(root: &mut Value, path: &str, value: Value) {
    let segments: Vec<&str> = path.split('.').collect();
    if segments.is_empty() {
        return;
    }
    if let Some(map) = ensure_object_path(root, &segments[..segments.len() - 1]) {
        map.insert(segments[segments.len() - 1].to_owned(), value);
    }
}

/// 读取共享 config.json 的通用 / 快捷键 / 编辑器 / JSON 缩进偏好（带默认值）。
fn config_prefs() -> Value {
    let config = read_shared_config();
    let max_history = get_path(&config, "general.max_history")
        .and_then(Value::as_u64)
        .unwrap_or(100);
    let confirm_on_clear = get_path(&config, "general.confirm_on_clear")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let mut editor_display = default_editor_display();
    if let (Some(stored), Some(target)) = (
        get_path(&config, "editor.display").and_then(Value::as_object),
        editor_display.as_object_mut(),
    ) {
        for (key, value) in stored {
            target.insert(key.clone(), value.clone());
        }
    }
    let mut naming = default_naming_convention();
    if let (Some(stored), Some(target)) = (
        get_path(&config, "editor.namingConvention").and_then(Value::as_object),
        naming.as_object_mut(),
    ) {
        for (key, value) in stored {
            if value.as_array().is_some_and(|items| !items.is_empty()) {
                target.insert(key.clone(), value.clone());
            }
        }
    }
    let mut json_indent = json!({ "useTabs": false, "size": 2 });
    if let Some(stored) = get_path(&config, "tool_prefs.json_formatter.values.indent") {
        let (use_tabs, size) = if let Some(size) = stored.as_u64() {
            (false, size)
        } else if let Some(object) = stored.as_object() {
            (
                object
                    .get("useTabs")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                object.get("size").and_then(Value::as_u64).unwrap_or(2),
            )
        } else {
            (false, 2)
        };
        json_indent = json!({ "useTabs": use_tabs, "size": size });
    }
    let mut shortcuts = default_shortcuts();
    if let (Some(stored), Some(target)) = (
        get_path(&config, "shortcuts").and_then(Value::as_object),
        shortcuts.as_object_mut(),
    ) {
        for (key, value) in stored {
            if let Some(text) = value.as_str() {
                target.insert(key.clone(), Value::String(text.to_owned()));
            }
        }
    }
    json!({
        "maxHistory": max_history,
        "confirmOnClear": confirm_on_clear,
        "editorDisplay": editor_display,
        "namingConvention": naming,
        "jsonIndent": json_indent,
        "shortcuts": shortcuts,
    })
}

fn prefs_json(data: &crate::prefs::Prefs, accent: &str, animations: bool) -> Value {
    let (config_dir, history_file, prefs_file) = data_paths();
    let extra = config_prefs();
    json!({
        "language": data.language,
        "palette": data.palette,
        "themeMode": data.theme_mode,
        "sidebarCollapsed": data.sidebar_collapsed,
        "favorites": data.favorites,
        "recents": data.recents,
        "expandedCategories": data.expanded_categories,
        "fontUi": data.font_ui,
        "fontMono": data.font_mono,
        "fontScale": data.font_scale,
        "fontWeight": data.font_weight,
        "customAccent": accent,
        "animations": animations,
        "paths": {
            "configDir": config_dir,
            "historyFile": history_file,
            "prefsFile": prefs_file,
        },
        "smartDetection": data.smart_detection,
        "maxHistory": extra["maxHistory"],
        "confirmOnClear": extra["confirmOnClear"],
        "editorDisplay": extra["editorDisplay"],
        "namingConvention": extra["namingConvention"],
        "jsonIndent": extra["jsonIndent"],
        "shortcuts": extra["shortcuts"],
    })
}

/// 合并应用 TSX 传来的偏好补丁（只改出现的字段）并异步落盘。
pub fn update_prefs(patch: &Value) -> Result<(), String> {
    let mut guard = lock(store_slot());
    let Some(store) = guard.as_mut() else {
        return Err("偏好存储尚未初始化".to_owned());
    };
    {
        let data = store.data_mut();
        if let Some(value) = patch.get("language").and_then(Value::as_str) {
            data.language = value.to_owned();
            crate::i18n::set_language_flag(Lang::parse(value));
        }
        if let Some(value) = patch.get("palette").and_then(Value::as_str) {
            data.palette = value.to_owned();
        }
        if let Some(value) = patch.get("themeMode").and_then(Value::as_str) {
            data.theme_mode = value.to_owned();
        }
        if let Some(value) = patch.get("sidebarCollapsed").and_then(Value::as_bool) {
            data.sidebar_collapsed = value;
        }
        if let Some(value) = patch.get("favorites").and_then(Value::as_array) {
            data.favorites = string_list(value);
        }
        if let Some(value) = patch.get("recents").and_then(Value::as_array) {
            data.recents = string_list(value);
        }
        if let Some(value) = patch.get("expandedCategories").and_then(Value::as_array) {
            data.expanded_categories = string_list(value);
        }
        if let Some(value) = patch.get("fontUi").and_then(Value::as_str) {
            data.font_ui = value.to_owned();
        }
        if let Some(value) = patch.get("fontMono").and_then(Value::as_str) {
            data.font_mono = value.to_owned();
        }
        if let Some(value) = patch.get("fontScale").and_then(Value::as_str) {
            data.font_scale = value.to_owned();
        }
        if let Some(value) = patch.get("fontWeight").and_then(Value::as_str) {
            data.font_weight = value.to_owned();
        }
        if let Some(value) = patch.get("smartDetection").and_then(Value::as_bool) {
            data.smart_detection = value;
        }
    }
    let accent = patch
        .get("customAccent")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let animations = patch.get("animations").and_then(Value::as_bool);
    if let Some(accent) = accent.as_deref() {
        save_nsh_ui(accent, animations.unwrap_or(true));
    } else if let Some(animations) = animations {
        let (accent, _) = load_nsh_ui();
        save_nsh_ui(&accent, animations);
    }
    update_shared_config_from_patch(patch);
    store.save_async();
    Ok(())
}

/// 把设置面板的通用 / 编辑器 / 快捷键 / JSON 缩进偏好写入共享 `config.json`。
fn update_shared_config_from_patch(patch: &Value) {
    let mut config = read_shared_config();
    let mut changed = false;
    if let Some(value) = patch.get("maxHistory").and_then(Value::as_u64) {
        set_path(&mut config, "general.max_history", json!(value.min(10_000)));
        changed = true;
    }
    if let Some(value) = patch.get("confirmOnClear").and_then(Value::as_bool) {
        set_path(&mut config, "general.confirm_on_clear", json!(value));
        changed = true;
    }
    if let Some(value) = patch.get("editorDisplay").and_then(Value::as_object) {
        let mut merged = get_path(&config, "editor.display")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (key, item) in value {
            merged.insert(key.clone(), item.clone());
        }
        set_path(&mut config, "editor.display", Value::Object(merged));
        changed = true;
    }
    if let Some(value) = patch.get("namingConvention").and_then(Value::as_object) {
        let mut merged = get_path(&config, "editor.namingConvention")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (key, item) in value {
            merged.insert(key.clone(), item.clone());
        }
        set_path(
            &mut config,
            "editor.namingConvention",
            Value::Object(merged),
        );
        changed = true;
    }
    if let Some(value) = patch.get("jsonIndent") {
        let use_tabs = value
            .get("useTabs")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let size = value
            .get("size")
            .and_then(Value::as_u64)
            .unwrap_or(2)
            .min(8) as i64;
        if let Some(prefs) = ensure_object_path(&mut config, &["tool_prefs", "json_formatter"]) {
            let entry = prefs
                .entry("values".to_owned())
                .or_insert_with(|| json!({}));
            if !entry.is_object() {
                *entry = json!({});
            }
            if let Some(values) = entry.as_object_mut() {
                values.insert(
                    "indent".to_owned(),
                    json!({ "useTabs": use_tabs, "size": size }),
                );
            }
        }
        changed = true;
    }
    if let Some(value) = patch.get("shortcuts").and_then(Value::as_object) {
        let mut merged = get_path(&config, "shortcuts")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (key, item) in value {
            if item.is_string() {
                merged.insert(key.clone(), item.clone());
            }
        }
        set_path(&mut config, "shortcuts", Value::Object(merged));
        changed = true;
    }
    if changed {
        write_shared_config(&config);
    }
}

/// 恢复指定配置段默认值（快捷键 / 编辑器 / JSON 缩进）。
pub fn reset_prefs_section(section: &str) -> Result<(), String> {
    let mut config = read_shared_config();
    match section {
        "shortcuts" => set_path(&mut config, "shortcuts", default_shortcuts()),
        "editor" => {
            set_path(&mut config, "editor.display", default_editor_display());
            set_path(
                &mut config,
                "editor.namingConvention",
                default_naming_convention(),
            );
        }
        "json_formatter" => {
            if let Some(prefs) = ensure_object_path(&mut config, &["tool_prefs", "json_formatter"])
            {
                let entry = prefs
                    .entry("values".to_owned())
                    .or_insert_with(|| json!({}));
                if let Some(values) = entry.as_object_mut() {
                    values.insert("indent".to_owned(), json!({ "useTabs": false, "size": 2 }));
                }
            }
        }
        other => return Err(format!("未知配置段: {other}")),
    }
    write_shared_config(&config);
    Ok(())
}

fn string_list(values: &[Value]) -> Vec<String> {
    values
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// nsh 专属偏好（`config.json.tool_prefs.nsh_ui`）：自定义强调色 / 减少动效。
pub fn load_nsh_ui() -> (String, bool) {
    let path = shared_config_path();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return (String::new(), true);
    };
    let Ok(config) = serde_json::from_str::<Value>(&raw) else {
        return (String::new(), true);
    };
    let ui = config
        .get("tool_prefs")
        .and_then(|value| value.get("nsh_ui"));
    let accent = ui
        .and_then(|value| value.get("accent"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let animations = ui
        .and_then(|value| value.get("animations"))
        .and_then(Value::as_bool)
        .unwrap_or(true);
    (accent, animations)
}

fn save_nsh_ui(accent: &str, animations: bool) {
    let path = shared_config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut config: Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| json!({}));
    let Some(root) = config.as_object_mut() else {
        return;
    };
    let prefs = root.entry("tool_prefs").or_insert_with(|| json!({}));
    let Some(prefs) = prefs.as_object_mut() else {
        return;
    };
    prefs.insert(
        "nsh_ui".to_owned(),
        json!({
            "accent": accent,
            "animations": animations,
            "updatedAt": unix_millis_now(),
            "source": "nsh",
        }),
    );
    write_shared_config(&config);
}

fn read_shared_config() -> Value {
    std::fs::read_to_string(shared_config_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| json!({}))
}

fn write_shared_config(config: &Value) {
    let path = shared_config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// 读取 `config.json.tool_prefs.<key>`（与 GPUI / Tauri 共享数据契约）。
pub fn load_tool_pref(key: &str) -> Option<Value> {
    let config = read_shared_config();
    config.get("tool_prefs")?.get(key)?.clone().into()
}

/// 合并写入 `config.json.tool_prefs.<key>`，保留其它壳与未知字段。
pub fn save_tool_pref(key: &str, value: &Value) {
    let mut config = read_shared_config();
    let Some(root) = config.as_object_mut() else {
        return;
    };
    let prefs = root.entry("tool_prefs").or_insert_with(|| json!({}));
    let Some(prefs) = prefs.as_object_mut() else {
        return;
    };
    prefs.insert(key.to_owned(), value.clone());
    write_shared_config(&config);
}

/// 读取 `history.jsonl` 最近 `limit` 条（解析失败的行跳过）。
pub fn history_rows(limit: usize) -> Vec<Value> {
    let path = qraft_runtime::paths::history_path();
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut rows: Vec<Value> = raw
        .lines()
        .rev()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .take(limit)
        .collect();
    rows.reverse();
    rows
}

/// 清空历史（与 Tauri / GPUI 同一 `history.jsonl`）。
///
/// # Errors
///
/// 写入失败时返回可读错误。
pub fn clear_history() -> Result<(), String> {
    let path = qraft_runtime::paths::history_path();
    if path.exists() {
        std::fs::write(&path, "").map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// 检查更新（仅访问 GitHub Releases `latest.json` 白名单）。
pub fn fetch_update_manifest(local: &str) -> Result<Option<(String, String)>, String> {
    let url = "https://github.com/mecoren/qraft/releases/latest/download/latest.json";
    let response = ureq::get(url)
        .timeout(std::time::Duration::from_secs(8))
        .call()
        .map_err(|error| format!("检查更新失败: {error}"))?;
    let raw = response
        .into_string()
        .map_err(|error| format!("读取更新清单失败: {error}"))?;
    let manifest: Value =
        serde_json::from_str(&raw).map_err(|error| format!("解析更新清单失败: {error}"))?;
    let remote = manifest
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim_start_matches('v');
    if remote.is_empty() {
        return Err("更新清单缺少 version 字段".to_owned());
    }
    let notes = manifest
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if version_parts(remote) > version_parts(local) {
        Ok(Some((remote.to_owned(), notes)))
    } else {
        Ok(None)
    }
}

fn version_parts(value: &str) -> Vec<u64> {
    value
        .split(['.', '-', '+'])
        .map(|part| part.parse::<u64>().unwrap_or(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_orders_semver_parts() {
        assert!(version_parts("0.4.0") > version_parts("0.3.8"));
        assert!(version_parts("1.0.0") > version_parts("0.99.99"));
        assert_eq!(version_parts("0.3.8"), version_parts("0.3.8"));
    }

    #[test]
    fn string_list_skips_non_strings() {
        let values = vec![json!("a"), json!(1), json!("b")];
        assert_eq!(string_list(&values), vec!["a".to_owned(), "b".to_owned()]);
    }
}
