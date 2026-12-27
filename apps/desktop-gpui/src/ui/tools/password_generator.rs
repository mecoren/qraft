//! 密码生成器（M3）：纯本地生成，参数与熵提示对齐 TS 版。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputEvent, InputState, MaskPattern};
use gpui::component::progress::Progress;
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, Disableable, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use qraft_editor_gpui::CodeEditorState as EditorState;
use crate::i18n::{self, Lang};
use crate::logic::password::{PasswordOptions, generate};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

#[allow(clippy::struct_excessive_bools)] // 四个字符集开关 + 排除易混淆
pub struct PasswordGeneratorView {
    length: gpui::Entity<InputState>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<EditorState>,
    lower: bool,
    upper: bool,
    digits: bool,
    symbols: bool,
    exclude_ambiguous: bool,
    error: Option<String>,
    _subs: Vec<Subscription>,
}

impl PasswordGeneratorView {
    pub fn new(_lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let length = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("16")
                .default_value("16")
                .mask_pattern(MaskPattern::Number {
                    separator: None,
                    fraction: None,
                })
                .validate(|text, _| text.chars().all(|ch| ch.is_ascii_digit()))
                .min(4.)
                .max(256.)
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("5")
                .default_value("5")
                .mask_pattern(MaskPattern::Number {
                    separator: None,
                    fraction: None,
                })
                .validate(|text, _| text.chars().all(|ch| ch.is_ascii_digit()))
                .min(1.)
                .max(1000.)
        });
        let output = cx.new(|cx| EditorState::new(window, cx).line_number(true).language("text"));
        // 强度条直接由输入值推导：任何编辑都重绘，熵/强度随输入实时变化。
        let length_sub = cx.subscribe_in(
            &length,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(view) = this.password_mut() else {
                    return;
                };
                clamp_typed_number(&view.length, 256, window, cx);
                cx.notify();
            },
        );
        let count_sub = cx.subscribe_in(
            &count,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(view) = this.password_mut() else {
                    return;
                };
                clamp_typed_number(&view.count, 1000, window, cx);
                cx.notify();
            },
        );
        Self {
            length,
            count,
            output,
            lower: true,
            upper: true,
            digits: true,
            symbols: false,
            exclude_ambiguous: false,
            error: None,
            _subs: vec![length_sub, count_sub],
        }
    }

    fn options(&self, cx: &gpui::App) -> PasswordOptions {
        let length = self
            .length
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(4)
            .clamp(4, 256);
        PasswordOptions {
            length,
            lower: self.lower,
            upper: self.upper,
            digits: self.digits,
            symbols: self.symbols,
            exclude_ambiguous: self.exclude_ambiguous,
        }
    }

    pub fn generate(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let options = self.options(cx);
        let count = self
            .count
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .unwrap_or(1)
            .clamp(1, 1000);
        let mut lines = Vec::with_capacity(count);
        for _ in 0..count {
            match generate(options) {
                Ok(password) => lines.push(password),
                Err(key) => {
                    self.error = Some(i18n::t(i18n::current(), key).to_string());
                    cx.notify();
                    return;
                }
            }
        }
        self.error = None;
        self.output.update(cx, |state, cx| {
            state.set_value(lines.join("\n"), window, cx);
        });
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let options = self.options(cx);
        let entropy = options.entropy();
        let no_type = !(self.lower || self.upper || self.digits || self.symbols);
        let (strength_key, percent) = if entropy >= 128 {
            ("tools.password_generator.strength_very_strong", 100.)
        } else if entropy >= 80 {
            ("tools.password_generator.strength_strong", 80.)
        } else if entropy >= 60 {
            ("tools.password_generator.strength_medium", 60.)
        } else if entropy >= 40 {
            ("tools.password_generator.strength_below_average", 40.)
        } else {
            ("tools.password_generator.strength_weak", 20.)
        };
        let strength = if no_type {
            i18n::t(lang, "tools.password_generator.no_type_selected").to_string()
        } else {
            i18n::t_with(
                lang,
                "tools.password_generator.strength_with_entropy",
                &[
                    ("label", i18n::t(lang, strength_key)),
                    ("entropy", &entropy.to_string()),
                ],
            )
        };

        let mut charsets = div().flex().flex_wrap().items_center().gap_x(px(12.)).gap_y(px(4.));
        for (id, label, checked, set) in [
            ("pwd-lower", "lowercase", self.lower, 0_u8),
            ("pwd-upper", "uppercase", self.upper, 1),
            ("pwd-digits", "digits", self.digits, 2),
            ("pwd-symbols", "symbols", self.symbols, 3),
            (
                "pwd-ambiguous",
                "exclude_ambiguous",
                self.exclude_ambiguous,
                4,
            ),
        ] {
            charsets = charsets.child(labeled_switch(
                id,
                i18n::t(lang, &format!("tools.password_generator.{label}")),
                checked,
                set,
                cx,
            ));
        }

        let rows = vec![
            config::config_row_icon(
                "key-round",
                i18n::t(lang, "tools.password_generator.length"),
                None,
                Input::new(&self.length)
                    .small()
                    .w(px(80.))
                    .text_align(gpui::TextAlign::Right)
                    .into_any_element(),
                cx,
            ),
            config::config_row_icon(
                "type",
                i18n::t(lang, "tools.password_generator.caption_charsets"),
                Some(i18n::t(
                    lang,
                    "tools.password_generator.caption_charsets_hint",
                )),
                charsets.into_any_element(),
                cx,
            ),
            config::config_row_icon(
                "list-ordered",
                i18n::t(lang, "tools.password_generator.caption_count"),
                None,
                Input::new(&self.count)
                    .small()
                    .w(px(80.))
                    .text_align(gpui::TextAlign::Right)
                    .into_any_element(),
                cx,
            ),
        ];

        let strength_strip = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(16.))
            .py(px(10.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.password_generator.strength_title")),
            )
            .child(
                Progress::new("pwd-strength")
                    .value(if no_type { 0. } else { percent })
                    .w(px(160.))
                    .h(px(6.))
                    .color(theme.primary),
            )
            .child(div().text_size(gpui::rems(12.0 / 15.0)).child(strength))
            .child(div().flex_1())
            .child(
                Button::new("pwd-generate")
                    .small()
                    .primary()
                    .icon(icon("refresh-cw", theme.foreground))
                    .label(i18n::t(lang, "tools.password_generator.generate"))
                    .disabled(no_type)
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.password_mut() {
                            view.generate(window, cx);
                        }
                    })),
            );

        let copy_action = config::header_action(
            "pwd-copy",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.password_mut() {
                    let value = view.output.read(cx).value().to_string();
                    if !value.is_empty() {
                        crate::ui::toast_bus::copy(value, cx);
                    }
                }
            }),
        );

        let output_text = self.output.read(cx).value();
        let cursor = self.output.read(cx).cursor_position();
        let (output_chars, output_crlf) = config::text_metrics(&output_text);
        let body = self.error.as_ref().map_or_else(
            || {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::editor(&self.output, true))
                    .into_any_element()
            },
            |error| config::error_banner(error, cx),
        );
        let output_pane = config::editor_pane(
            i18n::t(lang, "tools.password_generator.output_title").to_string(),
            vec![copy_action],
            body,
            config::editor_status_metrics(
                output_chars,
                cursor.line + 1,
                cursor.character + 1,
                2,
                if output_crlf { "CRLF" } else { "LF" },
                cx,
            ),
            cx,
        );

        div()
            .id("password-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.password_generator.section_hint"),
                rows,
                cx,
            ))
            .child(strength_strip)
            .child(div().flex_1().min_h_0().child(output_pane))
            .into_any_element()
    }
}

/// 输入框内容收敛：去掉非数字字符，并把超上限的值压回 `max`。
///
/// 低于下限的中间态（如长度下限 4 时键盘输入的 `2`）先保留，交给失焦钳制
/// 与生成时兜底——边输入边抬到下限会让 `25` 这类合法值无法逐字符键入。
fn clamp_typed_number(
    state: &gpui::Entity<InputState>,
    max: usize,
    window: &mut Window,
    cx: &mut Context<ToolView>,
) {
    let raw = state.read(cx).value().to_string();
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    let next = if digits.is_empty() {
        String::new()
    } else {
        match digits.parse::<usize>() {
            Ok(value) if value > max => max.to_string(),
            Ok(_) => digits,
            Err(_) => max.to_string(),
        }
    };
    if next != raw {
        state.update(cx, |state, cx| state.set_value(next, window, cx));
    }
}

/// 配置行里的「开关 + 文字」组（对齐 Tauri `label` 包裹 Switch 的写法）。
fn labeled_switch(
    id: &'static str,
    label: &'static str,
    checked: bool,
    which: u8,
    cx: &Context<ToolView>,
) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child(Switch::new(id).checked(checked).on_click(cx.listener(
            move |this: &mut ToolView, next: &bool, _, cx| {
                if let Some(view) = this.password_mut() {
                    match which {
                        0 => view.lower = *next,
                        1 => view.upper = *next,
                        2 => view.digits = *next,
                        3 => view.symbols = *next,
                        _ => view.exclude_ambiguous = *next,
                    }
                }
                cx.notify();
            },
        )))
        .child(div().text_size(gpui::rems(12.0 / 15.0)).child(label))
        .into_any_element()
}

/// 14px 主题色图标（动作按钮前缀）。
fn icon(name: &'static str, color: gpui::Hsla) -> gpui::component::Icon {
    gpui::component::Icon::empty()
        .path(crate::ui::icon_path(name))
        .size(px(14.))
        .text_color(color)
}
