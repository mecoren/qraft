//! Qraft desktop shell built with Rune. This binary is the headless-checkable app entry:
//! `qraft-rune --snap out.png --scene welcome` renders without a window.

#![forbid(unsafe_code)]

use rune::tok::{self, motion, radius, space, type_};
use rune::{App, AppSpec, Cx, El, Titlebar, col, el, row, text};

#[derive(Default)]
struct State {
    ready: bool,
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let title = text("Qraft").font(type_::TITLE).color(t.text);
    let subtitle = text("本地优先的开发者工具箱 — rune 版")
        .font(type_::LABEL)
        .color(t.text_secondary);
    let card = col()
        .key("card")
        .w(360.0)
        .padding(16.0)
        .gap(space::S2)
        .radius(radius::LG)
        .fill(t.card)
        .border(1.0, t.card_border);

    let button = el()
        .key("go")
        .role("button")
        .label("开始")
        .focusable(true)
        .h(28.0)
        .px(space::S3)
        .radius(radius::MD)
        .fill(tok::accent(0, true))
        .motion(motion::SNAPPY)
        .on_press(|s: &mut State| s.ready = !s.ready)
        .child(
            text(if s.ready { "已就绪" } else { "开始" })
                .font(type_::LABEL)
                .color(t.knob),
        );

    let header = row()
        .key("titlebar")
        .h(32.0)
        .window_drag()
        .items_center()
        .px(12.0)
        .fill(t.bg)
        .child(
            text("Qraft (rune)")
                .font(type_::LABEL)
                .color(t.text_secondary),
        );

    col().w_full().h_full().fill(t.bg).child(header).child(
        col()
            .grow(1.0)
            .min_h(0.0)
            .center()
            .padding(16.0)
            .gap(space::S3)
            .child(title)
            .child(subtitle)
            .child(card.child(button)),
    )
}

fn main() {
    rune::set_app_id("cn.wait.qraft.rune");
    let spec = AppSpec::<State> {
        scenes: &[("ready", |s| s.ready = true)],
        ..AppSpec::new("Qraft (rune)", (1200.0, 800.0), State::default, view)
    };
    App::new(spec)
        .titlebar(Titlebar::new(32.0))
        .window_options(rune::WindowOptions {
            min_size: Some((800.0, 600.0)),
            ..Default::default()
        })
        .run();
}
