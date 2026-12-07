//! 全局动效时长与节奏常量。
//!
//! 时长取自 Argus（GPUI 原生壳）的 Windows 11 动效规格：遮罩 167ms、Toast
//! 250ms 入场 / 2.5s 停留 / 167ms 退场、浮层面板 83ms 淡入 / 100ms 淡出、
//! 菜单 167ms、Tooltip 500ms（gpui-base 默认值）。所有动画入口都必须先判
//! `cx.reduce_motion()`，减少动效时直接落在终态。
//!
//! 说明：Argus 的对话框用 `LiveTransformValue` 在绘制期做 96%→100% 缩放；
//! GPUI Kit 0.11 没有该 API，缩放会触发布局回流，因此这里只做淡入淡出，
//! 升级 0.12 后再补缩放（已登记为已知差异）。

use std::time::Duration;

/// 浮层遮罩淡入 / 淡出。
pub const SCRIM_FADE: Duration = Duration::from_millis(167);

/// 浮层面板入场淡入（WinUI 对话框先淡入、再在 250ms 内长到目标尺寸）。
pub const PANEL_ENTER_FADE: Duration = Duration::from_millis(83);

/// 浮层面板退场淡出。
pub const PANEL_EXIT_FADE: Duration = Duration::from_millis(100);

/// Toast 入场滑入 + 淡入。
pub const TOAST_ENTER: Duration = Duration::from_millis(250);

/// Toast 自动消失前的停留时间。
pub const TOAST_DWELL: Duration = Duration::from_millis(2500);

/// Toast 退场滑出 + 淡出。
pub const TOAST_EXIT: Duration = Duration::from_millis(167);

/// 侧栏折叠 / 展开宽度过渡。
pub const SIDEBAR_COLLAPSE: Duration = Duration::from_millis(167);
