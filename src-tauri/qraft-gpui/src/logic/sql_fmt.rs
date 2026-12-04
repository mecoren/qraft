//! 轻量 SQL 格式化：词法切分 + 子句换行 + 关键字大小写。
//!
//! 范围说明：没有引入完整 SQL 方言解析器（GPUI 侧不依赖 WebAssembly），这里
//! 只做「词法级」排版：字符串/引号标识符/注释原样保留，关键字识别 + 子句换行。
//! 复杂嵌套查询的结构化缩进降级为平铺，输出始终语义等价。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeywordCase {
    Upper,
    Lower,
    Preserve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indent {
    Two,
    Four,
    Tab,
}

impl Indent {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Two => "  ",
            Self::Four => "    ",
            Self::Tab => "\t",
        }
    }
}

const CLAUSE_KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "GROUP BY",
    "ORDER BY",
    "HAVING",
    "LIMIT",
    "OFFSET",
    "UNION",
    "UNION ALL",
    "INTERSECT",
    "EXCEPT",
    "INSERT INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE FROM",
    "CREATE TABLE",
    "ALTER TABLE",
    "DROP TABLE",
    "WITH",
    "JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "INNER JOIN",
    "OUTER JOIN",
    "FULL JOIN",
    "CROSS JOIN",
    "ON",
    "RETURNING",
];

const KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "GROUP",
    "BY",
    "ORDER",
    "HAVING",
    "LIMIT",
    "OFFSET",
    "UNION",
    "ALL",
    "INTERSECT",
    "EXCEPT",
    "INSERT",
    "INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE",
    "CREATE",
    "TABLE",
    "ALTER",
    "DROP",
    "WITH",
    "JOIN",
    "LEFT",
    "RIGHT",
    "INNER",
    "OUTER",
    "FULL",
    "CROSS",
    "ON",
    "AS",
    "AND",
    "OR",
    "NOT",
    "NULL",
    "IS",
    "IN",
    "LIKE",
    "BETWEEN",
    "CASE",
    "WHEN",
    "THEN",
    "ELSE",
    "END",
    "DISTINCT",
    "COUNT",
    "SUM",
    "AVG",
    "MIN",
    "MAX",
    "ASC",
    "DESC",
    "RETURNING",
    "PRIMARY",
    "KEY",
    "FOREIGN",
    "REFERENCES",
    "DEFAULT",
    "CONSTRAINT",
    "INDEX",
    "VIEW",
    "IF",
    "EXISTS",
    "TRUE",
    "FALSE",
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(String),
    Quoted(String),
    Comment(String),
}

pub fn format(text: &str, case: KeywordCase, indent: Indent, minify: bool) -> String {
    let tokens = tokenize(text);
    if tokens.is_empty() {
        return String::new();
    }
    let mut output = String::new();
    let indent_text = indent.as_str();
    let mut line_start = true;
    let mut previous_word = String::new();

    for token in &tokens {
        let Token::Word(word) = token else {
            if !minify {
                if line_start {
                    line_start = false;
                } else if needs_space(&output, token) {
                    output.push(' ');
                }
            }
            match token {
                Token::Quoted(value) | Token::Comment(value) => output.push_str(value),
                Token::Word(_) => {}
            }
            continue;
        };
        let upper = word.to_uppercase();
        let keyword = KEYWORDS.contains(&upper.as_str());
        let clause = clause_match(&previous_word, &upper);
        if clause && !minify && !line_start && !output.is_empty() {
            output.push('\n');
            line_start = true;
        }
        if !minify {
            if line_start {
                output.push_str(indent_text);
                line_start = false;
            } else if !output.ends_with('(') && !output.ends_with(' ') && !output.ends_with('\n') {
                output.push(' ');
            }
        } else if !output.is_empty() && !output.ends_with('(') && !output.ends_with(' ') {
            output.push(' ');
        }
        output.push_str(&apply_case(word, keyword, case));
        previous_word = upper;
    }
    output.trim().to_string()
}

fn clause_match(previous: &str, current: &str) -> bool {
    if current == "GROUP" || current == "ORDER" {
        return true;
    }
    if current == "BY" {
        return false;
    }
    CLAUSE_KEYWORDS.contains(&current)
        && previous != "GROUP"
        && previous != "ORDER"
        && !matches!(current, "ON" | "ALL")
}

fn apply_case(word: &str, keyword: bool, case: KeywordCase) -> String {
    if !keyword {
        return word.to_string();
    }
    match case {
        KeywordCase::Upper => word.to_uppercase(),
        KeywordCase::Lower => word.to_lowercase(),
        KeywordCase::Preserve => word.to_string(),
    }
}

fn needs_space(output: &str, token: &Token) -> bool {
    match token {
        Token::Quoted(value) => {
            let tight = matches!(value.as_str(), "," | ")" | "." | ";" | "(");
            !tight && !output.ends_with('(') && !output.ends_with('.')
        }
        Token::Comment(_) => !output.ends_with(' '),
        Token::Word(_) => true,
    }
}

fn tokenize(text: &str) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        if ch == '\'' || ch == '"' || ch == '`' || ch == '[' {
            let close = if ch == '[' { ']' } else { ch };
            let start = index;
            index += 1;
            while index < chars.len() {
                if chars[index] == close {
                    index += 1;
                    break;
                }
                index += 1;
            }
            tokens.push(Token::Quoted(chars[start..index].iter().collect()));
            continue;
        }
        if ch == '-' && chars.get(index + 1) == Some(&'-') {
            let start = index;
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            tokens.push(Token::Comment(chars[start..index].iter().collect()));
            continue;
        }
        if ch == '/' && chars.get(index + 1) == Some(&'*') {
            let start = index;
            index += 2;
            while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                index += 1;
            }
            index = (index + 2).min(chars.len());
            tokens.push(Token::Comment(chars[start..index].iter().collect()));
            continue;
        }
        if ch == '(' || ch == ')' || ch == ',' || ch == ';' || ch == '.' {
            tokens.push(Token::Quoted(ch.to_string()));
            index += 1;
            continue;
        }
        let start = index;
        while index < chars.len()
            && !chars[index].is_whitespace()
            && !matches!(chars[index], '(' | ')' | ',' | ';' | '\'' | '"' | '`' | '[')
        {
            index += 1;
        }
        if start == index {
            index += 1;
            continue;
        }
        tokens.push(Token::Word(chars[start..index].iter().collect()));
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uppercases_keywords_and_breaks_clauses() {
        let output = format(
            "select a, b from t where x = 1",
            KeywordCase::Upper,
            Indent::Two,
            false,
        );
        assert!(output.starts_with("SELECT a, b"));
        assert!(output.lines().any(|line| line.trim() == "FROM t"));
        assert!(output.lines().any(|line| line.trim() == "WHERE x = 1"));
    }

    #[test]
    fn preserves_strings_and_comments() {
        let output = format(
            "select 'from where', \"col\" from t -- note",
            KeywordCase::Upper,
            Indent::Two,
            false,
        );
        assert!(output.contains("'from where'"));
        assert!(output.contains("\"col\""));
        assert!(output.contains("-- note"));
    }

    #[test]
    fn minifies_to_single_line() {
        let output = format(
            "select a,\n b\nfrom t",
            KeywordCase::Upper,
            Indent::Two,
            true,
        );
        assert!(!output.contains('\n'));
        assert!(output.starts_with("SELECT a, b"));
    }

    #[test]
    fn handles_lower_and_preserve_case() {
        assert!(
            format("SELECT A FROM T", KeywordCase::Lower, Indent::Two, false).contains("select")
        );
        assert!(format("Select A", KeywordCase::Preserve, Indent::Two, false).contains("Select"));
    }

    #[test]
    fn empty_input_is_empty() {
        assert_eq!(format("   ", KeywordCase::Upper, Indent::Two, false), "");
    }
}
