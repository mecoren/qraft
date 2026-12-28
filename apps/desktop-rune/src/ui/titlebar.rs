//! 32px 自绘标题栏：品牌、工具菜单（文本/Markdown 编辑器）、当前工具标题与窗控留白。
//!
//! 与 GPUI/Tauri 版一致：品牌右侧仅在文本编辑器 / Markdown 编辑器显示
//! 「文件 / 视图」菜单；中段标题绝对居中；Windows 窗控由 rune 绘制，
//! 视图用 `chrome_insets` 让位。

use rune::{Cx, El, Tx, col, row};
use rune_kit::{Kit, Menu, MenuItem};

use crate::app::{Page, QraftApp, TitlebarMenu};
use crate::catalog;
use crate::catalog::icons;
use crate::i18n::bi;
use crate::theme::Theme;
use crate::ui::{self, CAPTION_INSET, TITLEBAR_HEIGHT, glyph};

pub fn render(
    app: &QraftApp,
    theme: &Theme,
    kit: &Kit,
    cx: &Cx<QraftApp>,
    layers: &mut Vec<El>,
) -> El {
    let lang = app.lang;
    let insets = cx.chrome_insets();
    let trailing = insets
        .trailing
        .max(if cfg!(windows) { CAPTION_INSET } else { 0.0 });

    let brand = row()
        .key("titlebar-brand")
        .h_full()
        .items_center()
        .gap(6.0)
        .child(glyph(&icons::CodeXml, 16.0, theme.foreground))
        .child(
            rune::text("Qraft")
                .font(ui::label())
                .color(theme.foreground),
        );

    let center = if app.page == Page::Tool {
        let entry = app.current_tool.and_then(catalog::by_id);
        let content = entry.map_or_else(row, |entry| {
            row()
                .items_center()
                .gap(8.0)
                .px(4.0)
                .child(glyph(catalog::icon(entry), 16.0, theme.muted_foreground))
                .child(
                    rune::text(catalog::name(entry, lang).to_string())
                        .font(ui::label())
                        .color(theme.muted_foreground)
                        .truncate(),
                )
        });
        rune::el()
            .absolute(0.0, 0.0)
            .w_full()
            .h(TITLEBAR_HEIGHT)
            .center()
            .justify_center()
            .inert()
            .child(content)
    } else {
        rune::el().absolute(0.0, 0.0)
    };

    let popout_label = crate::i18n::bi(app.lang, "在新窗口打开", "Open in new window");
    let popout = if app.page == Page::Tool && !app.popout {
        rune::el()
            .key("titlebar-popout")
            .role("button")
            .label(popout_label)
            .help(popout_label.to_string())
            .focusable(true)
            .press_on_return()
            .size(26.0, 24.0)
            .center()
            .radius(6.0)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .on_press(|app: &mut QraftApp| {
                if let Some(tool_id) = app.current_tool {
                    app.open_popout(tool_id);
                }
            })
            .child(glyph(&icons::ExternalLink, 13.0, theme.muted_foreground))
    } else {
        rune::el()
    };

    let show_menus = !app.popout
        && app.page == Page::Tool
        && matches!(app.current_tool, Some("text_editor" | "markdown_editor"));

    let mut left = row()
        .key("titlebar-left")
        .h_full()
        .items_center()
        .gap(6.0)
        .pl(12.0)
        .pr(8.0)
        .child(brand);
    if show_menus {
        let trigger = |key: &'static str, label: &'static str, menu: TitlebarMenu, active: bool| {
            let mut trigger = row()
                .key(key)
                .role("button")
                .label(label)
                .focusable(true)
                .press_on_return()
                .h(24.0)
                .px(8.0)
                .center()
                .radius(6.0)
                .cursor(rune::Cursor::Pointer)
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .on_press(move |app: &mut QraftApp| {
                    app.titlebar_menu = if app.titlebar_menu == Some(menu) {
                        None
                    } else {
                        Some(menu)
                    };
                })
                .child(
                    rune::text(label.to_string())
                        .font(ui::label())
                        .color(if active {
                            theme.foreground
                        } else {
                            theme.muted_foreground
                        }),
                );
            if active {
                trigger = trigger.fill(ui::active_fill(theme));
            }
            trigger
        };
        if app.current_tool == Some("markdown_editor") {
            let menu = markdown_file_menu(app, lang);
            left = left.child(
                menu.trigger(trigger(
                    "titlebar-menu-file",
                    bi(lang, "文件", "File"),
                    TitlebarMenu::File,
                    app.titlebar_menu == Some(TitlebarMenu::File),
                ))
                .build(kit, layers),
            );
        } else {
            let file = file_menu(app, lang);
            left = left.child(
                file.trigger(trigger(
                    "titlebar-menu-file",
                    bi(lang, "文件", "File"),
                    TitlebarMenu::File,
                    app.titlebar_menu == Some(TitlebarMenu::File),
                ))
                .build(kit, layers),
            );
            let view = view_menu(app, lang);
            left = left.child(
                view.trigger(trigger(
                    "titlebar-menu-view",
                    bi(lang, "视图", "View"),
                    TitlebarMenu::View,
                    app.titlebar_menu == Some(TitlebarMenu::View),
                ))
                .build(kit, layers),
            );
        }
    }

    col()
        .key("titlebar")
        .w_full()
        .h(TITLEBAR_HEIGHT)
        .fill(theme.background)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .window_drag()
        .child(center)
        .child(
            row()
                .h_full()
                .items_center()
                .child(left)
                .child(rune::el().key("titlebar-spacer").grow(1.0).h_full())
                .child(popout)
                .child(rune::el().key("titlebar-inset").w(trailing).h_full()),
        )
}

/// 菜单项快捷键列；未绑定显示为空。
fn chord(app: &QraftApp, action: &str) -> String {
    let value = app.prefs.shortcut(action);
    if value.is_empty() {
        return String::new();
    }
    let canonical = value
        .parse::<rune::Shortcut>()
        .map_or_else(|_| value.clone(), |shortcut| shortcut.to_string());
    // 菜单按 Tauri `MenubarShortcut` 习惯显示 Ctrl+Shift+S / Esc / F7。
    canonical
        .split('+')
        .map(|part| match part {
            "ctrl" => "Ctrl".to_string(),
            "alt" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            "super" => "Super".to_string(),
            "escape" => "Esc".to_string(),
            "enter" => "Enter".to_string(),
            "tab" => "Tab".to_string(),
            "comma" => ",".to_string(),
            "period" => ".".to_string(),
            "slash" => "/".to_string(),
            "backspace" => "Backspace".to_string(),
            "delete" => "Delete".to_string(),
            "up" => "Up".to_string(),
            "down" => "Down".to_string(),
            "left" => "Left".to_string(),
            "right" => "Right".to_string(),
            key if key.len() == 1 => key.to_uppercase(),
            key if key.starts_with('f') && key.len() > 1 => key.to_uppercase(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn item(label: &str, action: &str, app: &QraftApp) -> MenuItem {
    let item = MenuItem::new(label.to_string()).key(format!("titlebar-item-{action}"));
    let combo = chord(app, action);
    if combo.is_empty() {
        item
    } else {
        item.shortcut(combo)
    }
}

/// 文本编辑器「文件」菜单（与 GPUI/Tauri 可用项一致）。
fn file_menu(app: &QraftApp, lang: crate::i18n::Lang) -> Menu {
    let open = app.titlebar_menu == Some(TitlebarMenu::File);
    Menu::new("titlebar-file")
        .label(bi(lang, "文件", "File"))
        .open(open)
        .min_width(220.0)
        .on_close(|app: &mut QraftApp| {
            if app.titlebar_menu == Some(TitlebarMenu::File) {
                app.titlebar_menu = None;
            }
        })
        .item(
            item(bi(lang, "新建", "New"), "new_file", app)
                .icon(&icons::FilePlus)
                .on_select(|app: &mut QraftApp| {
                    app.titlebar_menu = None;
                    crate::tools::editor::new_tab(app);
                }),
        )
        .item(
            item(bi(lang, "打开…", "Open…"), "open_file", app)
                .icon(&icons::FolderOpen)
                .on_select_tx(|app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    app.open_file_dialog(tx);
                }),
        )
        .item(
            MenuItem::new(bi(lang, "打开文件夹…", "Open folder…"))
                .key("titlebar-item-open-folder")
                .icon(&icons::Folder)
                .on_select_tx(|app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    crate::tools::editor::open_folder(app, tx);
                }),
        )
        .separator()
        .item(
            item(bi(lang, "保存", "Save"), "save_file", app).on_select_tx(
                |app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    crate::tools::editor::save_active(app, tx);
                },
            ),
        )
        .item(
            item(bi(lang, "全部保存", "Save all"), "save_all", app).on_select_tx(
                |app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    crate::tools::editor::save_all(app, tx);
                },
            ),
        )
        .separator()
        .item(
            item(bi(lang, "关闭", "Close"), "close_editor", app).on_select(|app: &mut QraftApp| {
                app.titlebar_menu = None;
                let index = app.editor.active;
                crate::tools::editor::request_close(app, index);
            }),
        )
        .item(
            item(bi(lang, "全部关闭", "Close all"), "close_all_editors", app).on_select(
                |app: &mut QraftApp| {
                    app.titlebar_menu = None;
                    crate::tools::editor::close_all_editors(app);
                },
            ),
        )
}

/// Markdown 编辑器「文件」菜单。
fn markdown_file_menu(app: &QraftApp, lang: crate::i18n::Lang) -> Menu {
    let open = app.titlebar_menu == Some(TitlebarMenu::File);
    Menu::new("titlebar-markdown-file")
        .label(bi(lang, "文件", "File"))
        .open(open)
        .min_width(220.0)
        .on_close(|app: &mut QraftApp| {
            if app.titlebar_menu == Some(TitlebarMenu::File) {
                app.titlebar_menu = None;
            }
        })
        .item(
            MenuItem::new(bi(lang, "新建文档", "New document"))
                .key("titlebar-md-new")
                .icon(&icons::FilePlus)
                .on_select(|app: &mut QraftApp| {
                    app.titlebar_menu = None;
                    crate::tools::documents::new_markdown(app);
                }),
        )
        .item(
            item(bi(lang, "打开…", "Open…"), "open_file", app)
                .icon(&icons::FolderOpen)
                .on_select_tx(|app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    crate::ui::documents::pick_markdown(app, tx);
                }),
        )
        .separator()
        .item(
            item(bi(lang, "保存", "Save"), "save_file", app)
                .icon(&icons::Save)
                .on_select_tx(|app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    crate::tools::documents::save_markdown(app, tx, false);
                }),
        )
        .item(
            MenuItem::new(bi(lang, "另存为…", "Save as…"))
                .key("titlebar-md-save-as")
                .icon(&icons::SaveAll)
                .on_select_tx(|app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    crate::tools::documents::save_markdown(app, tx, true);
                }),
        )
        .separator()
        .item(
            MenuItem::new(bi(lang, "导出 HTML…", "Export HTML…"))
                .key("titlebar-md-export-html")
                .icon(&icons::FileCode)
                .on_select_tx(|app: &mut QraftApp, tx: &mut Tx| {
                    app.titlebar_menu = None;
                    crate::tools::documents::export_markdown_html(app, tx);
                }),
        )
        .separator()
        .item(
            MenuItem::new(bi(lang, "关闭文档", "Close document"))
                .key("titlebar-md-close")
                .on_select(|app: &mut QraftApp| {
                    app.titlebar_menu = None;
                    crate::tools::documents::close_markdown(app);
                }),
        )
}

/// 文本编辑器「视图」菜单：左栏显示开关与代码折叠。
fn view_menu(app: &QraftApp, lang: crate::i18n::Lang) -> Menu {
    let open = app.titlebar_menu == Some(TitlebarMenu::View);
    let visible = app.editor.sidebar_visible;
    let label = if visible {
        bi(lang, "隐藏侧栏", "Hide sidebar")
    } else {
        bi(lang, "显示侧栏", "Show sidebar")
    };
    let combo = chord(app, "toggle_editor_sidebar");
    let mut entry = MenuItem::new(label.to_string())
        .key("titlebar-view-sidebar")
        .checked(visible)
        .on_select(|app: &mut QraftApp| {
            app.titlebar_menu = None;
            crate::tools::editor::toggle_sidebar(app);
        });
    if !combo.is_empty() {
        entry = entry.shortcut(combo);
    }
    let fold_all = MenuItem::new(bi(lang, "折叠全部", "Fold all").to_string())
        .key("titlebar-view-fold-all")
        .on_select(|app: &mut QraftApp| {
            app.titlebar_menu = None;
            crate::tools::editor::set_all_folds(app, true);
        });
    let unfold_all = MenuItem::new(bi(lang, "展开全部", "Unfold all").to_string())
        .key("titlebar-view-unfold-all")
        .on_select(|app: &mut QraftApp| {
            app.titlebar_menu = None;
            crate::tools::editor::set_all_folds(app, false);
        });
    let word_wrap = MenuItem::new(bi(lang, "自动换行", "Word wrap").to_string())
        .key("titlebar-view-word-wrap")
        .checked(crate::tools::editor::effective_word_wrap(app))
        .on_select(|app: &mut QraftApp| {
            app.titlebar_menu = None;
            crate::tools::editor::toggle_word_wrap(app);
        });
    Menu::new("titlebar-view")
        .label(bi(lang, "视图", "View"))
        .open(open)
        .min_width(200.0)
        .on_close(|app: &mut QraftApp| {
            if app.titlebar_menu == Some(TitlebarMenu::View) {
                app.titlebar_menu = None;
            }
        })
        .item(entry)
        .item(word_wrap)
        .item(fold_all)
        .item(unfold_all)
}
