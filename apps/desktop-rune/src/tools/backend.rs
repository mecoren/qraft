//! qraft-core 后端工具适配。
//!
//! 8 个带 `backend_id` 的工具（Base64 / JSON / JWT / Hash / 正则 / 时间戳 /
//! TOML / UUID / 颜色 / 文件夹分析）走与 Tauri、GPUI 相同的 Rust 工具引擎，
//! 保证输入参数与输出语义一致。

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use qraft_core::{
    HistoryEntry, HistorySink, ToolContext, ToolError, ToolInput, ToolOutput, ToolRegistry,
};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

/// 历史写入由桌面壳统一处理；引擎侧 sink 不做任何事，避免重复记录。
struct NoopSink;

#[async_trait]
impl HistorySink for NoopSink {
    async fn write(&self, _entry: HistoryEntry) -> Result<(), ToolError> {
        Ok(())
    }
}

/// 调用一个 qraft-core 工具。
///
/// # Errors
///
/// 工具 id 未注册、运行时构建失败或工具自身返回错误时，返回可读字符串。
pub fn run(
    id: &str,
    text: Option<&str>,
    file_path: Option<&str>,
    params: HashMap<String, Value>,
) -> Result<ToolOutput, String> {
    let entry = ToolRegistry::global()
        .get(id)
        .ok_or_else(|| format!("backend tool '{id}' is not registered"))?;
    let tool = (entry.ctor)();
    let context = ToolContext {
        cancel_token: CancellationToken::new(),
        config: Value::Null,
        history_sink: Arc::new(NoopSink),
    };
    let input = ToolInput {
        text: text.map(str::to_string),
        file_path: file_path.map(str::to_string),
        params,
    };
    crate::tools::runtime()
        .block_on(tool.execute(input, &context))
        .map_err(|error| error.to_string())
}

/// 便捷：text 输入 + 参数对。
pub fn run_text(id: &str, text: &str, params: &[(&str, Value)]) -> Result<ToolOutput, String> {
    let params = params
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect();
    run(id, Some(text), None, params)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn base64_roundtrip_through_engine() {
        let encoded = run_text(
            "base64_codec",
            "hello",
            &[("action", json!("encode")), ("mode", json!("text"))],
        )
        .expect("encode");
        assert_eq!(encoded.text, "aGVsbG8=");
        let decoded = run_text(
            "base64_codec",
            &encoded.text,
            &[("action", json!("decode")), ("mode", json!("text"))],
        )
        .expect("decode");
        assert_eq!(decoded.text, "hello");
    }

    #[test]
    fn unknown_tool_reports_id() {
        let error = run_text("not_a_tool", "", &[]).expect_err("must fail");
        assert!(error.contains("not_a_tool"));
    }
}
