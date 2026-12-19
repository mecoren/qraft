//! IP 解析与子网计算（IPv4 / IPv6），口径对齐 Tauri `ip-parser.ts` / `ipv4-subnet-utils.ts`。
//!
//! 输出结构化字段（TSX 视图直接渲染并逐项复制）与文本摘要（通用面板输出）。

use std::net::Ipv6Addr;

use num_bigint::BigUint;
use num_traits::One;
use serde_json::{Value, json};

use crate::logic::ipv4;

fn row(key: &str, value: impl Into<String>) -> Value {
    json!({ "key": key, "value": value.into() })
}

fn u32_hex(value: u32) -> String {
    format!("0x{value:08X}")
}

fn u32_int(value: u32) -> String {
    value.to_string()
}

/// IPv4 反查 PTR（`d.c.b.a.in-addr.arpa`）。
fn ipv4_ptr(ip: u32) -> String {
    format!(
        "{}.{}.{}.{}.in-addr.arpa",
        ip & 255,
        (ip >> 8) & 255,
        (ip >> 16) & 255,
        (ip >> 24) & 255
    )
}

/// 将 128 位 IPv6 转成 8 组四位十六进制展开形式。
fn ipv6_full(addr: u128) -> String {
    let groups: Vec<String> = (0..8)
        .rev()
        .map(|index| format!("{:04x}", (addr >> (index * 16)) & 0xffff))
        .collect();
    groups.join(":")
}

fn ipv6_mask(prefix: u8) -> u128 {
    if prefix == 0 {
        0
    } else {
        u128::MAX << (128 - prefix)
    }
}

/// IPv6 反查 PTR（32 个 nibble 反转 + `.ip6.arpa`）。
fn ipv6_ptr(addr: u128) -> String {
    let mut out = String::with_capacity(80);
    for index in 0..32 {
        let shift = 124 - index * 4;
        let nibble = (addr >> shift) & 0xf;
        out.push_str(&format!("{nibble:x}."));
    }
    out.push_str("ip6.arpa");
    out
}

/// IPv6 作用域归类（返回 i18n 键）。
pub fn ipv6_scope(addr: u128) -> &'static str {
    let first = (addr >> 112) as u16;
    if addr == 1 {
        return "tools.ip_parser.scope_loopback";
    }
    if addr == 0 {
        return "tools.ip_parser.scope_unspecified";
    }
    if (addr >> 32) == 0xffff {
        return "tools.ip_parser.scope_ipv4_mapped";
    }
    if (first & 0xfe00) == 0xfc00 {
        return "tools.ip_parser.scope_unique_local";
    }
    if (first & 0xffc0) == 0xfe80 {
        return "tools.ip_parser.scope_link_local";
    }
    if (first & 0xff00) == 0xff00 {
        return "tools.ip_parser.scope_multicast";
    }
    if (first & 0xffff) == 0x2001 && ((addr >> 96) as u32) == 0x0db8 {
        return "tools.ip_parser.scope_documentation";
    }
    if first == 0x2002 {
        return "tools.ip_parser.v6_6to4";
    }
    if first == 0x2001 && ((addr >> 96) as u32) == 0x0000 {
        return "tools.ip_parser.scope_teredo";
    }
    "tools.ip_parser.scope_public"
}

/// 解析 `addr/prefix` 或纯 IPv6，返回 `(addr, prefix)`。
pub fn parse_ipv6_cidr(input: &str) -> Result<(Ipv6Addr, u8, bool), String> {
    let trimmed = input.trim();
    let (addr_part, prefix) = match trimmed.split_once('/') {
        Some((addr, prefix_text)) => {
            let prefix: u8 = prefix_text
                .trim()
                .parse()
                .map_err(|_| "tools.ip_parser.err_bad_prefix".to_owned())?;
            if prefix > 128 {
                return Err("tools.ip_parser.err_v6_prefix_range".to_owned());
            }
            (addr, prefix)
        }
        None => (trimmed, 128),
    };
    let addr: Ipv6Addr = addr_part
        .trim()
        .parse()
        .map_err(|_| "tools.ip_parser.err_bad_ip".to_owned())?;
    Ok((addr, prefix, trimmed.contains('/')))
}

/// 解析 IPv4 / IPv6 并输出结构化字段与摘要文本。
pub fn analyze(input: &str) -> Result<Value, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("tools.ip_parser.err_empty".to_owned());
    }
    if trimmed.contains(':') {
        return analyze_v6(trimmed);
    }
    analyze_v4(trimmed)
}

fn analyze_v4(input: &str) -> Result<Value, String> {
    let info = ipv4::parse_cidr(input).ok_or_else(|| "tools.ip_parser.err_bad_ipv4".to_owned())?;
    let rows = vec![
        row("tools.ip_parser.field_ip", ipv4::to_ip(info.ip)),
        row(
            "tools.ip_parser.field_cidr",
            format!("{}/{}", ipv4::to_ip(info.ip), info.prefix),
        ),
        row("tools.ip_parser.field_netmask", ipv4::to_ip(info.netmask)),
        row("tools.ip_parser.field_wildcard", ipv4::to_ip(info.wildcard)),
        row("tools.ip_parser.field_prefix_len", info.prefix.to_string()),
        row("tools.ip_parser.field_network", ipv4::to_ip(info.network)),
        row(
            "tools.ip_parser.field_broadcast",
            ipv4::to_ip(info.broadcast),
        ),
        row(
            "tools.ip_parser.field_host_range",
            format!(
                "{} - {}",
                ipv4::to_ip(info.first_host),
                ipv4::to_ip(info.last_host)
            ),
        ),
        row(
            "tools.ip_parser.field_total_addresses",
            info.total_addrs.to_string(),
        ),
        row(
            "tools.ip_parser.field_usable_hosts",
            info.usable_hosts.to_string(),
        ),
        row(
            "tools.ip_parser.field_scope",
            crate::i18n::tr(ipv4::scope_key(info.ip)),
        ),
        row(
            "tools.ip_parser.field_class",
            crate::i18n::tr(ipv4::class_key(info.ip)),
        ),
        row("tools.ip_parser.field_int", u32_int(info.ip)),
        row("tools.ip_parser.field_hex", u32_hex(info.ip)),
        row("tools.ip_parser.field_binary", ipv4::to_binary(info.ip)),
        row("tools.ip_parser.field_ptr", ipv4_ptr(info.ip)),
    ];
    let summary = ipv4::to_ip(info.ip);
    Ok(json!({
        "version": 4,
        "summary": summary,
        "scopeKey": ipv4::scope_key(info.ip),
        "classKey": ipv4::class_key(info.ip),
        "rows": rows,
        "text": rows_text(&rows),
    }))
}

fn analyze_v6(input: &str) -> Result<Value, String> {
    let (addr, prefix, had_prefix) = parse_ipv6_cidr(input)?;
    let raw = u128::from(addr);
    let mask = ipv6_mask(prefix);
    let network = raw & mask;
    let last = network | !mask;
    let total = BigUint::one() << u32::from(128 - prefix);
    let mut rows = vec![
        row("tools.ip_parser.field_ip", addr.to_string()),
        row("tools.ip_parser.field_full_form", ipv6_full(raw)),
    ];
    if had_prefix {
        rows.push(row(
            "tools.ip_parser.field_cidr",
            format!("{addr}/{prefix}"),
        ));
        rows.push(row("tools.ip_parser.field_prefix_len", prefix.to_string()));
        rows.push(row(
            "tools.ip_parser.field_network",
            Ipv6Addr::from(network).to_string(),
        ));
        rows.push(row(
            "tools.ip_parser.field_last_address",
            Ipv6Addr::from(last).to_string(),
        ));
    }
    rows.push(row(
        "tools.ip_parser.field_total_addresses",
        total.to_string(),
    ));
    if let Some(mapped) = addr.to_ipv4_mapped() {
        rows.push(row("tools.ip_parser.field_mapped_ipv4", mapped.to_string()));
    }
    rows.push(row(
        "tools.ip_parser.field_scope",
        crate::i18n::tr(ipv6_scope(raw)),
    ));
    rows.push(row("tools.ip_parser.field_ptr", ipv6_ptr(raw)));
    let summary = addr.to_string();
    Ok(json!({
        "version": 6,
        "summary": summary,
        "scopeKey": ipv6_scope(raw),
        "rows": rows,
        "text": rows_text(&rows),
    }))
}

fn rows_text(rows: &[Value]) -> String {
    rows.iter()
        .map(|item| {
            let key = item["key"].as_str().unwrap_or("");
            let value = item["value"].as_str().unwrap_or("");
            let label = crate::i18n::tr_key(key);
            format!("{label}: {value}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// IPv4 子网信息（14 行）+ 可选拆分预览。
pub fn ipv4_subnet(input: &str, split_prefix: Option<u8>) -> Result<Value, String> {
    let info = ipv4::parse_cidr(input).ok_or_else(|| "tools.ip_parser.err_bad_ipv4".to_owned())?;
    let host_bits = 32 - info.prefix;
    let rows = vec![
        row(
            "tools.ipv4_subnet_calculator.network_address",
            format!("{}/{}", ipv4::to_ip(info.network), info.prefix),
        ),
        row(
            "tools.ipv4_subnet_calculator.netmask",
            ipv4::to_ip(info.netmask),
        ),
        row(
            "tools.ipv4_subnet_calculator.wildcard_mask",
            ipv4::to_ip(info.wildcard),
        ),
        row(
            "tools.ipv4_subnet_calculator.broadcast_address",
            ipv4::to_ip(info.broadcast),
        ),
        row(
            "tools.ipv4_subnet_calculator.first_host",
            ipv4::to_ip(info.first_host),
        ),
        row(
            "tools.ipv4_subnet_calculator.last_host",
            ipv4::to_ip(info.last_host),
        ),
        row(
            "tools.ipv4_subnet_calculator.total_addresses",
            info.total_addrs.to_string(),
        ),
        row(
            "tools.ipv4_subnet_calculator.usable_hosts",
            info.usable_hosts.to_string(),
        ),
        row(
            "tools.ipv4_subnet_calculator.prefix_length",
            info.prefix.to_string(),
        ),
        row(
            "tools.ipv4_subnet_calculator.host_bits",
            host_bits.to_string(),
        ),
        row(
            "tools.ipv4_subnet_calculator.ip_class",
            crate::i18n::tr(ipv4::class_key(info.ip)),
        ),
        row(
            "tools.ipv4_subnet_calculator.ip_scope",
            crate::i18n::tr(ipv4::scope_key(info.ip)),
        ),
        row(
            "tools.ipv4_subnet_calculator.binary_ip",
            ipv4::to_binary(info.ip),
        ),
        row(
            "tools.ipv4_subnet_calculator.binary_mask",
            ipv4::to_binary(info.netmask),
        ),
    ];
    let mut extra = json!({
        "prefix": info.prefix,
        "rows": rows,
        "text": rows_text(&rows),
    });
    if let Some(new_prefix) = split_prefix
        && new_prefix > info.prefix
        && new_prefix <= 32
    {
        let count = 1_u64 << (new_prefix - info.prefix);
        let mask = if new_prefix == 32 {
            u32::MAX
        } else {
            u32::MAX << (32 - new_prefix)
        };
        let step = 1_u64 << (32 - new_prefix);
        let hosts_per_subnet = if new_prefix >= 31 {
            1_u64 << (32 - new_prefix)
        } else {
            (1_u64 << (32 - new_prefix)) - 2
        };
        let mut subnets = Vec::new();
        for index in 0..count.min(8) {
            #[allow(clippy::cast_possible_truncation)]
            let network = info.network + (index * step) as u32;
            let broadcast = network | !mask;
            let (first_host, last_host) = if new_prefix >= 31 {
                (network, broadcast)
            } else {
                (network + 1, broadcast - 1)
            };
            subnets.push(json!({
                "index": index + 1,
                "network": ipv4::to_ip(network),
                "broadcast": ipv4::to_ip(broadcast),
                "firstHost": ipv4::to_ip(first_host),
                "lastHost": ipv4::to_ip(last_host),
            }));
        }
        extra["split"] = json!({
            "prefix": new_prefix,
            "subnetCount": count,
            "hostsPerSubnet": hosts_per_subnet,
            "subnets": subnets,
            "truncated": count > 8,
        });
    }
    Ok(extra)
}

/// 文本摘要：`ipv4_subnet` 行的拼接。
pub fn ipv4_subnet_text(extra: &Value) -> String {
    extra["text"].as_str().unwrap_or("").to_owned()
}
