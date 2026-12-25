//! 文档行到 UTF-16 偏移的换算缓存。
//!
//! 对应 rscode `editor/utf16_offsets.rs`（Apache-2.0）：按行缓存每行的 UTF-16 长度，
//! 每 128 行分块保存长度和，支持按行区间增删后的局部重建，供扩展宿主 / IME /
//! 平台文本输入做行列与 UTF-16 偏移的互相换算。

use std::ops::Range;

/// 每个分块缓存的行数，与 rscode 一致。
const LINES_PER_CHUNK: usize = 128;

/// 缓存的每行 UTF-16 长度与分块和。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Utf16Offsets {
    lengths: Vec<usize>,
    chunk_units: Vec<usize>,
}

impl Utf16Offsets {
    /// 用文档各行构建缓存。
    #[must_use]
    pub fn new(lines: &[String]) -> Self {
        let lengths: Vec<usize> = lines.iter().map(|line| utf16_len(line)).collect();
        let mut offsets = Self {
            lengths,
            chunk_units: Vec::new(),
        };
        offsets.recompute_chunks();
        offsets
    }

    fn recompute_chunks(&mut self) {
        self.chunk_units = self
            .lengths
            .chunks(LINES_PER_CHUNK)
            .map(|chunk| chunk.iter().sum())
            .collect();
    }

    /// 当前缓存的行数。
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.lengths.len()
    }

    /// 第 `line` 行行首的 UTF-16 偏移；行尾按 `eol_len` 个 UTF-16 单位计算。
    #[must_use]
    pub fn line_start(&self, line: usize, eol_len: usize) -> usize {
        if line == 0 || self.lengths.is_empty() {
            return 0;
        }
        let line = line.min(self.lengths.len());
        let chunk = line / LINES_PER_CHUNK;
        let before: usize = self.chunk_units[..chunk].iter().sum();
        let within: usize = self.lengths[chunk * LINES_PER_CHUNK..line].iter().sum();
        before + within + line * eol_len
    }

    /// UTF-16 偏移到 `(行, 行内 UTF-16 列)`；落在换行符上的偏移归到该行行尾。
    #[must_use]
    pub fn line_and_column(&self, offset: usize, eol_len: usize) -> (usize, usize) {
        if self.lengths.is_empty() {
            return (0, 0);
        }
        let total = self.lengths.iter().sum::<usize>() + (self.lengths.len() - 1) * eol_len;
        let offset = offset.min(total);
        let mut remaining = offset;
        let mut line = 0;
        for (chunk_index, chunk) in self.lengths.chunks(LINES_PER_CHUNK).enumerate() {
            let chunk_span = self.chunk_units[chunk_index] + chunk.len() * eol_len;
            if remaining >= chunk_span {
                remaining -= chunk_span;
                line += chunk.len();
                continue;
            }
            for &length in chunk {
                if remaining < length + eol_len {
                    return (line, remaining.min(length));
                }
                remaining -= length + eol_len;
                line += 1;
            }
        }
        let last = self.lengths.len() - 1;
        (last, self.lengths[last])
    }

    /// 用 `lines` 替换 `range` 行对应的 UTF-16 长度。
    pub fn replace<'a>(&mut self, range: Range<usize>, lines: impl Iterator<Item = &'a str>) {
        let start = range.start.min(self.lengths.len());
        let end = range.end.min(self.lengths.len());
        let replacement: Vec<usize> = lines.map(utf16_len).collect();
        self.lengths.splice(start..end, replacement);
        self.recompute_chunks();
    }
}

fn utf16_len(line: &str) -> usize {
    if line.is_ascii() {
        line.len()
    } else {
        line.encode_utf16().count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets_follow_chunk_boundaries_and_line_count_changes() {
        let mut lines: Vec<String> = (0..400).map(|line| format!("{line} é😀")).collect();
        let mut index = Utf16Offsets::new(&lines);
        for (range, replacement) in [
            (0..1, "x"),
            (127..259, "😀\n\nx"),
            (128..129, "one\ntwo\nthree"),
            (269..271, "😀"),
            (0..270, "é\n😀"),
        ] {
            index.replace(range.clone(), replacement.split('\n'));
            lines.splice(range, replacement.split('\n').map(String::from));
            for eol_len in [1, 2] {
                let mut expected = 0;
                for (line, text) in lines.iter().enumerate() {
                    assert_eq!(index.line_start(line, eol_len), expected, "line {line}");
                    let length = text.encode_utf16().count();
                    for column in 0..length + eol_len {
                        assert_eq!(
                            index.line_and_column(expected + column, eol_len),
                            (line, column.min(length))
                        );
                    }
                    expected += length + eol_len;
                }
            }
        }
    }

    #[test]
    fn empty_document_and_clamping_are_safe() {
        let index = Utf16Offsets::new(&[]);
        assert_eq!(index.line_count(), 0);
        assert_eq!(index.line_start(0, 1), 0);
        assert_eq!(index.line_and_column(42, 1), (0, 0));
        let index = Utf16Offsets::new(&["a".to_string(), "b".to_string()]);
        assert_eq!(index.line_start(1, 1), 2);
        assert_eq!(index.line_and_column(999, 1), (1, 1));
    }
}
