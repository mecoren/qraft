//! 手动更新检查：只读 GitHub Releases 的 `latest.json`，不自动下载或安装。
//!
//! 与 Tauri/GPUI 版同源（同一 URL、只比较版本号），但本壳是独立可执行文件，
//! 不使用发布版安装器，因此结果只展示版本与说明，并提供 Releases 页面入口。

use serde_json::Value;

use crate::app::QraftApp;

/// 与 Tauri/GPUI 相同的更新清单地址。
pub const LATEST_URL: &str =
    "https://github.com/mecoren/qraft/releases/latest/download/latest.json";

/// 远端版本信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub published: Option<String>,
    pub url: Option<String>,
}

/// 更新检查状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    Latest,
    Available(UpdateInfo),
    Failed(String),
}

impl UpdateStatus {
    pub const fn checking(&self) -> bool {
        matches!(self, Self::Checking)
    }
}

/// 比较语义化版本；非数字段按字符串比较。
pub fn is_newer(latest: &str, current: &str) -> bool {
    fn parts(version: &str) -> Vec<u64> {
        version
            .trim_start_matches('v')
            .split('.')
            .map(|part| {
                part.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    }
    let mut latest = parts(latest);
    let mut current = parts(current);
    let len = latest.len().max(current.len());
    latest.resize(len, 0);
    current.resize(len, 0);
    latest > current
}

/// 解析 `latest.json`；缺少版本号视为无效。
pub fn parse(body: &str, current: &str) -> Result<UpdateStatus, String> {
    let json: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
    let version = json
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing version".to_string())?
        .to_string();
    if !is_newer(&version, current) {
        return Ok(UpdateStatus::Latest);
    }
    let platform = json
        .get("platforms")
        .and_then(Value::as_object)
        .and_then(|platforms| {
            platforms
                .get("windows-x86_64")
                .or_else(|| platforms.values().next())
        });
    Ok(UpdateStatus::Available(UpdateInfo {
        version,
        notes: json
            .get("notes")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        published: json
            .get("pub_date")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        url: platform
            .and_then(|platform| platform.get("url"))
            .and_then(Value::as_str)
            .map(ToString::to_string),
    }))
}

/// 后台检查更新；结果经 `AppHandle` 回写。
pub fn check(handle: Option<rune::AppHandle<QraftApp>>) {
    let worker = handle.clone();
    let spawned = rune::task::spawn("qraft update check", move || {
        let status = fetch_status();
        if let Some(handle) = worker {
            handle.update(|app: &mut QraftApp, _tx| {
                app.update = status;
            });
        }
    });
    if spawned.is_err()
        && let Some(handle) = handle
    {
        handle.update(|app: &mut QraftApp, _tx| {
            app.update = UpdateStatus::Failed("failed to start worker".to_string());
        });
    }
}

fn fetch_status() -> UpdateStatus {
    let response = match ureq::get(LATEST_URL)
        .timeout(std::time::Duration::from_secs(8))
        .call()
    {
        Ok(response) => response,
        Err(error) => return UpdateStatus::Failed(error.to_string()),
    };
    let body = match response.into_string() {
        Ok(body) => body,
        Err(error) => return UpdateStatus::Failed(error.to_string()),
    };
    parse(&body, env!("CARGO_PKG_VERSION")).unwrap_or_else(UpdateStatus::Failed)
}

#[cfg(test)]
mod tests {
    use super::{UpdateInfo, UpdateStatus, is_newer, parse};

    #[test]
    fn version_comparison_handles_padding_and_prefix() {
        assert!(is_newer("0.3.9", "0.3.8"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(!is_newer("0.3.8", "0.3.8"));
        assert!(!is_newer("0.3.7", "0.3.8"));
        assert!(is_newer("0.3.10", "0.3.9"));
    }

    #[test]
    #[ignore = "network: hits the GitHub Releases latest.json endpoint"]
    fn live_endpoint_returns_a_version() {
        let status = super::fetch_status();
        assert!(
            matches!(status, UpdateStatus::Latest | UpdateStatus::Available(_)),
            "{status:?}"
        );
    }

    #[test]
    fn parses_latest_json() {
        let body = r#"{
            "version": "9.9.9",
            "pub_date": "2026-12-11T00:00:00Z",
            "notes": "notes here",
            "platforms": { "windows-x86_64": { "url": "https://example.test/app.exe" } }
        }"#;
        assert_eq!(
            parse(body, "0.3.8").unwrap(),
            UpdateStatus::Available(UpdateInfo {
                version: "9.9.9".to_string(),
                notes: Some("notes here".to_string()),
                published: Some("2026-12-11T00:00:00Z".to_string()),
                url: Some("https://example.test/app.exe".to_string()),
            })
        );
        assert_eq!(parse(body, "9.9.9").unwrap(), UpdateStatus::Latest);
        assert!(parse("{}", "0.3.8").is_err());
    }
}
