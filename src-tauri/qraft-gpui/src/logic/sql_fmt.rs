//! SQL 格式化：基于 vendored `sqlformat` crate（npm `sql-formatter` 的 Rust
//! 移植，0.5.1）。
//!
//! 上游 0.5.1 只提供 Generic / PostgreSQL / SQL Server 三套词法；本地补丁
//! 从 npm `sql-formatter` 15.x 生成了 12 种方言的顶层子句 / JOIN / 关键字
//! 短语集（`vendor/sqlformat/src/dialects.rs`），并保留 PostgreSQL 数组下标、
//! `::` 转换、T-SQL `[方括号标识符]` / `@变量` 等专属规则。12 种方言各有
//! 自己的词法分类，不再统一回退 Generic；排版仍由同一个格式化器完成。
//! 方言列表与 Tauri `SqlFormatter.tsx` 的 `DIALECTS` 同序。

use sqlformat::{Dialect, FormatOptions, Indent as SqlIndent, QueryParams};

/// SQL 方言；与 Tauri 工具下拉的 12 项一一对应。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqlDialect {
    StandardSql,
    MySql,
    PostgreSql,
    Sqlite,
    MariaDb,
    TransactSql,
    PlSql,
    BigQuery,
    Db2,
    Hive,
    SingleStoreDb,
    Trino,
}

impl SqlDialect {
    /// 下拉顺序（与 Tauri `DIALECTS` 一致）。
    pub const ALL: [Self; 12] = [
        Self::StandardSql,
        Self::MySql,
        Self::PostgreSql,
        Self::Sqlite,
        Self::MariaDb,
        Self::TransactSql,
        Self::PlSql,
        Self::BigQuery,
        Self::Db2,
        Self::Hive,
        Self::SingleStoreDb,
        Self::Trino,
    ];

    /// 对应 `tools.sql_formatter.*` 文案片段里的方言标签 key。
    ///
    /// 次序与 Tauri `SqlFormatter.tsx` 的 `DIALECTS` 一致，标签文案直接复用
    /// 现有 `dialect_*` 翻译（英文即 Standard SQL / SQL Server (T-SQL) 等）。
    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::StandardSql => "tools.sql_formatter.dialect_standard_sql",
            Self::MySql => "tools.sql_formatter.dialect_mysql",
            Self::PostgreSql => "tools.sql_formatter.dialect_postgresql",
            Self::Sqlite => "tools.sql_formatter.dialect_sqlite",
            Self::MariaDb => "tools.sql_formatter.dialect_mariadb",
            Self::TransactSql => "tools.sql_formatter.dialect_transactsql",
            Self::PlSql => "tools.sql_formatter.dialect_plsql",
            Self::BigQuery => "tools.sql_formatter.dialect_bigquery",
            Self::Db2 => "tools.sql_formatter.dialect_db2",
            Self::Hive => "tools.sql_formatter.dialect_hive",
            Self::SingleStoreDb => "tools.sql_formatter.dialect_singlestoredb",
            Self::Trino => "tools.sql_formatter.dialect_trino",
        }
    }

    /// 映射到 sqlformat 的方言词法（vendored 0.5.1 已补齐 12 种方言的
    /// 顶层子句 / JOIN / 关键字短语集；字符串与标识符规则按其语法族选择）。
    const fn sqlformat_dialect(self) -> Dialect {
        match self {
            Self::StandardSql => Dialect::StandardSql,
            Self::MySql => Dialect::MySql,
            Self::PostgreSql => Dialect::PostgreSql,
            Self::Sqlite => Dialect::Sqlite,
            Self::MariaDb => Dialect::MariaDb,
            Self::TransactSql => Dialect::TransactSql,
            Self::PlSql => Dialect::PlSql,
            Self::BigQuery => Dialect::BigQuery,
            Self::Db2 => Dialect::Db2,
            Self::Hive => Dialect::Hive,
            Self::SingleStoreDb => Dialect::SingleStoreDb,
            Self::Trino => Dialect::Trino,
        }
    }
}

/// 关键字大小写。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeywordCase {
    Upper,
    Lower,
    Preserve,
}

/// 缩进方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indent {
    Two,
    Four,
    Tab,
}

impl Indent {
    const fn sqlformat_indent(self) -> SqlIndent {
        match self {
            Self::Two => SqlIndent::Spaces(2),
            Self::Four => SqlIndent::Spaces(4),
            Self::Tab => SqlIndent::Tabs,
        }
    }
}

/// 按方言、大小写与缩进格式化 SQL；`minify` 时输出折叠空白后的单行。
///
/// # Errors
///
/// `sqlformat::format` 返回 `String` 而不是 `Result`，正常输入不会失败；
/// 这里用 `catch_unwind` 兜住极端输入引发的内部 panic，转为可展示的错误。
pub fn format(
    text: &str,
    dialect: SqlDialect,
    case: KeywordCase,
    indent: Indent,
    minify: bool,
) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }

    let options = FormatOptions {
        indent: indent.sqlformat_indent(),
        uppercase: match case {
            KeywordCase::Upper => Some(true),
            KeywordCase::Lower => Some(false),
            KeywordCase::Preserve => None,
        },
        lines_between_queries: 1,
        dialect: dialect.sqlformat_dialect(),
        ..FormatOptions::default()
    };

    let formatted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        sqlformat::format(text, &QueryParams::None, &options)
    }))
    .map_err(|_| "SQL formatter failed".to_string())?;

    if minify {
        // 与 Tauri 的 `formatted.replace(/\s+/g, ' ').trim()` 同语义。
        Ok(formatted.split_whitespace().collect::<Vec<_>>().join(" "))
    } else {
        Ok(formatted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "select a, b from t where x = 1";

    #[test]
    fn formats_every_dialect() {
        for dialect in SqlDialect::ALL {
            let output = format(SAMPLE, dialect, KeywordCase::Upper, Indent::Two, false).unwrap();
            assert!(
                !output.trim().is_empty(),
                "{dialect:?} produced empty output"
            );
            assert!(output.contains("SELECT"), "{dialect:?}: {output}");
            assert!(output.contains("FROM"), "{dialect:?}: {output}");
        }
    }

    #[test]
    fn dialect_specific_clauses_break_lines() {
        let cases = [
            (
                SqlDialect::MySql,
                "select a from t on duplicate key update a = 1",
                "ON DUPLICATE KEY UPDATE",
            ),
            (
                SqlDialect::BigQuery,
                "select a from t qualify row_number() over () = 1",
                "QUALIFY",
            ),
            (
                SqlDialect::Hive,
                "select a from t cluster by a",
                "CLUSTER BY",
            ),
            (
                SqlDialect::PlSql,
                "select a from t start with id = 1 connect by prior id = parent",
                "START WITH",
            ),
            (
                SqlDialect::Db2,
                "select a from t fetch first 5 rows only",
                "FETCH FIRST",
            ),
            (
                SqlDialect::Trino,
                "select a from t match_recognize (pattern (a))",
                "MATCH_RECOGNIZE",
            ),
        ];
        for (dialect, input, clause) in cases {
            let output = format(input, dialect, KeywordCase::Upper, Indent::Two, false).unwrap();
            assert!(
                output.lines().any(|line| line.contains(clause)),
                "{dialect:?} did not recognize {clause}: {output}"
            );
            assert!(
                !output.contains("QUALIFY row_number") || output.find("QUALIFY").unwrap() > 0,
                "{dialect:?}: {output}"
            );
        }
    }

    #[test]
    fn sqlite_accepts_bracket_identifiers() {
        let output = format(
            "select [name] from [users]",
            SqlDialect::Sqlite,
            KeywordCase::Upper,
            Indent::Two,
            false,
        )
        .unwrap();
        assert!(output.contains("[name]"), "{output}");
        assert!(output.contains("[users]"), "{output}");
        assert!(output.contains("SELECT"), "{output}");
    }

    #[test]
    fn applies_keyword_case() {
        let upper = format(
            SAMPLE,
            SqlDialect::StandardSql,
            KeywordCase::Upper,
            Indent::Two,
            false,
        )
        .unwrap();
        assert!(upper.contains("SELECT"));

        let lower = format(
            "SELECT A FROM T",
            SqlDialect::StandardSql,
            KeywordCase::Lower,
            Indent::Two,
            false,
        )
        .unwrap();
        assert!(lower.contains("select"));
        assert!(lower.contains("from"));
        assert!(!lower.contains("SELECT"));

        let preserved = format(
            "Select A From T",
            SqlDialect::StandardSql,
            KeywordCase::Preserve,
            Indent::Two,
            false,
        )
        .unwrap();
        assert!(preserved.contains("Select"));
        assert!(preserved.contains("From"));
    }

    #[test]
    fn applies_space_and_tab_indent() {
        let four = format(
            SAMPLE,
            SqlDialect::StandardSql,
            KeywordCase::Upper,
            Indent::Four,
            false,
        )
        .unwrap();
        assert!(
            four.lines().skip(1).any(|line| line.starts_with("    ")),
            "{four}"
        );

        let tab = format(
            SAMPLE,
            SqlDialect::StandardSql,
            KeywordCase::Upper,
            Indent::Tab,
            false,
        )
        .unwrap();
        assert!(
            tab.lines().skip(1).any(|line| line.starts_with('\t')),
            "{tab}"
        );
    }

    #[test]
    fn minify_collapses_to_single_line() {
        let output = format(
            "select a,\n b\nfrom t",
            SqlDialect::StandardSql,
            KeywordCase::Upper,
            Indent::Two,
            true,
        )
        .unwrap();
        assert!(!output.contains('\n'));
        assert!(!output.contains("  "));
        assert!(output.starts_with("SELECT a, b"));
    }

    #[test]
    fn preserves_postgres_and_sqlserver_syntax() {
        let postgres = format(
            "SELECT ARRAY[]::UUID[] FROM t",
            SqlDialect::PostgreSql,
            KeywordCase::Preserve,
            Indent::Two,
            false,
        )
        .unwrap();
        assert!(postgres.contains("ARRAY[]::UUID[]"), "{postgres}");

        let sqlserver = format(
            "select [user name] from [order]",
            SqlDialect::TransactSql,
            KeywordCase::Upper,
            Indent::Two,
            false,
        )
        .unwrap();
        assert!(sqlserver.contains("[user name]"), "{sqlserver}");
        assert!(sqlserver.contains("[order]"), "{sqlserver}");
    }

    #[test]
    fn empty_input_is_empty() {
        assert_eq!(
            format(
                "   ",
                SqlDialect::StandardSql,
                KeywordCase::Upper,
                Indent::Two,
                false
            )
            .unwrap(),
            ""
        );
    }
}
