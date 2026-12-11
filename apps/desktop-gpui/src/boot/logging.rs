//! 进程日志初始化。
//!
//! 只输出到 stderr，不写文件：GPUI 壳的启动诊断在开发期由控制台承担，
//! 发布期由系统崩溃转储与 `RUST_LOG` 环境变量控制 verbosity。

use std::sync::Once;

use tracing_subscriber::EnvFilter;

static INIT: Once = Once::new();

/// 初始化全局 tracing subscriber（幂等）。
pub fn init() {
    INIT.call_once(|| {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new("qraft_gpui=info,warn"));

        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .try_init();
    });
}
