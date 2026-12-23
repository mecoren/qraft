# gpui_platform_windows 0.3.0（本地补丁）

来源：crates.io `gpui_platform_windows = "0.3.0"`（官方 GPUI 0.3.0 的 Windows 后端）。

## 为什么打补丁

官方 0.3.0 的 `VSyncProvider` 线程在**每个 vsync** 对所有可见窗口调用
`RedrawWindow(..., RDW_INVALIDATE)`，不检查 GPUI 是否有帧需求。GPUI 0.3 已提供
`PlatformWindow::frame_waker` / `schedule_frame` 需求驱动接口，但该后端没有实现，
因此空闲欢迎页仍每 16ms 触发一次 `WM_PAINT` 与 `request_frame` 回调：release 实测空闲
CPU 1.3–2.5%，超出 ≤1% 预算，也偏离 Argus 的按需帧时钟。

## 本补丁内容

- `WindowsWindowState` 新增 `frame_requested: Arc<AtomicBool>`（初始 `true`，保证首帧）。
- `WindowsWindow` 实现 `PlatformWindow::frame_waker`（返回置位该标志的闭包）与
  `PlatformWindow::schedule_frame`；GPUI 的 invalidator / 下一帧回调 / 动画请求经这两个
  接口唤醒窗口。
- `TrackedWindow` 共享同一标志；vsync 线程只在 `presentable && frame_requested.swap(false)`
  时调用 `RedrawWindow`；不可见/最小化窗口保留标志，恢复可见后的首个 vsync 补发。
- `DirectWriteState::select_and_cache_font` 不再在缺失字体时触发
  `GetSystemFontCollection(..., check_for_updates = true)` 全量系统字体扫描；缺失探测
  （gpui-component 启动期 probe）直接复用启动时建立的系统字体集合，避免启动路径数百毫秒
  回退，同时保留运行时动态安装字体需重启后可见的既有边界。

## 变更文件

- `src/window.rs`：状态字段、初始化、`frame_waker` / `schedule_frame`。
- `src/platform.rs`：`TrackedWindow` 字段、注册窗口时共享标志、vsync 线程按需失效。
- `src/direct_write.rs`：系统字体集合单次刷新标志与缺失探测路径。

补丁保持 crate 版本 `0.3.0` 与公共 API 不变，由 `apps/desktop-gpui/Cargo.toml` 的
`[patch.crates-io]` 接入。验证：`cargo test --locked`（GPUI 629）、release 空闲 CPU
（见 `prd/gpui-migration/61-round32-verification.md`）与 46 工具冒烟。
