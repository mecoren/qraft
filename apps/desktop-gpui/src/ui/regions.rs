//! 壳层缓存区域：标题栏、内容、浮层与 Toast 各自是一个 cached view。
//!
//! 与 Argus 的 `frontend/regions.rs` 同构：状态仍全部留在 `QraftShell`，
//! 区域视图只按 kind 转发到 `QraftShell::render_region`。shell 被通知时
//! 所有区域重新渲染；浮层动画、Toast 计时或滚动请求的帧只重绘对应区域，
//! 其余区域由父视图重放，不再逐帧重建整棵壳层。

use std::collections::HashMap;
use std::marker::PhantomData;

use gpui::base::StyledExt as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement, Render,
    StyleRefinement, WeakEntity, Window, div,
};

use crate::ui::shell::QraftShell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionKind {
    Titlebar,
    Navigation,
    Content,
    Overlay,
    Toast,
}

/// 每种区域一个视图类型：帧追踪按类型列出实际重绘的视图。
mod named {
    pub struct Titlebar;
    pub struct Navigation;
    pub struct Content;
    pub struct Overlay;
    pub struct Toast;
}

pub struct Region<Name: 'static> {
    shell: WeakEntity<QraftShell>,
    kind: RegionKind,
    name: PhantomData<Name>,
}

impl<Name: 'static> Render for Region<Name> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = self.kind;
        // 诊断：确认浮层/Toast 动画帧只重绘对应区域，不重建整棵壳层。
        if std::env::var_os("QRAFT_GPUI_FRAME_TRACE").is_some() {
            eprintln!("qraft-region {kind:?}");
        }
        self.shell
            .update(cx, |shell, cx| shell.render_region(kind, window, cx))
            .unwrap_or_else(|_| div().into_any_element())
    }
}

#[derive(Default)]
pub struct Regions {
    views: HashMap<RegionKind, AnyView>,
}

impl QraftShell {
    /// 区域作为 cached view 布局在 `style` 上。
    pub(crate) fn region(
        &mut self,
        kind: RegionKind,
        style: StyleRefinement,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        fn view<Name: 'static>(
            shell: WeakEntity<QraftShell>,
            kind: RegionKind,
            cx: &mut Context<QraftShell>,
        ) -> AnyView {
            cx.new(|_| Region::<Name> {
                shell,
                kind,
                name: PhantomData,
            })
            .into()
        }

        let shell = cx.entity().downgrade();
        let view = self
            .regions
            .views
            .entry(kind)
            .or_insert_with(|| match kind {
                RegionKind::Titlebar => view::<named::Titlebar>(shell, kind, cx),
                RegionKind::Navigation => view::<named::Navigation>(shell, kind, cx),
                RegionKind::Content => view::<named::Content>(shell, kind, cx),
                RegionKind::Overlay => view::<named::Overlay>(shell, kind, cx),
                RegionKind::Toast => view::<named::Toast>(shell, kind, cx),
            })
            .clone();
        // 浮层不缓存渲染树：设置/关于的内部状态（分区、页签、折叠、语言）
        // 全部由 shell 字段驱动，缓存会把这些变更挡在已渲染子树之外。
        // 浮层动画帧仍经 `redraw_region(Overlay)` 单独重绘，不重建壳层。
        if kind == RegionKind::Overlay {
            return div()
                .refine_style(&style)
                .child(view.into_any_element())
                .into_any_element();
        }
        view.cached(style).into_any_element()
    }

    /// 通知一个区域重新渲染：shell 其余部分重放，区域内部按需绘制。
    pub(crate) fn refresh_region(&self, kind: RegionKind, cx: &mut Context<Self>) {
        if let Some(view) = self.regions.views.get(&kind) {
            let app: &mut App = cx;
            app.notify(view.entity_id());
        }
    }

    /// 全局变更（语言 / 字体 / 主题）后刷新全部区域：缓存视图不会因 shell
    /// 自身 notify 而重建，必须逐个唤醒。
    pub(crate) fn refresh_all_regions(&self, cx: &mut Context<Self>) {
        for kind in [
            RegionKind::Titlebar,
            RegionKind::Navigation,
            RegionKind::Content,
            RegionKind::Overlay,
            RegionKind::Toast,
        ] {
            self.refresh_region(kind, cx);
        }
    }

    /// 重绘该区域自身，内部 cached 区域继续重放；用于浮层动画帧。
    pub(crate) fn redraw_region(&self, kind: RegionKind, window: &Window) {
        if let Some(view) = self.regions.views.get(&kind) {
            window.request_view_redraw(view.entity_id());
        }
    }
}
