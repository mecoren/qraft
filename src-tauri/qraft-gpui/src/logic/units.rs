//! 字节数的统一人类可读格式。
//!
//! 与 Tauri `src/lib/file-utils.ts::formatBytes` 完全同口径：1024 进制、
//! `< 1024` 保留整数 B、其余单位在 `>= 100` 时取整、否则保留一位小数。
//! 之前各工具各自实现导致 `1999 B` 在部分页面显示 1.9 KB、部分显示 2.0 KB。

/// 把字节数格式化为 `B / KB / MB / GB / TB`（英文单位、单个 ASCII 空格）。
#[allow(clippy::cast_precision_loss)] // 展示用途，u64 转 f64 精度足够
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::human_bytes;

    #[test]
    fn matches_tauri_format_bytes_boundaries() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(1023), "1023 B");
        assert_eq!(human_bytes(1024), "1.0 KB");
        assert_eq!(human_bytes(1999), "2.0 KB");
        assert_eq!(human_bytes(100 * 1024), "100 KB");
        // 1048575 停在 KB 档并按 >=100 取整（不是 1.0 MB）。
        assert_eq!(human_bytes(1_048_575), "1024 KB");
        assert_eq!(human_bytes(1_048_576), "1.0 MB");
        assert_eq!(human_bytes(1024 * 1024 * 1024), "1.0 GB");
        assert_eq!(human_bytes(1024_u64.pow(4)), "1.0 TB");
    }
}
