//! 全局动效时长与节奏常量。
//!
//! 时长取自 Windows 11 动效规格：遮罩 167ms、Toast 250ms 入场 / 4s 停留
//! （Tauri `showAlert` / sonner 默认）/ 167ms 退场、浮层面板 250ms 缩放入场
//! （前 83ms 淡入）/ 167ms 缩放 + 100ms 淡出、菜单 167ms、Tooltip 500ms
//! （gpui-base 默认值）。所有动画入口都必须先判 `cx.reduce_motion()`，减少
//! 动效时直接落在终态。
//!
//! 浮层缩放与页面切换都用 vendored gpui-pre 的 `LiveTransformValue` 绘制期
//! 变换，不触发布局回流；面板尺寸与命中区始终是终态。

use std::time::Duration;

/// 浮层遮罩淡入 / 淡出。
pub const SCRIM_FADE: Duration = Duration::from_millis(167);

/// 浮层面板入场淡入（WinUI 对话框先淡入、再在 250ms 内长到目标尺寸）。
pub const PANEL_ENTER_FADE: Duration = Duration::from_millis(83);

/// 浮层面板入场 96%→100% 缩放。
pub const PANEL_ENTER_SCALE: Duration = Duration::from_millis(250);

/// 浮层面板退场淡出。
pub const PANEL_EXIT_FADE: Duration = Duration::from_millis(100);

/// 浮层面板退场 100%→96% 缩放，也是退场槽位的保留时长。
pub const PANEL_EXIT_SCALE: Duration = Duration::from_millis(167);

/// Toast 入场滑入 + 淡入。
pub const TOAST_ENTER: Duration = Duration::from_millis(250);

/// Toast 自动消失前的停留时间（Tauri `showAlert` / sonner 默认 4s）。
pub const TOAST_DWELL: Duration = Duration::from_millis(4000);

/// Toast 退场滑出 + 淡出。
pub const TOAST_EXIT: Duration = Duration::from_millis(167);

/// 侧栏折叠 / 展开宽度过渡。
pub const SIDEBAR_COLLAPSE: Duration = Duration::from_millis(167);

/// 主内容区页面切换（欢迎 / 工具 / 历史 / 扩展）250ms、24px 水平绘制位移。
pub const PAGE_TRANSITION: Duration = Duration::from_millis(250);
