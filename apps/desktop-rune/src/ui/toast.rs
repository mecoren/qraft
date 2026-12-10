//! 右下角 Toast 栈（最多 4 条，4 秒后由后台任务移除）。

use rune::{El, col};

use crate::app::QraftApp;
use crate::theme::Theme;
use crate::ui;
use rune_kit::Kit;

pub fn render(app: &QraftApp, theme: &Theme, _kit: &Kit) -> El {
    let mut stack = col()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .inert()
        .justify_end()
        .items_end()
        .padding(16.0)
        .gap(8.0);

    for toast in &app.toasts {
        let mut card = ui::card(theme, 8.0)
            .w(320.0)
            .px(12.0)
            .py(10.0)
            .gap(2.0)
            .box_shadow(ui::toast_shadow());
        card = card
            .child(
                rune::text(toast.title.clone())
                    .font(ui::BODY_MEDIUM)
                    .color(theme.foreground),
            )
            .child(
                rune::text(toast.body.clone())
                    .font(ui::SMALL)
                    .color(theme.muted_foreground)
                    .max_lines(2)
                    .wrap(),
            );
        stack = stack.child(card);
    }
    stack
}
