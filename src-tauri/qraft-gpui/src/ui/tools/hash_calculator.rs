//! 哈希计算器（M4）：文本哈希，调用 `qraft-core` 的 `hash_calculator`。
//! 文件哈希依赖系统文件选择器，M8 接入；当前仅文本模式（工具栏提示降级）。

use gpui::component::input::{TextareaState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Task, Window,
    div, px,
};
use qraft_core::ToolInput;

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct HashCalculatorView {
    algorithm: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<TextareaState>,
    output: gpui::Entity<TextareaState>,
    loading: bool,
    error: Option<String>,
    task: Option<Task<()>>,
}

impl HashCalculatorView {
    /// 跨工具 handoff：写入待哈希文本。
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
            loading: false,
            error: None,
            task: None,
        }
    }

    pub fn compute(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let text = self.input.read(cx).value().to_string();
        let algorithm = self
            .algorithm
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("sha256")
            .to_string();
        let Some(service) = crate::service::tools::ToolService::global() else {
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

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let rows = vec![config::config_row(
            i18n::t(lang, "tools.hash_calculator.algorithm"),
            None,
            Select::new(&self.algorithm)
                .small()
                .w(px(140.))
                .into_any_element(),
            cx,
        )];

        let input_header = config::pane_header(
            i18n::t(lang, "tools.hash_calculator.input_title").to_string(),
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
                    .child(config::text_editor(&self.input, false, 2, cx)),
            );

        let mut actions = vec![
            config::header_action_disabled("hash-run", if self.loading {
                    i18n::t(lang, "tools.hash_calculator.computing")
                } else {
                    i18n::t(lang, "tools.hash_calculator.compute")
                }, Some("play"), self.loading, cx, cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.hash_mut() {
                        view.compute(window, cx);
                    }
                })),
            
            config::header_action("hash-copy", i18n::t(lang, "chrome.copy"), Some("copy"), cx, cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.hash_mut() {
                        let value = view.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
                        }
                    }
                })),
            
        ];
        let output_text = self.output.read(cx).value().to_string();
        if let Some(send) =
            config::send_to_menu("hash-send", &output_text, "hash_calculator", cx)
        {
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

        let half = ((window.viewport_size().width.as_f32() - 300.) / 2.).max(180.);
        let split = gpui::component::h_resizable("hash-split")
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
}
