//! IP 归属地在线查询（两壳共用，Tauri-free）。
//!
//! 数据源：ip-api.com 免费接口（HTTP，无需注册）。本模块是「本地优先」原则的
//! 登记例外之一：URL 由常量拼接，查询 IP 先经字符白名单校验（拒绝路径注入 /
//! SSRF），且只在用户显式点击时调用，无自动请求、无遥测。
//!
//! 直接返回展示所需字段；国旗图片不在此下载（GPUI 侧用国家码徽标展示）。

use std::io::Read as _;
use std::time::Duration;

use serde::Deserialize;

/// ip-api.com 查询端点。免费版仅提供 HTTP（HTTPS 为付费特性）。
const API_BASE_URL: &str = "http://ip-api.com/json/";
/// 返回字段子集：定位 + 运营商 + ASN + 时区 + 邮编 + 网络类型标记。
const API_FIELDS: &str = "status,message,country,countryCode,region,regionName,city,zip,lat,lon,timezone,offset,isp,org,as,mobile,proxy,hosting,query";
/// 单次 HTTP 总超时。
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// 连接超时。
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// 响应体大小上限（防御性截断）。
const MAX_RESPONSE_BYTES: u64 = 256 * 1024;

/// 归属地查询结果（展示字段已格式化）。
#[derive(Debug, Clone, PartialEq)]
pub struct IpGeoData {
    /// 实际查询的 IP；自查询时为服务端回显的本机公网 IP。
    pub query_ip: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    /// 组织/运营商（`org` 为空时回退 `isp`）。
    pub org_isp: Option<String>,
    pub asn_number: Option<u32>,
    pub asn_org: Option<String>,
    /// 如 `(DCH) - Data Center/Web Hosting/Transit`。
    pub network_type: String,
    pub mobile: bool,
    pub proxy: bool,
    pub hosting: bool,
    /// 如 `+08:00`。
    pub timezone_display: Option<String>,
    pub postal_code: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

/// ip-api.com 原始响应（仅反序列化所需子集）。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiGeoResponse {
    status: Option<String>,
    message: Option<String>,
    country: Option<String>,
    country_code: Option<String>,
    #[serde(rename = "region")]
    #[allow(dead_code)]
    region_code: Option<String>,
    region_name: Option<String>,
    city: Option<String>,
    zip: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    #[allow(dead_code)]
    timezone: Option<String>,
    offset: Option<i32>,
    isp: Option<String>,
    org: Option<String>,
    #[serde(rename = "as")]
    as_field: Option<String>,
    mobile: Option<bool>,
    proxy: Option<bool>,
    hosting: Option<bool>,
    query: Option<String>,
}

/// 校验待查询的 IP 文本：非空、长度 ≤ 45、仅 IP 字符且含 `.` 或 `:`。
fn validate_lookup_ip(ip: &str) -> Result<(), String> {
    if ip.is_empty() || ip.len() > 45 {
        return Err(format!("invalid ip length: {ip}"));
    }
    let ok_chars = ip
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == ':');
    let has_sep = ip.contains('.') || ip.contains(':');
    if !ok_chars || !has_sep {
        return Err(format!("invalid ip characters: {ip}"));
    }
    Ok(())
}

/// 构造查询 URL；`None` 表示查询本机公网 IP。
fn build_api_url(ip: Option<&str>) -> Result<String, String> {
    match ip.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => {
            validate_lookup_ip(text)?;
            Ok(format!("{API_BASE_URL}{text}?fields={API_FIELDS}"))
        }
        None => Ok(format!("{API_BASE_URL}?fields={API_FIELDS}")),
    }
}

/// 解析 `as` 字段（如 `AS201217 RadishCloud Technology LLC`）为 (ASN, 组织名)。
fn parse_asn(raw: &str) -> (Option<u32>, Option<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    let body = trimmed.strip_prefix("AS").unwrap_or(trimmed);
    let split = body.find(' ');
    let num_part = split.map_or(body, |index| &body[..index]);
    let number = num_part.parse::<u32>().ok();
    let org = match (split, number) {
        (Some(index), Some(_)) => {
            let rest = body[index..].trim();
            (!rest.is_empty()).then(|| rest.to_string())
        }
        _ => None,
    };
    (
        number,
        org.or_else(|| number.is_none().then(|| trimmed.to_string())),
    )
}

/// epoch 偏移秒数 → `+08:00` 形式。
fn format_utc_offset(seconds: i32) -> String {
    let total = seconds.unsigned_abs();
    let sign = if seconds < 0 { '-' } else { '+' };
    format!("{sign}{:02}:{:02}", total / 3600, (total % 3600) / 60)
}

/// 由 mobile/proxy/hosting 标记推导网络类型（对齐 IP2Location usage type 风格）。
fn derive_network_type(mobile: bool, proxy: bool, hosting: bool) -> String {
    if mobile {
        "(MOB) - Mobile ISP".to_string()
    } else if hosting {
        "(DCH) - Data Center/Web Hosting/Transit".to_string()
    } else if proxy {
        "(PROXY) - Proxy/VPN Exit Node".to_string()
    } else {
        "(ISP) - Fixed Line ISP".to_string()
    }
}

/// 原始响应 → 展示数据。
fn map_response(api: ApiGeoResponse) -> Result<IpGeoData, String> {
    if api.status.as_deref() == Some("fail") {
        return Err(api.message.unwrap_or_else(|| "unknown error".to_string()));
    }
    let mobile = api.mobile.unwrap_or(false);
    let proxy = api.proxy.unwrap_or(false);
    let hosting = api.hosting.unwrap_or(false);
    let (asn_number, asn_org) = api.as_field.as_deref().map_or((None, None), parse_asn);
    Ok(IpGeoData {
        query_ip: api.query,
        country: api.country,
        country_code: api.country_code,
        region: api.region_name,
        city: api.city,
        org_isp: api.org.or(api.isp),
        asn_number,
        asn_org,
        network_type: derive_network_type(mobile, proxy, hosting),
        mobile,
        proxy,
        hosting,
        timezone_display: api.offset.map(format_utc_offset),
        postal_code: api.zip,
        latitude: api.lat,
        longitude: api.lon,
    })
}

/// 查询 IP 归属地；`ip` 为空时查询本机公网 IP。
///
/// # Errors
///
/// IP 字符不合法、网络不可达、响应超限或上游返回 fail 状态时返回可读错误文本。
pub fn lookup(ip: Option<&str>) -> Result<IpGeoData, String> {
    let url = build_api_url(ip)?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build();
    let response = agent
        .get(&url)
        .call()
        .map_err(|error| format!("ip lookup request failed: {error}"))?;
    let mut body = String::new();
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES)
        .read_to_string(&mut body)
        .map_err(|error| format!("ip lookup read failed: {error}"))?;
    let parsed: ApiGeoResponse =
        serde_json::from_str(&body).map_err(|error| format!("ip lookup parse failed: {error}"))?;
    map_response(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_builds_lookup_url() {
        assert_eq!(
            build_api_url(Some("8.8.8.8")).unwrap(),
            format!("{API_BASE_URL}8.8.8.8?fields={API_FIELDS}")
        );
        assert_eq!(
            build_api_url(None).unwrap(),
            format!("{API_BASE_URL}?fields={API_FIELDS}")
        );
        assert!(build_api_url(Some("8.8.8.8/24")).is_err());
        assert!(build_api_url(Some("../etc/passwd")).is_err());
        assert!(build_api_url(Some("abc")).is_err());
        assert!(build_api_url(Some("")).is_ok(), "empty means self lookup");
    }

    #[test]
    fn parses_asn_number_and_organization() {
        assert_eq!(
            parse_asn("AS201217 RadishCloud Technology LLC"),
            (
                Some(201_217),
                Some("RadishCloud Technology LLC".to_string())
            )
        );
        assert_eq!(parse_asn("AS15169"), (Some(15_169), None));
        assert_eq!(
            parse_asn("Cloudflare"),
            (None, Some("Cloudflare".to_string()))
        );
        assert_eq!(parse_asn(""), (None, None));
    }

    #[test]
    fn formats_utc_offsets() {
        assert_eq!(format_utc_offset(0), "+00:00");
        assert_eq!(format_utc_offset(8 * 3600), "+08:00");
        assert_eq!(format_utc_offset(-(5 * 3600 + 30 * 60)), "-05:30");
    }

    #[test]
    fn derives_network_type_precedence() {
        assert!(derive_network_type(true, false, false).starts_with("(MOB)"));
        assert!(derive_network_type(false, false, true).starts_with("(DCH)"));
        assert!(derive_network_type(false, true, false).starts_with("(PROXY)"));
        assert!(derive_network_type(false, false, false).starts_with("(ISP)"));
    }

    #[test]
    fn maps_success_and_failure_responses() {
        let data: ApiGeoResponse = serde_json::from_str(
            r#"{"status":"success","country":"United States","countryCode":"US",
                "region":"CA","regionName":"California","city":"Mountain View",
                "zip":"94043","lat":37.4,"lon":-122.1,"timezone":"America/Los_Angeles",
                "offset":-25200,"isp":"Google LLC","org":"Google Public DNS",
                "as":"AS15169 Google LLC","mobile":false,"proxy":false,
                "hosting":true,"query":"8.8.8.8"}"#,
        )
        .unwrap();
        let mapped = map_response(data).unwrap();
        assert_eq!(mapped.query_ip.as_deref(), Some("8.8.8.8"));
        assert_eq!(mapped.org_isp.as_deref(), Some("Google Public DNS"));
        assert_eq!(mapped.asn_number, Some(15_169));
        assert_eq!(mapped.timezone_display.as_deref(), Some("-07:00"));
        assert!(mapped.network_type.starts_with("(DCH)"));

        let fail: ApiGeoResponse =
            serde_json::from_str(r#"{"status":"fail","message":"private range"}"#).unwrap();
        assert_eq!(map_response(fail).unwrap_err(), "private range");
    }
}
