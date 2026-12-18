//! IP 归属地在线查询（local-first 登记例外）。
//!
//! 数据源与 Tauri `crates/qraft-tauri/src/net/ip_lookup.rs` 完全一致：
//! - `ip-api.com` 免费接口（仅 HTTP，字段子集与 Tauri 相同）
//! - `flagcdn.com` 国旗 PNG（转为 base64 data URI）
//!
//! 仅用户显式点击查询时调用；域名硬编码白名单，查询 IP 先经字符白名单校验，
//! 杜绝路径注入。无自动请求、无遥测。

use std::io::Read as _;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};

const API_BASE_URL: &str = "http://ip-api.com/json/";
const API_FIELDS: &str = "status,message,country,countryCode,region,regionName,city,zip,lat,lon,timezone,offset,isp,org,as,mobile,proxy,hosting,query";
const FLAG_BASE_URL: &str = "https://flagcdn.com/w80/";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_FLAG_BYTES: u64 = 256 * 1024;

fn validate_lookup_ip(ip: &str) -> Result<(), String> {
    if ip.is_empty() || ip.len() > 45 {
        return Err("invalid ip length".to_owned());
    }
    let ok_chars = ip
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == ':');
    if !ok_chars || !(ip.contains('.') || ip.contains(':')) {
        return Err("invalid ip characters".to_owned());
    }
    Ok(())
}

fn build_api_url(ip: Option<&str>) -> Result<String, String> {
    match ip.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => {
            validate_lookup_ip(text)?;
            Ok(format!("{API_BASE_URL}{text}?fields={API_FIELDS}"))
        }
        None => Ok(format!("{API_BASE_URL}?fields={API_FIELDS}")),
    }
}

fn parse_asn(raw: &str) -> (Option<u32>, Option<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    let body = trimmed.strip_prefix("AS").unwrap_or(trimmed);
    let split = body.find(' ');
    let num_part = split.map_or(body, |idx| &body[..idx]);
    let number = num_part.parse::<u32>().ok();
    let org = match (split, number) {
        (Some(idx), Some(_)) => {
            let rest = body[idx..].trim();
            (!rest.is_empty()).then(|| rest.to_string())
        }
        _ => None,
    };
    (
        number,
        org.or_else(|| number.is_none().then(|| trimmed.to_string())),
    )
}

fn format_offset(seconds: i64) -> String {
    let total = seconds.abs();
    let sign = if seconds < 0 { '-' } else { '+' };
    format!("{sign}{:02}:{:02}", total / 3600, (total % 3600) / 60)
}

fn timezone_display(timezone: Option<&str>, offset: Option<i64>) -> Option<String> {
    let tz = timezone?;
    let offset_text = offset.map(format_offset)?;
    let abbr = tz
        .parse::<chrono_tz::Tz>()
        .ok()
        .map(|zone| {
            chrono::Utc::now()
                .with_timezone(&zone)
                .format("%Z")
                .to_string()
        })
        .filter(|abbr| !abbr.is_empty() && !abbr.starts_with('+') && !abbr.starts_with('-'));
    Some(match abbr {
        Some(abbr) => format!("{offset_text} ({abbr})"),
        None => format!("{offset_text} ({tz})"),
    })
}

fn derive_network_type(mobile: bool, proxy: bool, hosting: bool) -> String {
    if mobile {
        "(MOB) - Mobile ISP".to_owned()
    } else if hosting {
        "(DCH) - Data Center/Web Hosting/Transit".to_owned()
    } else if proxy {
        "(PROXY) - Proxy/VPN Exit Node".to_owned()
    } else {
        "(ISP) - Fixed Line ISP".to_owned()
    }
}

fn fetch_flag(country_code: &str) -> Option<String> {
    let code = country_code.trim().to_ascii_lowercase();
    if code.len() != 2 || !code.chars().all(|ch| ch.is_ascii_lowercase()) {
        return None;
    }
    let url = format!("{FLAG_BASE_URL}{code}.png");
    let response = ureq::get(&url)
        .timeout(Duration::from_secs(8))
        .call()
        .ok()?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_FLAG_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn text_or_none(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// 查询 IP 归属地；`None` 表示查询本机公网 IP。
///
/// # Errors
///
/// IP 字符非法、网络失败或上游返回 fail 状态时返回可读错误。
pub fn lookup(ip: Option<&str>) -> Result<Value, String> {
    let url = build_api_url(ip)?;
    let response = ureq::get(&url)
        .timeout(REQUEST_TIMEOUT)
        .call()
        .map_err(|error| format!("ip lookup failed: {error}"))?;
    let raw = response
        .into_string()
        .map_err(|error| format!("ip lookup read failed: {error}"))?;
    let api: Value =
        serde_json::from_str(&raw).map_err(|error| format!("ip lookup json failed: {error}"))?;
    if api.get("status").and_then(Value::as_str) == Some("fail") {
        let message = text_or_none(&api, "message").unwrap_or_else(|| "unknown error".to_owned());
        return Err(format!("ip lookup failed: {message}"));
    }
    let mobile = api.get("mobile").and_then(Value::as_bool).unwrap_or(false);
    let proxy = api.get("proxy").and_then(Value::as_bool).unwrap_or(false);
    let hosting = api.get("hosting").and_then(Value::as_bool).unwrap_or(false);
    let as_field = text_or_none(&api, "as");
    let (asn_number, asn_org) = as_field.as_deref().map_or((None, None), parse_asn);
    let country_code = text_or_none(&api, "countryCode");
    let flag = country_code.as_deref().and_then(fetch_flag);
    let offset = api.get("offset").and_then(Value::as_i64);
    let timezone = text_or_none(&api, "timezone");
    Ok(json!({
        "queryIp": text_or_none(&api, "query"),
        "country": text_or_none(&api, "country"),
        "countryCode": country_code,
        "region": text_or_none(&api, "regionName"),
        "city": text_or_none(&api, "city"),
        "orgIsp": text_or_none(&api, "org").or_else(|| text_or_none(&api, "isp")),
        "asnNumber": asn_number,
        "asnOrg": asn_org,
        "networkType": derive_network_type(mobile, proxy, hosting),
        "mobile": mobile,
        "proxy": proxy,
        "hosting": hosting,
        "timezoneDisplay": timezone_display(timezone.as_deref(), offset),
        "postalCode": text_or_none(&api, "zip"),
        "latitude": api.get("lat").and_then(Value::as_f64),
        "longitude": api.get("lon").and_then(Value::as_f64),
        "flagDataUri": flag,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_ip_characters() {
        assert!(validate_lookup_ip("").is_err());
        assert!(validate_lookup_ip("abc").is_err());
        assert!(validate_lookup_ip("8.8.8.8/../x").is_err());
        assert!(validate_lookup_ip("8.8.8.8").is_ok());
        assert!(validate_lookup_ip("2001:4860:4860::8888").is_ok());
    }

    #[test]
    fn parses_asn_and_network_type() {
        let (num, org) = parse_asn("AS201217 RadishCloud Technology LLC");
        assert_eq!(num, Some(201217));
        assert_eq!(org.as_deref(), Some("RadishCloud Technology LLC"));
        assert_eq!(format_offset(28800), "+08:00");
        assert_eq!(
            derive_network_type(false, false, true),
            "(DCH) - Data Center/Web Hosting/Transit"
        );
    }

    #[test]
    fn builds_whitelisted_url() {
        assert_eq!(
            build_api_url(None).unwrap(),
            format!("{API_BASE_URL}?fields={API_FIELDS}")
        );
        assert!(
            build_api_url(Some("8.8.8.8"))
                .unwrap()
                .ends_with("8.8.8.8?fields=...".replace("...", API_FIELDS).as_str())
        );
    }
}
