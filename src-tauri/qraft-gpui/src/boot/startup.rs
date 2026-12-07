//! 启动阶段埋点（仅在 `QRAFT_GPUI_STARTUP_TRACE=1` 时输出）。
//!
//! 用于定位首帧前的同步成本（配置解析、单实例、窗口创建、首帧渲染），
//! 默认关闭，零格式化开销。

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();
static FIRST_FRAME_REPORTED: AtomicBool = AtomicBool::new(false);

/// 记录进程启动起点；重复调用无副作用。
pub fn init() {
    START.get_or_init(Instant::now);
}

/// 是否开启启动埋点。
pub fn enabled() -> bool {
    std::env::var_os("QRAFT_GPUI_STARTUP_TRACE").is_some()
}

/// 输出某个阶段的累计耗时；`QRAFT_GPUI_STARTUP_TRACE_FILE` 存在时同时落文件
/// （release 是无控制台的 windows 子系统，stderr 不可见）。
pub fn mark(label: &str) {
    if !enabled() {
        return;
    }
    let Some(start) = START.get() else {
        return;
    };
    let line = format!("[startup] {label}: {} ms", start.elapsed().as_millis());
    eprintln!("{line}");
    append_trace_file(&line);
}

/// 把一行埋点追加到 `QRAFT_GPUI_STARTUP_TRACE_FILE`；写入失败不影响启动。
fn append_trace_file(line: &str) {
    use std::io::Write as _;
    let Some(path) = std::env::var_os("QRAFT_GPUI_STARTUP_TRACE_FILE") else {
        return;
    };
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{line}");
    }
}

/// 首帧只记录一次（render 可能高频调用）。
pub fn first_frame() {
    if FIRST_FRAME_REPORTED.swap(true, Ordering::Relaxed) {
        return;
    }
    mark("first-frame");
}

/// 输出窗口几何与缩放（用于核对 `WindowBounds` / 布局单位语义）。
pub fn window_geometry(window: &gpui::Window) {
    if !enabled() {
        return;
    }
    let viewport = window.viewport_size();
    let bounds = window.bounds();
    let line = format!(
        "[startup] window: viewport={}x{} bounds={}x{}@({},{}) scale={}",
        viewport.width.as_f32(),
        viewport.height.as_f32(),
        bounds.size.width.as_f32(),
        bounds.size.height.as_f32(),
        bounds.origin.x.as_f32(),
        bounds.origin.y.as_f32(),
        window.scale_factor()
    );
    eprintln!("{line}");
    append_trace_file(&line);
}
