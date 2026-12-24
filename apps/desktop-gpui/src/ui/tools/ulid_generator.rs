//! ULID 生成器（M3）：48bit 时间戳 + 80bit 随机，Crockford Base32。

use gpui::component::input::{Input, InputState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::logic::ulid::generate;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct UlidGeneratorView {
    count: gpui::Entity<InputState>,
    output: gpui::Entity<CodeEditorState>,
}

impl UlidGeneratorView {
    pub fn new(_lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("5")
                .default_value("5")
        });
        // Tauri 版结果编辑器不带占位文案（标题固定为 ULID）。
        let output = cx.new(|cx| CodeEditorState::new(window, cx).line_number(false).language("text"));
        Self { count, output }
    }

    /// 全局 Ctrl+Enter：重新生成。
    pub fn shortcut_execute(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.generate(window, cx);
    }

    /// 全局 Ctrl+L：清空结果。
    pub fn shortcut_clear_input(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    /// 全局 Ctrl+Shift+C：复制结果。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    pub fn generate(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let count = self
            .count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(5)
            .clamp(1, 100);
        let lines: Vec<String> = (0..count).map(|_| generate()).collect();
        self.output.update(cx, |state, cx| {
            state.set_value(lines.join("\n"), window, cx);
        });
        cx.notify();
    }

    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![config::config_row_icon(
            "fingerprint-pattern",
            i18n::t(lang, "tools.ulid_generator.count"),
            Some(i18n::t(lang, "tools.ulid_generator.count_hint")),
            Input::new(&self.count)
                .small()
                .w(px(96.))
                .into_any_element(),
            cx,
        )];

        let output_text = self.output.read(cx).value().to_string();
        let mut actions = vec![config::header_action_disabled(
            "ulid-generate",
            i18n::t(lang, "tools.ulid_generator.generate"),
            Some("play"),
            false,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.ulid_mut() {
                    view.generate(window, cx);
                }
            }),
        )];
        if !output_text.is_empty() {
            actions.push(config::header_action(
                "ulid-copy",
                i18n::t(lang, "chrome.copy"),
                Some("copy"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.ulid_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    }
                }),
            ));
        }
        let header = config::pane_header("ULID".to_string(), actions, theme.border, theme.popover);

        div()
            .id("ulid-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.ulid_generator.section_hint"),
                rows,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(config::text_editor(&self.output, true, 2, cx)),
                    ),
            )
            .into_any_element()
    }
}
