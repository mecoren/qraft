//! `qraft-core` 工具执行服务：Tokio runtime + 三重隔离执行器 + 历史落盘。
//!
//! UI 只拿 `tokio::sync::oneshot::Receiver`，在 nsh 的 `spawn` 里 await，
//! 不把 Tokio runtime 泄漏到 UI 线程。

use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use qraft_core::{
    HistoryEntry, HistorySink, StreamEvent, ToolContext, ToolError, ToolExecutor, ToolInput,
    ToolOutput, ToolRegistry,
};
use qraft_runtime::store::config::JsonConfigStore;
use qraft_runtime::store::history::{HistoryStore, JsonlHistoryStore};
use tokio::runtime::Runtime;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

const HISTORY_PREVIEW_CHARS: usize = 200;

pub struct ToolService {
    runtime: Runtime,
    executor: &'static ToolExecutor,
    history: Arc<dyn HistoryStore>,
}

static SERVICE: OnceLock<Option<ToolService>> = OnceLock::new();
static EXECUTOR: OnceLock<ToolExecutor> = OnceLock::new();

impl ToolService {
    pub fn global() -> Option<&'static Self> {
        SERVICE.get_or_init(Self::create).as_ref()
    }

    fn create() -> Option<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .ok()?;
        let config = Arc::new(JsonConfigStore::new(qraft_runtime::paths::config_path()));
        let history: Arc<dyn HistoryStore> = Arc::new(JsonlHistoryStore::new(
            qraft_runtime::paths::history_path(),
            config.clone(),
        ));
        Some(Self {
            runtime,
            executor: EXECUTOR.get_or_init(|| ToolExecutor::new(ToolRegistry::global())),
            history,
        })
    }

    /// 启动异步执行；返回 oneshot 接收端与取消令牌。
    pub fn execute(
        &self,
        tool_id: &str,
        input: ToolInput,
    ) -> Result<oneshot::Receiver<Result<ToolOutput, ToolError>>, ToolError> {
        let (tx, rx) = oneshot::channel();
        let executor = self.executor;
        let ctx = ToolContext {
            cancel_token: CancellationToken::new(),
            config: serde_json::Value::Null,
            history_sink: Arc::new(NoopHistorySink),
        };
        let input_summary = text_preview(input.text.as_deref().unwrap_or(""));
        let id = tool_id.to_owned();
        self.runtime.spawn(async move {
            let started = std::time::Instant::now();
            let result = executor.execute(&id, input, ctx).await;
            let _ = tx.send(result);
            let _ = (started, id, input_summary);
        });
        Ok(rx)
    }

    /// 启动流式执行（folder_analyzer 等）：后台任务逐条回调事件（含终态 Done / Error）。
    ///
    /// # Errors
    ///
    /// 工具未注册流式执行器时返回 `ToolError`。
    pub fn execute_stream(
        &self,
        tool_id: &str,
        input: ToolInput,
        cancel: CancellationToken,
        mut on_event: impl FnMut(Result<StreamEvent, ToolError>) + Send + 'static,
    ) -> Result<(), ToolError> {
        let executor = self.executor;
        let ctx = ToolContext {
            cancel_token: cancel,
            config: serde_json::Value::Null,
            history_sink: Arc::new(NoopHistorySink),
        };
        let mut stream = executor.execute_stream(tool_id, input, &ctx)?;
        self.runtime.spawn(async move {
            use futures::StreamExt as _;
            while let Some(event) = stream.next().await {
                on_event(event);
            }
        });
        Ok(())
    }

    /// 记录一次工具历史（纯函数工具与后端工具共用同一 `history.jsonl`）。
    pub fn record_history(&self, tool_id: &str, input: &str, output: &str, duration_ms: u64) {
        let entry = HistoryEntry {
            tool_id: tool_id.to_owned(),
            input_summary: text_preview(input),
            output_summary: text_preview(output),
            timestamp: unix_millis(),
            duration_ms,
        };
        let history = Arc::clone(&self.history);
        self.runtime.spawn(async move {
            let _ = history.add(entry).await;
        });
    }
}

struct NoopHistorySink;

#[async_trait::async_trait]
impl HistorySink for NoopHistorySink {
    async fn write(&self, _entry: HistoryEntry) -> Result<(), ToolError> {
        Ok(())
    }
}

fn text_preview(text: &str) -> String {
    text.chars().take(HISTORY_PREVIEW_CHARS).collect()
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

/// 构造只含文本与参数的 `ToolInput`。
pub fn input_text(
    text: String,
    params: std::collections::HashMap<String, serde_json::Value>,
) -> ToolInput {
    ToolInput {
        text: Some(text),
        file_path: None,
        params,
    }
}

/// 构造以路径为输入的 `ToolInput`（folder_analyzer 等）。
pub fn input_path(
    path: String,
    params: std::collections::HashMap<String, serde_json::Value>,
) -> ToolInput {
    ToolInput {
        text: None,
        file_path: Some(path),
        params,
    }
}
