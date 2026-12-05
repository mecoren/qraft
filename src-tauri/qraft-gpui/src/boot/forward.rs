//! 单实例文件参数转发。
//!
//! 第二个实例无法直接操作第一个实例的窗口，这里用一个极小的追加队列：
//! 第二实例把文件路径写入 `%APPDATA%\<identifier>\gpui-open-queue.jsonl`
//! 后退出；运行中的实例每秒 drain 一次并在文本编辑器中打开。
//! 队列只由 GPUI 壳使用，不影响 Tauri 数据契约。

use std::io::Write as _;
use std::path::PathBuf;

/// 队列文件路径（与配置文件同目录）。
pub fn queue_path() -> PathBuf {
    qraft_runtime::paths::config_dir().join("gpui-open-queue.jsonl")
}

/// 第二实例：把文件路径追加进队列；不是文件/不存在的参数忽略。
pub fn push(args: &[String]) {
    let paths: Vec<String> = args
        .iter()
        .filter(|arg| !arg.starts_with('-'))
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .map(|path| path.display().to_string())
        .collect();
    if paths.is_empty() {
        return;
    }
    let path = queue_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    else {
        return;
    };
    for item in paths {
        let line = serde_json::json!({ "path": item }).to_string();
        let _ = writeln!(file, "{line}");
    }
}

/// 运行中实例：取走并清空队列。
pub fn drain() -> Vec<PathBuf> {
    let path = queue_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    if raw.trim().is_empty() {
        return Vec::new();
    }
    let _ = std::fs::write(&path, "");
    raw.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|value| value.get("path")?.as_str().map(PathBuf::from))
        .filter(|path| path.is_file())
        .collect()
}
