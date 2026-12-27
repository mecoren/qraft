//! 窗控按钮的最大化边缘命中区（参考 Arke `caption.rs`）。
//!
//! 最大化时窗口的上边缘与右上角属于关闭等窗控按钮（Fitts 法则：甩到屏幕角落
//! 即可关闭窗口）。Qraft 的按钮内缩在 48px 标题行里，因此每个按钮额外补一块
//! 直抵上边缘（关闭按钮再延伸到右边缘）的透明命中区，并登记为同一个
//! `WindowControlArea`，系统 `WM_NCHITTEST` 在那里返回 `HTCLOSE` 等结果。
//!
//! 指针落在额外命中区（按钮本体之外）时同样点亮按钮的悬停底色，让甩向角落
//! 的过程与直接悬停按钮一致。

use std::sync::atomic::{AtomicBool, Ordering};

use gpui::component::ActiveTheme as _;
use gpui::{
    Bounds, DispatchPhase, HitboxBehavior, IntoElement, MouseMoveEvent, Pixels, Size, Styled,
    WindowControlArea, canvas, fill, point, px,
};

/// 指针在关闭按钮的额外命中区（按钮本体之外）：图标按悬停态着色。
static CLOSE_EDGE_HOVERED: AtomicBool = AtomicBool::new(false);

/// 关闭按钮是否因额外命中区而处于悬停态。
pub fn close_edge_hovered() -> bool {
    CLOSE_EDGE_HOVERED.load(Ordering::Relaxed)
}

/// 距离窗口边缘多近的按钮才扩展到边缘：等于标题栏的上下内边距。
const fn edge_reach() -> Pixels {
    px(16.)
}

/// 最大化时按钮 `button` 的额外命中区：从上边缘延伸到按钮底部，
/// 非末尾按钮向右多覆盖按钮间距，末尾按钮贴近右边缘时一直延伸到窗口右缘。
/// 未最大化或按钮不在窗口顶部附近时返回 `None`。
pub fn edge_hit_bounds(
    button: Bounds<Pixels>,
    viewport: Size<Pixels>,
    maximized: bool,
    last: bool,
    gap: Pixels,
) -> Option<Bounds<Pixels>> {
    if !maximized || button.top() > edge_reach() {
        return None;
    }
    let right = if !last {
        button.right() + gap
    } else if viewport.width - button.right() <= edge_reach() {
        viewport.width
    } else {
        button.right()
    };
    Some(Bounds::from_corners(
        point(button.left(), px(0.)),
        point(right, button.bottom()),
    ))
}

/// 窗控按钮的子元素：登记 [`edge_hit_bounds`] 为命中区与窗控区，并在指针进入
/// 额外命中区时绘制悬停底色。放在图标之前，让图标画在上层。
pub fn edge_hit(
    area: WindowControlArea,
    last: bool,
    gap: Pixels,
    radius: Pixels,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            edge_hit_bounds(
                bounds,
                window.viewport_size(),
                window.is_maximized(),
                last,
                gap,
            )
            .map(|bounds| window.insert_hitbox(bounds, HitboxBehavior::Normal))
        },
        move |button, hitbox, window, cx| {
            let Some(hitbox) = hitbox else {
                if last && CLOSE_EDGE_HOVERED.swap(false, Ordering::Relaxed) {
                    window.on_next_frame(|window, _| window.refresh());
                }
                return;
            };
            let edge = hitbox.clone();
            let in_edge = move |window: &gpui::Window| {
                edge.is_hovered(window) && !button.contains(&window.mouse_position())
            };
            let lit = in_edge(window);
            // 关闭按钮图标颜色在渲染期决定：状态变化时补一帧重绘。
            if last && CLOSE_EDGE_HOVERED.swap(lit, Ordering::Relaxed) != lit {
                window.on_next_frame(|window, _| window.refresh());
            }
            if lit {
                let color = if last {
                    cx.theme().danger
                } else {
                    cx.theme().secondary_hover
                };
                window.paint_quad(fill(button, color).corner_radii(radius));
            }
            window.insert_window_control_hitbox(area, hitbox);
            // 指针进出额外命中区时重绘，让悬停反馈跟随。
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble && in_edge(window) != lit {
                    window.refresh();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use gpui::{Point, point, px, size};

    use super::*;

    const SCREEN: Size<Pixels> = Size {
        width: px(1920.),
        height: px(1080.),
    };

    /// 标题行里排布的三个 32px 窗控按钮：高 48，右缘内缩 8，按钮间距 2。
    fn buttons() -> [Bounds<Pixels>; 3] {
        let top = px((48. - 32.) / 2.);
        let close_left = SCREEN.width - px(8.) - px(32.);
        [2., 1., 0.].map(|n| {
            Bounds::new(
                point(close_left - (px(32.) + px(2.)) * n, top),
                size(px(32.), px(32.)),
            )
        })
    }

    /// 坐标 `at` 命中的窗控按钮下标（Min=0 / Max=1 / Close=2）。
    fn target(at: Point<Pixels>, maximized: bool) -> Option<usize> {
        let buttons = buttons();
        buttons.iter().enumerate().position(|(ix, bounds)| {
            bounds.contains(&at)
                || edge_hit_bounds(*bounds, SCREEN, maximized, ix == 2, px(2.))
                    .is_some_and(|edge| edge.contains(&at))
        })
    }

    #[test]
    fn the_maximized_corner_pixel_closes() {
        let corner = point(SCREEN.width - px(1.), px(0.));
        assert_eq!(target(corner, true), Some(2));
        assert_eq!(target(corner, false), None, "还原态角落属于缩放热区");
    }

    #[test]
    fn the_maximized_top_edge_above_each_button_hits_it() {
        for (ix, bounds) in buttons().iter().enumerate() {
            let above = point(bounds.center().x, px(0.));
            assert_eq!(target(above, true), Some(ix));
            assert_eq!(target(above, false), None);
            if ix < 2 {
                let gap = point(bounds.right() + px(1.), px(0.));
                assert_eq!(target(gap, true), Some(ix));
            }
        }
        let right = point(SCREEN.width - px(1.), buttons()[2].center().y);
        assert_eq!(target(right, true), Some(2));
    }

    #[test]
    fn nothing_is_stretched_below_the_buttons_or_away_from_the_edges() {
        let [min, ..] = buttons();
        let below = point(SCREEN.width - px(1.), min.bottom() + px(1.));
        assert_eq!(target(below, true), None);
        let left_of_min = point(min.left() - px(1.), px(0.));
        assert_eq!(target(left_of_min, true), None);
        let low = Bounds::new(point(px(100.), px(200.)), size(px(32.), px(32.)));
        assert_eq!(edge_hit_bounds(low, SCREEN, true, true, px(2.)), None);
        let inner = Bounds::new(point(px(100.), px(8.)), size(px(32.), px(32.)));
        let hit = edge_hit_bounds(inner, SCREEN, true, true, px(2.)).expect("靠近顶部");
        assert_eq!(hit.right(), inner.right());
        assert_eq!(hit.top(), px(0.));
    }
}
