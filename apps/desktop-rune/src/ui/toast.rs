//! 右下角 Toast 栈（最多 4 条）：语义状态图标 + 标题/正文，入场 250ms 滑入淡入、
//! 退场 167ms 滑出淡出，悬停暂停停留计时。

use rune::{Curve, Easing, El, Shadow, Transition, col, row};

use crate::app::{QraftApp, ToastKind};
use crate::catalog::icons;
use crate::theme::Theme;
use crate::ui::{self, glyph};
use rune_kit::Kit;

/// 入场：easeOutQuint 250ms；退场 167ms。
const ENTER: f32 = 0.25;
const EXIT: f32 = 0.167;

pub fn render(app: &QraftApp, theme: &Theme, _kit: &Kit) -> El {
    let mut stack = col()
        .key("toast-stack")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .justify_end()
        .items_end()
        // 绝对铺满的容器在 rune 里按内容盒计算，padding 会把卡片推到窗口外；
        // 用绘制偏移把右下角收进 20px（命中测试随子元素一起偏移）。
        .offset(-20.0, -20.0)
        .gap(8.0);

    for toast in &app.toasts {
        let (icon, color) = match toast.kind {
            ToastKind::Info => (&icons::Info, theme.info),
            ToastKind::Success => (&icons::CircleCheck, theme.success),
            ToastKind::Error => (&icons::CircleAlert, theme.destructive),
            ToastKind::Warning => (&icons::TriangleAlert, theme.warning),
        };
        let id = toast.id;
        let card = row()
            .key(format!("toast-{id}"))
            .role("status")
            .label(format!("{}: {}", toast.title, toast.body))
            .w(340.0)
            .max_w(340.0)
            .items_start()
            .gap(10.0)
            .px(14.0)
            .py(12.0)
            .radius(14.0)
            .clip_rounded(14.0)
            .fill(theme.card)
            .border(1.0, theme.border)
            .border_sides([0.0, 0.0, 0.0, 3.0], color)
            .box_shadow(Shadow {
                x: 0.0,
                y: 10.0,
                blur: 26.0,
                spread: -10.0,
                color: rune::Color::BLACK.alpha(0.4),
                inset: false,
            })
            // 语义色只出现在 ≤14pt 的状态符号。
            .child(glyph(icon, 14.0, color))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        rune::text(toast.title.clone())
                            .font(ui::title())
                            .color(theme.foreground),
                    )
                    .child(
                        rune::text(toast.body.clone())
                            .font(ui::subtitle())
                            .color(theme.ink_2)
                            .max_lines(2)
                            .wrap(),
                    ),
            )
            .on_hover_change(move |app: &mut QraftApp, hovered, _tx| {
                app.set_toast_hovered(id, hovered);
            })
            .transition(Transition::offset(0.0, -16.0).combined(Transition::opacity()))
            .transition_motion(
                Curve::tween(ENTER, Easing::cubic(0.23, 1.0, 0.32, 1.0)),
                Curve::tween(EXIT, Easing::EASE_OUT),
            );
        stack = stack.child(card);
    }
    stack
}
