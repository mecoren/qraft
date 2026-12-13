//! 图标悬停动效（对齐 Argus `frontend/icon_motion.rs`）。
//!
//! 指针进入控件时，图标播放一次短动效并回到静止态：旋转 / 摆动 / 轻推 /
//! 胀缩 / 眨眼 / 换图入场。动效只变换 SVG 本身（不参与布局），播放完毕严格
//! 落回未变换的静止态；减少动效时直接返回静止图标，不创建动画元素。
//!
//! 与 Argus 一样按绝对时间取姿态，而不是累加帧步长：掉帧不会拖慢动效，
//! 控件在动效中途重绘也会从正确的相位继续。

use std::f32::consts::PI;
use std::time::{Duration, Instant};

use gpui::component::Icon;
use gpui::{
    Animation, AnimationExt as _, AnyElement, ElementId, Hsla, IntoElement, SharedString,
    Styled as _, Transformation, point, px, radians, size,
};

use crate::ui::motion::{bezier, ease_enter, ease_move, ease_out};

/// 指针进入时图标做什么。
#[derive(Clone, Copy, Debug)]
pub enum Motion {
    /// 从该角度转回原位；起始姿态与原位同形（整圈或自身对称角）。
    Spin(f32),
    /// 摆到该角度再回来。
    Swing(f32),
    /// 位移该像素距离再回来。
    Nudge(f32, f32),
    /// 轻微胀大再落定。
    Pop,
    /// 像眼睛一样闭合再睁开。
    Blink,
    /// 作为「换上的新图标」入场。
    Enter,
}

/// 动效某一刻的绘制姿态。
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub scale: (f32, f32),
    /// 顺时针弧度。
    pub turn: f32,
    pub shift: (f32, f32),
    pub alpha: f32,
}

impl Pose {
    pub const REST: Self = Self {
        scale: (1., 1.),
        turn: 0.,
        shift: (0., 0.),
        alpha: 1.,
    };

    /// 是否已回到静止态（悬浮残影守卫）。
    pub fn is_rest(self) -> bool {
        (self.scale.0 - 1.).abs() < 1e-6
            && (self.scale.1 - 1.).abs() < 1e-6
            && self.turn.abs() < 1e-6
            && self.shift.0.abs() < 1e-6
            && self.shift.1.abs() < 1e-6
            && (self.alpha - 1.).abs() < 1e-6
    }
}

/// 快速出去、缓慢回来：两端为 0，约五分之一处到 1。
fn there_and_back(t: f32) -> f32 {
    (PI * ease_enter(t)).sin()
}

impl Motion {
    /// 按图标语义选择动效；没有专门语义的图标做一次轻胀。
    pub fn of(icon: &str) -> Self {
        match icon {
            // 齿轮 / 十字准星有自身对称角，转回原位看不出跳变。
            "settings" | "settings-2" | "cog" => Self::Spin(-60.),
            "crosshair" | "locate" | "locate-fixed" => Self::Spin(90.),
            "refresh-cw" | "refresh-ccw" | "rotate-cw" | "rotate-ccw" => Self::Spin(-360.),
            "history" | "clock" | "database" => Self::Swing(-40.),
            "sun" | "moon" | "palette" | "paintbrush" => Self::Swing(180.),
            "pin" | "pin-off" => Self::Swing(-18.),
            "timer" | "sparkles" | "wand-sparkles" => Self::Swing(18.),
            "trash" | "trash-2" => Self::Swing(-10.),
            "download" | "arrow-down" | "arrow-down-to-line" | "chevron-down" | "sort-desc" => {
                Self::Nudge(0., 2.)
            }
            "upload" | "arrow-up" | "arrow-up-from-line" | "chevron-up" | "sort-asc" => {
                Self::Nudge(0., -2.)
            }
            "external-link" | "square-arrow-out-up-right" => Self::Nudge(1.5, -1.5),
            "chevron-right" | "arrow-right" | "arrow-up-right" => Self::Nudge(2., 0.),
            "keyboard" => Self::Nudge(0., 1.),
            "eye" | "eye-off" => Self::Blink,
            _ => Self::Pop,
        }
    }

    pub fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Spin(degrees) if degrees.abs() >= 180. => 620,
            Self::Spin(_) | Self::Nudge(..) => 420,
            Self::Swing(_) => 460,
            Self::Pop => 320,
            Self::Blink => 240,
            Self::Enter => 260,
        })
    }

    /// 从 `since` 开始的一次播放到 `now` 的进度（0..1）；播放结束返回 `None`。
    ///
    /// 播放只走一遍：之后控件重绘（切页再回来、对话框重开）直接回到静止态。
    pub fn played(self, since: Instant, now: Instant) -> Option<f32> {
        let t = now.saturating_duration_since(since).as_secs_f32() / self.duration().as_secs_f32();
        (t < 1.).then_some(t)
    }

    /// 进度 `t`（0..1）处的姿态；播放结束后严格静止。
    pub fn pose(self, t: f32) -> Pose {
        if t >= 1. {
            return Pose::REST;
        }
        let t = t.max(0.);
        match self {
            Self::Spin(degrees) => Pose {
                turn: degrees.to_radians() * (1. - ease_move(t)),
                ..Pose::REST
            },
            Self::Swing(degrees) => Pose {
                turn: degrees.to_radians() * there_and_back(t),
                ..Pose::REST
            },
            Self::Nudge(x, y) => {
                let far = there_and_back(t);
                Pose {
                    shift: (x * far, y * far),
                    ..Pose::REST
                }
            }
            Self::Pop => {
                let scale = 0.14_f32.mul_add(there_and_back(t), 1.);
                Pose {
                    scale: (scale, scale),
                    ..Pose::REST
                }
            }
            Self::Blink => Pose {
                scale: (1., 0.82f32.mul_add(-(PI * t).sin(), 1.)),
                ..Pose::REST
            },
            Self::Enter => {
                // 入场先越过目标尺寸一点，再落定。
                let scale = 0.4_f32.mul_add(bezier(0.34, 1.56, 0.64, 1., t), 0.6);
                Pose {
                    scale: (scale, scale),
                    alpha: ease_out((t / 0.5).min(1.)),
                    ..Pose::REST
                }
            }
        }
    }
}

/// 某个控件最近一次图标播放的进度戳。
#[derive(Clone, Copy, Debug)]
pub struct IconPlay {
    /// 播放序号；每次重播递增，用来刷新动画元素 id。
    pub plays: u64,
    pub since: Instant,
    pub icon: &'static str,
    /// 本次播放是「换上新图标」的入场，而不是指针悬停。
    pub entered: bool,
}

/// 计算下一次播放；序号只增不减，便于动画元素重建。
pub fn next_play(
    previous: Option<&IconPlay>,
    icon: &'static str,
    now: Instant,
    entered: bool,
) -> IconPlay {
    IconPlay {
        plays: previous.map_or(1, |play| play.plays + 1),
        since: now,
        icon,
        entered,
    }
}

/// 渲染图标；有正在进行的播放时包一层 SVG 变换，否则返回静止图标。
///
/// `control` 只用于动画元素 id，同一控件的每次播放用 `plays` 区分。
pub fn moving_icon(
    play: Option<&IconPlay>,
    icon: &'static str,
    size_px: f32,
    color: Hsla,
    reduce_motion: bool,
    control: &str,
) -> AnyElement {
    let glyph = Icon::empty()
        .path(crate::ui::icon_path(icon))
        .size(px(size_px))
        .text_color(color);

    let Some(play) = play else {
        return glyph.into_any_element();
    };
    if reduce_motion {
        return glyph.into_any_element();
    }

    let motion = if play.entered {
        Motion::Enter
    } else {
        Motion::of(play.icon)
    };
    let now = Instant::now();
    if motion.played(play.since, now).is_none() {
        return glyph.into_any_element();
    }

    let since = play.since;
    glyph
        .with_animation(
            ElementId::NamedInteger(
                SharedString::from(format!("icon-motion-{control}")),
                play.plays,
            ),
            Animation::new(motion.duration()),
            move |glyph, _| {
                // 不能让动画元素自己的缓动决定相位：用播放起点取绝对时间。
                let t = motion.played(since, Instant::now()).unwrap_or(1.);
                let pose = motion.pose(t);
                if pose.is_rest() {
                    return glyph;
                }

                let transformed = glyph.transform(
                    Transformation::scale(size(pose.scale.0, pose.scale.1))
                        .with_rotation(radians(pose.turn))
                        .with_translation(point(px(pose.shift.0), px(pose.shift.1))),
                );
                if pose.alpha < 1. {
                    transformed.opacity(pose.alpha)
                } else {
                    transformed
                }
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Motion, next_play, there_and_back};
    use std::time::{Duration, Instant};

    fn motion_of_spin() -> Motion {
        Motion::of("settings")
    }

    #[test]
    fn motions_end_exactly_at_rest() {
        for motion in [
            Motion::Spin(-60.),
            Motion::Swing(-40.),
            Motion::Nudge(0., 2.),
            Motion::Pop,
            Motion::Blink,
            Motion::Enter,
        ] {
            assert!(
                motion.pose(1.).is_rest(),
                "motion must settle at rest: {motion:?}"
            );
            assert!(motion.pose(1.5).is_rest());
        }
    }

    #[test]
    fn each_motion_starts_from_its_characteristic_pose() {
        let spin = Motion::Spin(-60.).pose(0.);
        assert!((spin.turn - (-60f32).to_radians()).abs() < 1e-5);

        let swing = Motion::Swing(-40.).pose(0.);
        assert!(swing.turn.abs() < 1e-5);

        let nudge = Motion::Nudge(0., 2.).pose(0.);
        assert!(nudge.shift.1.abs() < 1e-5);

        let pop = Motion::Pop.pose(0.);
        assert!((pop.scale.0 - 1.).abs() < 1e-6);

        let blink = Motion::Blink.pose(0.25);
        assert!(
            blink.scale.1 < 0.5,
            "blink should nearly close at a quarter"
        );

        let enter = Motion::Enter.pose(0.);
        assert!((enter.scale.0 - 0.6).abs() < 1e-5);
        assert!(enter.alpha.abs() < 1e-5);
    }

    #[test]
    fn play_window_is_one_duration_long() {
        let start = Instant::now();
        let motion = Motion::Spin(-360.);
        assert_eq!(motion.played(start, start), Some(0.));
        let half = motion.played(start, start + motion.duration() / 2).unwrap();
        assert!((half - 0.5).abs() < 1e-3);
        assert_eq!(motion.played(start, start + motion.duration()), None);
        assert_eq!(motion.played(start, start + Duration::from_secs(60)), None);
    }

    #[test]
    fn motion_mapping_follows_icon_semantics() {
        assert!(matches!(motion_of_spin(), Motion::Spin(-60.)));
        assert!(matches!(Motion::of("refresh-cw"), Motion::Spin(-360.)));
        assert!(matches!(Motion::of("history"), Motion::Swing(-40.)));
        assert!(matches!(Motion::of("download"), Motion::Nudge(0., 2.)));
        assert!(matches!(Motion::of("eye"), Motion::Blink));
        assert!(matches!(Motion::of("unknown-icon"), Motion::Pop));
    }

    #[test]
    fn durations_match_argus_tiers() {
        assert_eq!(Motion::Spin(-60.).duration(), Duration::from_millis(420));
        assert_eq!(Motion::Spin(-360.).duration(), Duration::from_millis(620));
        assert_eq!(Motion::Swing(12.).duration(), Duration::from_millis(460));
        assert_eq!(Motion::Nudge(0., 2.).duration(), Duration::from_millis(420));
        assert_eq!(Motion::Pop.duration(), Duration::from_millis(320));
        assert_eq!(Motion::Blink.duration(), Duration::from_millis(240));
        assert_eq!(Motion::Enter.duration(), Duration::from_millis(260));
    }

    #[test]
    fn there_and_back_leaves_and_returns() {
        assert!(there_and_back(0.).abs() < 1e-6);
        assert!(there_and_back(1.).abs() < 1e-5);
        assert!(there_and_back(0.2) > 0.5);
    }

    #[test]
    fn next_play_increments_and_keeps_the_latest_state() {
        let start = Instant::now();
        let first = next_play(None, "settings", start, false);
        assert_eq!(first.plays, 1);
        assert_eq!(first.icon, "settings");
        assert!(!first.entered);

        let later = start + Duration::from_millis(300);
        let second = next_play(Some(&first), "eye", later, true);
        assert_eq!(second.plays, 2);
        assert_eq!(second.icon, "eye");
        assert!(second.entered);
        assert_eq!(second.since, later);
    }
}
