//! Markdown 扩展预处理（Rune 壳本地）：front matter 属性表、GitHub alerts 与任务清单勾选回写。
//!
//! rune-kit `Markdown` 仅启用 tables/strike/tasks；这里在不改上游的前提下做纯文本预处理，
//! 保持偏移映射可回溯到原始源码，供预览与 Rich 模式共用。

use crate::i18n::{Lang, bi};
use crate::logic::markdown::{Block, ImageSize, InlineRun};
use std::collections::BTreeMap;

/// 收集文档中所有图片的 `=WxH` 尺寸约束，键为 `(src, alt)`。
#[must_use]
pub fn image_sizes(source: &str) -> BTreeMap<(String, String), ImageSize> {
    let mut out = BTreeMap::new();
    collect_image_sizes(&crate::logic::markdown::parse_markdown(source), &mut out);
    out
}

fn collect_image_sizes(blocks: &[Block], out: &mut BTreeMap<(String, String), ImageSize>) {
    for block in blocks {
        match block {
            Block::Heading { runs, .. } | Block::Paragraph(runs) => {
                for run in runs {
                    push_run_image_size(run, out);
                }
            }
            Block::Quote(inner) => collect_image_sizes(inner, out),
            Block::List { items, .. } => {
                for item in items {
                    collect_image_sizes(&item.blocks, out);
                }
            }
            _ => {}
        }
    }
}

fn push_run_image_size(run: &InlineRun, out: &mut BTreeMap<(String, String), ImageSize>) {
    if let (Some(src), Some(size)) = (run.image.as_ref(), run.image_size) {
        out.insert((src.clone(), run.text.clone()), size);
    }
}

/// front matter 一条键值（只做一级 `key: value` 宽容提取，与 Tauri `stripFrontMatter` 同口径）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontMatterEntry {
    pub key: String,
    pub value: String,
}

/// 剥离首部 YAML front matter；返回（属性条目，正文切片）。未闭合时原样返回。
#[must_use]
pub fn split_front_matter(source: &str) -> (Option<Vec<FrontMatterEntry>>, &str) {
    let Some(first) = source.split_inclusive('\n').next() else {
        return (None, source);
    };
    if first.trim() != "---" {
        return (None, source);
    }
    let mut entries = Vec::new();
    let mut consumed = first.len();
    for line in source[first.len()..].split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            let body_start = consumed + line.len();
            return (Some(entries), &source[body_start..]);
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            let key = key.trim();
            if !key.is_empty() && !key.starts_with('#') && !key.starts_with('-') {
                let value = value
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string();
                entries.push(FrontMatterEntry {
                    key: key.to_string(),
                    value,
                });
            }
        }
        consumed += line.len();
    }
    (None, source)
}

/// 把 `> [!NOTE]` 一类 GitHub alert 首行转成 `> **标签**`（runes-kit 支持 blockquote + 粗体）。
#[must_use]
pub fn transform_alerts(source: &str, lang: Lang) -> String {
    let mut out = String::with_capacity(source.len() + 32);
    let mut fence: Option<&'static str> = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            out.push_str(line);
            if trimmed.starts_with(marker) {
                fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") {
            fence = Some("```");
            out.push_str(line);
            continue;
        }
        if trimmed.starts_with("~~~") {
            fence = Some("~~~");
            out.push_str(line);
            continue;
        }
        let lower = line.to_ascii_lowercase();
        let mut replaced = false;
        for (tag, zh, en) in [
            ("note", "注意", "Note"),
            ("tip", "提示", "Tip"),
            ("important", "重要", "Important"),
            ("warning", "警告", "Warning"),
            ("caution", "小心", "Caution"),
        ] {
            let needle = format!("[!{tag}]");
            if let Some(pos) = lower.find(&needle) {
                out.push_str(&line[..pos]);
                out.push_str("**");
                out.push_str(bi(lang, zh, en));
                out.push_str("**");
                out.push_str(&line[pos + needle.len()..]);
                replaced = true;
                break;
            }
        }
        if !replaced {
            out.push_str(line);
        }
    }
    out
}

/// 预览预处理：剥离 front matter → 白名单内联 HTML 转换 → GitHub alert 标签化。
#[must_use]
pub fn preview_markdown(source: &str, lang: Lang) -> (Option<Vec<FrontMatterEntry>>, String) {
    let (front_matter, body) = split_front_matter(source);
    let converted = crate::logic::html::inline_html_to_markdown(body);
    (front_matter, transform_alerts(&converted, lang))
}

/// 列出源码中 GFM 任务清单 `[` 的字节偏移（跳过围栏代码；支持引用与有序/无序列表）。
#[must_use]
pub fn task_marker_offsets(source: &str) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut byte = 0_usize;
    let mut fence: Option<&'static str> = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            if trimmed.starts_with(marker) {
                fence = None;
            }
            byte += line.len();
            continue;
        }
        if trimmed.starts_with("```") {
            fence = Some("```");
            byte += line.len();
            continue;
        }
        if trimmed.starts_with("~~~") {
            fence = Some("~~~");
            byte += line.len();
            continue;
        }
        let mut rest = trimmed;
        while let Some(after) = rest.strip_prefix('>') {
            rest = after.trim_start();
        }
        let marker_len =
            if rest.starts_with("- ") || rest.starts_with("* ") || rest.starts_with("+ ") {
                2
            } else {
                let digits = rest.chars().take_while(char::is_ascii_digit).count();
                if digits > 0
                    && rest
                        .as_bytes()
                        .get(digits)
                        .is_some_and(|byte| *byte == b'.' || *byte == b')')
                    && rest.as_bytes().get(digits + 1) == Some(&b' ')
                {
                    digits + 2
                } else {
                    0
                }
            };
        if marker_len > 0 {
            let tail = &rest[marker_len..];
            let marker = tail.as_bytes();
            if marker.len() >= 3
                && marker[0] == b'['
                && marker[2] == b']'
                && matches!(marker[1], b' ' | b'x' | b'X' | b'~')
            {
                let prefix = line.len() - rest.len();
                offsets.push(byte + prefix + marker_len);
            }
        }
        byte += line.len();
    }
    offsets
}

/// 预览任务框点击后回写源码：按「预览文本中第 n 个任务标记」映射回原始源码对应标记。
#[must_use]
pub fn toggle_task_marker(
    source: &str,
    preview_source: &str,
    preview_offset: usize,
    checked: bool,
) -> Option<String> {
    let preview_offsets = task_marker_offsets(preview_source);
    let ordinal = preview_offsets
        .iter()
        .position(|&offset| offset == preview_offset)?;
    let source_offsets = task_marker_offsets(source);
    let offset = *source_offsets.get(ordinal)?;
    let index = offset + 1;
    let mut bytes = source.as_bytes().to_vec();
    if index >= bytes.len() {
        return None;
    }
    bytes[index] = if checked { b'x' } else { b' ' };
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_splits_and_keeps_body() {
        let source = "---\ntitle: \"Qraft\"\ntags: [a, b]\n---\n# Body\n";
        let (entries, body) = split_front_matter(source);
        let entries = entries.expect("front matter");
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0],
            FrontMatterEntry {
                key: "title".into(),
                value: "Qraft".into()
            }
        );
        assert_eq!(entries[1].key, "tags");
        assert_eq!(body, "# Body\n");
        assert!(split_front_matter("# no fm\n").0.is_none());
        assert!(split_front_matter("---\ntitle: x\n").0.is_none());
    }

    #[test]
    fn alerts_transform_bilingual_and_skip_code() {
        let source = "> [!NOTE]\n> body\n\n```\n> [!WARNING]\n```\n";
        let zh = transform_alerts(source, Lang::ZhCn);
        assert!(zh.contains("> **注意**"));
        assert!(zh.contains("> [!WARNING]"), "code fence untouched");
        let en = transform_alerts("> [!tip] hi\n", Lang::EnUs);
        assert_eq!(en, "> **Tip** hi\n");
    }

    #[test]
    fn preview_strips_front_matter_before_html_and_alerts() {
        let (entries, preview) = preview_markdown(
            "---\ntitle: Demo\n---\n# H\n<b>x</b>\n> [!NOTE]\n",
            Lang::EnUs,
        );
        assert_eq!(entries.expect("entries").len(), 1);
        assert!(preview.contains("# H"));
        assert!(preview.contains("**x**"));
        assert!(preview.contains("> **Note**"));
        assert!(!preview.contains("title: Demo"));
    }

    #[test]
    fn task_markers_cover_nested_lists_and_skip_fences() {
        let source = "```\n- [ ] fenced\n```\n- [ ] one\n  - [x] sub\n> 1. [~] quoted\n";
        let offsets = task_marker_offsets(source);
        assert_eq!(offsets.len(), 3);
        assert_eq!(&source[offsets[0]..offsets[0] + 3], "[ ]");
        assert_eq!(&source[offsets[1]..offsets[1] + 3], "[x]");
        assert_eq!(&source[offsets[2]..offsets[2] + 3], "[~]");
    }

    #[test]
    fn image_sizes_reads_typora_size_from_nested_blocks() {
        let sizes = image_sizes(
            "![alt](img.png \"=120x60\")\n\n> - ![nested](a.png \"caption = 80x\")\n\n![plain](b.png)\n",
        );
        assert_eq!(
            sizes.get(&("img.png".to_string(), "alt".to_string())),
            Some(&ImageSize {
                width: Some(120),
                height: Some(60)
            })
        );
        assert_eq!(
            sizes.get(&("a.png".to_string(), "nested".to_string())),
            Some(&ImageSize {
                width: Some(80),
                height: None
            })
        );
        assert_eq!(sizes.len(), 2);
    }

    #[test]
    fn toggle_maps_preview_offset_back_to_original() {
        let source = "---\ntitle: x\n---\n<b>bold</b>\n- [ ] task\n";
        let (_, preview) = preview_markdown(source, Lang::EnUs);
        let offsets = task_marker_offsets(&preview);
        let next = toggle_task_marker(source, &preview, offsets[0], true).expect("toggle");
        assert!(next.contains("- [x] task"));
        assert!(next.starts_with("---\ntitle: x\n---"));
        let (_, preview2) = preview_markdown(&next, Lang::EnUs);
        let offsets2 = task_marker_offsets(&preview2);
        let back = toggle_task_marker(&next, &preview2, offsets2[0], false).expect("untoggle");
        assert!(back.contains("- [ ] task"));
    }
}
