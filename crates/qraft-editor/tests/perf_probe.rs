//! 编辑器热路径性能探针（非门禁，手动运行）：
//! `cargo test --release -p qraft-editor --test perf_probe -- --ignored --nocapture`
//!
//! 比较「每帧全量扫描」旧路径与「按版本/位置缓存命中」新路径在 10 万行文档上的耗时。

#![allow(clippy::print_stdout, clippy::cast_precision_loss)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use qraft_editor::{
    BracketMatch, Position, TextDocument, active_indent_guide, indent_guides, matching_bracket,
    sticky_scope_headers,
};

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[samples.len() / 2]
}

fn per_call_ns(total: Duration, calls: u64) -> f64 {
    total.as_secs_f64() * 1e9 / calls as f64
}

fn measure(iterations: usize, mut run: impl FnMut()) -> Duration {
    let mut samples = Vec::with_capacity(iterations);
    for _ in 0..iterations {
        let start = Instant::now();
        run();
        samples.push(start.elapsed());
    }
    median(samples)
}

#[test]
#[ignore = "性能探针，手动运行"]
fn editor_hot_path_benchmark() {
    // 1) 缩进参考线：每帧全量扫描 vs 缓存后的 O(1) 读取 + 活动范围计算。
    let indent_text: String = (0..100_000)
        .map(|index| format!("{}let value_{index} = {index};", "    ".repeat(index % 4)))
        .collect::<Vec<_>>()
        .join("\n");
    let indent_document = TextDocument::from_text(&indent_text);
    let lines = indent_document.lines();
    let full_scan = measure(5, || {
        let levels = indent_guides(black_box(lines), 4, 4, false);
        assert_eq!(levels.len(), lines.len());
    });
    let levels = indent_guides(lines, 4, 4, false);
    let lookup_total = measure(10, || {
        let mut sink = 0usize;
        for index in 0..100_000 {
            let active = active_indent_guide(black_box(&levels), black_box(90_000 + index % 8));
            sink = sink.wrapping_add(active.1);
        }
        black_box(sink);
    });
    let lookup_ns = per_call_ns(lookup_total, 1_000_000);
    println!(
        "indent_guides(100k lines): full_scan={full_scan:?}, cached_lookup={lookup_ns:.2}ns, speedup={:.0}x",
        full_scan.as_secs_f64() * 1e9 / lookup_ns.max(1e-9)
    );

    // 2) 吸顶作用域的缩进回退扫描 vs 缓存命中（一次克隆头部行数组）。
    let sticky_text = format!("root\n{}", "        body\n".repeat(99_999).trim_end());
    let sticky_document = TextDocument::from_text(&sticky_text);
    let sticky_lines = sticky_document.lines();
    let sticky_scan = measure(5, || {
        let headers = sticky_scope_headers(black_box(sticky_lines), 99_998, 3);
        assert_eq!(headers.first().copied(), Some(0));
    });
    let cached_headers = vec![0usize];
    let sticky_cached_total = measure(10, || {
        let mut sink = 0usize;
        for _ in 0..100_000 {
            let headers = cached_headers.clone();
            sink = sink.wrapping_add(black_box(&headers).first().copied().unwrap_or(0));
        }
        black_box(sink);
    });
    let sticky_cached_ns = per_call_ns(sticky_cached_total, 1_000_000);
    println!(
        "sticky_scope_headers(100k lines): scan={sticky_scan:?}, cache_hit={sticky_cached_ns:.2}ns, speedup={:.0}x",
        sticky_scan.as_secs_f64() * 1e9 / sticky_cached_ns.max(1e-9)
    );

    // 3) 大块括号匹配：单次扫描上限 2000 行 vs 缓存命中（Copy）。
    let bracket_text = format!("fn main() {{\n{}}}\n", "    let x = 1;\n".repeat(1_998));
    let bracket_document = TextDocument::with_config(
        &bracket_text,
        qraft_editor::config::LanguageConfig::for_id("rust"),
        qraft_editor::config::Indentation::default(),
        None,
    );
    let pairs = &bracket_document.language.bracket_pairs;
    let open = Position::new(0, 10);
    let scan = measure(20, || {
        let matched = matching_bracket(black_box(&bracket_document), open, pairs);
        assert_eq!(matched.map(|pair| pair.close.line), Some(1_999));
    });
    let cached: Option<BracketMatch> = matching_bracket(&bracket_document, open, pairs);
    let cache_total = measure(10, || {
        let mut sink = 0usize;
        for _ in 0..100_000 {
            let matched = black_box(cached);
            sink = sink.wrapping_add(matched.map_or(0, |pair| pair.close.line));
        }
        black_box(sink);
    });
    let cache_ns = per_call_ns(cache_total, 1_000_000);
    println!(
        "matching_bracket(2000-line block): scan={scan:?}, cache_hit={cache_ns:.2}ns, speedup={:.0}x",
        scan.as_secs_f64() * 1e9 / cache_ns.max(1e-9)
    );
}
