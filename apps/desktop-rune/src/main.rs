//! Qraft 桌面版（Rune）。无头检查：
//! `qraft-rune --snap out.png --scene welcome` / `--tree tree.json --frames 1`。

#![deny(unsafe_code)]
// Release 使用 Windows GUI 子系统，避免每次启动闪出控制台窗口（与 GPUI/Argus 一致）。
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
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
#[cfg(test)]
mod app_tests;
mod catalog;
#[allow(unsafe_code)]
mod file_assoc;
#[allow(unsafe_code)]
mod fonts;
mod i18n;
mod logic;
mod prefs;
mod theme;
mod tools;
mod ui;
mod update;

fn main() {
    app::PROCESS_START.get_or_init(std::time::Instant::now);
    rune::set_app_id("cn.wait.qraft.rune");
    // 无头验证（--snap / --tree / --script）不占单实例锁，避免被正在运行的 GUI 吞掉。
    if rune::is_headless() {
        app::run(app::QraftApp::default());
        return;
    }
    if !rune::single_instance("cn.wait.qraft.rune") {
        return;
    }
    app::run(app::QraftApp::default());
    rune::release_instance();
}
