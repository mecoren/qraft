//! UUID 生成器（M3 首个接入 qraft-core 的工具）。
//!
//! 参数经 `ToolInput.params` 传给 `qraft-core` 的 `uuid_generator`：
//! version(v4/v7)、count(1..=1000)、uppercase、hyphens。

use gpui::component::input::{Input, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::switch::Switch;
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Task, Window,
    div, px,
};
use qraft_core::ToolInput;
use serde_json::json;

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 生成器 UI 状态；参数控件常驻，输出用只读 Textarea。
pub struct UuidGeneratorView {
    version: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    count: gpui::Entity<InputState>,
    output: gpui::Entity<CodeEditorState>,
    uppercase: bool,
    hyphens: bool,
    loading: bool,
    error: Option<String>,
    task: Option<Task<()>>,
}

impl UuidGeneratorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let version = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["v4", "v7"]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let count = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("1")
                .default_value("1")
        });
        let output = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text")
                .placeholder(i18n::t(lang, "tools.uuid_generator.output_placeholder"))
        });

        Self {
            version,
            count,
            output,
            uppercase: false,
            hyphens: true,
            loading: false,
            error: None,
            task: None,
        }
    }

    fn selected_version(&self, cx: &gpui::App) -> &'static str {
        self.version
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("v4")
    }

    fn count_value(&self, cx: &gpui::App) -> i64 {
        self.count
            .read(cx)
            .value()
            .trim()
            .parse::<i64>()
            .unwrap_or(1)
            .clamp(1, 1000)
    }

    /// 全局 Ctrl+Enter：重新生成（加载中忽略）。
    pub fn shortcut_execute(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        self.generate(window, cx);
    }

    /// 全局 Ctrl+L：清空结果。
    #[allow(clippy::needless_pass_by_ref_mut)] // set_value 在订阅闭包内需要 &mut Window
    pub fn shortcut_clear_input(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.output
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    /// 全局 Ctrl+Shift+C：复制结果。
    pub fn shortcut_copy_output(&self, cx: &mut Context<ToolView>) {
        let text = self.output.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    pub fn generate(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        if self.loading {
            return;
        }
        let Some(service) = crate::service::tools::ToolService::global() else {
            self.error = Some(
                i18n::t(i18n::current(), "tools.common.service_unavailable").to_string(),
            );
            cx.notify();
            return;
        };

        let version = self.selected_version(cx).to_string();
        let count = self.count_value(cx);
        let input = ToolInput {
            text: None,
            file_path: None,
            params: [
                ("version".to_string(), json!(version)),
                ("count".to_string(), json!(count)),
                ("uppercase".to_string(), json!(self.uppercase)),
                ("hyphens".to_string(), json!(self.hyphens)),
            ]
            .into_iter()
            .collect(),
        };

        self.loading = true;
        self.error = None;
        cx.notify();

        let output = self.output.clone();
        self.task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = service.execute("uuid_generator", input).await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(uuid) = this.uuid_mut() else {
                    return;
                };
                uuid.loading = false;
                uuid.task = None;
                match result {
                    Ok(result) => output.update(cx, |state, cx| {
                        state.set_value(result.text, window, cx);
                    }),
                    Err(error) => {
                        uuid.error = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let version_select = Select::new(&self.version).small().w(px(96.)).h(px(28.));
        let count_input = Input::new(&self.count).small().w(px(96.));

        let rows = vec![
            config::config_row_icon(
                "fingerprint-pattern",
                i18n::t(lang, "tools.uuid_generator.version"),
                Some(i18n::t(lang, "tools.uuid_generator.version_hint")),
                version_select.into_any_element(),
                cx,
            ),
            config::config_row_icon(
                "hash",
                i18n::t(lang, "tools.uuid_generator.count"),
                Some("1 ~ 1000"),
                count_input.into_any_element(),
                cx,
            ),
            config::config_row_icon(
                "type",
                i18n::t(lang, "tools.uuid_generator.format"),
                Some(i18n::t(lang, "tools.uuid_generator.format_hint")),
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Switch::new("uuid-uppercase")
                            .checked(self.uppercase)
                            .label(i18n::t(lang, "tools.uuid_generator.uppercase"))
                            .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                                if let Some(uuid) = this.uuid_mut() {
                                    uuid.uppercase = *checked;
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        Switch::new("uuid-hyphens")
                            .checked(self.hyphens)
                            .label(i18n::t(lang, "tools.uuid_generator.hyphens"))
                            .on_click(cx.listener(|this: &mut ToolView, checked, _, cx| {
                                if let Some(uuid) = this.uuid_mut() {
                                    uuid.hyphens = *checked;
                                    cx.notify();
                                }
                            })),
                    )
                    .into_any_element(),
                cx,
            ),
        ];

        let generate_label = if self.loading {
            i18n::t(lang, "tools.uuid_generator.generating")
        } else {
            i18n::t(lang, "tools.uuid_generator.generate")
        };
        let output_text = self.output.read(cx).value().to_string();
        let mut actions = vec![config::header_action_disabled(
            "uuid-generate",
            generate_label,
            Some("play"),
            self.loading,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(uuid) = this.uuid_mut() {
                    uuid.generate(window, cx);
                }
            }),
        )];
        if !output_text.is_empty() {
            actions.push(config::header_action(
                "uuid-copy",
                i18n::t(lang, "chrome.copy"),
                Some("copy"),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(uuid) = this.uuid_mut() {
                        let value = uuid.output.read(cx).value().to_string();
                        if !value.is_empty() {
                            crate::ui::toast_bus::copy(value, cx);
                        }
                    }
                }),
            ));
        }

        let header = config::pane_header(
            i18n::t(lang, "tools.uuid_generator.output_title").to_string(),
            actions,
            theme.border,
            theme.popover,
        );

        // 错误条只追加在编辑器上方，保留上一次生成结果可继续复制。
        let mut body = div().flex().flex_col().flex_1().min_h_0().w_full();
        if let Some(error) = self.error.as_ref() {
            body = body.child(config::error_banner(error, cx));
        }
        let body = body
            .child(
                div()
                    .id("uuid-output-body")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::text_editor(&self.output, true, 2, cx)),
            )
            .into_any_element();

        div()
            .id("uuid-generator")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.uuid_generator.section_hint"),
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
                    .child(body),
            )
            .into_any_element()
    }
}
