//! `NanoID` 生成器（M3）：拒绝采样算法与 TS 版同语义。

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::logic::nanoid::{DEFAULT_ALPHABET, DEFAULT_SIZE, generate, validate_alphabet};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct NanoidGeneratorView {
    alphabet: gpui::Entity<InputState>,
    size: gpui::Entity<InputState>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<CodeEditorState>,
    subscriptions: Vec<Subscription>,
}

impl NanoidGeneratorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let alphabet = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(DEFAULT_ALPHABET)
                .default_value(DEFAULT_ALPHABET)
        });
        let size = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("21")
                .default_value("21")
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("5")
                .default_value("5")
        });
        let output = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.nanoid_generator.section_hint"))
        });
        let mut view = Self {
            alphabet,
            size,
            count,
            output,
            subscriptions: Vec::new(),
        };
        // 三个输入任一变化都重渲染：参数摘要、合法性提示与生成按钮禁用态随动。
        let alphabet_sub = cx.subscribe(&view.alphabet, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) && this.nanoid_mut().is_some() {
                cx.notify();
            }
        });
        let size_sub = cx.subscribe(&view.size, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) && this.nanoid_mut().is_some() {
                cx.notify();
            }
        });
        let count_sub = cx.subscribe(&view.count, |this: &mut ToolView, _, event, cx| {
            if matches!(event, InputEvent::Change) && this.nanoid_mut().is_some() {
                cx.notify();
            }
        });
        view.subscriptions = vec![alphabet_sub, size_sub, count_sub];
        view.generate(window, cx);
        view
    }

    fn alphabet_value(&self, cx: &gpui::App) -> String {
        self.alphabet.read(cx).value().to_string()
    }

    /// 解析后的生成长度（与生成时的钳制口径一致）。
    fn parsed_size(&self, cx: &gpui::App) -> usize {
        self.size
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(DEFAULT_SIZE)
            .clamp(1, 256)
    }

    /// 解析后的生成数量（与生成时的钳制口径一致）。
    fn parsed_count(&self, cx: &gpui::App) -> usize {
        self.count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(5)
            .clamp(1, 500)
    }

    /// 全局 Ctrl+Enter：重新生成。
    pub fn shortcut_execute(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.generate(window, cx);
    }

    /// 全局 Ctrl+L：清空结果。
    pub fn shortcut_clear_input(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.output            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    /// 全局 Ctrl+Shift+C：复制结果。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 测试用：当前结果文本（快捷键清空断言）。
    #[cfg(test)]
    pub fn test_output(&self, cx: &gpui::App) -> String {
        self.output.read(cx).value().to_string()
    }

    pub fn generate(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let alphabet = self.alphabet_value(cx);
        if !validate_alphabet(&alphabet) {
            // 生成按钮已禁用；这里兜底清空旧结果，让错误条成为唯一可见反馈。
            self.output.update(cx, |state, cx| {
                state.set_value("", window, cx);
            });
            cx.notify();
            return;
        }
        let size = self.parsed_size(cx);
        let count = self.parsed_count(cx);
        let lines: Vec<String> = (0..count).map(|_| generate(size, &alphabet)).collect();
        self.output.update(cx, |state, cx| {
            state.set_value(lines.join("\n"), window, cx);
        });
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let alphabet = self.alphabet_value(cx);
        let valid = validate_alphabet(&alphabet);
        let alphabet_hint = if valid {
            i18n::t(lang, "tools.nanoid_generator.alphabet_hint")
        } else {
            i18n::t(lang, "tools.nanoid_generator.alphabet_invalid")
        };

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.nanoid_generator.count"),
                Some(i18n::t(lang, "tools.nanoid_generator.count_hint")),
                Input::new(&self.count)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.nanoid_generator.size"),
                Some(i18n::t(lang, "tools.nanoid_generator.size_hint")),
                Input::new(&self.size).small().w(px(96.)).into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.nanoid_generator.alphabet"),
                Some(alphabet_hint),
                div()
                    .w_full()
                    .child(Input::new(&self.alphabet).small().w_full())
                    .into_any_element(),
                cx,
            ),
        ];

        // 左：参数摘要（长度 / 字母表 / 数量三行）+ 字母表校验；右：生成结果。
        let summary = |label: &'static str, value: String, mono: bool| {
            let mut value_el = div()
                .text_size(gpui::rems(1.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.foreground)
                .child(value);
            if mono {
                value_el = value_el.font_family(theme.mono_font_family.clone());
            }
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(label),
                )
                .child(value_el)
                .into_any_element()
        };
        let size_text = {
            let raw = self.size.read(cx).value().trim().to_string();
            if raw.is_empty() { "-".to_string() } else { raw }
        };
        let alphabet_text = if alphabet.is_empty() {
            "-".to_string()
        } else {
            alphabet
        };
        let count_text = self.parsed_count(cx).to_string();
        let mut params_body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(12.))
            .p(px(16.))
            .child(summary(
                i18n::t(lang, "tools.nanoid_generator.size"),
                size_text,
                false,
            ))
            .child(summary(
                i18n::t(lang, "tools.nanoid_generator.alphabet"),
                alphabet_text,
                true,
            ))
            .child(summary(
                i18n::t(lang, "tools.nanoid_generator.count"),
                count_text,
                false,
            ));
        if !valid {
            params_body = params_body.child(config::error_banner(
                i18n::t(lang, "tools.nanoid_generator.alphabet_invalid"),
                cx,
            ));
        }
        let generate = config::header_action_disabled(
            "nanoid-generate",
            i18n::t(lang, "tools.nanoid_generator.generate"),
            Some("play"),
            !valid,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.nanoid_mut() {
                    view.generate(window, cx);
                }
            }),
        );
        let left_pane = config::text_pane(
            i18n::t(lang, "tools.nanoid_generator.params_title").to_string(),
            vec![generate],
            params_body.into_any_element(),
            cx,
        );

        let actions = vec![config::header_action(
            "nanoid-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.nanoid_mut() {
                    let value = view.output.read(cx).value().to_string();
                    if !value.is_empty() {
                        crate::ui::toast_bus::copy(value, cx);
                    }
                }
            }),
        )];
        let right_body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(config::text_editor(&self.output, true, 2, cx));
        let right_pane = config::text_pane(
            i18n::t(lang, "tools.nanoid_generator.output_title").to_string(),
            actions,
            right_body.into_any_element(),
            cx,
        );

        let split = config::split_half(
            "nanoid-split",
            crate::ui::tools::config::viewport_size(window).0,
            left_pane,
            right_pane,
            cx,
        );

        div()
            .id("nanoid-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.nanoid_generator.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
