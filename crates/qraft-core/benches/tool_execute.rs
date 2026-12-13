//! GPUI/Tauri 共用执行链基准：`ToolExecutor::execute` 直调 `json_formatter`。
//!
//! 与 `crates/qraft-tauri/benches/json_formatter.rs` 的 `Tool::execute` 单步基准
//! 互补：这里走完整 executor（工具查找、实例化、timeout/cancel/panic 隔离、
//! `spawn_blocking`），即 GPUI `ToolService` 与 Tauri 命令层共同的下半段路径。
//! 两端差异只剩 Tauri 的 IPC 序列化，可用 `ipc_tool_path` 基准对照。
//!
//! 运行：`cargo bench -p qraft-core --bench tool_execute`。

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use tokio::runtime::Runtime;
use tokio_util::sync::CancellationToken;

use qraft_core::{
    HistoryEntry, HistorySink, ToolContext, ToolError, ToolExecutor, ToolInput, ToolRegistry,
};

const KB: usize = 1024;
const MB: usize = 1024 * KB;

struct NoopSink;

#[async_trait::async_trait]
impl HistorySink for NoopSink {
    async fn write(&self, _entry: HistoryEntry) -> Result<(), ToolError> {
        Ok(())
    }
}

fn context() -> ToolContext {
    ToolContext {
        cancel_token: CancellationToken::new(),
        config: serde_json::Value::Object(serde_json::Map::new()),
        history_sink: Arc::new(NoopSink),
    }
}

fn nested_json(target_bytes: usize) -> String {
    let mut out = String::with_capacity(target_bytes + 16);
    out.push_str("{\"items\":[");
    let mut index = 0usize;
    while out.len() < target_bytes {
        if index > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"id\":{index},\"name\":\"item-{index}\",\"tags\":[\"alpha\",\"beta\"],\"score\":0.{index:03}}}"
        );
        index += 1;
    }
    out.push_str("]}");
    out
}

fn execute_json(runtime: &Runtime, executor: &ToolExecutor, input: &str) {
    let mut params = HashMap::new();
    params.insert("indent".to_string(), serde_json::Value::from(2));
    let tool_input = ToolInput {
        text: Some(input.to_string()),
        params,
        ..ToolInput::default()
    };
    let result = runtime.block_on(executor.execute("json_formatter", tool_input, context()));
    assert!(result.is_ok(), "json_formatter failed: {result:?}");
}

#[allow(clippy::expect_used)] // bench 场景 runtime 构建失败直接失败，无需恢复
fn bench_tool_execute(criterion: &mut Criterion) {
    let runtime = Runtime::new().expect("tokio runtime");
    let executor = ToolExecutor::new(ToolRegistry::global());
    let sizes = [
        ("gpui_execute_small", 24usize),
        ("gpui_execute_1mb", MB),
        ("gpui_execute_10mb", 10 * MB - 64 * KB),
    ];

    for (name, bytes) in sizes {
        let input = nested_json(bytes);
        criterion.bench_function(name, |bencher| {
            bencher.iter(|| {
                execute_json(&runtime, &executor, black_box(input.as_str()));
            });
        });
    }
}

criterion_group!(benches, bench_tool_execute);
criterion_main!(benches);
