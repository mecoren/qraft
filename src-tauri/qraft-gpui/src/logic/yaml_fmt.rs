//! YAML 格式化：多文档往返 + 可选递归键排序。
//!
//! 与前端 `yaml` 库的差异：`serde_yaml` 不保留注释与原始引号风格（降级为
//!「语义等价」格式化）；多文档用 `---` 分隔保留。

use serde_yaml::{Mapping, Value};

/// 格式化 YAML；空输入返回空串。
pub fn format(text: &str, sort_keys: bool) -> Result<String, String> {
    if text.trim().is_empty() {
        return Ok(String::new());
    }
    let mut documents = Vec::new();
    for document in serde_yaml::Deserializer::from_str(text) {
        let mut value = Value::deserialize(document).map_err(|error| error.to_string())?;
        if sort_keys {
            sort_mapping(&mut value);
        }
        documents.push(value);
    }
    let mut output = String::new();
    for (index, document) in documents.iter().enumerate() {
        if index > 0 {
            output.push_str("---\n");
        }
        output.push_str(&serde_yaml::to_string(document).map_err(|error| error.to_string())?);
    }
    Ok(output)
}

fn sort_mapping(value: &mut Value) {
    match value {
        Value::Mapping(mapping) => {
            let mut entries: Vec<(Value, Value)> = std::mem::take(mapping).into_iter().collect();
            for (_, value) in &mut entries {
                sort_mapping(value);
            }
            entries.sort_by(|(left, _), (right, _)| {
                left.as_str()
                    .unwrap_or_default()
                    .cmp(right.as_str().unwrap_or_default())
            });
            let mut sorted = Mapping::new();
            for (key, value) in entries {
                sorted.insert(key, value);
            }
            *mapping = sorted;
        }
        Value::Sequence(sequence) => {
            for item in sequence {
                sort_mapping(item);
            }
        }
        _ => {}
    }
}

use serde::Deserialize;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_mapping_and_sorts_keys() {
        let output = format("b: 1\na: 2\n", true).unwrap();
        let a = output.find("a:").unwrap();
        let b = output.find("b:").unwrap();
        assert!(a < b);
        assert!(output.contains("a: 2"));
    }

    #[test]
    fn keeps_multiple_documents() {
        let output = format("a: 1\n---\nb: 2\n", false).unwrap();
        assert!(output.contains("---"));
        assert!(output.contains("a: 1"));
        assert!(output.contains("b: 2"));
    }

    #[test]
    fn rejects_invalid_yaml() {
        assert!(format("a: [1,", false).is_err());
        assert_eq!(format("   ", false).unwrap(), "");
    }
}
