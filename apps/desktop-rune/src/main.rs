//! Qraft 桌面版（Rune）。无头检查：
//! `qraft-rune --snap out.png --scene welcome` / `--tree tree.json --frames 1`。

#![forbid(unsafe_code)]
// Shared pure logic arrives from qraft-gpui through #[path]; its numeric code and test
// helpers follow that crate's conventions.
#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::missing_const_for_fn,
    clippy::too_many_lines
)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod app;
mod catalog;
mod i18n;
mod logic;
mod prefs;
mod theme;
mod tools;
mod ui;

fn main() {
    rune::set_app_id("cn.wait.qraft.rune");
    app::run(app::QraftApp::default());
}
