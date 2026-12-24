//! 可复用的编辑器标签页组件。
//!
//! 视觉与交互对齐 rscode `workbench/editor_view.rs`（connectedEditorTabs / tabs.css）：
//! 仅活动标签连接编辑区背景并带顶部圆角与描边、非活动标签悬停浅底、固定标签图标、
//! 脏标记与关闭按钮在悬停时互换、中键关闭、可叠加右键菜单/拖拽排序。

use gpui::component::{ActiveTheme as _, Icon};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Div, FocusHandle, InteractiveElement, IntoElement, MouseButton, MouseUpEvent,
    ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, TestSupportExt as _,
    Window, div, px, rems,
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type MiddleClickHandler = Box<dyn Fn(&MouseUpEvent, &mut Window, &mut App) + 'static>;
type CloseActivateHandler = Box<dyn Fn(&mut Window, &mut App) + 'static>;

/// 单个编辑器标签页。
pub struct EditorTab {
    id: SharedString,
    close_id: SharedString,
    dirty_id: Option<SharedString>,
    close_label: SharedString,
    pin_label: SharedString,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<SharedString>,
    badge: Option<SharedString>,
    active: bool,
    dirty: bool,
    pinned: bool,
    closable: bool,
    pin_id: Option<SharedString>,
    on_select: Option<ClickHandler>,
    on_close: Option<ClickHandler>,
    on_pin_toggle: Option<ClickHandler>,
    on_middle_click: Option<MiddleClickHandler>,
    close_focus: Option<(FocusHandle, bool, CloseActivateHandler)>,
}

impl EditorTab {
    /// 创建标签页；默认跟随当前主题、未激活、可关闭。
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        let id = id.into();
        let close_id = SharedString::from(format!("{id}-close"));
        Self {
            id,
            close_id,
            dirty_id: None,
            close_label: SharedString::new_static("Close Tab"),
            pin_label: SharedString::new_static("Pin Tab"),
            title: title.into(),
            description: None,
            icon: None,
            badge: None,
            active: false,
            dirty: false,
            pinned: false,
            closable: true,
            pin_id: None,
            on_select: None,
            on_close: None,
            on_pin_toggle: None,
            on_middle_click: None,
            close_focus: None,
        }
    }

    /// 关闭按钮的元素 id（测试与样式定位用）。
    pub fn close_id(mut self, id: impl Into<SharedString>) -> Self {
        self.close_id = id.into();
        self
    }

    /// 脏标记圆点的元素 id（可选，便于测试定位）。
    pub fn dirty_id(mut self, id: impl Into<SharedString>) -> Self {
        self.dirty_id = Some(id.into());
        self
    }

    /// 关闭按钮的无障碍标签（本地化文案）。
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = label.into();
        self
    }

    /// 固定按钮的无障碍标签（本地化文案）。
    pub fn pin_label(mut self, label: impl Into<SharedString>) -> Self {
        self.pin_label = label.into();
        self
    }

    /// 图标资产路径（`icons/*.svg`）；固定标签未提供时默认展示 `icons/pin.svg`。
    pub fn icon(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(path.into());
        self
    }

    /// 标题右侧的辅助描述（如工作区相对路径）。
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// 标题右侧的小徽标（如大文件标记）。
    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        self.badge = Some(badge.into());
        self
    }

    pub const fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub const fn dirty(mut self, dirty: bool) -> Self {
        self.dirty = dirty;
        self
    }

    pub const fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub const fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// 左键点击标签。
    pub fn on_select(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Box::new(handler));
        self
    }

    /// 点击关闭按钮；组件会先阻止事件冒泡（避免同时触发选中）。
    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Box::new(handler));
        self
    }

    /// 中键点击标签。
    pub fn on_middle_click(
        mut self,
        handler: impl Fn(&MouseUpEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_middle_click = Some(Box::new(handler));
        self
    }

    /// 关闭按钮的键盘焦点：显示焦点描边，Tab/Shift+Tab 在可聚焦元素间移动，
    /// Enter/Space 触发关闭。`focused` 由调用方按当前帧焦点状态传入。
    pub fn close_focus(
        mut self,
        focus: FocusHandle,
        focused: bool,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.close_focus = Some((focus, focused, Box::new(handler)));
        self
    }

    /// 独立的固定/取消固定按钮（元素 id 与回调）；固定在标签标题与关闭按钮之间。
    pub fn pin_action(
        mut self,
        id: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pin_id = Some(id.into());
        self.on_pin_toggle = Some(Box::new(handler));
        self
    }

    /// 渲染标签页；返回 `Stateful<Div>`，调用方可继续叠加 `.on_drag`、`.on_drop`、
    /// `.context_menu` 等宿主级交互。
    pub fn render(self, cx: &App) -> Stateful<Div> {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let background = theme.background;
        let border = theme.border;
        let primary = theme.primary;
        let danger = theme.danger;
        let danger_foreground = theme.danger_foreground;
        let accent = theme.accent;

        let close_visible_by_default = self.active && !self.dirty;
        let group = SharedString::from(format!("editor-tab-group-{}", self.id));
        let title = self.title.clone();

        let mut tab = div()
            .id(self.id.clone())
            .group(group.clone())
            .relative()
            .flex_shrink_0()
            .h_full()
            .min_w(px(84.))
            .max_w(px(220.))
            .flex()
            .items_center()
            .gap(px(5.))
            .px(px(10.))
            .text_size(rems(12.0 / 15.0))
            .text_color(if self.active { foreground } else { muted })
            .when(self.active, |this| {
                this.bg(background)
                    .rounded_tl(px(6.))
                    .rounded_tr(px(6.))
                    .border_t_1()
                    .border_l_1()
                    .border_r_1()
                    .border_color(border)
            })
            .when(!self.active, |this| {
                this.hover(move |style| style.bg(accent).text_color(foreground))
            });

        let icon_path = if self.pinned {
            Some(SharedString::from("icons/pin.svg"))
        } else {
            self.icon
        };
        if let Some(icon_path) = icon_path {
            tab = tab.child(
                Icon::empty()
                    .path(icon_path)
                    .size(px(13.))
                    .text_color(if self.pinned { primary } else { muted }),
            );
        } else if self.pinned {
            tab = tab.child(
                Icon::empty()
                    .path("icons/pin.svg")
                    .size(px(13.))
                    .text_color(primary),
            );
        }

        tab = tab.child(div().min_w_0().flex_1().truncate().child(title));
        if let Some(description) = self.description {
            tab = tab.child(
                div()
                    .min_w_0()
                    .max_w(px(96.))
                    .truncate()
                    .text_color(muted.opacity(0.85))
                    .child(description),
            );
        }
        if let Some(badge) = self.badge {
            tab = tab.child(
                div()
                    .flex_shrink_0()
                    .rounded(px(6.))
                    .bg(accent)
                    .px(px(4.))
                    .text_size(rems(11.0 / 15.0))
                    .text_color(muted)
                    .child(badge),
            );
        }

        if let (Some(pin_id), Some(pin_handler)) = (self.pin_id, self.on_pin_toggle) {
            let pin_color = if self.pinned { primary } else { muted };
            tab = tab.child(
                div()
                    .id(pin_id)
                    .test_support()
                    .role(gpui::Role::Button)
                    .aria_label(self.pin_label.clone())
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size(px(18.))
                    .rounded(px(5.))
                    .text_color(pin_color)
                    .cursor_pointer()
                    .hover(move |style| style.bg(accent).text_color(foreground))
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        pin_handler(event, window, cx);
                    })
                    .child(
                        Icon::empty()
                            .path("icons/pin.svg")
                            .size(px(12.))
                            .text_color(pin_color),
                    ),
            );
        }

        if self.closable {
            let close_label = self.close_label.clone();
            let mut close_button = div()
                .id(self.close_id.clone())
                .test_support()
                .role(gpui::Role::Button)
                .aria_label(close_label)
                .relative()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(px(18.))
                .rounded(px(5.))
                .border_1()
                .border_color(gpui::transparent_black())
                .text_color(muted);
            if let Some((focus, focused, handler)) = self.close_focus {
                close_button = close_button
                    .border_color(if focused {
                        primary
                    } else {
                        gpui::transparent_black()
                    })
                    .track_focus(&focus)
                    .on_key_down(
                        move |event, window, cx| match event.keystroke.key.as_str() {
                            "tab" => {
                                cx.stop_propagation();
                                if event.keystroke.modifiers.shift {
                                    window.focus_prev(cx);
                                } else {
                                    window.focus_next(cx);
                                }
                            }
                            "enter" | "space" => {
                                cx.stop_propagation();
                                handler(window, cx);
                            }
                            _ => {}
                        },
                    );
            }
            if self.dirty {
                let dot = div()
                    .size(px(7.))
                    .rounded_full()
                    .bg(if self.active { foreground } else { muted })
                    .group_hover(group.clone(), |style| style.invisible());
                let dot_slot = match self.dirty_id.clone() {
                    Some(id) => div()
                        .id(id)
                        .test_support()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(dot)
                        .into_any_element(),
                    None => div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(dot)
                        .into_any_element(),
                };
                close_button = close_button.child(dot_slot).child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .invisible()
                        .group_hover(group.clone(), |style| style.visible())
                        .child(close_glyph(muted)),
                );
            } else {
                close_button = close_button.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(!close_visible_by_default, |glyph| glyph.invisible())
                        .group_hover(group.clone(), |style| style.visible())
                        .child(close_glyph(muted)),
                );
            }
            let close_button =
                close_button.hover(move |style| style.bg(danger).text_color(danger_foreground));
            let close_button = if let Some(handler) = self.on_close {
                close_button.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    handler(event, window, cx);
                })
            } else {
                close_button
            };
            tab = tab.child(close_button);
        }

        if let Some(select) = self.on_select {
            tab = tab.on_click(move |event, window, cx| select(event, window, cx));
        }
        if let Some(middle) = self.on_middle_click {
            tab = tab.on_mouse_up(MouseButton::Middle, move |event, window, cx| {
                middle(event, window, cx);
            });
        }
        // 活动标签的底部 1px 与编辑区背景相接，避免 strip 背景色露出。
        if self.active {
            tab = tab.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(-1.))
                    .h(px(1.))
                    .bg(background),
            );
        }
        tab
    }
}

fn close_glyph(color: gpui::Hsla) -> Icon {
    Icon::empty()
        .path("icons/x.svg")
        .size(px(12.))
        .text_color(color)
}
