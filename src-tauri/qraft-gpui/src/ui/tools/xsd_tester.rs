//! XML/XSD 测试器（GPUI 视图）：`xsd-schema` 真实 XSD 校验。
//!
//! 与 Tauri 版一致：两侧输入任一变化后 400ms 防抖自动校验，无显式
//! 「校验」按钮（`Ctrl+Enter` 仅作为立即执行快捷键）。结论区区分
//! 空闲 / 校验中 / XML 语法错误 / XSD 语法错误 / 通过 / 校验失败，
//! 校验失败逐条列出消息与可提取的 `L{n}` 行号。

use std::time::Duration;

use gpui::component::ActiveTheme;
use gpui::component::input::{Editor, EditorState, InputEvent};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement as _, Styled, Subscription, Task, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::xsd::{self, Issue, ValidateOutcome};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 自动校验防抖（与 Tauri 一致）。
const VALIDATE_DEBOUNCE_MS: u64 = 400;

/// 单侧输入上限：2 MB；超限直接提示，不进入校验。
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;

/// 结论区状态（`Running` 由视图维护，其余对应逻辑层结果）。
enum Verdict {
    Idle,
    Running,
    XmlInvalid(Issue),
    XsdInvalid(Issue),
    Valid,
    Invalid(Vec<Issue>),
    TooLarge(&'static str),
}

pub struct XsdTesterView {
    xsd: gpui::Entity<EditorState>,
    xml: gpui::Entity<EditorState>,
    verdict: Verdict,
    debounce: Option<Task<()>>,
    task: Option<Task<()>>,
    run_seq: u64,
    window_handle: AnyWindowHandle,
    _subs: Vec<Subscription>,
}

impl XsdTesterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let xsd = cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .line_number(true)
                .language("xml")
                .placeholder(i18n::t(lang, "tools.xml_xsd_tester.idle_hint"));
            match std::env::var("QRAFT_GPUI_XSD_SAMPLE") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let xml = cx.new(|cx| {
            let state = EditorState::new(window, cx)
                .line_number(true)
                .language("xml")
                .placeholder(i18n::t(lang, "tools.xml_xsd_tester.structure_ok"));
            match std::env::var("QRAFT_GPUI_XML_SAMPLE") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let xsd_sub = Self::subscribe_editor(cx, &xsd);
        let xml_sub = Self::subscribe_editor(cx, &xml);
        let mut view = Self {
            xsd,
            xml,
            verdict: Verdict::Idle,
            debounce: None,
            task: None,
            run_seq: 0,
            window_handle: window.window_handle(),
            _subs: vec![xsd_sub, xml_sub],
        };
        // 预填样本（截图钩子 / handoff）不经过 Change 事件，构造后补一次校验。
        if !view.xml.read(cx).value().trim().is_empty()
            || !view.xsd.read(cx).value().trim().is_empty()
        {
            view.schedule_validate(cx);
        }
        view
    }

    /// 订阅输入变化：`Change` 走 400ms 防抖，`Ctrl+Enter` 立即校验。
    fn subscribe_editor(
        cx: &mut Context<ToolView>,
        editor: &gpui::Entity<EditorState>,
    ) -> Subscription {
        cx.subscribe(editor, |this: &mut ToolView, _, event: &InputEvent, cx| {
            if let Some(view) = this.xsd_mut() {
                match event {
                    InputEvent::Change => view.schedule_validate(cx),
                    InputEvent::PressEnter {
                        secondary: true, ..
                    } => view.validate_now(cx),
                    _ => {}
                }
            }
        })
    }

    /// 400ms 防抖；新事件取消上一拍，只校验最后一次输入状态。
    fn schedule_validate(&mut self, cx: &Context<ToolView>) {
        self.run_seq = self.run_seq.wrapping_add(1);
        let seq = self.run_seq;
        let handle = self.window_handle;
        self.debounce.take();
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(VALIDATE_DEBOUNCE_MS))
                .await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.xsd_mut()
                        && view.run_seq == seq
                    {
                        view.start_validation(window, cx);
                    }
                });
            });
        }));
    }

    /// `Ctrl+Enter` 立即校验：取消尚未触发的防抖任务。
    fn validate_now(&mut self, cx: &Context<ToolView>) {
        self.debounce.take();
        let handle = self.window_handle;
        cx.spawn(async move |this, cx| {
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |this: &mut ToolView, cx| {
                    if let Some(view) = this.xsd_mut() {
                        view.start_validation(window, cx);
                    }
                });
            });
        })
        .detach();
    }

    /// 启动一次后台校验；输入超限 / 为空时直接给出结论。
    fn start_validation(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        // 先让在途结果失效，避免旧结论覆盖本轮提示。
        self.run_seq = self.run_seq.wrapping_add(1);
        let seq = self.run_seq;
        self.task.take();

        let xsd_text = self.xsd.read(cx).value().to_string();
        let xml_text = self.xml.read(cx).value().to_string();

        if xsd_text.len() > MAX_INPUT_BYTES {
            self.verdict = Verdict::TooLarge("XSD");
            cx.notify();
            return;
        }
        if xml_text.len() > MAX_INPUT_BYTES {
            self.verdict = Verdict::TooLarge("XML");
            cx.notify();
            return;
        }
        if xsd_text.trim().is_empty() && xml_text.trim().is_empty() {
            self.verdict = Verdict::Idle;
            cx.notify();
            return;
        }

        self.verdict = Verdict::Running;
        cx.notify();

        let executor = cx.background_executor().clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let outcome = executor
                .spawn(async move { xsd::validate(&xsd_text, &xml_text) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.xsd_mut() else {
                    return;
                };
                if view.run_seq != seq {
                    return;
                }
                view.task = None;
                view.verdict = match outcome {
                    ValidateOutcome::Idle => Verdict::Idle,
                    ValidateOutcome::XmlInvalid(issue) => Verdict::XmlInvalid(issue),
                    ValidateOutcome::XsdInvalid(issue) => Verdict::XsdInvalid(issue),
                    ValidateOutcome::Valid => Verdict::Valid,
                    ValidateOutcome::Invalid(issues) => Verdict::Invalid(issues),
                };
                cx.notify();
            });
        }));
    }

    fn line_chip(line: usize, cx: &App) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex_shrink_0()
            .rounded(px(3.))
            .bg(theme.danger.opacity(0.15))
            .px(px(5.))
            .py(px(1.))
            .text_size(px(11.))
            .text_color(theme.danger)
            .child(format!("L{line}"))
            .into_any_element()
    }

    fn issue_row(issue: &Issue, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let mut row = div().flex().items_start().gap(px(6.)).py(px(1.));
        if let Some(line) = issue.line {
            row = row.child(Self::line_chip(line, cx));
        }
        row.child(
            div()
                .min_w_0()
                .flex_1()
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(issue.message.clone()),
        )
        .into_any_element()
    }

    fn syntax_error(prefix: &str, issue: &Issue, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let mut row = div().flex().items_start().gap(px(6.));
        if let Some(line) = issue.line {
            row = row.child(Self::line_chip(line, cx));
        }
        row.child(
            div()
                .min_w_0()
                .flex_1()
                .text_size(px(12.))
                .text_color(theme.danger)
                .child(format!("{prefix} {}", issue.message)),
        )
        .into_any_element()
    }

    fn verdict_view(&self, lang: Lang, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let content = match &self.verdict {
            Verdict::Idle => div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.xml_xsd_tester.idle_hint").to_string())
                .into_any_element(),
            Verdict::Running => div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.xml_xsd_tester.validating").to_string())
                .into_any_element(),
            Verdict::XmlInvalid(issue) => {
                Self::syntax_error(i18n::t(lang, "tools.xml_xsd_tester.xml_invalid"), issue, cx)
            }
            Verdict::XsdInvalid(issue) => {
                Self::syntax_error(i18n::t(lang, "tools.xml_xsd_tester.xsd_invalid"), issue, cx)
            }
            Verdict::Valid => div()
                .text_size(px(12.))
                .text_color(theme.success)
                .child(i18n::t(lang, "tools.xml_xsd_tester.structure_ok").to_string())
                .into_any_element(),
            Verdict::Invalid(issues) => {
                let mut list = div().flex().flex_col().gap(px(2.)).child(
                    div()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.danger)
                        .child(i18n::t(lang, "tools.xml_xsd_tester.validation_failed").to_string()),
                );
                for issue in issues {
                    list = list.child(Self::issue_row(issue, cx));
                }
                list.into_any_element()
            }
            Verdict::TooLarge(side) => div()
                .text_size(px(12.))
                .text_color(theme.danger)
                .child(i18n::t_with(
                    lang,
                    "tools.xml_xsd_tester.input_too_large",
                    &[("side", *side)],
                ))
                .into_any_element(),
        };

        div()
            .id("xsd-verdict-scroll")
            .flex_shrink_0()
            .w_full()
            .max_h(px(160.))
            .overflow_y_scroll()
            .border_b_1()
            .border_color(theme.border)
            .px(px(12.))
            .py(px(8.))
            .child(content)
            .into_any_element()
    }

    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let pane = |title: String, state: &gpui::Entity<EditorState>| {
            div()
                .flex()
                .flex_col()
                .h_full()
                .w_full()
                .min_h_0()
                .child(config::pane_header(
                    title,
                    Vec::new(),
                    theme.border,
                    theme.popover,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(Editor::new(state).h_full().w_full()),
                )
        };

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("xsd-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(pane("XSD".to_string(), &self.xsd)),
            )
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(pane("XML".to_string(), &self.xml)),
            );

        div()
            .id("xml-xsd-tester")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(self.verdict_view(lang, cx))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
