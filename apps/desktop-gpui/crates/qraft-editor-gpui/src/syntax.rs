//! 独立编辑器的语法 token 缓存。
//!
//! 直接使用 Syntect 解析作用域栈并映射为 [`TokenKind`]，渲染层再把类别映射到
//! 当前主题色，不依赖 gpui-base 的 `InputHighlighter`。

use std::rc::Rc;
use std::sync::LazyLock;

use qraft_editor::{LineTokens, Token, TokenKind};
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxSet};

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);

fn scope(name: &str) -> Scope {
    Scope::new(name).unwrap_or_default()
}

/// 预编译的作用域前缀 → token 类别表。
///
/// 改为位运算前缀判断后，分类一行代码不再为每个作用域分配 String 并加全局仓库锁。
static CLASSIFIER_RULES: LazyLock<Vec<(Scope, TokenKind)>> = LazyLock::new(|| {
    vec![
        (scope("comment"), TokenKind::Comment),
        (scope("string"), TokenKind::String),
        (scope("constant.numeric"), TokenKind::Number),
        (scope("keyword.operator"), TokenKind::Operator),
        (scope("storage.modifier.operator"), TokenKind::Operator),
        (scope("storage.type.operator"), TokenKind::Operator),
        (scope("keyword"), TokenKind::Keyword),
        (scope("storage.modifier"), TokenKind::Keyword),
        (scope("storage.type"), TokenKind::Keyword),
        (scope("entity.name.type"), TokenKind::Type),
        (scope("entity.name.class"), TokenKind::Type),
        (scope("support.type"), TokenKind::Type),
        (scope("entity.name.function"), TokenKind::Function),
        (scope("support.function"), TokenKind::Function),
        (scope("constant.language"), TokenKind::Constant),
        (scope("variable.other.constant"), TokenKind::Constant),
        (scope("punctuation.operator"), TokenKind::Operator),
        (scope("punctuation"), TokenKind::Punctuation),
        (scope("entity.other.attribute-name"), TokenKind::Attribute),
        (scope("meta.annotation"), TokenKind::Attribute),
        (scope("variable"), TokenKind::Variable),
        (scope("entity.name"), TokenKind::Variable),
    ]
});

/// 把编辑器使用的语言别名映射到 Syntect 的语法名/扩展名。
fn syntax_token(language: &str) -> &str {
    let lower = language.to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "text" | "plaintext" | "plain" => Some("txt"),
        "js" | "javascript" => Some("js"),
        "ts" | "typescript" => Some("ts"),
        "sh" | "shell" | "bash" | "zsh" => Some("sh"),
        "md" | "markdown" => Some("md"),
        "ini" | "conf" => Some("ini"),
        "yml" | "yaml" => Some("yaml"),
        "toml" => Some("toml"),
        "rs" | "rust" => Some("rs"),
        "json" | "jsonc" | "json5" => Some("json"),
        "sql" => Some("sql"),
        "html" | "htm" => Some("html"),
        "css" => Some("css"),
        "xml" => Some("xml"),
        "py" | "python" => Some("py"),
        "diff" | "patch" => Some("diff"),
        "powershell" | "ps1" => Some("ps1"),
        "perl" | "pl" => Some("pl"),
        "dockerfile" | "docker" => Some("dockerfile"),
        "c" => Some("c"),
        "cpp" | "c++" => Some("cpp"),
        "cs" | "csharp" | "c#" => Some("cs"),
        "go" => Some("go"),
        "java" => Some("java"),
        "kotlin" | "kt" => Some("kt"),
        "lua" => Some("lua"),
        "php" => Some("php"),
        "ruby" | "rb" => Some("rb"),
        "swift" => Some("swift"),
        "bat" | "batch" | "cmd" => Some("bat"),
        _ => None,
    };
    mapped.unwrap_or(language)
}

fn classify(stack: &ScopeStack) -> TokenKind {
    // 从最内层作用域向外查找，先命中的语义优先。
    for scope in stack.as_slice().iter().rev() {
        let scope = *scope;
        for (prefix, kind) in CLASSIFIER_RULES.iter() {
            if prefix.is_prefix_of(scope) {
                return *kind;
            }
        }
    }
    TokenKind::Plain
}

/// 用 Syntect 解析一行并累计作用域栈，返回该行的 token。
fn tokenize_lines(lines: &[String], language: &str) -> Vec<LineTokens> {
    let Some(syntax) = SYNTAXES
        .find_syntax_by_token(syntax_token(language))
        .or_else(|| SYNTAXES.find_syntax_by_extension(syntax_token(language)))
    else {
        return lines
            .iter()
            .map(|line| LineTokens::plain(line.len()))
            .collect();
    };
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut result = Vec::with_capacity(lines.len());
    for line in lines {
        // Syntect 的 default-syntaxes 以 `\n` 结尾的语法定义解析；行尾补 `\n` 保证规则一致。
        let mut source = line.clone();
        source.push('\n');
        let ops = state.parse_line(&source, &SYNTAXES).unwrap_or_default();
        let mut tokens = Vec::new();
        let mut start = 0usize;
        for (byte, op) in ops {
            let byte = byte.min(line.len());
            if byte > start {
                tokens.push(Token::new(start, byte, classify(&stack)));
            }
            let _ = stack.apply(&op);
            start = byte.max(start);
        }
        if start < line.len() {
            tokens.push(Token::new(start, line.len(), classify(&stack)));
        }
        if tokens.is_empty() {
            tokens.push(Token::new(0, line.len(), TokenKind::Plain));
        }
        result.push(LineTokens { tokens });
    }
    result
}

/// 每隔多少行保存一份解析状态检查点。
const CHECKPOINT_INTERVAL: usize = 64;

/// 一次完整后台 tokenize 的结果。
pub(crate) struct TokenizedDocument {
    tokens: Vec<LineTokens>,
    states: Vec<(Option<ParseState>, ScopeStack)>,
    checkpoints: Vec<(usize, ParseState, ScopeStack)>,
    parse: Option<ParseState>,
    stack: ScopeStack,
}

/// 增量失效时保留的旧后缀，用于在解析状态重新收敛后复用后续行。
struct StaleSuffix {
    start: usize,
    tokens: Vec<Rc<LineTokens>>,
    states: Vec<(Option<ParseState>, ScopeStack)>,
    checkpoints: Vec<(usize, ParseState, ScopeStack)>,
}

/// 延迟、按行缓存语法 token：只在可视行需要时顺序解析到该行。
///
/// 编辑时只让首行变更行之后的缓存失效，并从最近检查点恢复解析状态，避免每次
/// 按键都从第 0 行重新解析整个文档。
pub struct SyntaxCache {
    version: u32,
    language: String,
    tab_size: usize,
    parse: Option<ParseState>,
    stack: ScopeStack,
    lines: Vec<Rc<LineTokens>>,
    states: Vec<(Option<ParseState>, ScopeStack)>,
    stale: Option<StaleSuffix>,
    checkpoints: Vec<(usize, ParseState, ScopeStack)>,
}

impl Default for SyntaxCache {
    fn default() -> Self {
        Self {
            version: u32::MAX,
            language: String::new(),
            tab_size: 0,
            parse: None,
            stack: ScopeStack::new(),
            lines: Vec::new(),
            states: Vec::new(),
            stale: None,
            checkpoints: Vec::new(),
        }
    }
}

fn syntax_for(language: &str) -> Option<&'static syntect::parsing::SyntaxReference> {
    let token = syntax_token(language);
    SYNTAXES
        .find_syntax_by_token(token)
        .or_else(|| SYNTAXES.find_syntax_by_extension(token))
}

impl SyntaxCache {
    fn reset(&mut self, version: u32, language: &str, tab_size: usize) {
        self.version = version;
        self.language = language.to_string();
        self.tab_size = tab_size;
        self.lines.clear();
        self.states.clear();
        self.stale = None;
        self.checkpoints.clear();
        self.parse = syntax_for(language).map(ParseState::new);
        self.stack = ScopeStack::new();
    }

    /// 让 `from_line` 及之后的 token 失效；已有完整缓存时保留此前前缀，
    /// 仅从编辑行重新解析并在解析状态收敛后复用旧后缀。
    fn invalidate_from(&mut self, from_line: usize) {
        if self.states.len() == self.lines.len() && from_line <= self.lines.len() {
            if from_line < self.lines.len() {
                self.stale = Some(StaleSuffix {
                    start: from_line,
                    tokens: self.lines[from_line..].to_vec(),
                    states: self.states[from_line..].to_vec(),
                    checkpoints: self.checkpoints.clone(),
                });
            } else {
                self.stale = None;
            }
            self.lines.truncate(from_line);
            self.states.truncate(from_line);
            self.checkpoints.retain(|(index, _, _)| *index <= from_line);
            if let Some((parse, stack)) = self.states.last().cloned() {
                self.parse = parse;
                self.stack = stack;
            } else {
                self.parse = syntax_for(&self.language).map(ParseState::new);
                self.stack = ScopeStack::new();
            }
            return;
        }
        let restart = self
            .checkpoints
            .iter()
            .rev()
            .find(|(index, _, _)| *index <= from_line)
            .map(|(index, parse, stack)| (*index, parse.clone(), stack.clone()));
        if let Some((line, parse, stack)) = restart {
            self.lines.truncate(line);
            self.states.truncate(line);
            self.checkpoints.retain(|(index, _, _)| *index <= line);
            self.parse = Some(parse);
            self.stack = stack;
        } else {
            self.lines.clear();
            self.states.clear();
            self.stale = None;
            self.checkpoints.clear();
            self.parse = syntax_for(&self.language).map(ParseState::new);
            self.stack = ScopeStack::new();
        }
    }

    /// 获取指定行 token（共享 `Rc`）；版本变化时按 `change_line_hint` 增量失效。
    #[allow(clippy::too_many_arguments)]
    pub fn line_shared(
        &mut self,
        version: u32,
        language: &str,
        tab_size: usize,
        lines: &[String],
        line: usize,
        change_line_hint: usize,
        expand_tabs: impl Fn(&str) -> String,
    ) -> Rc<LineTokens> {
        if self.language != language || self.tab_size != tab_size {
            self.reset(version, language, tab_size);
        } else if self.version != version {
            if version == self.version.wrapping_add(1) {
                let from = change_line_hint.min(self.lines.len());
                self.invalidate_from(from);
            } else {
                self.reset(version, language, tab_size);
            }
            self.version = version;
        }
        while self.lines.len() <= line && self.lines.len() < lines.len() {
            let index = self.lines.len();
            if index.is_multiple_of(CHECKPOINT_INTERVAL)
                && let Some(parse) = self.parse.as_ref()
            {
                self.checkpoints
                    .push((index, parse.clone(), self.stack.clone()));
            }
            let expanded = expand_tabs(&lines[index]);
            let tokens = if let Some(parse) = self.parse.as_mut() {
                parse_line_tokens(parse, &mut self.stack, &expanded)
            } else {
                LineTokens::plain(expanded.len())
            };
            let state_after = (self.parse.clone(), self.stack.clone());
            if let Some(stale) = &self.stale
                && index >= stale.start
                && let Some(offset) = index.checked_sub(stale.start)
                && let Some(old_tokens) = stale.tokens.get(offset)
                && let Some(old_state) = stale.states.get(offset)
                && **old_tokens == tokens
                && *old_state == state_after
            {
                // 解析状态在这一行后与旧文档完全一致：后续行无需重新分词，直接复用旧缓存。
                self.lines.extend(stale.tokens[offset..].iter().cloned());
                self.states.extend(stale.states[offset..].iter().cloned());
                self.checkpoints.extend(
                    stale
                        .checkpoints
                        .iter()
                        .filter(|(i, _, _)| *i > index)
                        .cloned(),
                );
                if let Some((parse, stack)) = stale.states.last() {
                    self.parse = parse.clone();
                    self.stack = stack.clone();
                }
                self.stale = None;
                break;
            }
            self.lines.push(Rc::new(tokens));
            self.states.push(state_after);
        }
        self.lines.get(line).cloned().unwrap_or_else(|| {
            let expanded = expand_tabs(lines.get(line).map_or("", String::as_str));
            Rc::new(LineTokens::plain(expanded.len()))
        })
    }

    /// 以模型行的语法上下文解析展示行（含注入文本/展开 Tab），不污染后续模型行的缓存状态。
    #[allow(clippy::too_many_arguments)]
    pub fn display_line_shared(
        &mut self,
        version: u32,
        language: &str,
        tab_size: usize,
        lines: &[String],
        line: usize,
        change_line_hint: usize,
        expand_tabs: impl Fn(&str) -> String,
        display: &str,
    ) -> Rc<LineTokens> {
        let last_line = lines.len().saturating_sub(1);
        let _ = self.line_shared(
            version,
            language,
            tab_size,
            lines,
            line.min(last_line),
            change_line_hint,
            &expand_tabs,
        );
        let Some((checkpoint_index, checkpoint_parse, checkpoint_stack)) = self
            .checkpoints
            .iter()
            .rev()
            .find(|(index, _, _)| *index <= line)
            .map(|(index, parse, stack)| (*index, parse.clone(), stack.clone()))
        else {
            return Rc::new(LineTokens::plain(display.len()));
        };
        let mut parse = checkpoint_parse;
        let mut stack = checkpoint_stack;
        for raw in lines
            .iter()
            .take(line.min(lines.len()))
            .skip(checkpoint_index)
        {
            let expanded = expand_tabs(raw);
            let _ = parse_line_tokens(&mut parse, &mut stack, &expanded);
        }
        Rc::new(parse_line_tokens(&mut parse, &mut stack, display))
    }

    /// 获取指定行 token 的副本；渲染热路径应改用 [`Self::line_shared`]。
    #[allow(clippy::too_many_arguments)]
    pub fn line(
        &mut self,
        version: u32,
        language: &str,
        tab_size: usize,
        lines: &[String],
        line: usize,
        change_line_hint: usize,
        expand_tabs: impl Fn(&str) -> String,
    ) -> LineTokens {
        self.line_shared(
            version,
            language,
            tab_size,
            lines,
            line,
            change_line_hint,
            expand_tabs,
        )
        .as_ref()
        .clone()
    }

    /// 当前已缓存的 token 行数。
    #[must_use]
    pub fn cached_lines(&self) -> usize {
        self.lines.len()
    }

    /// 当前缓存对应的版本与语言是否匹配。
    #[must_use]
    pub fn matches(&self, version: u32, language: &str, tab_size: usize) -> bool {
        self.version == version && self.language == language && self.tab_size == tab_size
    }

    /// 语法语言与缩进档位是否仍与缓存一致（编辑不会改变它们，版本变化不算）。
    #[must_use]
    pub fn language_matches(&self, language: &str, tab_size: usize) -> bool {
        self.language == language && self.tab_size == tab_size
    }

    /// 接收后台完整分词的成果（调用方已确认版本、语言、缩进仍匹配）。
    pub(crate) fn adopt(
        &mut self,
        version: u32,
        language: &str,
        tab_size: usize,
        doc: TokenizedDocument,
    ) {
        self.version = version;
        self.language = language.to_string();
        self.tab_size = tab_size;
        self.lines = doc.tokens.into_iter().map(Rc::new).collect();
        self.states = doc.states;
        self.stale = None;
        self.checkpoints = doc.checkpoints;
        self.parse = doc.parse;
        self.stack = doc.stack;
    }

    /// 当前缓存的 token 是否不适用于指定语言/缩进（需要重新分词）。
    #[must_use]
    pub fn uninitialized_for(&self, language: &str, tab_size: usize) -> bool {
        self.language != language || self.tab_size != tab_size || self.lines.is_empty()
    }
}

/// 在后台线程完整分词整份文档（含供后续增量编辑使用的检查点）。
pub(crate) fn tokenize_document(
    lines: &[String],
    language: &str,
    _tab_size: usize,
    expand_tabs: impl Fn(&str) -> String,
) -> TokenizedDocument {
    let syntax = syntax_for(language);
    let mut parse = syntax.map(ParseState::new);
    let mut stack = ScopeStack::new();
    let mut tokens = Vec::with_capacity(lines.len());
    let mut states = Vec::with_capacity(lines.len());
    let mut checkpoints = Vec::with_capacity(lines.len() / CHECKPOINT_INTERVAL + 1);
    for (index, line) in lines.iter().enumerate() {
        if index.is_multiple_of(CHECKPOINT_INTERVAL)
            && let Some(state) = parse.as_ref()
        {
            checkpoints.push((index, state.clone(), stack.clone()));
        }
        let expanded = expand_tabs(line);
        let line_tokens = if let Some(state) = parse.as_mut() {
            parse_line_tokens(state, &mut stack, &expanded)
        } else {
            LineTokens::plain(expanded.len())
        };
        tokens.push(line_tokens);
        states.push((parse.clone(), stack.clone()));
    }
    TokenizedDocument {
        tokens,
        states,
        checkpoints,
        parse,
        stack,
    }
}

fn parse_line_tokens(state: &mut ParseState, stack: &mut ScopeStack, line: &str) -> LineTokens {
    let mut source = line.to_string();
    source.push('\n');
    let ops = state.parse_line(&source, &SYNTAXES).unwrap_or_default();
    let mut tokens = Vec::new();
    let mut start = 0usize;
    for (byte, op) in ops {
        let byte = byte.min(line.len());
        if byte > start {
            tokens.push(Token::new(start, byte, classify(stack)));
        }
        let _ = stack.apply(&op);
        start = byte.max(start);
    }
    if start < line.len() {
        tokens.push(Token::new(start, line.len(), classify(stack)));
    }
    if tokens.is_empty() {
        tokens.push(Token::new(0, line.len(), TokenKind::Plain));
    }
    LineTokens { tokens }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_rust_keywords_and_comments() {
        let lines = vec![
            "fn main() { // hi".to_string(),
            "    let x = 1;".to_string(),
        ];
        let tokens = tokenize_lines(&lines, "rust");
        assert!(
            tokens[0]
                .tokens
                .iter()
                .any(|token| token.kind == TokenKind::Keyword),
            "{:?}",
            tokens
        );
        assert!(
            tokens[0]
                .tokens
                .iter()
                .any(|token| token.kind == TokenKind::Comment),
            "{:?}",
            tokens
        );
    }

    #[test]
    fn classifies_strings_and_numbers_without_scope_strings() {
        let lines = vec!["let text = \"hi\"; let n = 42;".to_string()];
        let tokens = tokenize_lines(&lines, "rust");
        assert!(
            tokens[0]
                .tokens
                .iter()
                .any(|token| token.kind == TokenKind::String),
            "{:?}",
            tokens
        );
        assert!(
            tokens[0]
                .tokens
                .iter()
                .any(|token| token.kind == TokenKind::Number),
            "{:?}",
            tokens
        );
    }

    #[test]
    fn unknown_language_falls_back_to_plain() {
        let lines = vec!["hello world".to_string()];
        let tokens = tokenize_lines(&lines, "not-a-language");
        assert_eq!(tokens[0].tokens.len(), 1);
        assert_eq!(tokens[0].tokens[0].kind, TokenKind::Plain);
    }

    #[test]
    fn incremental_edit_reuses_prefix_from_checkpoint() {
        let mut cache = SyntaxCache::default();
        let lines: Vec<String> = (0..130).map(|i| format!("let x{i} = {i};")).collect();
        for line in 0..130 {
            let _ = cache.line(1, "rust", 4, &lines, line, 0, |line| line.to_string());
        }
        assert_eq!(cache.cached_lines(), 130);
        let mut edited = lines;
        edited[120] = "let z = 1;".to_string();
        let _ = cache.line(2, "rust", 4, &edited, 125, 120, |line| line.to_string());
        // 解析状态在 120 行后重新收敛，直接复用旧后缀，无需重建 121..130。
        assert_eq!(cache.cached_lines(), 130);
        let _ = cache.line(2, "rust", 4, &edited, 129, 120, |line| line.to_string());
        assert_eq!(cache.cached_lines(), 130);
    }

    #[test]
    fn shared_tokens_keep_pointer_until_edit() {
        let mut cache = SyntaxCache::default();
        let lines = vec!["fn main() {}".to_string()];
        let first = cache.line_shared(1, "rust", 4, &lines, 0, 0, |line| line.to_string());
        let second = cache.line_shared(1, "rust", 4, &lines, 0, 0, |line| line.to_string());
        assert!(Rc::ptr_eq(&first, &second));
        let edited = vec!["fn other() {}".to_string()];
        let changed = cache.line_shared(2, "rust", 4, &edited, 0, 0, |line| line.to_string());
        assert!(!Rc::ptr_eq(&first, &changed));
    }

    #[test]
    fn display_line_keeps_multiline_comment_context() {
        let mut cache = SyntaxCache::default();
        let lines = vec![
            "/* start".to_string(),
            "still comment".to_string(),
            "end */".to_string(),
        ];
        let tokens = cache.display_line_shared(
            1,
            "rust",
            4,
            &lines,
            1,
            0,
            |line| line.to_string(),
            "still comment",
        );
        assert!(
            tokens
                .tokens
                .iter()
                .all(|token| token.kind == TokenKind::Comment),
            "{:?}",
            tokens
        );
    }

    #[test]
    #[ignore = "性能探针，手动运行"]
    #[allow(clippy::print_stdout)]
    fn token_cache_clone_vs_shared_benchmark() {
        let mut cache = SyntaxCache::default();
        let lines: Vec<String> = (0..50)
            .map(|i| format!("let value_{i} = compute({i}, \"text\");"))
            .collect();
        for line in 0..50 {
            let _ = cache.line_shared(1, "rust", 4, &lines, line, 0, |l| l.to_string());
        }
        let start = std::time::Instant::now();
        for _ in 0..1_000 {
            for line in 0..50 {
                let cloned = cache.line(1, "rust", 4, &lines, line, 0, |l| l.to_string());
                std::hint::black_box(cloned);
            }
        }
        let clone_time = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..1_000 {
            for line in 0..50 {
                let shared = cache.line_shared(1, "rust", 4, &lines, line, 0, |l| l.to_string());
                std::hint::black_box(shared);
            }
        }
        let shared_time = start.elapsed();
        println!(
            "line_tokens 50 rows x1000 frames: clone={clone_time:?}, shared={shared_time:?}, speedup={:.1}x",
            clone_time.as_secs_f64() / shared_time.as_secs_f64().max(1e-9)
        );
    }

    #[test]
    fn cache_reuses_tokens_until_version_changes() {
        let mut cache = SyntaxCache::default();
        let lines = vec!["let x = 1;".to_string()];
        let first = cache.line(1, "rust", 4, &lines, 0, 0, |line| line.to_string());
        let second = cache.line(1, "rust", 4, &lines, 0, 0, |line| line.to_string());
        assert_eq!(first, second);
        let changed = cache.line(2, "rust", 4, &lines, 0, 0, |line| line.to_string());
        assert_ne!(changed.tokens.len(), 0);
    }
}
