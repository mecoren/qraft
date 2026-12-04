//! 侧栏：展开 224px / 折叠 56px。
//!
//! 工具行数据来自生成目录；图标按分类取 gpui-kit 自带 Lucide 子集。
//! M1 不含搜索框与右键菜单（M2），但工具打开、收藏、折叠、扩展入口已可用。

use gpui::TestSupportExt;
use gpui::component::{ActiveTheme, Icon, IconName, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::catalog::{self, Category};
use crate::ui::shell::{self, QraftShell};

const SIDEBAR_WIDTH: f32 = 224.;
const SIDEBAR_COLLAPSED: f32 = 56.;

/// 渲染侧栏。
#[allow(clippy::too_many_lines)] // 单一视图树，拆分会割裂布局阅读顺序
pub fn render(shell: &QraftShell, cx: &Context<QraftShell>) -> impl IntoElement {
    let theme = cx.theme();
    let background = theme.sidebar;
    let border = theme.sidebar_border;
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let hover = theme.sidebar_accent;
    let accent = theme.sidebar_primary;
    let collapsed = shell.sidebar_collapsed();
    let selected = shell.current_tool().map(|entry| entry.id);

    let width = if collapsed {
        SIDEBAR_COLLAPSED
    } else {
        SIDEBAR_WIDTH
    };

    let mut column = div()
        .id("qraft-sidebar")
        .test_support()
        .w(px(width))
        .h_full()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .border_r_1()
        .border_color(border)
        .bg(background)
        .text_color(foreground);

    // 顶栏：折叠/展开按钮常驻。
    column = column.child(
        div()
            .h(px(40.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(8.))
            .child(
                div()
                    .id("sidebar-toggle")
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(28.))
                    .h(px(28.))
                    .rounded(px(6.))
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx)))
                    .child(Icon::new(IconName::PanelLeft).small()),
            )
            .when(!collapsed, |this| {
                this.child(
                    div()
                        .id("sidebar-home")
                        .text_size(px(11.))
                        .text_color(muted)
                        .on_click(cx.listener(|this, _, _, cx| this.show_welcome(cx)))
                        .child(shell::label(shell, "chrome.sidebar.tools")),
                )
            }),
    );

    if collapsed {
        // 折叠态只留分类图标：点击展开侧栏，避免误开工具。
        column = column.child(
            div()
                .id("sidebar-rail")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(2.))
                .py(px(6.))
                .children(Category::ALL.iter().map(|category| {
                    div()
                        .id(SharedString::from(format!("rail-{}", category.id())))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(36.))
                        .rounded(px(6.))
                        .hover(move |style| style.bg(hover))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_sidebar(cx)))
                        .child(Icon::new(category_icon(*category)).small())
                })),
        );
        return column;
    }

    // 展开态：分类分组 + 工具行。
    let mut list = div()
        .id("sidebar-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(6.))
        .py(px(6.));

    for category in Category::ALL {
        let tools: Vec<&'static catalog::Entry> = catalog::visible_tools()
            .filter(|entry| entry.category == *category)
            .collect();
        if tools.is_empty() {
            continue;
        }

        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .h(px(28.))
                .px(px(6.))
                .text_size(px(11.))
                .text_color(muted)
                .child(Icon::new(category_icon(*category)).size(px(12.)))
                .child(shell::label(
                    shell,
                    &format!("catalog.categories.{}", category.id()),
                )),
        );

        for entry in tools {
            let id = entry.id;
            let is_selected = selected == Some(id);
            let is_favorite = shell.is_favorite(id);
            let row_background = if is_selected { accent } else { theme.sidebar };
            let row_foreground = if is_selected {
                theme.sidebar_primary_foreground
            } else {
                foreground
            };

            list = list.child(
                div()
                    .id(SharedString::from(format!("tool-{id}")))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(28.))
                    .px(px(6.))
                    .rounded(px(5.))
                    .bg(row_background)
                    .text_color(row_foreground)
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_tool(id, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .child(catalog::name(entry, shell.lang())),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("favorite-{id}")))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .rounded(px(4.))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_favorite(id, cx);
                            }))
                            .child(
                                Icon::new(if is_favorite {
                                    IconName::StarFill
                                } else {
                                    IconName::Star
                                })
                                .size(px(12.))
                                .text_color(if is_favorite { accent } else { muted }),
                            ),
                    ),
            );
        }
    }

    column
        .child(list)
        // 底部：扩展入口（M1）；设置/关于在 M2。
        .child(
            div()
                .flex_shrink_0()
                .h(px(36.))
                .border_t_1()
                .border_color(border)
                .flex()
                .items_center()
                .px(px(8.))
                .gap(px(6.))
                .child(
                    div()
                        .id("sidebar-extensions")
                        .flex()
                        .flex_1()
                        .items_center()
                        .gap(px(6.))
                        .h(px(26.))
                        .px(px(4.))
                        .rounded(px(5.))
                        .text_size(px(12.))
                        .hover(move |style| style.bg(hover))
                        .on_click(cx.listener(|this, _, _, cx| this.show_extensions(cx)))
                        .child(Icon::new(IconName::GalleryVerticalEnd).size(px(13.)))
                        .child(shell::label(shell, "chrome.sidebar.manage_extensions")),
                ),
        )
}

const fn category_icon(category: Category) -> IconName {
    match category {
        Category::Encoder => IconName::FileText,
        Category::Tester => IconName::CircleCheck,
        Category::Formatter => IconName::CaseSensitive,
        Category::Generator => IconName::Plus,
        Category::Graphic => IconName::GalleryVerticalEnd,
        Category::Editor => IconName::SquareTerminal,
        Category::Text => IconName::ALargeSmall,
        Category::Converter => IconName::ArrowRight,
    }
}
