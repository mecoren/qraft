//! 主窗口创建。
//!
//! 1200×800、最小 800×600、居中；隐藏系统标题栏并用 32px 自绘标题栏。
//! Windows 11 上使用 Mica 背景，其余平台回退不透明背景（GPUI 平台层自动处理）。
//! 位置/尺寸从与 Tauri 共用的 `.window-state.json` 还原。

use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowKind, WindowOptions, px, size,
};

use crate::state::prefs::PrefsStore;
use crate::state::shared::ShellShared;
use crate::state::window_state::MAIN_WINDOW_LABEL;
use crate::ui::shell::{DEFAULT_WINDOW_SIZE, QraftShell, WindowMode, prefs_path};

const MIN_WIDTH: f32 = 800.;
const MIN_HEIGHT: f32 = 600.;

/// 截图/固定视觉矩阵可覆盖窗口尺寸（`QRAFT_GPUI_WINDOW_SIZE=960x640`），不读窗口状态。
fn capture_window_size() -> Option<(f32, f32)> {
    let value = std::env::var("QRAFT_GPUI_WINDOW_SIZE").ok()?;
    let (width, height) = value.split_once('x')?;
    let width = width.trim().parse::<f32>().ok()?;
    let height = height.trim().parse::<f32>().ok()?;
    (width >= MIN_WIDTH && height >= MIN_HEIGHT).then_some((width, height))
}

/// 打开主窗口；平台窗口创建失败时记录日志并退出应用。
pub fn open_main_window(cx: &mut App) {
    crate::boot::startup::mark("window:shared-start");
    let shared = ShellShared::load_default();
    // 上个进程遗留的 popout 均已不存在；先清掉，避免文件随使用无限膨胀。
    let pruned = shared.window_state.borrow_mut().prune_popouts(&[]);
    if pruned {
        shared.window_state.borrow_mut().save();
    }
    crate::boot::startup::mark("window:shared");

    let forced_size = capture_window_size();
    let size_points = forced_size.unwrap_or(DEFAULT_WINDOW_SIZE);
    let fallback = Bounds::centered(None, size(px(size_points.0), px(size_points.1)), cx);
    let window_bounds = if forced_size.is_some() {
        WindowBounds::Windowed(fallback)
    } else {
        let scale = crate::state::window_state::system_scale();
        shared
            .window_state
            .borrow()
            .get(MAIN_WINDOW_LABEL)
            .map_or(WindowBounds::Windowed(fallback), |state| {
                state.window_bounds(fallback, scale)
            })
    };

    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        titlebar: Some(TitlebarOptions {
            title: Some("Qraft".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        // 自定义标题栏拖拽由 `WindowControlArea::Drag` 承担；macOS 需要 AppKit
        // 知道标题栏归应用所有，否则双击最大化会执行两次。
        app_owns_titlebar_drag: true,
        window_background: crate::platform::window_background(),
        window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
        // 与 Argus 一致：失焦窗口不按 30Hz 重绘；需要帧时由内容显式请求。
        inactive_frame_interval: None,
        kind: WindowKind::Normal,
        ..Default::default()
    };

    crate::boot::startup::mark("window:options");
    let task = gpui::open_window(options, cx, move |window, cx| {
        crate::boot::startup::mark("window:closure");
        crate::boot::startup::window_geometry(window);
        let shell = cx.new(|cx| {
            QraftShell::with_prefs(
                PrefsStore::load(prefs_path()),
                shared,
                WindowMode::Main,
                window,
                cx,
                None,
            )
        });
        shell.update(cx, |shell, cx| {
            shell.install_appearance_observer(window, cx);
        });
        // 工具实体经 App 级总线回投 Toast；仅主窗接收（popout 不覆盖）。
        crate::ui::toast_bus::install(shell.downgrade(), cx);
        shell
    });
    cx.spawn(async move |cx| {
        if let Err(error) = task.await {
            tracing::error!(?error, "failed to open main window");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    crate::boot::startup::mark("window:open-return");
}
