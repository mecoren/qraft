//! 编辑器整帧耗时探针（优化 probe profile 手动运行，不进入常规 CI 门禁）。
//!
//! ```text
//! cargo test --profile probe -p qraft-editor-gpui --test frame_probe -- --ignored --nocapture --test-threads=1
//! ```
//!
//! 口径与 rscode `workbench/scroll_frame_time.rs` 一致：headless `TestAppContext` 下
//! 测量「更新状态 + `window.draw(cx).clear(cx)`」的 CPU 时间，不含 GPU 呈现；同一台机器、
//! 同一构建、预热后取 p50/p95/p99。滚动门禁 8 ms，键入/查找门禁 16 ms。

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, IntoElement, ParentElement, Render,
    Styled, TestAppContext, Window, div, px, size,
};
use qraft_editor::{Marker, Position, Selection};
use qraft_editor_gpui::{CodeEditor, CodeEditorState, Diagnostic, DiagnosticSeverity};

const WINDOW_WIDTH: f32 = 1200.0;
const WINDOW_HEIGHT: f32 = 800.0;
const SCROLL_STEP_PX: f64 = 30.0;
const SCROLL_BUDGET_MS: f64 = 8.0;
const EDIT_BUDGET_MS: f64 = 16.0;

struct FrameHost {
    state: Entity<CodeEditorState>,
}

impl Render for FrameHost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .child(CodeEditor::new(&self.state).h(px(WINDOW_HEIGHT - 20.0)))
    }
}

struct Fixture {
    window: AnyWindowHandle,
    state: Entity<CodeEditorState>,
}

#[derive(Clone, Copy, Debug)]
struct FrameStats {
    median: f64,
    p95: f64,
    p99: f64,
    max: f64,
}

fn frame_stats(samples: &mut [f64]) -> FrameStats {
    samples.sort_by(f64::total_cmp);
    let count = samples.len().max(1);
    let at = |percent: usize| samples[(count * percent / 100).min(count - 1)];
    FrameStats {
        median: samples[(count - 1) / 2],
        p95: at(95),
        p99: at(99),
        max: samples[count - 1],
    }
}

fn report(label: &str, samples: &mut [f64]) -> FrameStats {
    let stats = frame_stats(samples);
    eprintln!(
        "{label} (n={}): median {:.3} ms, p95 {:.3} ms, p99 {:.3} ms, max {:.3} ms",
        samples.len(),
        stats.median,
        stats.p95,
        stats.p99,
        stats.max
    );
    stats
}

fn check_scroll_budget(
    label: &str,
    samples: &mut [f64],
    budget_ms: f64,
) -> Result<FrameStats, String> {
    let stats = report(label, samples);
    if stats.median < budget_ms && stats.p95 < budget_ms && stats.p99 < budget_ms {
        Ok(stats)
    } else {
        Err(format!(
            "{label}: median {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, the gate is {budget_ms} ms",
            stats.median, stats.p95, stats.p99
        ))
    }
}

fn check_edit_budget(
    label: &str,
    samples: &mut [f64],
    budget_ms: f64,
) -> Result<FrameStats, String> {
    let stats = report(label, samples);
    if stats.p95 < budget_ms {
        Ok(stats)
    } else {
        Err(format!(
            "{label}: median {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, the gate is p95 < {budget_ms} ms",
            stats.median, stats.p95, stats.p99
        ))
    }
}

fn plain_source(lines: usize) -> String {
    let mut source = String::with_capacity(lines * 72);
    for index in 0..lines {
        let _ = writeln!(
            source,
            "export function f{index:06}(value: number): string {{ return `value + {index}`; }}"
        );
    }
    source
}

fn cjk_source(lines: usize) -> String {
    let mut source = String::with_capacity(lines * 64);
    for index in 0..lines {
        let _ = writeln!(
            source,
            "const 标题{index:06} = \"中文内容 {index} 号\" + 行号; // 注释"
        );
    }
    source
}

fn open_fixture(
    cx: &mut TestAppContext,
    text: String,
    language: &'static str,
    minimap: bool,
    sticky_scroll: bool,
    diagnostics: Vec<Diagnostic>,
    markers: Vec<Arc<Marker>>,
) -> Fixture {
    cx.update(gpui::init);
    let slot = Rc::new(RefCell::new(None));
    let slot_in = slot.clone();
    let handle = cx.open_window(
        size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)),
        move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value(&text, window, cx);
                state.set_language_name(language, cx);
                state.set_minimap(minimap, cx);
                state.set_sticky_scroll(sticky_scroll, cx);
                state.set_smooth_scrolling(false, cx);
                if !diagnostics.is_empty() {
                    state.set_diagnostics(diagnostics, cx);
                }
                if !markers.is_empty() {
                    state.set_markers(&markers, cx);
                }
                state
            });
            *slot_in.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| FrameHost { state }), window, cx)
        },
    );
    let state = slot.borrow().clone().expect("editor state");
    let window: AnyWindowHandle = handle.into();
    for _ in 0..3 {
        draw_frame(cx, window, |_| {});
    }
    Fixture { window, state }
}

fn draw_frame(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    update: impl FnOnce(&mut App),
) -> f64 {
    cx.update_window(window, |_, window, cx| {
        let profile = std::env::var_os("QRAFT_EDITOR_PROFILE").is_some();
        let update_start = Instant::now();
        update(cx);
        let update_ms = update_start.elapsed().as_secs_f64() * 1000.0;
        let draw_start = Instant::now();
        window.draw(cx).clear(cx);
        let draw_ms = draw_start.elapsed().as_secs_f64() * 1000.0;
        if profile {
            eprintln!("profile frame update {update_ms:.3} ms, draw {draw_ms:.3} ms");
        }
        update_ms + draw_ms
    })
    .expect("window update")
}

fn measure_scroll(cx: &mut TestAppContext, fixture: &Fixture, frames: usize) -> Vec<f64> {
    let mut y = 0.0_f64;
    let mut samples = Vec::with_capacity(frames);
    for _ in 0..frames {
        y += SCROLL_STEP_PX;
        let state = fixture.state.clone();
        let elapsed = draw_frame(cx, fixture.window, move |cx| {
            state.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
        });
        samples.push(elapsed);
    }
    samples
}

fn line_len(source: &str) -> usize {
    source.find('\n').map_or(source.len(), |index| index + 1)
}

#[test]
fn scroll_frame_gate_rejects_slow_tail() {
    let mut ok = vec![2.0; 100];
    assert!(check_scroll_budget("synthetic ok", &mut ok, SCROLL_BUDGET_MS).is_ok());

    let mut slow_tail = vec![2.0; 100];
    slow_tail[..5].fill(9.0);
    let error = check_scroll_budget("synthetic tail", &mut slow_tail, SCROLL_BUDGET_MS)
        .expect_err("slow tail must fail");
    assert!(error.contains("p95"), "{error}");

    let mut slow_median = vec![7.0; 100];
    slow_median[50] = 9.0;
    slow_median.sort_by(f64::total_cmp);
    assert!(check_scroll_budget("synthetic median", &mut slow_median, SCROLL_BUDGET_MS).is_err());
}

#[gpui::test]
#[ignore = "release frame probe"]
fn editor_scroll_frame_time(cx: &mut TestAppContext) {
    let mut failures = Vec::new();
    for (lines, frames) in [(10_000, 300), (100_000, 600)] {
        let fixture = open_fixture(
            cx,
            plain_source(lines),
            "rust",
            false,
            false,
            Vec::new(),
            Vec::new(),
        );
        let mut samples = measure_scroll(cx, &fixture, frames);
        let label = format!("editor_scroll_frame_time[{lines} lines]");
        if let Err(error) = check_scroll_budget(&label, &mut samples, SCROLL_BUDGET_MS) {
            failures.push(error);
        }
    }
    assert!(
        failures.is_empty(),
        "{}",
        failures.join(
            "
"
        )
    );
}

#[gpui::test]
#[ignore = "release frame probe"]
fn non_ascii_editor_scroll_frame_time(cx: &mut TestAppContext) {
    let fixture = open_fixture(
        cx,
        cjk_source(100_000),
        "rust",
        false,
        false,
        Vec::new(),
        Vec::new(),
    );
    let mut samples = measure_scroll(cx, &fixture, 300);
    let label = "non_ascii_editor_scroll_frame_time[100000 lines]";
    assert!(
        check_scroll_budget(label, &mut samples, SCROLL_BUDGET_MS).is_ok(),
        "{label} exceeded {SCROLL_BUDGET_MS} ms"
    );
}

#[gpui::test]
#[ignore = "release frame probe"]
fn decorated_editor_scroll_frame_time(cx: &mut TestAppContext) {
    const LINES: usize = 100_000;
    let source = plain_source(LINES);
    let width = line_len(&source);
    let mut diagnostics = Vec::with_capacity(LINES);
    let mut markers = Vec::with_capacity(LINES);
    for line in 0..LINES {
        let start = line * width;
        diagnostics.push(Diagnostic {
            range: start..start + 8,
            severity: if line % 3 == 0 {
                DiagnosticSeverity::Error
            } else {
                DiagnosticSeverity::Warning
            },
            message: format!("diagnostic {line}"),
        });
        markers.push(Arc::new(Marker {
            owner: "frame-probe".to_string(),
            resource: "file:///frame-probe.rs".to_string(),
            severity: qraft_editor::markers::WARNING,
            message: format!("marker {line}"),
            source: None,
            code: serde_json::Value::Null,
            start_line: line + 1,
            start_column: 1,
            end_line: line + 1,
            end_column: 8,
            tags: Vec::new(),
            related_information: serde_json::Value::Null,
            model_version_id: None,
            origin: None,
        }));
    }
    let fixture = open_fixture(cx, source, "rust", true, true, diagnostics, markers);
    let mut samples = measure_scroll(cx, &fixture, 8);
    let label = "decorated_editor_scroll_frame_time[100000 lines, minimap + sticky]";
    assert!(
        check_scroll_budget(label, &mut samples, SCROLL_BUDGET_MS).is_ok(),
        "{label} exceeded {SCROLL_BUDGET_MS} ms"
    );
}

#[gpui::test]
#[ignore = "release frame probe"]
fn editor_typing_frame_time(cx: &mut TestAppContext) {
    let fixture = open_fixture(
        cx,
        plain_source(100_000),
        "rust",
        true,
        true,
        Vec::new(),
        Vec::new(),
    );
    fixture.state.update(cx, |state, cx| {
        state.set_selection_raw(Selection::caret(Position::new(10, 0)), cx);
    });
    draw_frame(cx, fixture.window, |_| {});
    let mut samples = Vec::with_capacity(100);
    for index in 0..100 {
        let state = fixture.state.clone();
        let elapsed = draw_frame(cx, fixture.window, move |cx| {
            state.update(cx, |state, cx| {
                if index % 11 == 10 {
                    state.backspace(cx);
                } else {
                    state.insert_text("x", cx);
                }
            });
        });
        samples.push(elapsed);
    }
    let label = "editor_typing_frame_time[100000 lines, 100 edits]";
    assert!(
        check_edit_budget(label, &mut samples, EDIT_BUDGET_MS).is_ok(),
        "{label} exceeded p95 {EDIT_BUDGET_MS} ms"
    );
}

#[gpui::test]
#[ignore = "release frame probe"]
fn editor_find_keystroke_frame_time(cx: &mut TestAppContext) {
    let fixture = open_fixture(
        cx,
        plain_source(100_000),
        "rust",
        true,
        true,
        Vec::new(),
        Vec::new(),
    );
    let queries = [
        "f", "fu", "fun", "func", "funct", "functi", "functio", "function",
    ];
    fixture.state.update(cx, |state, cx| {
        state.open_find(false, cx);
        state.set_find_query("f", cx);
    });
    draw_frame(cx, fixture.window, |_| {});
    let mut samples = Vec::with_capacity(96);
    for index in 0..96 {
        let query = queries[index % queries.len()];
        let state = fixture.state.clone();
        let elapsed = draw_frame(cx, fixture.window, move |cx| {
            state.update(cx, |state, cx| state.set_find_query(query, cx));
        });
        samples.push(elapsed);
    }
    let label = "editor_find_keystroke_frame_time[100000 lines, 96 keystrokes]";
    assert!(
        check_edit_budget(label, &mut samples, EDIT_BUDGET_MS).is_ok(),
        "{label} exceeded p95 {EDIT_BUDGET_MS} ms"
    );
}

#[gpui::test]
#[ignore = "release frame probe"]
fn minimap_rebuild_frame_time(cx: &mut TestAppContext) {
    let fixture = open_fixture(
        cx,
        plain_source(100_000),
        "rust",
        true,
        true,
        Vec::new(),
        Vec::new(),
    );
    fixture.state.update(cx, |state, cx| {
        state.set_selection_raw(Selection::caret(Position::new(0, 0)), cx);
    });
    draw_frame(cx, fixture.window, |_| {});
    let mut samples = Vec::with_capacity(60);
    for index in 0..60 {
        let state = fixture.state.clone();
        let elapsed = draw_frame(cx, fixture.window, move |cx| {
            state.update(cx, |state, cx| {
                if index % 2 == 0 {
                    state.insert_text("x", cx);
                } else {
                    state.backspace(cx);
                }
            });
        });
        samples.push(elapsed);
    }
    let stats = report(
        "minimap_rebuild_frame_time[100000 lines, 60 edits]",
        &mut samples,
    );
    assert!(
        stats.p95 < EDIT_BUDGET_MS,
        "minimap rebuild p95 {:.2} ms exceeds {EDIT_BUDGET_MS} ms",
        stats.p95
    );
}

#[gpui::test]
#[ignore = "release frame probe"]
fn range_decorations_scroll_frame_time(cx: &mut TestAppContext) {
    const LINES: usize = 100_000;
    let source = plain_source(LINES);
    let width = line_len(&source);
    let fixture = open_fixture(cx, source, "rust", false, false, Vec::new(), Vec::new());
    let decorations: Vec<qraft_editor_gpui::RangeDecoration> = (0..LINES)
        .filter(|line| line % 5 == 0)
        .map(|line| {
            let start = line * width;
            qraft_editor_gpui::RangeDecoration::new(start..start + 5)
                .with_style(qraft_editor_gpui::RangeDecorationStyle::Frame)
                .with_color(gpui::hsla(0.6, 0.6, 0.5, 0.4))
        })
        .collect();
    let highlights: Vec<(std::ops::Range<usize>, gpui::Hsla)> = (0..LINES)
        .filter(|line| line % 5 == 1)
        .map(|line| {
            let start = line * width;
            (start + 2..start + 6, gpui::hsla(0.1, 0.8, 0.5, 0.3))
        })
        .collect();
    fixture.state.update(cx, |state, cx| {
        state.create_range_decorations_collection(decorations, cx);
        state.set_match_highlights(highlights, cx);
    });
    draw_frame(cx, fixture.window, |_| {});
    let mut samples = measure_scroll(cx, &fixture, 20);
    let label = "range_decorations_scroll_frame_time[100000 lines, 40k decorations/highlights]";
    assert!(
        check_scroll_budget(label, &mut samples, SCROLL_BUDGET_MS).is_ok(),
        "{label} exceeded {SCROLL_BUDGET_MS} ms"
    );
}
