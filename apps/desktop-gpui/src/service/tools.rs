//! 工具执行服务：直接调用 `qraft-core` 的 executor，不经过 Tauri IPC。
//!
//! `qraft-core` 的 timeout/cancellation 建立在 Tokio 之上，而 GPUI 有自己的
//! 异步执行器。这里的做法是：服务持有一个多线程 Tokio runtime，执行结果经
//! `tokio::sync::oneshot` 回传；UI 侧 await 的是普通 future，不需要 Tokio
//! context（与 Tauri 命令的异步执行语义等价）。

use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use futures::StreamExt as _;
use qraft_core::{
    HistoryEntry, HistorySink, StreamEvent, ToolContext, ToolError, ToolExecutor, ToolInput,
    ToolOutput, ToolRegistry,
};
use qraft_runtime::store::config::{ConfigStore, JsonConfigStore, UserConfig};
use qraft_runtime::store::history::{HistoryStore, JsonlHistoryStore};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{self, UnboundedReceiver};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

/// 历史预览截断（与 Tauri 命令层一致）。
const HISTORY_PREVIEW_CHARS: usize = 200;

/// 流式工具事件接收端（进度 / 分块 / 完成 / 错误）。
pub type StreamEvents = UnboundedReceiver<Result<StreamEvent, ToolError>>;

/// 流式任务句柄：事件流 + 取消令牌。
///
/// 接收端是普通 `tokio` 通道，不要求调用方处于 Tokio 运行时；工具流本身
/// 由 [`ToolService`] 的运行时代为驱动（见 `ToolService::execute_stream`）。
pub struct StreamSession {
    events: Option<StreamEvents>,
    cancel: CancellationToken,
}

impl StreamSession {
    /// 请求取消；工具流会在下一个检查点收尾，并以 `cancelled` 部分报告
    /// （或 `ToolError::Cancelled`）结束。
    #[allow(clippy::missing_const_for_fn)] // CancellationToken::cancel 不是 const fn
    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// 取走事件接收端，句柄继续持有取消令牌（供视图保留并响应取消按钮）。
    #[allow(clippy::missing_const_for_fn)] // Option::take 不是 const fn
    pub fn take_events(&mut self) -> Option<StreamEvents> {
        self.events.take()
    }
}

/// 全局工具执行服务；Tokio runtime 创建失败时为 `None`，UI 显示错误。
pub struct ToolService {
    runtime: Runtime,
    executor: &'static ToolExecutor,
    history: Arc<dyn HistoryStore>,
    config: Arc<JsonConfigStore>,
}

static SERVICE: OnceLock<Option<ToolService>> = OnceLock::new();
static EXECUTOR: OnceLock<ToolExecutor> = OnceLock::new();

impl ToolService {
    /// 进程级单例。首次调用时创建 Tokio runtime 与历史存储。
    pub fn global() -> Option<&'static Self> {
        SERVICE.get_or_init(Self::create).as_ref()
    }

    fn create() -> Option<Self> {
        Self::create_with_paths(
            qraft_runtime::paths::config_path(),
            qraft_runtime::paths::history_path(),
        )
    }

    fn create_with_paths(
        config_path: std::path::PathBuf,
        history_path: std::path::PathBuf,
    ) -> Option<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|error| tracing::error!(?error, "failed to create tool runtime"))
            .ok()?;

        let config = Arc::new(JsonConfigStore::new(config_path));
        let history: Arc<dyn HistoryStore> =
            Arc::new(JsonlHistoryStore::new(history_path, config.clone()));

        Some(Self {
            runtime,
            executor: EXECUTOR.get_or_init(|| ToolExecutor::new(ToolRegistry::global())),
            history,
            config,
        })
    }

    /// 读取完整 `config.json`（设置页初始值）。
    pub async fn config_all(&self) -> UserConfig {
        self.config.get_all().await.unwrap_or_default()
    }

    /// 按点分路径写入配置（与 Tauri `config_set` 同一实现）。
    ///
    /// # Errors
    ///
    /// 路径非法或持久化失败时返回 `ToolError`。
    pub async fn config_set(&self, key: &str, value: serde_json::Value) -> Result<(), ToolError> {
        self.config.set(key, value).await
    }

    /// 读取最近历史（供 `HistoryPanel` 使用）。
    pub async fn history(&self, limit: usize) -> Vec<HistoryEntry> {
        self.history.list(limit).await.unwrap_or_default()
    }

    /// 清空历史（HistoryPanel 的「清空」动作）。
    pub async fn clear_history(&self) -> Result<(), ToolError> {
        self.history.clear().await
    }

    /// 执行工具并在成功后写一条历史（历史写入失败不阻断结果返回）。
    pub async fn execute(&self, tool_id: &str, input: ToolInput) -> Result<ToolOutput, ToolError> {
        let (tx, rx) = oneshot::channel();
        let executor = self.executor;
        let ctx = ToolContext {
            cancel_token: CancellationToken::new(),
            config: serde_json::Value::Null,
            history_sink: Arc::new(NoopHistorySink),
        };
        let input_summary = text_preview(input.text.as_deref().unwrap_or(""));
        let id = tool_id.to_string();

        self.runtime.spawn(async move {
            let started = std::time::Instant::now();
            let result = executor.execute(&id, input, ctx).await;
            let entry = result.as_ref().ok().map(|output| HistoryEntry {
                tool_id: id,
                input_summary,
                output_summary: text_preview(&output.text),
                timestamp: unix_millis(),
                duration_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            });
            let _ = tx.send((result, entry));
        });

        let (result, entry) = rx
            .await
            .map_err(|_| ToolError::Internal("tool task cancelled".into()))?;
        if let Some(entry) = entry {
            let _ = self.history.add(entry).await;
        }
        result
    }

    /// 启动流式工具执行，返回事件流与取消句柄。
    ///
    /// 工具流在服务运行时上驱动；每个事件经无界通道转发，终止事件
    /// （`Done` / 错误）之后发送端立即掉落，接收端读到 `None`。
    /// 成功 `Done` 时与 [`ToolService::execute`] 一样落一条历史。
    ///
    /// # Errors
    ///
    /// - `ToolError::ToolNotFound`: 工具未注册流式执行
    pub fn execute_stream(
        &self,
        tool_id: &str,
        input: ToolInput,
    ) -> Result<StreamSession, ToolError> {
        let cancel = CancellationToken::new();
        let ctx = ToolContext {
            cancel_token: cancel.clone(),
            config: serde_json::Value::Null,
            history_sink: Arc::new(NoopHistorySink),
        };
        let input_summary = text_preview(input.text.as_deref().unwrap_or(""));
        let stream = self.executor.execute_stream(tool_id, input, &ctx)?;
        let (tx, rx) = mpsc::unbounded_channel();
        let history = Arc::clone(&self.history);
        let id = tool_id.to_string();

        self.runtime.spawn(async move {
            let started = std::time::Instant::now();
            let mut stream = std::pin::pin!(stream);
            while let Some(item) = stream.next().await {
                match item {
                    Ok(StreamEvent::Done { output }) => {
                        let entry = HistoryEntry {
                            tool_id: id,
                            input_summary,
                            output_summary: text_preview(&output.text),
                            timestamp: unix_millis(),
                            duration_ms: u64::try_from(started.elapsed().as_millis())
                                .unwrap_or(u64::MAX),
                        };
                        let _ = history.add(entry).await;
                        let _ = tx.send(Ok(StreamEvent::Done { output }));
                        break;
                    }
                    Ok(StreamEvent::Error { error }) | Err(error) => {
                        let _ = tx.send(Err(error));
                        break;
                    }
                    Ok(event) => {
                        if tx.send(Ok(event)).is_err() {
                            break;
                        }
                    }
                }
            }
        });

        Ok(StreamSession {
            events: Some(rx),
            cancel,
        })
    }
}

/// `ToolContext` 要求一个 sink；历史由 `ToolService` 在执行成功后统一写。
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

/// 构造只含文本与参数的 `ToolInput`（新工具统一入口）。
pub const fn input_text(
    text: String,
    params: std::collections::HashMap<String, serde_json::Value>,
) -> ToolInput {
    ToolInput {
        text: Some(text),
        file_path: None,
        params,
    }
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uuid_generator_runs_through_service_and_records_history() {
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.json");
        let history_path = dir.path().join("history.jsonl");
        let service = ToolService::create_with_paths(config_path, history_path.clone()).unwrap();

        let input = ToolInput {
            text: None,
            file_path: None,
            params: [
                ("version".to_string(), json!("v4")),
                ("count".to_string(), json!(3)),
                ("uppercase".to_string(), json!(false)),
                ("hyphens".to_string(), json!(true)),
            ]
            .into_iter()
            .collect(),
        };

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let output = runtime
            .block_on(service.execute("uuid_generator", input))
            .expect("uuid execution");
        let lines: Vec<&str> = output.text.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].len(), 36);
        assert!(lines[0].contains('-'));

        let history = std::fs::read_to_string(&history_path).unwrap();
        assert!(history.contains("uuid_generator"));
    }

    #[test]
    fn toml_formatter_runs_through_service() {
        let dir = tempfile::tempdir().unwrap();
        let service = ToolService::create_with_paths(
            dir.path().join("config.json"),
            dir.path().join("history.jsonl"),
        )
        .unwrap();

        let input = ToolInput {
            text: Some(
                "b=1
a=2
"
                .into(),
            ),
            file_path: None,
            params: [
                ("indent".to_string(), json!(2)),
                ("align_entries".to_string(), json!(false)),
                ("reorder_keys".to_string(), json!(false)),
            ]
            .into_iter()
            .collect(),
        };

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let output = runtime
            .block_on(service.execute("toml_formatter", input))
            .expect("toml execution");
        assert!(output.text.contains("b = 1"));
        assert!(output.text.contains("a = 2"));
        assert!(output.meta.is_some());
    }

    #[test]
    fn execute_stream_unknown_tool_returns_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let service = ToolService::create_with_paths(
            dir.path().join("config.json"),
            dir.path().join("history.jsonl"),
        )
        .unwrap();

        match service.execute_stream("no_such_stream_tool", ToolInput::default()) {
            Err(ToolError::ToolNotFound(id)) => assert_eq!(id, "no_such_stream_tool"),
            Err(other) => panic!("unexpected error: {other}"),
            Ok(_) => panic!("unknown tool must not start a session"),
        }
    }

    /// 流内校验错误必须经通道回传，并在发送端退出后关闭通道。
    #[test]
    fn execute_stream_forwards_error_and_closes_channel() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("note.md");
        std::fs::write(&file, "hello\n").unwrap();
        let service = ToolService::create_with_paths(
            dir.path().join("config.json"),
            dir.path().join("history.jsonl"),
        )
        .unwrap();

        let input = ToolInput {
            text: None,
            file_path: Some(file.to_string_lossy().into_owned()),
            params: std::iter::once(("mode".to_string(), json!("file"))).collect(),
        };

        let mut session = match service.execute_stream("folder_analyzer", input) {
            Ok(session) => session,
            Err(error) => panic!("stream must start: {error}"),
        };
        let Some(mut events) = session.take_events() else {
            panic!("events receiver must be available");
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();
        runtime.block_on(async move {
            assert!(matches!(
                events.recv().await,
                Some(Err(ToolError::InvalidInput(_)))
            ));
            assert!(
                events.recv().await.is_none(),
                "channel must close after error"
            );
        });
    }

    /// 正常 `Done` 先写历史再转发，事件流结束后通道关闭。
    #[test]
    fn execute_stream_done_records_history_and_closes_channel() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), b"hi\n").unwrap();
        let config_path = dir.path().join("config.json");
        let history_path = dir.path().join("history.jsonl");
        let service = ToolService::create_with_paths(config_path, history_path.clone()).unwrap();

        let input = ToolInput {
            text: None,
            file_path: Some(dir.path().to_string_lossy().into_owned()),
            params: std::iter::once(("mode".to_string(), json!("scan"))).collect(),
        };

        let mut session = match service.execute_stream("folder_analyzer", input) {
            Ok(session) => session,
            Err(error) => panic!("stream must start: {error}"),
        };
        let Some(mut events) = session.take_events() else {
            panic!("events receiver must be available");
        };
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let output = runtime.block_on(async move {
            let mut done = None;
            while let Some(item) = events.recv().await {
                match item {
                    Ok(StreamEvent::Done { output }) => done = Some(output),
                    Ok(_) => {}
                    Err(error) => panic!("unexpected stream error: {error}"),
                }
            }
            done.expect("done event before channel close")
        });

        assert_eq!(output.extra.unwrap()["total_files"], 1);
        let history = std::fs::read_to_string(&history_path).unwrap();
        assert!(history.contains("folder_analyzer"));
    }
}
