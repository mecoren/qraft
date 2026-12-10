//! HTML 编码/解码（M3）：方向 + 转义级别，左右分栏。

use gpui::component::input::{EditorState, InputEvent};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Subscription,
    Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::html_codec::{Mode, decode, encode};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct HtmlCodecView {
    encode_mode: bool,
    level: gpui::Entity<SelectState<SearchableVec<String>>>,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    _subs: Vec<Subscription>,
}

impl HtmlCodecView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let level = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.html_codec.escape_minimal").to_string(),
                    i18n::t(lang, "tools.html_codec.escape_non_ascii").to_string(),
                    i18n::t(lang, "tools.html_codec.escape_all").to_string(),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("html")
                .placeholder(i18n::t(lang, "tools.html_codec.title_input"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("html")
                .placeholder(i18n::t(lang, "tools.html_codec.title_output"))
        });
        // Tauri 版输出随输入 / 方向 / 转义级别实时派生；这里订阅三处变化。
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.html_codec_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let level_sub = cx.subscribe_in(
            &level,
            window,
            |this: &mut ToolView,
             _,
             _: &SelectEvent<SearchableVec<String>>,
             window,
             cx| {
                if let Some(view) = this.html_codec_mut() {
                    view.run(window, cx);
                }
            },
        );
        Self {
            encode_mode: true,
            level,
            input,
            output,
            _subs: vec![input_sub, level_sub],
        }
    }

    fn mode(&self, cx: &gpui::App) -> Mode {
        match self.level.read(cx).selected_index(cx).map_or(0, |index| index.row) {
            1 => Mode::NonAscii,
            2 => Mode::All,
            _ => Mode::Minimal,
        }
    }

    /// 全局 Ctrl+L：清空输入并重新计算（输出随输入清空）。
    pub fn shortcut_clear_input(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.run(window, cx);
    }

    /// 全局 Ctrl+Shift+C：复制当前输出。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    pub fn run(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let input = self.input.read(cx).value().to_string();
        let value = if input.is_empty() {
            String::new()
        } else if self.encode_mode {
            encode(&input, self.mode(cx))
        } else {
            decode(&input)
        };
        self.output
            .update(cx, |state, cx| state.set_value(value, window, cx));
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let direction = TabBar::new("html-direction")
            .small()
            .segmented()
            .selected_index(usize::from(!self.encode_mode))
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.html_codec_mut() {
                    view.encode_mode = *index == 0;
                    view.run(window, cx);
                }
            }))
            .child(Tab::new().label(i18n::t(lang, "tools.html_codec.mode_encode")))
            .child(Tab::new().label(i18n::t(lang, "tools.html_codec.mode_decode")));

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.html_codec.label_convert"),
            None,
            direction.into_any_element(),
            cx,
        )];
        if self.encode_mode {
            rows.push(config::config_row(
                i18n::t(lang, "tools.html_codec.label_escape_level"),
                None,
                Select::new(&self.level)
                    .small()
                    .w(px(148.))
                    .into_any_element(),
                cx,
            ));
        }

        let input_header = config::pane_header(
            i18n::t(lang, "tools.html_codec.title_input").to_string(),
            Vec::new(),
            theme.border,
            theme.popover,
        );
        let input_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(input_header)
            .child(config::code_editor(&self.input, false, 2, cx));

        // 输出随输入实时派生，标题栏只保留复制动作（对齐 Tauri）。
        let actions = vec![config::header_action("html-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.html_codec_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    }
                }))];
        let output_header = config::pane_header(
            i18n::t(lang, "tools.html_codec.title_output").to_string(),
            actions,
            theme.border,
            theme.popover,
        );
        let output_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(output_header)
            .child(config::code_editor(&self.output, true, 2, cx));

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("html-split")
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(input_pane),
            )
            .child(
                gpui::component::resizable_panel()
                    .size(px(half))
                    .child(output_pane),
            );

        div()
            .id("html-codec")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.html_codec.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
