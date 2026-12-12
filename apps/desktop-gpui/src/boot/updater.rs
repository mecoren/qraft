//! 更新安装：下载安装包 → minisign 验签 → 静默运行安装器。
//!
//! 与 Tauri updater 同一把公钥（`tauri.conf.json` 的 `plugins.updater.pubkey`）：
//! GPUI 壳不能直接复用 tauri-plugin-updater，但可以按其 latest.json 协议取
//! `platforms.<target>.{url, signature}`，下载后用 minisign 验签再执行，
//! 保持与 Tauri 相同的信任链。验签失败或下载失败一律不执行安装器。

use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine as _;

/// `tauri.conf.json` → `plugins.updater.pubkey`（整份 minisign 公钥文件的 base64）。
pub const UPDATE_PUBKEY_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEZFOUZFMTdDMEQ0RDQ2NEUKUldST1JrME5mT0dmL2tObWhyMkY2TmVpemt5b3dSSVJlanpibHZ0VWtyMEd1bndCcUdleWpLVm4K";

const DOWNLOAD_TIMEOUT_SECS: u64 = 180;

/// 解码 base64 文本（公钥/签名都是 base64 包裹的文本文件）。
fn decode_text(encoded: &str, label: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .map_err(|error| format!("{label} base64 解码失败: {error}"))?;
    String::from_utf8(bytes).map_err(|error| format!("{label} 不是 UTF-8 文本: {error}"))
}

/// 用 Tauri 公钥校验安装包字节。签名文件与公钥文件均为 base64 包裹的多行文本。
///
/// # Errors
///
/// 公钥/签名格式错误、key id 不匹配或签名不通过时返回可读错误。
pub fn verify_bytes(pubkey_b64: &str, signature_b64: &str, data: &[u8]) -> Result<(), String> {
    let pubkey_text = decode_text(pubkey_b64, "更新公钥")?;
    let public_key = minisign_verify::PublicKey::decode(&pubkey_text)
        .or_else(|_| minisign_verify::PublicKey::from_base64(pubkey_text.trim()))
        .map_err(|error| format!("更新公钥无效: {error}"))?;
    let signature_text = decode_text(signature_b64, "更新签名")?;
    let signature = minisign_verify::Signature::decode(&signature_text)
        .map_err(|error| format!("更新签名无效: {error}"))?;
    public_key
        .verify(data, &signature, false)
        .map_err(|error| format!("更新包验签失败: {error}"))
}

fn temp_installer_path(version: &str) -> PathBuf {
    let safe_version: String = version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    std::env::temp_dir().join(format!("qraft-update-{safe_version}.exe"))
}

/// 下载进度百分比；总长度未知时返回 `None`（界面显示不确定态）。
///
/// 下载完成后固定为 100，避免 `Content-Length` 与实际字节数不一致时停在 99。
#[allow(clippy::cast_precision_loss)] // 百分比只用于展示，u64 转 f64 精度足够
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamp 后必在 0..=100
pub fn progress_percent(downloaded: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|total| *total > 0)?;
    let ratio = downloaded.min(total) as f64 / total as f64;
    Some((ratio * 100.0).round().clamp(0.0, 100.0) as u8)
}

/// 下载并校验更新包；成功返回临时安装器路径。
///
/// `on_progress(downloaded, total)` 在每个数据块写入后调用；`total` 取自
/// `Content-Length`，服务器未提供时为 `None`。
fn download_verified_with_progress(
    version: &str,
    url: &str,
    signature_b64: &str,
    mut on_progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    let response = ureq::get(url)
        .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
        .call()
        .map_err(|error| format!("下载更新失败: {error}"))?;
    let total = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok());
    let path = temp_installer_path(version);
    let mut file =
        std::fs::File::create(&path).map_err(|error| format!("创建临时文件失败: {error}"))?;
    let mut reader = response.into_reader();
    let mut downloaded = 0_u64;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) => {
                let _ = std::fs::remove_file(&path);
                return Err(format!("读取更新包失败: {error}"));
            }
        };
        if let Err(error) = file.write_all(&buffer[..read]) {
            let _ = std::fs::remove_file(&path);
            return Err(format!("写入更新包失败: {error}"));
        }
        downloaded = downloaded.saturating_add(read as u64);
        on_progress(downloaded, total);
    }
    drop(file);

    let data = match std::fs::read(&path) {
        Ok(data) => data,
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            return Err(format!("读取更新包失败: {error}"));
        }
    };
    if let Err(error) = verify_bytes(UPDATE_PUBKEY_B64, signature_b64, &data) {
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    Ok(path)
}

/// 更新包类型；决定能否静默安装以及失败时的回退文案。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdatePackageKind {
    Nsis,
    Msi,
    Dmg,
    Deb,
    AppImage,
    Unknown,
}

/// 按下载地址后缀判断安装包类型。
#[must_use]
pub fn package_kind(url: &str) -> UpdatePackageKind {
    let path = url.split(['?', '#']).next().unwrap_or(url).to_lowercase();
    let extension = std::path::Path::new(&path)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or_default();
    match extension {
        "exe" => UpdatePackageKind::Nsis,
        "msi" => UpdatePackageKind::Msi,
        "dmg" => UpdatePackageKind::Dmg,
        "deb" => UpdatePackageKind::Deb,
        "appimage" => UpdatePackageKind::AppImage,
        _ => UpdatePackageKind::Unknown,
    }
}

/// 当前平台能否对该 URL 静默安装。只有 Windows + NSIS 走自动安装，
/// MSI/dmg/deb/AppImage 一律回退到手动下载，避免装错包。
#[must_use]
pub fn supports_auto_install(url: &str) -> bool {
    cfg!(windows) && package_kind(url) == UpdatePackageKind::Nsis
}

/// 下载、验签并静默运行 NSIS 安装器；成功返回后调用方应立即退出应用，
/// 以便安装器替换正在运行的程序。`on_progress(downloaded, total)` 在下载线程执行。
///
/// # Errors
///
/// 非 Windows 平台、非 NSIS 包、网络/磁盘失败或验签失败时返回可读错误；
/// 安装器启动失败同样返回错误（不会静默吞掉）。
pub fn download_and_install_with_progress(
    version: &str,
    url: &str,
    signature_b64: &str,
    on_progress: impl FnMut(u64, Option<u64>),
) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("自动安装目前仅支持 Windows".to_string());
    }
    if package_kind(url) != UpdatePackageKind::Nsis {
        return Err(format!(
            "该更新包类型（{:?}）不支持静默安装，请前往 Releases 手动下载",
            package_kind(url)
        ));
    }
    let installer = download_verified_with_progress(version, url, signature_b64, on_progress)?;

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new(&installer)
            .arg("/S")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| format!("启动安装器失败: {error}"))?;
    }
    #[cfg(not(windows))]
    {
        let _ = installer;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // minisign-verify 文档中的公开测试向量（prehashed 模式，内容 b"test"）。
    const PUBKEY_LINE: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const SIG_FILE: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";

    fn b64(text: &str) -> String {
        base64::engine::general_purpose::STANDARD.encode(text)
    }

    #[test]
    fn verify_accepts_tauri_wrapped_minisign_signature() {
        let pubkey_file =
            format!("untrusted comment: minisign public key: 1FE8B4420F62E799\n{PUBKEY_LINE}\n");
        verify_bytes(&b64(&pubkey_file), &b64(SIG_FILE), b"test")
            .expect("known-good signature should verify");
    }

    #[test]
    fn verify_rejects_tampered_payload() {
        let pubkey_file =
            format!("untrusted comment: minisign public key: 1FE8B4420F62E799\n{PUBKEY_LINE}\n");
        assert!(verify_bytes(&b64(&pubkey_file), &b64(SIG_FILE), b"tampered").is_err());
    }

    #[test]
    fn package_kind_routes_only_nsis_to_auto_install() {
        assert_eq!(
            package_kind("https://example.com/qraft-setup.exe"),
            UpdatePackageKind::Nsis
        );
        assert_eq!(
            package_kind("https://example.com/qraft.msi?token=1"),
            UpdatePackageKind::Msi
        );
        assert_eq!(
            package_kind("https://example.com/qraft.dmg"),
            UpdatePackageKind::Dmg
        );
        assert_eq!(
            package_kind("https://example.com/qraft.deb"),
            UpdatePackageKind::Deb
        );
        assert_eq!(
            package_kind("https://example.com/qraft.AppImage"),
            UpdatePackageKind::AppImage
        );
        assert_eq!(
            package_kind("https://example.com/latest.json"),
            UpdatePackageKind::Unknown
        );
        assert_eq!(
            supports_auto_install("https://example.com/qraft-setup.exe"),
            cfg!(windows)
        );
        assert!(!supports_auto_install("https://example.com/qraft.msi"));
    }

    #[test]
    fn progress_percent_handles_known_and_unknown_lengths() {
        assert_eq!(progress_percent(0, Some(100)), Some(0));
        assert_eq!(progress_percent(50, Some(100)), Some(50));
        assert_eq!(progress_percent(99, Some(100)), Some(99));
        assert_eq!(progress_percent(100, Some(100)), Some(100));
        assert_eq!(progress_percent(200, Some(100)), Some(100));
        assert_eq!(progress_percent(10, None), None);
        assert_eq!(progress_percent(10, Some(0)), None);
    }
}
