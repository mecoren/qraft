//! 哈希计算器：文本即时哈希 + 文件流式哈希（进度 / 取消），调用
//! `qraft-core` 的 `hash_calculator`。行为对齐 Tauri `HashCalculator.tsx`：
//! 文本模式在工具栏「计算」；文件模式选文件即走流式读取，GB 级文件内存恒定。

use std::path::PathBuf;

use gpui::component::input::{InputEvent};
use gpui::component::progress::Progress;
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AnyElement, AnyWindowHandle, AppContext as _, Context, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, Subscription, Task, TestSupportExt, Window,
    div, px,
};
use qraft_core::{StreamEvent, ToolError, ToolInput};

use qraft_editor_gpui::CodeEditorState;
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
    input: gpui::Entity<CodeEditorState>,
    output: gpui::Entity<CodeEditorState>,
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
    /// 文本 / 文件两通道各自的结果元信息（输入字节数、耗时），供输出标题栏徽标。
    text_meta: Option<(usize, u64)>,
    file_meta: Option<(usize, u64)>,
    window_handle: AnyWindowHandle,
    subscriptions: Vec<Subscription>,
}

impl HashCalculatorView {
    /// 跨工具 handoff：写入待哈希文本并切到文本模式。
    pub fn set_handoff_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.mode = HashMode::Text;
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.text_meta = None;
        self.error = None;
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let window_handle = window.window_handle();
        let algorithm = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["MD5", "SHA-1", "SHA-256", "SHA-512", "BLAKE3"]),
                Some(IndexPath::default().row(2)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.hash_calculator.input_placeholder"))
        });
        let output = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.hash_calculator.output_placeholder"))
        });
        let mut view = Self {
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
            text_meta: None,
            file_meta: None,
            window_handle,
            subscriptions: Vec::new(),
        };

        // 文件已加载时换算法立即按新口径重算（Tauri 的 handleAlgorithmChange）；
        // 文本模式仍由左栏「计算」按钮显式触发。
        let algorithm_sub = cx.subscribe(
            &view.algorithm,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                let Some(view) = this.hash_mut() else {
                    return;
                };
                if view.mode != HashMode::File || view.loading {
                    return;
                }
                let Some(path) = view.file_path.clone() else {
                    return;
                };
                let handle = view.window_handle;
                // 订阅回调不提供 Window，用窗口句柄异步补一轮文件哈希。
                cx.spawn(async move |this, cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = this.update(cx, |this: &mut ToolView, cx| {
                            if let Some(view) = this.hash_mut() {
                                view.start_file_hash(path, window, cx);
                            }
                        });
                    });
                })
                .detach();
            },
        );
        view.subscriptions.push(algorithm_sub);
        // 输入变化只影响「计算」按钮的禁用态（空文本禁用），重渲染即可。
        let input_sub = cx.subscribe(&view.input, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) && this.hash_mut().is_some() {
                cx.notify();
            }
        });
        view.subscriptions.push(input_sub);
        view
    }

    fn algorithm(&self, cx: &Context<ToolView>) -> String {
        // 下拉展示大小写对齐 Tauri 的算法标签，回传后端时映射到小写 id。
        match self
            .algorithm
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("SHA-256")
        {
            "MD5" => "md5",
            "SHA-1" => "sha1",
            "SHA-512" => "sha512",
            "BLAKE3" => "blake3",
            _ => "sha256",
        }
        .to_string()
    }

    /// 全局 Ctrl+Enter：按当前模式计算（文本或已选文件）。
    pub fn shortcut_execute(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        match self.mode {
            HashMode::Text => self.compute_text(window, cx),
            HashMode::File => {
                if let Some(path) = self.file_path.clone() {
                    self.start_file_hash(path, window, cx);
                }
            }
        }
    }

    /// 全局 Ctrl+L：清空输入、文件选择与结果。
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.cancel_file_hash(cx);
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.file_path = None;
        self.file_size = 0;
        self.file_processed = 0;
        self.file_total = 0;
        self.file_percent = 0;
        self.error = None;
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制十六进制结果。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 文本模式：把输入文本交给后端计算哈希。
    pub fn compute_text(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        if text.is_empty() {
            // 空输入不是错误：清空结果并回到空态（Tauri 侧按钮同时禁用）。
            self.output
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.text_meta = None;
            self.error = None;
            cx.notify();
            return;
        }
        let algorithm = self.algorithm(cx);
        let Some(service) = ToolService::global() else {
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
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
                    Ok(result) => {
                        view.text_meta = result
                            .meta
                            .as_ref()
                            .map(|meta| (meta.input_bytes, meta.duration_ms));
                        output.update(cx, |state, cx| {
                            state.set_value(result.text, window, cx);
                        });
                    }
                    Err(error) => {
                        view.text_meta = None;
                        view.error = Some(error.to_string());
                    }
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
    #[allow(clippy::too_many_lines)]
    fn start_file_hash(&mut self, path: PathBuf, window: &Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let Ok(metadata) = std::fs::metadata(&path) else {
            self.error = Some(i18n::t_with(
                i18n::current(),
                "tools.common.read_file_meta_failed",
                &[("message", &path.display().to_string())],
            ));
            cx.notify();
            return;
        };
        let algorithm = self.algorithm(cx);
        let Some(service) = ToolService::global() else {
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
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
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.stream_channel_missing").to_string(),
            );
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
        self.file_meta = None;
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
                            let input_bytes = result.meta.as_ref().map_or_else(
                                || usize::try_from(view.file_total).unwrap_or(usize::MAX),
                                |meta| meta.input_bytes,
                            );
                            // 文件通道耗时恒为 0（与 Tauri 的文件哈希徽标一致）。
                            view.file_meta = Some((input_bytes, 0));
                            output.update(cx, |state, cx| {
                                state.set_value(result.text, window, cx);
                            });
                        }
                        Ok(StreamEvent::Error { error }) | Err(error) => {
                            view.loading = false;
                            view.session = None;
                            view.task = None;
                            view.file_meta = None;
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
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.hash_mut() {
                    let next = if *index == 0 {
                        HashMode::Text
                    } else {
                        HashMode::File
                    };
                    if view.mode != next {
                        view.mode = next;
                        view.output
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        view.error = None;
                    }
                }
                cx.notify();
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.hash_calculator.mode_text")))
            .child(Tab::new().label(i18n::t(lang, "tools.hash_calculator.mode_file")));

        let rows = vec![
            config::config_row_icon(
                "shield-check",
                i18n::t(lang, "tools.hash_calculator.algorithm"),
                Some(i18n::t(lang, "tools.hash_calculator.algorithm_hint")),
                Select::new(&self.algorithm)
                    .small()
                    .w(px(128.))
                    .into_any_element(),
                cx,
            ),
            config::config_row_icon(
                "shield-check",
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

        // 「计算」在左栏输入面板标题栏（Tauri 的 CodeEditor actions），
        // 输出标题栏只放元信息徽标与复制 / 发送动作。
        let mut actions = Vec::new();
        let meta = if self.mode == HashMode::Text {
            self.text_meta
        } else {
            self.file_meta
        };
        if let Some((bytes, ms)) = meta {
            actions.push(meta_badge(lang, bytes, ms, cx));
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
                        crate::ui::toast_bus::copy(value, cx);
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

        let split = config::split_half(
            "hash-split",
            config::viewport_size(window).0,
            left_pane.into_any_element(),
            output_pane.into_any_element(),
            cx,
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
        let compute = config::header_action_disabled(
            "hash-run",
            if self.loading {
                i18n::t(lang, "tools.hash_calculator.computing")
            } else {
                i18n::t(lang, "tools.hash_calculator.compute")
            },
            Some("play"),
            self.loading || self.input.read(cx).value().is_empty(),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.hash_mut() {
                    view.compute_text(window, cx);
                }
            }),
        );
        div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(config::pane_header(
                i18n::t(lang, "tools.hash_calculator.input_title").to_string(),
                vec![compute],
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
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(muted)
                        .text_center()
                        .child(path.display().to_string()),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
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
                                .text_size(gpui::rems(12.0 / 15.0))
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
                .text_size(gpui::rems(12.0 / 15.0))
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
                    .drag_over::<gpui::ExternalPaths>(|style, _, _, cx| {
                        style.bg(cx.theme().accent)
                    })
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

/// 输出标题栏徽标：输入字节数 + 耗时（对齐 Tauri 的 `bytes_unit` 文案）。
fn meta_badge(lang: Lang, bytes: usize, ms: u64, cx: &gpui::App) -> AnyElement {
    let theme = cx.theme();
    let bytes_text = bytes.to_string();
    let ms_text = ms.to_string();
    div()
        .flex_shrink_0()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(i18n::t_with(
            lang,
            "tools.hash_calculator.bytes_unit",
            &[("count", &bytes_text), ("ms", &ms_text)],
        ))
        .into_any_element()
}

/// 人类可读字节数（文件模式展示，与 Tauri `formatBytes` 同口径）。
fn human_bytes(bytes: u64) -> String {
    crate::logic::units::human_bytes(bytes)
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
