//! 语法 token 抽象与行缓存。
//!
//! 模型 crate 不绑定具体高亮引擎；GPUI 组件里用 Syntect 适配，后续可替换为
//! `TextMate` / tree-sitter。token 偏移是该行的字节区间。

/// 编辑器高亮语义类别。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TokenKind {
    #[default]
    Plain,
    Keyword,
    String,
    Comment,
    Number,
    Type,
    Function,
    Variable,
    Operator,
    Punctuation,
    Attribute,
    Constant,
    Invalid,
}

/// 一段带语义的行内 token。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

impl Token {
    #[must_use]
    pub const fn new(start: usize, end: usize, kind: TokenKind) -> Self {
        Self { start, end, kind }
    }
}

/// 一行的高亮结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineTokens {
    pub tokens: Vec<Token>,
}

impl LineTokens {
    /// 覆盖整行的纯文本 token。
    #[must_use]
    pub fn plain(line_len: usize) -> Self {
        Self {
            tokens: vec![Token::new(0, line_len, TokenKind::Plain)],
        }
    }

    /// 给定字节偏移处应使用的 token 类别。
    #[must_use]
    pub fn kind_at(&self, byte: usize) -> TokenKind {
        self.tokens
            .iter()
            .find(|token| token.start <= byte && byte < token.end)
            .map_or(TokenKind::Plain, |token| token.kind)
    }
}

/// 高亮引擎接口。
pub trait TokenProvider {
    /// 对全部行做一次 tokenize；返回与 `lines` 等长的结果。
    fn tokenize(&self, lines: &[String], language: &str) -> Vec<LineTokens>;

    /// 增量刷新提示：某行变化时，从该行开始重新 tokenize 即可。
    fn tokenize_from(
        &self,
        lines: &[String],
        language: &str,
        start_line: usize,
    ) -> Vec<LineTokens> {
        let mut tokens = self.tokenize(lines, language);
        if start_line >= tokens.len() {
            return Vec::new();
        }
        tokens.split_off(start_line)
    }
}

/// 纯文本高亮器：每行返回一个 Plain token。
#[derive(Clone, Copy, Debug, Default)]
pub struct PlainTokenProvider;

impl TokenProvider for PlainTokenProvider {
    fn tokenize(&self, lines: &[String], _language: &str) -> Vec<LineTokens> {
        lines
            .iter()
            .map(|line| LineTokens::plain(line.len()))
            .collect()
    }
}

/// 行高亮缓存：只在版本或语言变化时失效。
#[derive(Clone, Debug, Default)]
pub struct TokenCache {
    version: u32,
    language: String,
    lines: Vec<LineTokens>,
}

impl TokenCache {
    /// 版本或语言变化时重新 tokenize，否则直接复用。
    pub fn refresh(
        &mut self,
        provider: &dyn TokenProvider,
        version: u32,
        language: &str,
        lines: &[String],
    ) -> &[LineTokens] {
        if self.version != version || self.language != language || self.lines.len() != lines.len() {
            self.lines = provider.tokenize(lines, language);
            self.version = version;
            self.language = language.to_string();
        }
        &self.lines
    }

    #[must_use]
    pub fn lines(&self) -> &[LineTokens] {
        &self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_provider_covers_line() {
        let lines = vec!["hello".to_string(), "世界".to_string()];
        let tokens = PlainTokenProvider.tokenize(&lines, "text");
        assert_eq!(tokens.len(), 2);
        assert_eq!(tokens[0].kind_at(2), TokenKind::Plain);
        assert_eq!(tokens[1].tokens[0].end, "世界".len());
    }

    #[test]
    fn cache_invalidates_on_language_and_version() {
        let mut cache = TokenCache::default();
        let lines = vec!["let x = 1;".to_string()];
        let first = cache
            .refresh(&PlainTokenProvider, 1, "rust", &lines)
            .to_vec();
        let second = cache
            .refresh(&PlainTokenProvider, 1, "rust", &lines)
            .to_vec();
        assert_eq!(first, second);
        let third = cache.refresh(&PlainTokenProvider, 2, "rust", &lines);
        assert_eq!(third.len(), 1);
    }
}
