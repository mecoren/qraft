//! IPv4/CIDR 解析与子网计算（与 TS `ipv4-subnet-utils.ts` 同语义）。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubnetInfo {
    pub ip: u32,
    pub prefix: u8,
    pub network: u32,
    pub netmask: u32,
    pub wildcard: u32,
    pub broadcast: u32,
    pub first_host: u32,
    pub last_host: u32,
    pub total_addrs: u64,
    pub usable_hosts: u64,
}

/// 解析点分十进制 IPv4；拒绝对前导零八位组。
pub fn parse_ipv4(input: &str) -> Option<u32> {
    let parts: Vec<&str> = input.trim().split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut value = 0_u32;
    for part in parts {
        if part.is_empty() || part.len() > 1 && part.starts_with('0') {
            return None;
        }
        let octet: u32 = part.parse().ok()?;
        if octet > 255 {
            return None;
        }
        value = (value << 8) | octet;
    }
    Some(value)
}

pub fn to_ip(value: u32) -> String {
    format!(
        "{}.{}.{}.{}",
        (value >> 24) & 255,
        (value >> 16) & 255,
        (value >> 8) & 255,
        value & 255
    )
}

pub fn to_binary(value: u32) -> String {
    [
        (value >> 24) & 255,
        (value >> 16) & 255,
        (value >> 8) & 255,
        value & 255,
    ]
    .iter()
    .map(|octet| format!("{octet:08b}"))
    .collect::<Vec<_>>()
    .join(".")
}

#[allow(clippy::cast_possible_truncation)] // trailing_zeros() <= 32, 结果必在 u8 内
const fn mask_to_prefix(mask: u32) -> Option<u8> {
    let inverse = !mask;
    if (inverse & inverse.wrapping_add(1)) != 0 {
        return None;
    }
    Some((32 - (inverse + 1).trailing_zeros()) as u8)
}

/// 解析 `a.b.c.d/p`、`a.b.c.d 255.255.255.0`、`a.b.c.d/p` 或纯 IP。
pub fn parse_cidr(input: &str) -> Option<SubnetInfo> {
    let input = input.trim();
    let (ip_part, tail) = if let Some((ip, tail)) = input.split_once('/') {
        (ip, Some(tail.trim()))
    } else if let Some((ip, tail)) = input.split_once(char::is_whitespace) {
        (ip, Some(tail.trim()))
    } else {
        (input, None)
    };
    let ip = parse_ipv4(ip_part)?;
    let prefix = match tail {
        None | Some("") => 32,
        Some(tail) => {
            if tail.contains('.') {
                mask_to_prefix(parse_ipv4(tail)?)?
            } else {
                let prefix: u8 = tail.parse().ok()?;
                if prefix > 32 {
                    return None;
                }
                prefix
            }
        }
    };
    let netmask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    let network = ip & netmask;
    let broadcast = network | !netmask;
    let total_addrs = 1_u64 << (32 - prefix);
    let usable_hosts = if prefix >= 31 {
        total_addrs
    } else {
        total_addrs - 2
    };
    Some(SubnetInfo {
        ip,
        prefix,
        network,
        netmask,
        wildcard: !netmask,
        broadcast,
        first_host: if prefix >= 31 { network } else { network + 1 },
        last_host: if prefix >= 31 {
            broadcast
        } else {
            broadcast - 1
        },
        total_addrs,
        usable_hosts,
    })
}

/// 传统 A/B/C/D/E 分类（返回 i18n 键）。
pub const fn class_key(ip: u32) -> &'static str {
    match (ip >> 24) & 255 {
        0..=127 => "tools.ip_parser.class_a",
        128..=191 => "tools.ip_parser.class_b",
        192..=223 => "tools.ip_parser.class_c",
        224..=239 => "tools.ip_parser.class_d",
        _ => "tools.ip_parser.class_e",
    }
}

/// 用途/作用域（返回 i18n 键）。
pub fn scope_key(ip: u32) -> &'static str {
    const RANGES: &[(u32, u32, &str)] = &[
        (
            0x0000_0000,
            0x00ff_ffff,
            "tools.ip_parser.scope_this_network",
        ),
        (0x0a00_0000, 0x0aff_ffff, "tools.ip_parser.scope_private"),
        (0x6440_0000, 0x647f_ffff, "tools.ip_parser.scope_cgnat"),
        (0x7f00_0000, 0x7fff_ffff, "tools.ip_parser.scope_loopback"),
        (0xa9fe_0000, 0xa9fe_ffff, "tools.ip_parser.scope_link_local"),
        (0xac10_0000, 0xac1f_ffff, "tools.ip_parser.scope_private"),
        (0xc000_0000, 0xc000_00ff, "tools.ip_parser.scope_ietf"),
        (0xc000_0200, 0xc000_02ff, "tools.ip_parser.scope_test_net1"),
        (0xc0a8_0000, 0xc0a8_ffff, "tools.ip_parser.scope_private"),
        (0xe000_0000, 0xefff_ffff, "tools.ip_parser.scope_multicast"),
        (0xf000_0000, 0xffff_ffff, "tools.ip_parser.scope_reserved"),
    ];
    RANGES
        .iter()
        .find(|(low, high, _)| ip >= *low && ip <= *high)
        .map_or("tools.ip_parser.scope_public", |(_, _, key)| key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cidr_and_netmask_forms() {
        let info = parse_cidr("192.168.1.10/24").unwrap();
        assert_eq!(info.prefix, 24);
        assert_eq!(to_ip(info.network), "192.168.1.0");
        assert_eq!(to_ip(info.broadcast), "192.168.1.255");
        assert_eq!(info.usable_hosts, 254);
        assert_eq!(to_ip(info.first_host), "192.168.1.1");

        let spaced = parse_cidr("192.168.1.130 255.255.255.192").unwrap();
        assert_eq!(spaced.prefix, 26);
        let slashed = parse_cidr("10.0.0.5/255.255.0.0").unwrap();
        assert_eq!(slashed.prefix, 16);
    }

    #[test]
    fn handles_edge_prefixes() {
        assert_eq!(parse_cidr("10.0.0.5").unwrap().usable_hosts, 1);
        let slash31 = parse_cidr("10.0.0.5/31").unwrap();
        assert_eq!(slash31.usable_hosts, 2);
        assert_eq!(to_ip(slash31.first_host), "10.0.0.4");
        let slash0 = parse_cidr("0.0.0.0/0").unwrap();
        assert_eq!(slash0.usable_hosts, (1_u64 << 32) - 2);
        assert_eq!(to_ip(slash0.broadcast), "255.255.255.255");
    }

    #[test]
    fn rejects_invalid_inputs() {
        for input in [
            "999.1.1.1/24",
            "abc",
            "1.2.3.4/33",
            "1.2.3",
            "1.2.3.-1/8",
            "010.0.0.1/8",
            "1.2.3.4 255.0.255.0",
        ] {
            assert!(parse_cidr(input).is_none(), "{input}");
        }
    }

    #[test]
    fn class_and_scope() {
        assert_eq!(
            class_key(parse_ipv4("10.0.0.1").unwrap()),
            "tools.ip_parser.class_a"
        );
        assert_eq!(
            class_key(parse_ipv4("200.0.0.1").unwrap()),
            "tools.ip_parser.class_c"
        );
        assert_eq!(
            scope_key(parse_ipv4("10.0.0.1").unwrap()),
            "tools.ip_parser.scope_private"
        );
        assert_eq!(
            scope_key(parse_ipv4("127.0.0.1").unwrap()),
            "tools.ip_parser.scope_loopback"
        );
        assert_eq!(
            scope_key(parse_ipv4("8.8.8.8").unwrap()),
            "tools.ip_parser.scope_public"
        );
    }

    #[test]
    fn binary_dotted_octets() {
        assert_eq!(
            to_binary(parse_ipv4("192.168.1.1").unwrap()),
            "11000000.10101000.00000001.00000001"
        );
    }
}
