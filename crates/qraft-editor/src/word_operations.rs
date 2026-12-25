//! 词移动、词删除与词选择（`WordOperations` / `WordPartOperations`）。
//!
//! 移植自 rscode `editor/word_operations.rs`：`editor.wordSeparators` 与
//! `editor.wordSegmenterLocales`（ICU 词典分词）决定词边界；列号为字符索引。

use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakInvariantOptions;

use crate::selection::{Position, Selection};

/// `USUAL_WORD_SEPARATORS`（`editor.wordSeparators` 默认值）。
pub const DEFAULT_WORD_SEPARATORS: &str = "`~!@#$%^&*()-=+[{]}\\|;:'\",.<>/?";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CharClass {
    Regular,
    Whitespace,
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WordType {
    Regular,
    Separator,
}

#[derive(Clone, Copy, Debug)]
struct Word {
    start: usize,
    end: usize,
    kind: WordType,
    next: CharClass,
}

/// 词移动的落点语义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordNavigation {
    /// 词的开头。
    WordStart,
    /// 跳过单个分隔符组成的词（`a.b` 的 `.`）。
    WordStartFast,
    /// 词的结尾。
    WordEnd,
    /// 无障碍模式：跳过分隔符，停在真正的词边界。
    WordAccessibility,
}

/// `WordCharacterClassifier`：空格/制表符为空白，`separators` 为分隔符，其余为词字符；
/// 带 `segmenter_locales` 时 ICU 词典分词得到的词段作为独立词。
#[derive(Clone, Debug)]
pub struct WordClassifier {
    separators: Vec<char>,
    segment: bool,
}

impl Default for WordClassifier {
    fn default() -> Self {
        Self::new(DEFAULT_WORD_SEPARATORS, &[])
    }
}

impl WordClassifier {
    /// 构造分类器；`segmenter_locales` 非空时启用 ICU 词典分词。
    #[must_use]
    pub fn new(separators: &str, segmenter_locales: &[String]) -> Self {
        Self {
            separators: separators.chars().collect(),
            segment: !segmenter_locales.is_empty(),
        }
    }

    /// 按宿主设置（`editor.wordSeparators` 与 `editor.wordSegmenterLocales`）构造。
    #[must_use]
    pub fn from_settings(separators: Option<&str>, segmenter_locales: &[String]) -> Self {
        Self::new(
            separators.unwrap_or(DEFAULT_WORD_SEPARATORS),
            &validate_segmenter_locales(segmenter_locales),
        )
    }

    fn get(&self, c: char) -> CharClass {
        match c {
            ' ' | '\t' => CharClass::Whitespace,
            c if self.separators.contains(&c) => CharClass::Separator,
            _ => CharClass::Regular,
        }
    }

    fn intl_words(&self, line: &[char]) -> Vec<(usize, usize)> {
        if !self.segment {
            return Vec::new();
        }
        let text: String = line.iter().collect();
        let char_index = |byte: usize| text[..byte].chars().count();
        let segmenter = WordSegmenter::new_dictionary(WordBreakInvariantOptions::default());
        let mut breaks = segmenter.segment_str(&text);
        let mut words = Vec::new();
        let mut start = breaks.next().unwrap_or(0);
        while let Some(end) = breaks.next() {
            if breaks.is_word_like() {
                words.push((char_index(start), char_index(end)));
            }
            start = end;
        }
        words
    }

    fn previous_intl_word(&self, line: &[char], offset: Option<usize>) -> Option<(usize, usize)> {
        let offset = offset?;
        self.intl_words(line)
            .into_iter()
            .take_while(|&(start, _)| start <= offset)
            .last()
    }

    fn next_intl_word(&self, line: &[char], offset: usize) -> Option<(usize, usize)> {
        self.intl_words(line)
            .into_iter()
            .find(|&(start, _)| start >= offset)
    }
}

/// 过滤不合法的 BCP 47 locale，保留 ICU 能解析的。
#[must_use]
pub fn validate_segmenter_locales(locales: &[String]) -> Vec<String> {
    locales
        .iter()
        .filter(|locale| icu_locale_core::Locale::try_from_str(locale).is_ok())
        .cloned()
        .collect()
}

fn chars(lines: &[String], line: usize) -> Vec<char> {
    lines[line].chars().collect()
}

fn is_whitespace(c: char) -> bool {
    c == ' ' || c == '\t'
}

fn previous_word(line: &[char], classifier: &WordClassifier, column: usize) -> Option<Word> {
    let mut kind = None;
    let previous_intl = classifier.previous_intl_word(line, column.checked_sub(1));
    for index in (0..column).rev() {
        let class = classifier.get(line[index]);
        if let Some((start, end)) = previous_intl.filter(|&(start, _)| start == index) {
            return Some(Word {
                start,
                end,
                kind: WordType::Regular,
                next: class,
            });
        }
        let word = |kind| {
            Some(Word {
                start: index + 1,
                end: end_of_word(line, classifier, kind, index + 1),
                kind,
                next: class,
            })
        };
        match class {
            CharClass::Regular if kind == Some(WordType::Separator) => {
                return word(WordType::Separator);
            }
            CharClass::Regular => kind = Some(WordType::Regular),
            CharClass::Separator if kind == Some(WordType::Regular) => {
                return word(WordType::Regular);
            }
            CharClass::Separator => kind = Some(WordType::Separator),
            CharClass::Whitespace => {
                if let Some(kind) = kind {
                    return word(kind);
                }
            }
        }
    }
    kind.map(|kind| Word {
        start: 0,
        end: end_of_word(line, classifier, kind, 0),
        kind,
        next: CharClass::Whitespace,
    })
}

fn end_of_word(line: &[char], classifier: &WordClassifier, kind: WordType, start: usize) -> usize {
    let next_intl = classifier.next_intl_word(line, start);
    for (index, &c) in line.iter().enumerate().skip(start) {
        if next_intl.is_some_and(|(_, end)| index == end) {
            return index;
        }
        match (classifier.get(c), kind) {
            (CharClass::Whitespace, _)
            | (CharClass::Separator, WordType::Regular)
            | (CharClass::Regular, WordType::Separator) => return index,
            _ => {}
        }
    }
    line.len()
}

fn next_word(line: &[char], classifier: &WordClassifier, column: usize) -> Option<Word> {
    let mut kind = None;
    let next_intl = classifier.next_intl_word(line, column);
    for (index, &c) in line.iter().enumerate().skip(column) {
        let class = classifier.get(c);
        if let Some((start, end)) = next_intl.filter(|&(start, _)| start == index) {
            return Some(Word {
                start,
                end,
                kind: WordType::Regular,
                next: class,
            });
        }
        let word = |kind| {
            Some(Word {
                start: start_of_word(line, classifier, kind, index - 1),
                end: index,
                kind,
                next: class,
            })
        };
        match class {
            CharClass::Regular if kind == Some(WordType::Separator) => {
                return word(WordType::Separator);
            }
            CharClass::Regular => kind = Some(WordType::Regular),
            CharClass::Separator if kind == Some(WordType::Regular) => {
                return word(WordType::Regular);
            }
            CharClass::Separator => kind = Some(WordType::Separator),
            CharClass::Whitespace => {
                if let Some(kind) = kind {
                    return word(kind);
                }
            }
        }
    }
    kind.map(|kind| Word {
        start: start_of_word(line, classifier, kind, line.len() - 1),
        end: line.len(),
        kind,
        next: CharClass::Whitespace,
    })
}

fn start_of_word(
    line: &[char],
    classifier: &WordClassifier,
    kind: WordType,
    start: usize,
) -> usize {
    let previous_intl = classifier.previous_intl_word(line, Some(start));
    for index in (0..=start).rev() {
        if previous_intl.is_some_and(|(intl_start, _)| index == intl_start) {
            return index;
        }
        match (classifier.get(line[index]), kind) {
            (CharClass::Whitespace, _)
            | (CharClass::Separator, WordType::Regular)
            | (CharClass::Regular, WordType::Separator) => return index + 1,
            _ => {}
        }
    }
    0
}

fn is_lone_separator(word: &Word) -> bool {
    word.kind == WordType::Separator
        && word.end - word.start == 1
        && word.next == CharClass::Regular
}

/// 光标处的完整词范围（char 列）。
#[must_use]
pub fn word_at_position(
    classifier: &WordClassifier,
    line: &str,
    column: usize,
) -> Option<std::ops::Range<usize>> {
    let text: Vec<char> = line.chars().collect();
    let touches =
        |word: &Word| word.kind == WordType::Regular && word.start <= column && column <= word.end;
    let word = previous_word(&text, classifier, column)
        .filter(touches)
        .or_else(|| next_word(&text, classifier, column).filter(touches))?;
    Some(word.start..word.end)
}

/// 双击 / 拖拽的词选择（`WordOperations.word`）。
#[must_use]
pub fn word(
    classifier: &WordClassifier,
    lines: &[String],
    selection_start: Option<(Position, Position)>,
    position: Position,
) -> ((Position, Position), Position) {
    let text = chars(lines, position.line);
    let at = |column| Position::new(position.line, column);
    let column = position.column;
    let previous = previous_word(&text, classifier, column);
    let next = next_word(&text, classifier, column);
    let Some(start) = selection_start else {
        let touches = |word: &Word| match word.kind {
            WordType::Regular => word.start <= column && column <= word.end,
            WordType::Separator => word.start <= column && column < word.end,
        };
        let (start, end) = match (previous.filter(touches), next.filter(touches)) {
            (Some(word), _) | (None, Some(word)) => (word.start, word.end),
            (None, None) => (
                previous.map_or(0, |word| word.end),
                next.map_or(text.len(), |word| word.start),
            ),
        };
        return ((at(start), at(end)), at(end));
    };
    let inside =
        |word: &Word| word.kind == WordType::Regular && word.start < column && column < word.end;
    let (word_start, word_end) = match previous.filter(inside).or_else(|| next.filter(inside)) {
        Some(word) => (word.start, word.end),
        None => (column, column),
    };
    let contains = |position: Position| start.0 <= position && position <= start.1;
    let head = if contains(position) {
        at(start.1.column)
    } else if position <= start.0 {
        if contains(at(word_start)) {
            at(start.1.column)
        } else {
            at(word_start)
        }
    } else if contains(at(word_end)) {
        at(start.0.column)
    } else {
        at(word_end)
    };
    (start, head)
}

/// `moveWordLeft`。
#[must_use]
pub fn move_word_left(
    classifier: &WordClassifier,
    lines: &[String],
    position: Position,
    navigation: WordNavigation,
    has_multicursor: bool,
) -> Position {
    let Position {
        mut line,
        mut column,
    } = position;
    if column == 0 && line > 0 {
        line -= 1;
        column = lines[line].chars().count();
    }
    let text = chars(lines, line);
    let mut word = previous_word(&text, classifier, column);
    match navigation {
        WordNavigation::WordStart => {}
        WordNavigation::WordStartFast => {
            if let Some(found) = word.filter(|word| !has_multicursor && is_lone_separator(word)) {
                word = previous_word(&text, classifier, found.start);
            }
        }
        WordNavigation::WordAccessibility => {
            while let Some(found) = word.filter(|word| word.kind == WordType::Separator) {
                word = previous_word(&text, classifier, found.start);
            }
        }
        WordNavigation::WordEnd => {
            if let Some(found) = word.filter(|word| column <= word.end) {
                word = previous_word(&text, classifier, found.start);
            }
            return Position::new(line, word.map_or(0, |word| word.end));
        }
    }
    Position::new(line, word.map_or(0, |word| word.start))
}

fn is_word_part_boundary(
    left: char,
    right: char,
    right_right: Option<char>,
    rightward: bool,
) -> bool {
    let snake = if rightward {
        left != '_' && right == '_'
    } else {
        left == '_' && right != '_'
    };
    let kebab = if rightward {
        left != '-' && right == '-'
    } else {
        left == '-' && right != '-'
    };
    let camel = (left.is_ascii_lowercase() || left.is_ascii_digit()) && right.is_ascii_uppercase();
    let one_letter_words = left.is_ascii_uppercase()
        && right.is_ascii_uppercase()
        && right_right.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    snake || kebab || camel || one_letter_words
}

fn move_to_word_part_left(lines: &[String], position: Position) -> Position {
    let Position { line, column } = position;
    if column == 0 {
        return if line > 0 {
            Position::new(line - 1, lines[line - 1].chars().count())
        } else {
            position
        };
    }
    let text = chars(lines, line);
    for index in (1..column).rev() {
        if is_word_part_boundary(
            text[index - 1],
            text[index],
            text.get(index + 1).copied(),
            false,
        ) {
            return Position::new(line, index);
        }
    }
    Position::new(line, 0)
}

/// `moveWordRight`。
#[must_use]
pub fn move_word_right(
    classifier: &WordClassifier,
    lines: &[String],
    position: Position,
    navigation: WordNavigation,
) -> Position {
    let Position {
        mut line,
        mut column,
    } = position;
    let moved_down = column == lines[line].chars().count() && line + 1 < lines.len();
    if moved_down {
        line += 1;
        column = 0;
    }
    let text = chars(lines, line);
    let mut word = next_word(&text, classifier, column);
    match navigation {
        WordNavigation::WordEnd => {
            if let Some(found) = word.filter(is_lone_separator) {
                word = next_word(&text, classifier, found.end);
            }
            return Position::new(line, word.map_or(text.len(), |word| word.end));
        }
        WordNavigation::WordAccessibility => {
            while let Some(found) = word.filter(|word| {
                word.kind == WordType::Separator || (!moved_down && word.start <= column)
            }) {
                word = next_word(&text, classifier, found.end);
            }
        }
        WordNavigation::WordStart | WordNavigation::WordStartFast => {
            if let Some(found) = word.filter(|word| !moved_down && column >= word.start) {
                word = next_word(&text, classifier, found.end);
            }
        }
    }
    Position::new(line, word.map_or(text.len(), |word| word.start))
}

fn move_to_word_part_right(lines: &[String], position: Position) -> Position {
    let Position { line, column } = position;
    let text = chars(lines, line);
    if column == text.len() {
        return if line + 1 < lines.len() {
            Position::new(line + 1, 0)
        } else {
            position
        };
    }
    for index in column + 1..text.len() {
        if is_word_part_boundary(
            text[index - 1],
            text[index],
            text.get(index + 1).copied(),
            true,
        ) {
            return Position::new(line, index);
        }
    }
    Position::new(line, text.len())
}

/// `WordPartOperations.moveWordPartLeft`：词开头、词结尾与词段边界中最靠左/右的停靠点。
#[must_use]
pub fn move_word_part_left(
    classifier: &WordClassifier,
    lines: &[String],
    position: Position,
    has_multicursor: bool,
) -> Position {
    let mut candidates = [
        move_word_left(
            classifier,
            lines,
            position,
            WordNavigation::WordStart,
            has_multicursor,
        ),
        move_word_left(
            classifier,
            lines,
            position,
            WordNavigation::WordEnd,
            has_multicursor,
        ),
        move_to_word_part_left(lines, position),
    ];
    candidates.sort();
    candidates[2]
}

/// `WordPartOperations.moveWordPartRight`。
#[must_use]
pub fn move_word_part_right(
    classifier: &WordClassifier,
    lines: &[String],
    position: Position,
) -> Position {
    let mut candidates = [
        move_word_right(classifier, lines, position, WordNavigation::WordStart),
        move_word_right(classifier, lines, position, WordNavigation::WordEnd),
        move_to_word_part_right(lines, position),
    ];
    candidates.sort();
    candidates[0]
}

fn delete_word_left_whitespace(
    lines: &[String],
    position: Position,
) -> Option<(Position, Position)> {
    let text = chars(lines, position.line);
    let blanks = text[..position.column]
        .iter()
        .rev()
        .take_while(|&&c| is_whitespace(c))
        .count();
    (blanks >= 2).then(|| {
        (
            Position::new(position.line, position.column - blanks),
            position,
        )
    })
}

/// 左侧按词删除范围（`deleteWordLeft`）；文档开头返回 `None`。
#[must_use]
pub fn delete_word_left_range(
    classifier: &WordClassifier,
    lines: &[String],
    selection: Selection,
    navigation: WordNavigation,
    whitespace_heuristics: bool,
) -> Option<(Position, Position)> {
    if !selection.is_empty() {
        return Some((selection.start(), selection.end()));
    }
    let position = selection.head;
    if position == Position::new(0, 0) {
        return None;
    }
    if whitespace_heuristics && let Some(range) = delete_word_left_whitespace(lines, position) {
        return Some(range);
    }
    let text = chars(lines, position.line);
    let mut word = previous_word(&text, classifier, position.column);
    if navigation != WordNavigation::WordStart
        && let Some(found) = word.filter(|word| position.column <= word.end)
    {
        word = previous_word(&text, classifier, found.start);
    }
    let start = match word {
        Some(word) if navigation == WordNavigation::WordStart => {
            Position::new(position.line, word.start)
        }
        Some(word) => Position::new(position.line, word.end),
        None if position.column > 0 => Position::new(position.line, 0),
        None => Position::new(position.line - 1, lines[position.line - 1].chars().count()),
    };
    Some((start, position))
}

fn delete_word_right_whitespace(
    lines: &[String],
    position: Position,
) -> Option<(Position, Position)> {
    let text = chars(lines, position.line);
    let blanks = text[position.column..]
        .iter()
        .take_while(|&&c| is_whitespace(c))
        .count();
    (blanks > 0).then(|| {
        (
            position,
            Position::new(position.line, position.column + blanks),
        )
    })
}

/// 右侧按词删除范围（`deleteWordRight`）；文档末尾返回 `None`。
#[must_use]
pub fn delete_word_right_range(
    classifier: &WordClassifier,
    lines: &[String],
    selection: Selection,
    navigation: WordNavigation,
    whitespace_heuristics: bool,
) -> Option<(Position, Position)> {
    if !selection.is_empty() {
        return Some((selection.start(), selection.end()));
    }
    let position = selection.head;
    let text = chars(lines, position.line);
    let last_line = position.line + 1 == lines.len();
    if last_line && position.column == text.len() {
        return None;
    }
    if whitespace_heuristics && let Some(range) = delete_word_right_whitespace(lines, position) {
        return Some(range);
    }
    let mut word = next_word(&text, classifier, position.column);
    if navigation != WordNavigation::WordEnd
        && let Some(found) = word.filter(|word| position.column >= word.start)
    {
        word = next_word(&text, classifier, found.end);
    }
    let end = match word {
        Some(word) if navigation == WordNavigation::WordEnd => {
            Position::new(position.line, word.end)
        }
        Some(word) => Position::new(position.line, word.start),
        None if position.column < text.len() || last_line => {
            Position::new(position.line, text.len())
        }
        None => {
            let next_line = chars(lines, position.line + 1);
            Position::new(
                position.line + 1,
                next_word(&next_line, classifier, 0).map_or(next_line.len(), |word| word.start),
            )
        }
    };
    Some((position, end))
}

/// `deleteInsideWord`：空白或光标所在词（含一侧空白）。
#[must_use]
pub fn delete_inside_word(
    classifier: &WordClassifier,
    lines: &[String],
    selection: Selection,
    only_word: bool,
) -> (Position, Position) {
    if !selection.is_empty() {
        return (selection.start(), selection.end());
    }
    let position = selection.head;
    delete_inside_word_whitespace(lines, position)
        .unwrap_or_else(|| delete_inside_word_range(classifier, lines, position, only_word))
}

fn delete_inside_word_whitespace(
    lines: &[String],
    position: Position,
) -> Option<(Position, Position)> {
    let text = chars(lines, position.line);
    if text.is_empty() {
        return None;
    }
    let mut left = position.column.saturating_sub(1);
    let mut right = position.column.min(text.len() - 1);
    if !is_whitespace(text[left]) || !is_whitespace(text[right]) {
        return None;
    }
    while left > 0 && is_whitespace(text[left - 1]) {
        left -= 1;
    }
    while right + 1 < text.len() && is_whitespace(text[right + 1]) {
        right += 1;
    }
    Some((
        Position::new(position.line, left),
        Position::new(position.line, right + 1),
    ))
}

fn delete_inside_word_range(
    classifier: &WordClassifier,
    lines: &[String],
    position: Position,
    only_word: bool,
) -> (Position, Position) {
    let Position { line, column } = position;
    let text = chars(lines, line);
    if text.is_empty() {
        if line > 0 {
            return (
                Position::new(line - 1, lines[line - 1].chars().count()),
                Position::new(line, 0),
            );
        }
        if line + 1 < lines.len() {
            return (Position::new(line, 0), Position::new(line + 1, 0));
        }
        return (position, position);
    }
    let touches = |word: &Word| word.start <= column && column <= word.end;
    let with_position = |start: usize, end: usize| {
        (
            Position::new(line, start.min(column)),
            Position::new(line, end.max(column)),
        )
    };
    let word_and_whitespace = |word: Word| {
        let (mut start, mut end) = (word.start, word.end);
        if only_word {
            return with_position(start, end);
        }
        let expanded_right = end < text.len() && is_whitespace(text[end]);
        while end < text.len() && is_whitespace(text[end]) {
            end += 1;
        }
        while !expanded_right && start > 0 && is_whitespace(text[start - 1]) {
            start -= 1;
        }
        with_position(start, end)
    };
    let previous = previous_word(&text, classifier, column);
    if let Some(word) = previous.filter(touches) {
        return word_and_whitespace(word);
    }
    let next = next_word(&text, classifier, column);
    if let Some(word) = next.filter(touches) {
        return word_and_whitespace(word);
    }
    match (previous, next) {
        (Some(previous), Some(next)) => with_position(previous.end, next.start),
        (Some(word), None) | (None, Some(word)) => with_position(word.start, word.end),
        (None, None) => with_position(0, text.len()),
    }
}

fn ordered(a: Position, b: Position) -> (Position, Position) {
    if a <= b { (a, b) } else { (b, a) }
}

/// `WordPartOperations.deleteWordPartLeft`。
#[must_use]
pub fn delete_word_part_left(
    classifier: &WordClassifier,
    lines: &[String],
    selection: Selection,
    whitespace_heuristics: bool,
) -> Option<(Position, Position)> {
    let word_part = if selection.is_empty() {
        ordered(
            selection.head,
            move_to_word_part_left(lines, selection.head),
        )
    } else {
        (selection.start(), selection.end())
    };
    let mut candidates: Vec<(Position, Position)> = [
        delete_word_left_range(
            classifier,
            lines,
            selection,
            WordNavigation::WordStart,
            whitespace_heuristics,
        ),
        delete_word_left_range(
            classifier,
            lines,
            selection,
            WordNavigation::WordEnd,
            whitespace_heuristics,
        ),
        Some(word_part),
    ]
    .into_iter()
    .flatten()
    .collect();
    candidates.sort_by_key(|&(start, end)| (end, start));
    candidates.get(2).copied()
}

/// `WordPartOperations.deleteWordPartRight`。
#[must_use]
pub fn delete_word_part_right(
    classifier: &WordClassifier,
    lines: &[String],
    selection: Selection,
    whitespace_heuristics: bool,
) -> (Position, Position) {
    let word_part = if selection.is_empty() {
        ordered(
            selection.head,
            move_to_word_part_right(lines, selection.head),
        )
    } else {
        (selection.start(), selection.end())
    };
    let candidates = [
        delete_word_right_range(
            classifier,
            lines,
            selection,
            WordNavigation::WordStart,
            whitespace_heuristics,
        ),
        delete_word_right_range(
            classifier,
            lines,
            selection,
            WordNavigation::WordEnd,
            whitespace_heuristics,
        ),
        Some(word_part),
    ];
    candidates.into_iter().flatten().min().unwrap_or(word_part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.split('\n').map(str::to_string).collect()
    }

    #[test]
    fn word_at_position_finds_identifier_and_cjk_dictionary_words() {
        let classifier = WordClassifier::default();
        assert_eq!(
            word_at_position(&classifier, "let value = 1;", 6),
            Some(4..9)
        );
        assert_eq!(word_at_position(&classifier, "foo.bar", 2), Some(0..3));

        let cjk = WordClassifier::new(DEFAULT_WORD_SEPARATORS, &["zh-CN".to_string()]);
        let range = word_at_position(&cjk, "我们使用编辑器", 3).expect("dictionary word");
        assert!(range.start <= 3 && range.end > 3);
        assert!(
            range.end - range.start < 7,
            "dictionary segmentation, not the whole line"
        );
    }

    #[test]
    fn word_navigation_stops_skip_single_separator() {
        let classifier = WordClassifier::default();
        let text = lines("foo.bar baz");
        let at = Position::new(0, 11);
        assert_eq!(
            move_word_left(&classifier, &text, at, WordNavigation::WordStartFast, false),
            Position::new(0, 8)
        );
        assert_eq!(
            move_word_left(
                &classifier,
                &text,
                Position::new(0, 4),
                WordNavigation::WordStartFast,
                false
            ),
            Position::new(0, 0)
        );
        assert_eq!(
            move_word_left(
                &classifier,
                &text,
                Position::new(0, 4),
                WordNavigation::WordStart,
                false
            ),
            Position::new(0, 3)
        );
        assert_eq!(
            move_word_right(
                &classifier,
                &text,
                Position::new(0, 0),
                WordNavigation::WordEnd
            ),
            Position::new(0, 3)
        );
        assert_eq!(
            move_word_right(
                &classifier,
                &text,
                Position::new(0, 0),
                WordNavigation::WordStart
            ),
            Position::new(0, 3)
        );
    }

    #[test]
    fn word_part_moves_at_camel_and_snake_boundaries() {
        let classifier = WordClassifier::default();
        let text = lines("helloWorld_again");
        assert_eq!(
            move_word_part_right(&classifier, &text, Position::new(0, 0)),
            Position::new(0, 5)
        );
        assert_eq!(
            move_word_part_right(&classifier, &text, Position::new(0, 5)),
            Position::new(0, 10)
        );
        assert_eq!(
            move_word_part_left(&classifier, &text, Position::new(0, 16), false),
            Position::new(0, 11)
        );
    }

    #[test]
    fn double_click_word_and_drag_extend_by_whole_words() {
        let classifier = WordClassifier::default();
        let text = lines("one two three");
        let ((anchor, head), caret) = word(&classifier, &text, None, Position::new(0, 5));
        assert_eq!((anchor, head), (Position::new(0, 4), Position::new(0, 7)));
        assert_eq!(caret, Position::new(0, 7));
        let (start, drag_head) = word(
            &classifier,
            &text,
            Some((Position::new(0, 4), Position::new(0, 7))),
            Position::new(0, 10),
        );
        assert_eq!(start, (Position::new(0, 4), Position::new(0, 7)));
        assert_eq!(drag_head, Position::new(0, 13));
    }

    #[test]
    fn delete_word_left_right_and_inside_word() {
        let classifier = WordClassifier::default();
        let text = lines("hello world  again");
        let selection = Selection::caret(Position::new(0, 18));
        let (start, end) = delete_word_left_range(
            &classifier,
            &text,
            selection,
            WordNavigation::WordStart,
            true,
        )
        .unwrap();
        assert_eq!((start, end), (Position::new(0, 13), Position::new(0, 18)));
        let selection = Selection::caret(Position::new(0, 4));
        let (start, end) =
            delete_word_right_range(&classifier, &text, selection, WordNavigation::WordEnd, true)
                .unwrap();
        assert_eq!((start, end), (Position::new(0, 4), Position::new(0, 5)));
        let (start, end) = delete_inside_word(
            &classifier,
            &text,
            Selection::caret(Position::new(0, 7)),
            false,
        );
        assert_eq!((start, end), (Position::new(0, 6), Position::new(0, 13)));
    }
}
