//! JSON ↔ CSV 转换（M3）：方向、分隔符、表头/推断/深展平。
//!
//! 行为对齐 Tauri `JsonCsvConverter.tsx`：输入、方向与选项变化即时重算，
//! 输入始终为纯文本编辑器；转换错误写入输出编辑器（与 Tauri 一致）。

use gpui::component::input::{EditorState, InputEvent};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{IndexPath, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled,
    Subscription, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::logic::json_csv::{Delimiter, convert_csv_to_json, convert_json_to_csv};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

#[allow(clippy::struct_excessive_bools)]
pub struct JsonCsvView {
    json_to_csv: bool,
    delimiter: gpui::Entity<SelectState<SearchableVec<String>>>,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    header: bool,
    infer: bool,
    deep: bool,
    subs: Vec<Subscription>,
}

impl JsonCsvView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let delimiter = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    i18n::t(lang, "tools.json_csv_converter.delimiter_comma").to_string(),
                    i18n::t(lang, "tools.json_csv_converter.delimiter_semicolon").to_string(),
                    i18n::t(lang, "tools.json_csv_converter.delimiter_tab").to_string(),
                    i18n::t(lang, "tools.json_csv_converter.delimiter_pipe").to_string(),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        // 输入恒为纯文本（Tauri input 的 language 固定 plaintext）。
        let input = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("text")
                .placeholder(i18n::t(lang, "tools.json_csv_converter.json_input"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("text")
                .placeholder(i18n::t(lang, "tools.json_csv_converter.output_title"))
        });

        let mut view = Self {
            json_to_csv: true,
            delimiter,
            input,
            output,
            header: true,
            infer: false,
            deep: false,
            subs: Vec::new(),
        };
        let input_sub = cx.subscribe_in(
            &view.input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.json_csv_mut()
                {
                    view.run(window, cx);
                }
            },
        );
        let delimiter_sub = cx.subscribe_in(
            &view.delimiter,
            window,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<String>>, window, cx| {
                if let Some(view) = this.json_csv_mut() {
                    view.run(window, cx);
                }
            },
        );
        view.subs = vec![input_sub, delimiter_sub];
        view
    }

    fn delimiter(&self, cx: &gpui::App) -> Delimiter {
        let id = match self.delimiter.read(cx).selected_index(cx).map(|index| index.row) {
            Some(1) => "semicolon",
            Some(2) => "tab",
            Some(3) => "pipe",
            _ => "comma",
        };
        Delimiter::parse(id)
    }

    /// 全局 Ctrl+L：清空输入并重算（输出随输入清空）。
    pub fn shortcut_clear_input(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.clear_input(window, cx);
    }

    /// 全局 Ctrl+Shift+C：复制当前输出。
    pub fn shortcut_copy_output(&self, cx: &Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        }
    }

    pub fn run(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        let delimiter = self.delimiter(cx);
        let result = if self.json_to_csv {
            convert_json_to_csv(&text, delimiter, self.deep)
        } else {
            convert_csv_to_json(&text, delimiter, self.header, self.infer)
        };
        // 错误与 Tauri 一致地叠在输出编辑器里，不替换整个输出面板。
        let value = match result {
            Ok(value) => value,
            Err(message) => i18n::t_with(
                i18n::current(),
                "tools.json_csv_converter.convert_failed",
                &[("message", &message)],
            ),
        };
        self.output
            .update(cx, |state, cx| state.set_value(value, window, cx));
        cx.notify();
    }

    /// 清空输入；输入订阅会立即按空输入重算（输出同步清空）。
    fn clear_input(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.input
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.run(window, cx);
    }

    /// 结果落盘：JSON→CSV 存 `.csv`，CSV→JSON 存 `.json`（与 Tauri 下载按钮一致）。
    fn download(&self, cx: &gpui::App) {
        let text = self.output.read(cx).value().to_string();
        if text.is_empty() {
            return;
        }
        let (name, filter, ext) = if self.json_to_csv {
            ("data.csv", "CSV", "csv")
        } else {
            ("data.json", "JSON", "json")
        };
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(name)
            .add_filter(filter, &[ext])
            .save_file()
        else {
            return;
        };
        let _ = std::fs::write(path, text);
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let direction = TabBar::new("json-csv-direction")
            .small()
            .segmented()
            .selected_index(usize::from(!self.json_to_csv))
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.json_csv_mut() {
                    view.json_to_csv = *index == 0;
                    // 编辑器占位符与输出高亮跟随方向；输入恒为纯文本。
                    let (input_placeholder, output_language) = if view.json_to_csv {
                        (
                            i18n::t(i18n::current(), "tools.json_csv_converter.json_input"),
                            "text",
                        )
                    } else {
                        (
                            i18n::t(i18n::current(), "tools.json_csv_converter.csv_input"),
                            "json",
                        )
                    };
                    view.input.update(cx, |state, cx| {
                        state.set_placeholder(input_placeholder, window, cx);
                    });
                    view.output
                        .update(cx, |state, cx| state.set_highlighter(output_language, cx));
                    // 方向切换立即按新语义重算，避免输出停留在上一方向。
                    view.run(window, cx);
                }
                cx.notify();
            }))
            .child(Tab::new().label("JSON → CSV"))
            .child(Tab::new().label("CSV → JSON"));

        let mut rows = vec![
            config::config_row(
                i18n::t(lang, "tools.json_csv_converter.direction"),
                None,
                direction.into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.json_csv_converter.delimiter"),
                None,
                Select::new(&self.delimiter)
                    .small()
                    .w(px(140.))
                    .into_any_element(),
                cx,
            ),
        ];
        if self.json_to_csv {
            rows.push(config::config_row(
                i18n::t(lang, "tools.json_csv_converter.caption_flatten"),
                None,
                Switch::new("jcsv-deep")
                    .checked(self.deep)
                    .label(i18n::t(lang, "tools.json_csv_converter.deep_flatten"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.json_csv_mut() {
                            view.deep = *checked;
                            view.run(window, cx);
                        }
                    }))
                    .into_any_element(),
                cx,
            ));
        } else {
            rows.push(config::config_row(
                i18n::t(lang, "tools.json_csv_converter.caption_header"),
                None,
                Switch::new("jcsv-header")
                    .checked(self.header)
                    .label(i18n::t(lang, "tools.json_csv_converter.first_row_header"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.json_csv_mut() {
                            view.header = *checked;
                            view.run(window, cx);
                        }
                    }))
                    .into_any_element(),
                cx,
            ));
            rows.push(config::config_row(
                i18n::t(lang, "tools.json_csv_converter.caption_inference"),
                None,
                Switch::new("jcsv-infer")
                    .checked(self.infer)
                    .label(i18n::t(lang, "tools.json_csv_converter.type_inference"))
                    .on_click(cx.listener(|this: &mut ToolView, checked, window, cx| {
                        if let Some(view) = this.json_csv_mut() {
                            view.infer = *checked;
                            view.run(window, cx);
                        }
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        let input_title = if self.json_to_csv {
            i18n::t(lang, "tools.json_csv_converter.json_input")
        } else {
            i18n::t(lang, "tools.json_csv_converter.csv_input")
        };
        let input_actions = vec![config::header_action(
            "jcsv-clear",
            i18n::t(lang, "chrome.code_editor.clear"),
            Some("x"),
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.json_csv_mut() {
                    view.clear_input(window, cx);
                }
            }),
        )];
        let input_pane = config::text_pane(
            input_title.to_string(),
            input_actions,
            config::code_editor(&self.input, false, 2, cx),
            cx,
        );

        let output_text = self.output.read(cx).value().to_string();
        let output_empty = output_text.is_empty();
        let mut actions = vec![
            config::header_action_disabled(
                "jcsv-download",
                i18n::t(lang, "tools.json_csv_converter.download"),
                Some("file-down"),
                output_empty,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_csv_mut() {
                        view.download(cx);
                    }
                }),
            ),
            config::header_action_disabled(
                "jcsv-copy",
                i18n::t(lang, "chrome.copy"),
                Some("copy"),
                output_empty,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_csv_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                }),
            ),
        ];
        if let Some(send) =
            config::send_to_menu("jcsv-send", &output_text, "json_csv_converter", cx)
        {
            actions.push(send);
        }
        let output_pane = config::text_pane(
            i18n::t(lang, "tools.json_csv_converter.output_title").to_string(),
            actions,
            config::code_editor(&self.output, true, 2, cx),
            cx,
        );

        let half = ((crate::ui::tools::config::viewport_size(window).0 - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("json-csv-split")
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
            .id("json-csv-converter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.json_csv_converter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}
