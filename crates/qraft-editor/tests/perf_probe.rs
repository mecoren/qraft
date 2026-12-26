//! 编辑器模型热路径基线探针（非门禁，手动运行）：
//! `cargo test --release -p qraft-editor --test perf_probe -- --ignored --nocapture`
//!
//! 只测真实公开 API 的完整执行路径，所有返回值经 `black_box` 消费，避免把
//! 「读取缓存值」与「全量扫描」混比，也避免优化器消去被测循环。

#![allow(
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::missing_const_for_fn,
    clippy::expect_used
)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use qraft_editor::config::LanguageConfig;
use qraft_editor::section_headers::{FindOptions, RegionMarkers, find_section_headers};
use qraft_editor::{
    BracketMatch, FindOptions as SearchOptions, Position, TextDocument, find_matches_limited,
    indent_guides, matching_bracket, sticky_scope_headers, wrap_line,
};

const SIZES: [usize; 3] = [10_000, 100_000, 1_000_000];
const WRAP_WIDTH: usize = 80;

fn percentile(sorted: &[Duration], percent: usize) -> Duration {
    let index = (sorted.len() - 1) * percent / 100;
    sorted[index]
}

fn measure<R>(iterations: usize, mut run: impl FnMut() -> R) -> (Duration, Duration) {
    for _ in 0..2 {
        black_box(run());
    }
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        let output = run();
        samples.push(start.elapsed());
        black_box(output);
    }
    samples.sort_unstable();
    (percentile(&samples, 50), percentile(&samples, 95))
}

fn format_duration(duration: Duration) -> String {
    let micros = duration.as_secs_f64() * 1e6;
    if micros >= 1_000.0 {
        format!("{:.3} ms", micros / 1_000.0)
    } else {
        format!("{micros:.2} us")
    }
}

fn report(label: &str, lines: usize, iterations: usize, p50: Duration, p95: Duration) {
    println!(
        "[{lines:>7} lines] {label:<28} p50={:<12} p95={:<12} (n={iterations})",
        format_duration(p50),
        format_duration(p95),
    );
}

fn build_lines(lines: usize) -> String {
    let mut text = String::with_capacity(lines * 44);
    for index in 0..lines {
        if index > 0 {
            text.push('\n');
        }
        if index % 200 == 0 {
            text.push_str("// #region section_");
            text.push_str(&index.to_string());
            continue;
        }
        text.push_str("    let value_");
        text.push_str(&index.to_string());
        text.push_str(" = compute_value(index, \"needle\");");
    }
    text
}

#[test]
#[ignore = "性能探针，手动运行"]
fn editor_hot_path_benchmark() {
    for lines_count in SIZES {
        let iterations = if lines_count >= 1_000_000 { 3 } else { 5 };
        let text = build_lines(lines_count);
        let document = TextDocument::from_text(&text);
        let lines = document.lines();
        assert_eq!(lines.len(), lines_count);

        let (p50, p95) = measure(iterations, || {
            let levels = indent_guides(black_box(lines), 4, 4, false);
            assert_eq!(levels.len(), lines.len());
            levels
        });
        report(
            "indent_guides(full scan)",
            lines_count,
            iterations,
            p50,
            p95,
        );

        let (p50, p95) = measure(iterations, || {
            sticky_scope_headers(lines, lines.len() - 1, 3)
        });
        report("sticky scope_headers", lines_count, iterations, p50, p95);

        let region = RegionMarkers::new(r"^\s*//\s*#region\b", "").expect("region regex");
        let options = FindOptions {
            region_start: Some(&region),
            mark_regex: None,
            block_comment: None,
        };
        let (p50, p95) = measure(iterations, || {
            find_section_headers(black_box(lines), &options)
        });
        report("section_headers(region)", lines_count, iterations, p50, p95);

        let (p50, p95) = measure(iterations, || {
            let mut total = 0usize;
            for line in lines.iter().take(lines_count.min(100_000)) {
                let ranges = wrap_line(black_box(line), WRAP_WIDTH, 4);
                total = total.wrapping_add(ranges.len());
            }
            total
        });
        report("wrap_line(all/<=100k)", lines_count, iterations, p50, p95);

        let search = SearchOptions {
            case_sensitive: true,
            whole_word: true,
            regex: false,
        };
        let (p50, p95) = measure(iterations, || {
            find_matches_limited(black_box(&document), "needle", search, 19_999)
                .expect("literal search")
        });
        report("find_matches_limited", lines_count, iterations, p50, p95);
    }

    let bracket_text = format!("fn main() {{\n{}}}\n", "    let x = 1;\n".repeat(1_998));
    let bracket_document = TextDocument::with_config(
        &bracket_text,
        LanguageConfig::for_id("rust"),
        qraft_editor::config::Indentation::default(),
        None,
    );
    let pairs = &bracket_document.language.bracket_pairs;
    let open = Position::new(0, 10);
    let iterations = 20;
    let (p50, p95) = measure(iterations, || {
        let matched: Option<BracketMatch> =
            matching_bracket(black_box(&bracket_document), open, pairs);
        assert_eq!(matched.map(|pair| pair.close.line), Some(1_999));
        matched
    });
    report("matching_bracket(2000 lines)", 2_000, iterations, p50, p95);
}
