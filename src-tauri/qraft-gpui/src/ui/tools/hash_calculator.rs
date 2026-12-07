//! 哈希计算器：文本即时哈希 + 文件流式哈希（进度 / 取消），调用
//! `qraft-core` 的 `hash_calculator`。行为对齐 Tauri `HashCalculator.tsx`：
//! 文本模式在工具栏「计算」；文件模式选文件即走流式读取，GB 级文件内存恒定。

use std::path::PathBuf;

use gpui::component::input::TextareaState;
use gpui::component::progress::Progress;
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, TestSupportExt, Window, div, px,
};
use qraft_core::{StreamEvent, ToolError, ToolInput};

use crate::i18n::{self, Lang};
use crate::service::tools::{StreamSession, ToolService};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 输入模式：文本或文件（互斥，用分段控件表达）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HashMode {
    Text,
    File,
}

pub struct HashCalculatorView {
    algorithm: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<TextareaState>,
    output: gpui::Entity<TextareaState>,
    mode: HashMode,
    loading: bool,
    error: Option<String>,
    task: Option<Task<()>>,
    /// 文件模式：路径、大小、进度、运行代次与可取消会话。
    file_path: Option<PathBuf>,
    file_size: u64,
    file_processed: u64,
    file_total: u64,
    file_percent: u8,
    file_run: u64,
    session: Option<StreamSession>,
}

impl HashCalculatorView {
    /// 跨工具 handoff：写入待哈希文本并切到文本模式。
    pub fn set_handoff_text(
        &self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let algorithm = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["sha256", "sha1", "sha512", "md5", "blake3"]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.hash_calculator.input_placeholder"))
        });
        let output = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.hash_calculator.output_placeholder"))
        });
        Self {
            algorithm,
            input,
            output,
            mode: HashMode::Text,
            loading: false,
            error: None,
            task: None,
            file_path: None,
            file_size: 0,
            file_processed: 0,
            file_total: 0,
            file_percent: 0,
            file_run: 0,
            session: None,
        }
    }

    fn algorithm(&self, cx: &Context<ToolView>) -> String {
        self.algorithm
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("sha256")
            .to_string()
    }

    /// 文本模式：把输入文本交给后端计算哈希。
    pub fn compute_text(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        let algorithm = self.algorithm(cx);
        let Some(service) = ToolService::global() else {
            self.error = Some("工具执行服务初始化失败".into());
            cx.notify();
            return;
        };
        self.loading = true;
        self.error = None;
        cx.notify();
        let input = ToolInput {
            text: Some(text),
            file_path: None,
            params: std::collections::HashMap::from([(
                "algorithm".to_string(),
                serde_json::json!(algorithm),
            )]),
        };
        let output = self.output.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("hash_calculator", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.hash_mut() else {
                    return;
                };
                view.loading = false;
                view.task = None;
                match result {
                    Ok(result) => output.update(cx, |state, cx| {
                        state.set_value(result.text, window, cx);
                    }),
                    Err(error) => view.error = Some(error.to_string()),
                }
                cx.notify();
            });
        }));
    }

    /// 选择文件后立即开始流式哈希（与 Tauri 的 `handlePickFile` 一致）。
    fn pick_file(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new().pick_file() else {
            return;
        };
        self.start_file_hash(path, window, cx);
    }

    /// 文件模式：流式读取 + 增量哈希；每块进度回传 UI，可取消。
    fn start_file_hash(&mut self, path: PathBuf, window: &Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let Ok(metadata) = std::fs::metadata(&path) else {
            self.error = Some(format!("读取文件信息失败：{}", path.display()));
            cx.notify();
            return;
        };
        let algorithm = self.algorithm(cx);
        let Some(service) = ToolService::global() else {
            self.error = Some("工具执行服务初始化失败".into());
            cx.notify();
            return;
        };
        let input = ToolInput {
            text: None,
            file_path: Some(path.display().to_string()),
            params: std::collections::HashMap::from([(
                "algorithm".to_string(),
                serde_json::json!(algorithm),
            )]),
        };
        let mut session = match service.execute_stream("hash_calculator", input) {
            Ok(session) => session,
            Err(error) => {
                self.error = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        let Some(mut events) = session.take_events() else {
            self.error = Some("流式会话缺少事件通道".into());
            cx.notify();
            return;
        };

        self.file_run += 1;
        let run = self.file_run;
        self.file_size = metadata.len();
        self.file_total = metadata.len();
        self.file_processed = 0;
        self.file_percent = 0;
        self.file_path = Some(path);
        self.loading = true;
        self.error = None;
        self.session = Some(session);
        cx.notify();

        let output = self.output.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            while let Some(event) = events.recv().await {
                let terminal = matches!(
                    &event,
                    Ok(StreamEvent::Done { .. } | StreamEvent::Error { .. }) | Err(_)
                );
                let _ = this.update_in(async_cx, |this, window, cx| {
                    let Some(view) = this.hash_mut() else {
                        return;
                    };
                    if view.file_run != run {
                        return;
                    }
                    match event {
                        Ok(StreamEvent::Progress {
                            percent,
                            processed,
                            total,
                            ..
                        }) => {
                            view.file_percent = percent;
                            view.file_processed = processed;
                            view.file_total = total;
                        }
                        Ok(StreamEvent::Chunk { .. }) => {}
                        Ok(StreamEvent::Done { output: result }) => {
                            view.loading = false;
                            view.session = None;
                            view.task = None;
                            view.file_percent = 100;
                            view.file_processed = view.file_total;
                            output.update(cx, |state, cx| {
                                state.set_value(result.text, window, cx);
                            });
                        }
                        Ok(StreamEvent::Error { error }) | Err(error) => {
                            view.loading = false;
                            view.session = None;
                            view.task = None;
                            if !matches!(error, ToolError::Cancelled) {
                                view.error = Some(error.to_string());
                            }
                        }
                    }
                    cx.notify();
                });
                if terminal {
                    break;
                }
            }
        }));
    }

    /// 取消文件哈希：后端在下一个 64KB 块检查点结束，UI 回到空闲。
    #[allow(clippy::needless_pass_by_ref_mut)]
    fn cancel_file_hash(&mut self, cx: &mut Context<ToolView>) {
        if let Some(session) = self.session.as_ref() {
            session.cancel();
        }
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mode_tabs = TabBar::new("hash-mode")
            .small()
            .segmented()
            .selected_index(usize::from(self.mode == HashMode::File))
            .on_click(cx.listener(|this: &mut ToolView, index, _, cx| {
                if let Some(view) = this.hash_mut() {
                    view.mode = if *index == 0 {
                        HashMode::Text
                    } else {
                        HashMode::File
                    };
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.hash_calculator.mode_text")))
            .child(Tab::new().label(i18n::t(lang, "tools.hash_calculator.mode_file")));

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.hash_calculator.algorithm"),
                None,
                Select::new(&self.algorithm)
                    .small()
                    .w(px(140.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.hash_calculator.label_mode"),
                Some(i18n::t(lang, "tools.hash_calculator.mode_hint")),
                mode_tabs.into_any_element(),
                cx,
            ),
        ];

        let left_pane = if self.mode == HashMode::Text {
            self.render_text_input(lang, theme, cx)
        } else {
            self.render_file_panel(lang, theme, cx)
        };

        let mut actions = Vec::new();
        if self.mode == HashMode::Text {
            actions.push(config::header_action_disabled(
                "hash-run",
                if self.loading {
                    i18n::t(lang, "tools.hash_calculator.computing")
                } else {
                    i18n::t(lang, "tools.hash_calculator.compute")
                },
                Some("play"),
                self.loading,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.hash_mut() {
                        view.compute_text(window, cx);
                    }
                }),
            ));
        }
        actions.push(config::header_action(
            "hash-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.hash_mut() {
                    let value = view.output.read(cx).value().to_string();
                    if !value.is_empty() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                    }
                }
            }),
        ));

        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) = config::send_to_menu("hash-send", &output_text, "hash_calculator", cx) {
            actions.push(send);
        }
        let output_header = config::pane_header(
            i18n::t(lang, "tools.hash_calculator.output_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let output_body = self.error.as_ref().map_or_else(
            || {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(&self.output, true, 2, cx))
                    .into_any_element()
            },
            |error| config::error_banner(error, cx),
        );
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(output_body);

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("hash-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(left_pane),
            )
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(output_pane),
            );

        div()
            .id("hash-calculator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.hash_calculator.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }

    fn render_text_input(
        &self,
        lang: Lang,
        theme: &gpui::component::Theme,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(config::pane_header(
                i18n::t(lang, "tools.hash_calculator.input_title").to_string(),
                Vec::new(),
                theme.border,
                theme.popover,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(&self.input, false, 2, cx)),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_lines, clippy::option_if_let_else)] // 单一视图树
    fn render_file_panel(
        &self,
        lang: Lang,
        theme: &gpui::component::Theme,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let muted = theme.muted_foreground;
        let choose = config::header_action(
            "hash-open",
            i18n::t(lang, "tools.hash_calculator.choose_file"),
            Some("folder-open"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.hash_mut() {
                    view.pick_file(window, cx);
                }
            }),
        );

        let body = if let Some(path) = self.file_path.as_ref() {
            let mut info = div()
                .flex()
                .w_full()
                .max_w(px(420.))
                .flex_col()
                .items_center()
                .gap(px(12.))
                .child(
                    gpui::component::Icon::empty()
                        .path(crate::ui::icon_path("file-down"))
                        .size(px(30.))
                        .text_color(theme.primary),
                )
                .child(
                    div()
                        .w_full()
                        .text_size(px(12.))
                        .text_color(muted)
                        .text_center()
                        .child(path.display().to_string()),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(muted)
                        .child(human_bytes(self.file_size)),
                );

            if self.loading {
                info = info.child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div().flex_1().child(
                                Progress::new("hash-progress")
                                    .value(f32::from(self.file_percent))
                                    .small(),
                            ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_size(px(12.))
                                .text_color(muted)
                                .child(format!("{}%", self.file_percent)),
                        )
                        .child(config::header_action(
                            "hash-cancel",
                            i18n::t(lang, "tools.hash_calculator.cancel"),
                            Some("square"),
                            cx,
                            cx.listener(|this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.hash_mut() {
                                    view.cancel_file_hash(cx);
                                }
                            }),
                        )),
                );
            }

            info.into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.))
                .text_color(muted)
                .child(
                    gpui::component::Icon::empty()
                        .path(crate::ui::icon_path("file-down"))
                        .size(px(30.)),
                )
                .child(i18n::t(lang, "tools.hash_calculator.dropzone_hint"))
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(config::pane_header(
                i18n::t(lang, "tools.hash_calculator.file_title").to_string(),
                vec![choose],
                theme.border,
                theme.popover,
            ))
            .child(
                div()
                    .id("hash-dropzone")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .test_support()
                    .on_drop(config::drop_paths(cx, |this, path, window, cx| {
                        if let Some(view) = this.hash_mut() {
                            view.start_file_hash(path, window, cx);
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .h_full()
                            .min_h_full()
                            .items_center()
                            .justify_center()
                            .p(px(16.))
                            .child(body),
                    ),
            )
            .into_any_element()
    }
}

/// 人类可读字节数（文件模式展示）。
#[allow(clippy::cast_precision_loss)]
fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::human_bytes;

    #[test]
    fn human_bytes_scales_decimal_units() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(1023), "1023 B");
        assert_eq!(human_bytes(1024), "1.0 KB");
        assert_eq!(human_bytes(1024 * 1024), "1.0 MB");
        assert_eq!(human_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }
}
