//! 问题标记（Problem Markers）模型。
//!
//! 对应 rscode `markers.rs`（platform/markers/common/markerService.ts，Apache-2.0）：
//! `IMarker` 为 1 基行号与 UTF-16 列，由问题提供器上报。

use serde_json::Value;

/// `MarkerSeverity`。
pub const HINT: u8 = 1;
pub const INFO: u8 = 2;
pub const WARNING: u8 = 4;
pub const ERROR: u8 = 8;

/// `MarkerTag`。
pub const UNNECESSARY: u8 = 1;
pub const DEPRECATED: u8 = 2;

/// 一条问题标记：1 基行号与 UTF-16 列，按 owner 上报的原样保存。
#[derive(Clone, Debug, PartialEq)]
#[allow(clippy::derive_partial_eq_without_eq)]
pub struct Marker {
    pub owner: String,
    /// 资源的 `URI.toString()`。
    pub resource: String,
    pub severity: u8,
    pub message: String,
    pub source: Option<String>,
    /// 字符串或 `{ value, target }`。
    pub code: Value,
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
    pub tags: Vec<u8>,
    pub related_information: Value,
    pub model_version_id: Option<u64>,
    pub origin: Option<String>,
}

impl Marker {
    /// `_toMarker`：没有消息时返回 `None`；小于 1 的位置与早于起点的终点被修正。
    #[must_use]
    pub fn new(owner: &str, resource: &str, data: &Value) -> Option<Self> {
        let message = data["message"]
            .as_str()
            .filter(|message| !message.is_empty())?;
        let number = |key: &str| data[key].as_f64().unwrap_or(0.0);
        let start_line = if number("startLineNumber") > 0.0 {
            number("startLineNumber")
        } else {
            1.0
        };
        let start_column = if number("startColumn") > 0.0 {
            number("startColumn")
        } else {
            1.0
        };
        let end_line = if number("endLineNumber") >= start_line {
            number("endLineNumber")
        } else {
            start_line
        };
        let end_column = if number("endColumn") > 0.0 {
            number("endColumn")
        } else {
            start_column
        };
        // `Number.MAX_VALUE` 终点列饱和到 usize::MAX，由 validateRange 按行钳制。
        Some(Self {
            owner: owner.to_string(),
            resource: resource.to_string(),
            severity: data["severity"].as_u64().unwrap_or(0) as u8,
            message: message.to_string(),
            source: data["source"].as_str().map(String::from),
            code: data["code"].clone(),
            start_line: start_line as usize,
            start_column: start_column as usize,
            end_line: end_line as usize,
            end_column: end_column as usize,
            tags: data["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_u64)
                .map(|tag| tag as u8)
                .collect(),
            related_information: data["relatedInformation"].clone(),
            model_version_id: data["modelVersionId"].as_u64(),
            origin: data["origin"].as_str().map(String::from),
        })
    }

    /// 序列化为 `IMarkerData`。
    #[must_use]
    pub fn to_data(&self) -> Value {
        let mut data = serde_json::json!({
            "severity": self.severity,
            "message": self.message,
            "startLineNumber": self.start_line,
            "startColumn": self.start_column,
            "endLineNumber": self.end_line,
            "endColumn": self.end_column,
        });
        let optional = [
            ("source", self.source.clone().map(Value::from)),
            ("code", Some(self.code.clone())),
            ("relatedInformation", Some(self.related_information.clone())),
            ("modelVersionId", self.model_version_id.map(Value::from)),
            ("origin", self.origin.clone().map(Value::from)),
        ];
        for (key, value) in optional {
            if let Some(value) = value.filter(|value| !value.is_null()) {
                data[key] = value;
            }
        }
        if !self.tags.is_empty() {
            data["tags"] = self.tags.clone().into();
        }
        data
    }

    /// 是否带有某个 `MarkerTag`。
    #[must_use]
    pub fn has_tag(&self, tag: u8) -> bool {
        self.tags.contains(&tag)
    }
}

/// `MarkerStatistics`。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkerStatistics {
    pub errors: usize,
    pub warnings: usize,
    pub infos: usize,
    pub unknowns: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn marker_round_trips_its_data_and_sanitizes_positions() {
        let data = json!({
            "severity": ERROR,
            "message": "boom",
            "startLineNumber": 3,
            "startColumn": 2,
            "endLineNumber": 1,
            "endColumn": 0,
            "source": "rust",
            "tags": [UNNECESSARY],
        });
        let marker = Marker::new("owner", "file:///a", &data).expect("valid marker");
        assert_eq!(marker.start_line, 3);
        assert_eq!(marker.end_line, 3);
        assert_eq!(marker.end_column, 2);
        assert!(marker.has_tag(UNNECESSARY));
        assert!(!marker.has_tag(DEPRECATED));
        let round_trip = Marker::new("owner", "file:///a", &marker.to_data()).expect("round trip");
        assert_eq!(round_trip, marker);
        assert!(Marker::new("owner", "file:///a", &json!({ "message": "" })).is_none());
    }
}
