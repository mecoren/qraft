//! JSON ↔ CSV 转换（M3）：方向、分隔符、表头/推断/深展平。

use gpui::component::input::{Editor, EditorState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::json_csv::{Delimiter, convert_csv_to_json, convert_json_to_csv};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

#[allow(clippy::struct_excessive_bools)] // 方向/表头/推断/展平四个独立开关
pub struct JsonCsvView {
    json_to_csv: bool,
    delimiter: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<EditorState>,
    output: gpui::Entity<EditorState>,
    header: bool,
    infer: bool,
    deep: bool,
    error: Option<String>,
}

impl JsonCsvView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let delimiter = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["comma", "semicolon", "tab", "pipe"]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("json")
                .placeholder(i18n::t(lang, "tools.json_csv_converter.json_input"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true).language("json")
                .placeholder(i18n::t(lang, "tools.json_csv_converter.output_title"))
        });
        Self {
            json_to_csv: true,
            delimiter,
            input,
            output,
            header: true,
            infer: false,
            deep: false,
            error: None,
        }
    }

    fn delimiter(&self, cx: &gpui::App) -> Delimiter {
        let value = self
            .delimiter
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("comma");
        Delimiter::parse(value)
    }

    pub fn run(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        let delimiter = self.delimiter(cx);
        let result = if self.json_to_csv {
            convert_json_to_csv(&text, delimiter, self.deep)
        } else {
            convert_csv_to_json(&text, delimiter, self.header, self.infer)
        };
        match result {
            Ok(value) => {
                self.error = None;
                self.output
                    .update(cx, |state, cx| state.set_value(value, window, cx));
            }
            Err(message) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.json_csv_converter.convert_failed",
                    &[("message", &message)],
                ));
            }
        }
        cx.notify();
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
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let direction = TabBar::new("json-csv-direction")
            .small()
            .selected_index(usize::from(!self.json_to_csv))
            .on_click(cx.listener(|this: &mut ToolView, index, window, cx| {
                if let Some(view) = this.json_csv_mut() {
                    view.json_to_csv = *index == 0;
                    // 编辑器语言与占位符跟随方向，避免 JSON 高亮停留在 CSV 文本上。
                    let (input_language, input_placeholder, output_language) =
                        if view.json_to_csv {
                            (
                                "json",
                                i18n::t(i18n::current(), "tools.json_csv_converter.json_input"),
                                "text",
                            )
                        } else {
                            (
                                "text",
                                i18n::t(i18n::current(), "tools.json_csv_converter.csv_input"),
                                "json",
                            )
                        };
                    view.input.update(cx, |state, cx| {
                        state.set_highlighter(input_language, cx);
                        state.set_placeholder(input_placeholder, window, cx);
                    });
                    view.output.update(cx, |state, cx| {
                        state.set_highlighter(output_language, cx);
                    });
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
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.json_csv_mut() {
                            view.deep = *checked;
                            cx.notify();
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
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.json_csv_mut() {
                            view.header = *checked;
                            cx.notify();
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
                    .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                        if let Some(view) = this.json_csv_mut() {
                            view.infer = *checked;
                            cx.notify();
                        }
                    }))
                    .into_any_element(),
                cx,
            ));
        }

        let input_header = config::pane_header(
            if self.json_to_csv {
                i18n::t(lang, "tools.json_csv_converter.json_input")
            } else {
                i18n::t(lang, "tools.json_csv_converter.csv_input")
            }
            .to_string(),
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
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(Editor::new(&self.input).h_full().w_full()),
            );

        let mut actions = vec![
            config::header_action_disabled("jcsv-run", i18n::t(lang, "tools.json_csv_converter.convert"), Some("play"), false, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.json_csv_mut() {
                        view.run(window, cx);
                    }
                })),
            
            config::header_action(
                "jcsv-download",
                i18n::t(lang, "tools.json_csv_converter.download"),
                Some("file-down"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_csv_mut() {
                        view.download(cx);
                    }
                }),
            ),
            config::header_action("jcsv-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.json_csv_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("jcsv-send", &output_text, "json_csv_converter", cx)
        {
            actions.push(send);
        }
        let output_header = config::pane_header(
            i18n::t(lang, "tools.json_csv_converter.output_title").to_string(),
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
                    .child(Editor::new(&self.output).readonly(true).h_full().w_full())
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
