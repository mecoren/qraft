//! 右下角 Toast 栈（最多 4 条）：类型色条 + 图标，入场 250ms 滑入淡入、
//! 退场 167ms 滑出淡出，悬停暂停停留计时（对齐 GPUI sonner 规格）。

use rune::{Curve, Easing, El, Shadow, TextStyle, Transition, col, row};

use crate::app::{QraftApp, ToastKind};
use crate::catalog::icons;
use crate::theme::Theme;
use crate::ui::glyph;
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
        .offset(-40.0, -20.0)
        .gap(8.0);

    for toast in &app.toasts {
        let (icon, color) = match toast.kind {
            ToastKind::Info => (&icons::Info, theme.primary),
            ToastKind::Success => (&icons::CircleCheck, theme.success),
            ToastKind::Error => (&icons::CircleAlert, theme.destructive),
        };
        let id = toast.id;
        let card = row()
            .key(format!("toast-{id}"))
            .w(356.0)
            .max_w(356.0)
            .items_start()
            .gap(14.0)
            .px(16.0)
            .py(16.0)
            .radius(12.0)
            .clip_rounded(12.0)
            .fill(theme.popover)
            .border(1.0, theme.border)
            .box_shadow(Shadow {
                x: 0.0,
                y: 10.0,
                blur: 15.0,
                spread: -3.0,
                color: rune::Color::BLACK.alpha(0.12),
                inset: false,
            })
            .box_shadow(Shadow {
                x: 0.0,
                y: 4.0,
                blur: 6.0,
                spread: -4.0,
                color: rune::Color::BLACK.alpha(0.10),
                inset: false,
            })
            // 左侧 4px 类型色条，撑满卡片高度。
            .child(
                rune::el()
                    .absolute(0.0, 0.0)
                    .w(4.0)
                    .h_full()
                    .fill(color),
            )
            .child(glyph(icon, 20.0, color))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(4.0)
                    .child(
                        rune::text(toast.title.clone())
                            .font(TextStyle::new(14.0, 600.0).lh(14.0))
                            .color(theme.foreground),
                    )
                    .child(
                        rune::text(toast.body.clone())
                            .font(TextStyle::new(14.0, 400.0).lh(18.0))
                            .color(theme.muted_foreground)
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
