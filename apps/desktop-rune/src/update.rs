//! 手动更新检查：读取 GitHub Releases 的 `latest.json`，下载并验签后启动官方安装包。
//!
//! 与 Tauri/GPUI 版同源（同一 URL、同一 minisign 公钥），下载的安装包必须先通过
//! `latest.json#platforms.*.signature` 的 minisign 校验与签名内版本比对，失败即删除
//! 临时文件，绝不启动未经校验的可执行文件。

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::app::QraftApp;

/// 与 Tauri/GPUI 相同的更新清单地址。
pub const LATEST_URL: &str =
    "https://github.com/mecoren/qraft/releases/latest/download/latest.json";

/// 更新失败时的官方 Releases 回退页（Tauri/GPUI 同入口）。
pub const RELEASES_URL: &str = "https://github.com/mecoren/qraft/releases/latest";

/// 允许的清单平台键，按优先级排列（Tauri updater 先选带安装器类型的条目）。
///
/// 只认 Windows x64 条目：清单缺失时不得回退到 macOS / Linux 资产。
const PLATFORM_KEYS: &[&str] = &["windows-x86_64-nsis", "windows-x86_64"];

/// Tauri updater 的 minisign 公钥（`tauri.conf.json#plugins.updater.pubkey`，base64 包装）。
const UPDATE_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEZFOUZFMTdDMEQ0RDQ2NEUKUldST1JrME5mT0dmL2tObWhyMkY2TmVpemt5b3dSSVJlanpibHZ0VWtyMEd1bndCcUdleWpLVm4K";

/// 远端版本信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub published: Option<String>,
    pub url: Option<String>,
    /// minisign 签名（base64 包装的 .sig 文件内容）。
    pub signature: Option<String>,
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

/// 更新包下载 / 安装阶段。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum UpdateDownload {
    #[default]
    Idle,
    Downloading(u8),
    Ready(std::path::PathBuf),
    Installing,
    Failed(String),
}

/// 后台下载并验签更新包；进度写回 `QraftApp::update_download`。
///
/// 签名缺失或下载地址不在官方 Releases 前缀内时，在发起下载前直接失败：
/// 与 Tauri 清单「签名必填」同口径，不先把安装包拉完再删除。
pub fn download(
    handle: Option<rune::AppHandle<QraftApp>>,
    url: String,
    signature: Option<String>,
    version: String,
) {
    let Some(handle) = handle else {
        return;
    };
    let Some(signature) = signature else {
        reject(
            &handle,
            "update manifest has no signature; refusing to download",
        );
        return;
    };
    if let Err(error) = validate_update_url(&url) {
        reject(&handle, &error);
        return;
    }
    let worker = handle.clone();
    let spawned = rune::task::spawn("qraft update download", move || {
        let result = download_to(&url, &worker).and_then(|path| {
            let data = std::fs::read(&path).map_err(|error| error.to_string())?;
            if let Err(error) = verify_package(&data, &signature, &version) {
                let _ = std::fs::remove_file(&path);
                return Err(error);
            }
            Ok(path)
        });
        worker.update(move |app: &mut QraftApp, _tx| {
            app.update_download = match result {
                Ok(path) => UpdateDownload::Ready(path),
                Err(error) => UpdateDownload::Failed(error),
            };
        });
    });
    if spawned.is_err() {
        handle.update(|app: &mut QraftApp, _tx| {
            app.update_download = UpdateDownload::Failed("failed to start worker".to_string());
        });
    } else {
        handle.update(|app: &mut QraftApp, _tx| {
            app.update_download = UpdateDownload::Downloading(0);
        });
    }
}

/// 下载前拒绝：写入失败状态并提示，不启动后台线程。
fn reject(handle: &rune::AppHandle<QraftApp>, error: &str) {
    let error = error.to_string();
    handle.update(move |app: &mut QraftApp, _tx| {
        app.update_download = UpdateDownload::Failed(error);
    });
}

/// 更新包地址守卫：只允许官方 Releases 前缀与 `.exe` 资产。
fn validate_update_url(url: &str) -> Result<(), String> {
    const PREFIX: &str = "https://github.com/mecoren/qraft/releases/download/";
    if !url.starts_with(PREFIX) {
        return Err("update URL is outside the Qraft release host".to_string());
    }
    let name = url.rsplit('/').next().unwrap_or_default();
    if name.is_empty() || !name.to_ascii_lowercase().ends_with(".exe") {
        return Err("unsupported update package (expect .exe)".to_string());
    }
    Ok(())
}

/// minisign 验签 + 签名内版本比对（与 Tauri updater 同口径）。
///
/// # Errors
///
/// 公钥/签名编码非法、签名不匹配、签名缺少 version 或与 `version` 不一致时返回可读错误。
fn verify_package(data: &[u8], signature_b64: &str, version: &str) -> Result<(), String> {
    let key_text = STANDARD
        .decode(UPDATE_PUBKEY)
        .map_err(|error| format!("invalid update public key: {error}"))?;
    let key_text = String::from_utf8(key_text)
        .map_err(|error| format!("update public key is not utf8: {error}"))?;
    let public_key = minisign_verify::PublicKey::decode(&key_text)
        .map_err(|error| format!("invalid update public key: {error}"))?;
    let signature_text = STANDARD
        .decode(signature_b64)
        .map_err(|error| format!("invalid update signature: {error}"))?;
    let signature_text = std::str::from_utf8(&signature_text)
        .map_err(|error| format!("update signature is not utf8: {error}"))?;
    let signature = minisign_verify::Signature::decode(signature_text)
        .map_err(|error| format!("invalid update signature: {error}"))?;
    public_key
        .verify(data, &signature, true)
        .map_err(|error| format!("update signature verification failed: {error}"))?;
    let signed_version = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"));
    // Tauri 默认不强制签名携带 version（旧签名没有该字段）；带了就比对，
    // 阻止「旧签名 + 抬高清单版本号」的降级替换。
    if let Some(signed_version) = signed_version
        && !versions_match(signed_version, version)
    {
        return Err(format!(
            "signed version {signed_version} does not match {version}"
        ));
    }
    Ok(())
}

/// 版本等价比较：可解析为 semver 时按 semver（预发布/构建元数据），否则按字面。
fn versions_match(left: &str, right: &str) -> bool {
    let normalize = |value: &str| value.trim().trim_start_matches('v').to_string();
    match (
        semver::Version::parse(&normalize(left)),
        semver::Version::parse(&normalize(right)),
    ) {
        (Ok(left), Ok(right)) => left == right,
        _ => normalize(left) == normalize(right),
    }
}

fn download_to(
    url: &str,
    handle: &rune::AppHandle<QraftApp>,
) -> Result<std::path::PathBuf, String> {
    validate_update_url(url)?;
    let name = url
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("qraft-update.exe");
    let dir = crate::prefs::data_dir().join("updates");
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let path = dir.join(name);
    let response = ureq::get(url)
        .timeout(std::time::Duration::from_secs(300))
        .call()
        .map_err(|error| error.to_string())?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let mut reader = response.into_reader();
    let mut file = std::fs::File::create(&path).map_err(|error| error.to_string())?;
    let mut buffer = vec![0_u8; 256 * 1024];
    let mut written = 0_u64;
    let mut last_percent = 101_u8;
    loop {
        use std::io::{Read as _, Write as _};
        let count = reader
            .read(&mut buffer)
            .map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])
            .map_err(|error| error.to_string())?;
        written += count as u64;
        let percent = if total == 0 {
            0
        } else {
            written
                .saturating_mul(100)
                .checked_div(total)
                .unwrap_or(0)
                .min(99) as u8
        };
        if percent != last_percent {
            last_percent = percent;
            handle.update(move |app: &mut QraftApp, _tx| {
                if matches!(app.update_download, UpdateDownload::Downloading(_)) {
                    app.update_download = UpdateDownload::Downloading(percent);
                }
            });
        }
    }
    if written == 0 {
        return Err("update package is empty".to_string());
    }
    Ok(path)
}

/// 校验并启动已下载的安装包；成功后退出当前进程，让安装器接管。
pub fn install(
    handle: Option<rune::AppHandle<QraftApp>>,
    path: &std::path::Path,
    signature: Option<&str>,
    version: &str,
) {
    let Some(handle) = handle else {
        return;
    };
    // 启动前再验一次：下载到安装之间文件仍可能被替换。
    let verified = signature.map_or_else(
        || Err("update manifest has no signature; refusing to install".to_string()),
        |signature| {
            std::fs::read(path)
                .map_err(|error| error.to_string())
                .and_then(|data| verify_package(&data, signature, version))
        },
    );
    if let Err(error) = verified {
        let _ = std::fs::remove_file(path);
        handle.update(move |app: &mut QraftApp, _tx| {
            app.update_download = UpdateDownload::Failed(error);
        });
        return;
    }
    handle.update(|app: &mut QraftApp, _tx| {
        app.update_download = UpdateDownload::Installing;
    });
    #[cfg(windows)]
    let result = install_command(path).spawn();
    #[cfg(not(windows))]
    let result = std::process::Command::new(path).spawn();
    match result {
        Ok(_) => handle.quit(),
        Err(error) => handle.update(move |app: &mut QraftApp, _tx| {
            app.update_download = UpdateDownload::Failed(error.to_string());
        }),
    }
}

/// Tauri NSIS 的更新参数：passive（`/P`）+ 更新模式（`/UPDATE`）。
#[cfg(windows)]
fn install_args() -> [&'static str; 2] {
    ["/P", "/UPDATE"]
}

/// 构造安装器命令：隐藏控制台窗口，参数与 Tauri updater 的 NSIS 分支一致。
#[cfg(windows)]
fn install_command(path: &std::path::Path) -> std::process::Command {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new(path);
    command.args(install_args());
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

/// 比较语义化版本；可解析为 semver 时按 semver，否则回退数字前缀比较。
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
    let normalize = |value: &str| value.trim().trim_start_matches('v').to_string();
    if let (Ok(latest), Ok(current)) = (
        semver::Version::parse(&normalize(latest)),
        semver::Version::parse(&normalize(current)),
    ) {
        return latest > current;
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
        .and_then(select_platform)
        .ok_or_else(|| {
            format!(
                "update manifest has no Windows x64 package (expected {})",
                PLATFORM_KEYS.join(" or ")
            )
        })?;
    Ok(UpdateStatus::Available(UpdateInfo {
        version,
        notes: json
            .get("notes")
            .and_then(Value::as_str)
            .and_then(sanitize_notes),
        published: json
            .get("pub_date")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        url: platform
            .get("url")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        signature: platform
            .get("signature")
            .and_then(Value::as_str)
            .map(ToString::to_string),
    }))
}

/// 按 `PLATFORM_KEYS` 优先级选择平台条目；不消费其他平台（macOS/Linux）。
fn select_platform(platforms: &serde_json::Map<String, Value>) -> Option<&Value> {
    PLATFORM_KEYS.iter().find_map(|key| platforms.get(*key))
}

/// 过滤 Tauri action 自动附带的英文样板行；清洗后为空返回 `None`。
fn sanitize_notes(notes: &str) -> Option<String> {
    let cleaned: Vec<&str> = notes
        .lines()
        .filter(|line| !line.to_lowercase().contains("see the assets"))
        .collect();
    let trimmed = cleaned.join("\n").trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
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
    fn version_comparison_follows_semver_prerelease_order() {
        assert!(is_newer("0.4.0-beta.1", "0.3.8"));
        assert!(is_newer("0.4.0", "0.4.0-beta.1"));
        assert!(!is_newer("0.4.0-beta.1", "0.4.0"));
        assert!(!is_newer("0.4.0-alpha", "0.4.0-beta"));
        assert!(super::versions_match("v0.4.0", "0.4.0"));
        assert!(!super::versions_match("0.4.0-beta.1", "0.4.0"));
    }

    #[test]
    fn platform_selection_prefers_nsis_and_never_falls_back_to_other_os() {
        let body = r#"{
            "version": "9.9.9",
            "platforms": {
                "darwin-aarch64": { "url": "https://example.test/mac.dmg", "signature": "mac" },
                "windows-x86_64": { "url": "https://example.test/plain.exe", "signature": "plain" },
                "windows-x86_64-nsis": { "url": "https://example.test/nsis.exe", "signature": "nsis" }
            }
        }"#;
        let UpdateStatus::Available(info) = parse(body, "0.3.8").unwrap() else {
            panic!("expected an available update");
        };
        assert_eq!(info.url.as_deref(), Some("https://example.test/nsis.exe"));

        let mac_only = r#"{
            "version": "9.9.9",
            "platforms": {
                "darwin-aarch64": { "url": "https://example.test/mac.dmg", "signature": "mac" }
            }
        }"#;
        let error = parse(mac_only, "0.3.8").unwrap_err();
        assert!(error.contains("Windows"), "{error}");
    }

    #[test]
    fn notes_strip_tauri_action_boilerplate() {
        assert_eq!(
            super::sanitize_notes("See the assets below to download.\n\n- fix A\n- fix B"),
            Some("- fix A\n- fix B".to_string())
        );
        assert_eq!(
            super::sanitize_notes("see the assets below to download and install"),
            None
        );
        assert_eq!(
            super::sanitize_notes("修复拖放"),
            Some("修复拖放".to_string())
        );
    }

    #[test]
    fn update_url_must_stay_on_the_official_release_host() {
        assert!(
            super::validate_update_url(
                "https://github.com/mecoren/qraft/releases/download/v0.3.9/Qraft-Setup.exe"
            )
            .is_ok()
        );
        assert!(super::validate_update_url("https://example.test/Qraft-Setup.exe").is_err());
        assert!(
            super::validate_update_url(
                "https://github.com/mecoren/qraft/releases/download/v0.3.9/Qraft.dmg"
            )
            .is_err()
        );
    }

    #[cfg(windows)]
    #[test]
    fn install_args_match_tauri_nsis_update_mode() {
        assert_eq!(super::install_args(), ["/P", "/UPDATE"]);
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
            "platforms": { "windows-x86_64": { "url": "https://example.test/app.exe", "signature": "sig" } }
        }"#;
        assert_eq!(
            parse(body, "0.3.8").unwrap(),
            UpdateStatus::Available(UpdateInfo {
                version: "9.9.9".to_string(),
                notes: Some("notes here".to_string()),
                published: Some("2026-12-11T00:00:00Z".to_string()),
                url: Some("https://example.test/app.exe".to_string()),
                signature: Some("sig".to_string()),
            })
        );
        assert_eq!(parse(body, "9.9.9").unwrap(), UpdateStatus::Latest);
        assert!(parse("{}", "0.3.8").is_err());
    }

    #[test]
    fn verification_rejects_malformed_signature() {
        assert!(super::verify_package(b"payload", "not base64!", "0.3.9").is_err());
        assert!(super::verify_package(b"payload", "c2ln", "0.3.9").is_err());
    }
}
