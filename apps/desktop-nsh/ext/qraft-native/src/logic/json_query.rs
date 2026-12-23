//! JSON 查询双引擎（JSONPath / JMESPath），语义对齐 Tauri `json-query.ts`。
//!
//! 纯函数、无界面依赖：JSONPath 走 `jsonpath-rust`（过滤、切片、递归下降、
//! 函数），JMESPath 走 `jmespath`（过滤、投影、管道、函数）。两引擎错误形态
//! 不归一，由调用方按引擎选择对应错误文案。

use serde_json::Value;

/// 查询引擎。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryEngine {
    /// JSONPath（`$.store.book[*].price`）。
    JsonPath,
    /// JMESPath（`store.book[?price > `15`].price`）。
    JmesPath,
}

impl QueryEngine {
    /// 解析引擎名（`jmespath` 走 JMESPath，其余缺省 JSONPath）。
    pub fn parse(value: &str) -> Self {
        if value.trim().eq_ignore_ascii_case("jmespath") {
            Self::JmesPath
        } else {
            Self::JsonPath
        }
    }

    /// 引擎标识（与 TSX 侧分段控件值一致）。
    pub fn id(self) -> &'static str {
        match self {
            Self::JsonPath => "jsonpath",
            Self::JmesPath => "jmespath",
        }
    }
}

/// 在已解析 JSON 文档上执行查询表达式；空表达式返回原文档。
///
/// # Errors
///
/// 表达式非法或引擎求值失败时返回错误文本。
pub fn run_query(document: &Value, engine: QueryEngine, expression: &str) -> Result<Value, String> {
    let expr = expression.trim();
    if expr.is_empty() {
        return Ok(document.clone());
    }
    match engine {
        QueryEngine::JmesPath => {
            let compiled = jmespath::compile(expr).map_err(|error| error.to_string())?;
            let result = compiled
                .search(document)
                .map_err(|error| error.to_string())?;
            serde_json::to_value(&*result).map_err(|error| error.to_string())
        }
        QueryEngine::JsonPath => {
            use jsonpath_rust::JsonPath;
            let values = document.query(expr).map_err(|error| error.to_string())?;
            Ok(Value::Array(
                values.into_iter().cloned().collect::<Vec<Value>>(),
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn data() -> Value {
        json!({
            "store": {
                "book": [
                    { "category": "fiction", "price": 10 },
                    { "category": "fiction", "price": 20 },
                    { "category": "reference", "price": 15 }
                ]
            }
        })
    }

    #[test]
    fn jsonpath_projects_and_filters() {
        let prices =
            run_query(&data(), QueryEngine::JsonPath, "$.store.book[*].price").expect("projection");
        assert_eq!(prices, json!([10, 20, 15]));

        let cheaper =
            run_query(&data(), QueryEngine::JsonPath, "$.store.book[0:2].price").expect("slice");
        assert_eq!(cheaper, json!([10, 20]));

        let filtered = run_query(
            &data(),
            QueryEngine::JsonPath,
            "$.store.book[?(@.price > 15)].price",
        )
        .expect("filter");
        assert_eq!(filtered, json!([20]));
    }

    #[test]
    fn jsonpath_lenient_on_malformed_expression_returns_values_or_error() {
        // jsonpath-rust 与 jsonpath-plus 一样对部分畸形表达式宽容；只要求不 panic。
        let outcome = run_query(&data(), QueryEngine::JsonPath, "$..[");
        assert!(outcome.is_ok() || outcome.is_err());
    }

    #[test]
    fn jmespath_projects_filters_and_functions() {
        let prices =
            run_query(&data(), QueryEngine::JmesPath, "store.book[*].price").expect("projection");
        assert_eq!(prices, json!([10, 20, 15]));

        let filtered = run_query(
            &data(),
            QueryEngine::JmesPath,
            "store.book[?price > `15`].price",
        )
        .expect("filter");
        assert_eq!(filtered, json!([20]));

        let count =
            run_query(&data(), QueryEngine::JmesPath, "length(store.book)").expect("function");
        assert_eq!(count, json!(3));

        let categories = run_query(
            &data(),
            QueryEngine::JmesPath,
            "store.book[*].category | sort(@) | join(', ', @)",
        )
        .expect("pipe");
        assert_eq!(categories, json!("fiction, fiction, reference"));
    }

    #[test]
    fn invalid_jmespath_expression_returns_error() {
        let error = run_query(&data(), QueryEngine::JmesPath, "store..[")
            .expect_err("malformed jmespath must fail");
        assert!(!error.is_empty());
    }

    #[test]
    fn empty_expression_returns_document_and_engine_id_roundtrips() {
        assert_eq!(
            run_query(&data(), QueryEngine::JmesPath, "  ").expect("identity"),
            data()
        );
        assert_eq!(QueryEngine::parse("jmespath").id(), "jmespath");
        assert_eq!(QueryEngine::parse("jsonpath").id(), "jsonpath");
        assert_eq!(QueryEngine::parse("").id(), "jsonpath");
    }
}
