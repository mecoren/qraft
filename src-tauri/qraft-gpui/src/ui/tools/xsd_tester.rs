//! XML/XSD 结构校验：良构性 + 元素/属性/出现次数/基础类型（XSD 子集）。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Editor, EditorState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div,
    px,
};

use crate::i18n::{self, Lang};
use crate::logic::xsd::validate;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

pub struct XsdTesterView {
    xsd: gpui::Entity<EditorState>,
    xml: gpui::Entity<EditorState>,
    status: Option<String>,
    error: Option<String>,
}

impl XsdTesterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let xsd = cx.new(|cx| {
            let state = EditorState::new(window, cx).line_number(true).language("xml")
                .placeholder(i18n::t(lang, "tools.xml_xsd_tester.idle_hint"));
            match std::env::var("QRAFT_GPUI_XSD_SAMPLE") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        let xml = cx.new(|cx| {
            let state = EditorState::new(window, cx).line_number(true).language("xml")
                .placeholder(i18n::t(lang, "tools.xml_xsd_tester.structure_ok"));
            match std::env::var("QRAFT_GPUI_XML_SAMPLE") {
                Ok(sample) => state.default_value(sample),
                Err(_) => state,
            }
        });
        Self {
            xsd,
            xml,
            status: None,
            error: None,
        }
    }

    pub fn run(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        let xsd = self.xsd.read(cx).value().to_string();
        let xml = self.xml.read(cx).value().to_string();
        self.status = None;
        self.error = None;
        match validate(&xsd, &xml) {
            Ok(root) => {
                self.status = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.xml_xsd_tester.structure_ok",
                    &[("root", &root)],
                ));
            }
            Err(message) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.xml_xsd_tester.xml_invalid",
                    &[("message", &message)],
                ));
            }
        }
        cx.notify();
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
        let actions = vec![
            Button::new("xsd-run")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.xml_xsd_tester.validate"))
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.xsd_mut() {
                        view.run(window, cx);
                    }
                }))
                .into_any_element(),
        ];

        let half = ((window.viewport_size().width.as_f32() - 300.) / 2.).max(180.);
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

        let status = self
            .error
            .clone()
            .or_else(|| self.status.clone())
            .unwrap_or_else(|| i18n::t(lang, "tools.xml_xsd_tester.idle_hint").to_string());

        div()
            .id("xml-xsd-tester")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .px(px(12.))
                    .py(px(6.))
                    .child(div().flex().gap(px(6.)).children(actions)),
            )
            .child(div().flex_1().min_h_0().child(split))
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(6.))
                    .text_size(px(11.))
                    .text_color(if self.error.is_some() {
                        theme.danger
                    } else {
                        theme.muted_foreground
                    })
                    .child(status),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .pb(px(6.))
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.xml_xsd_tester.degraded_note")),
            )
            .into_any_element()
    }
}
