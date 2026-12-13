//! PNG 有损量化（中位切分 + Floyd–Steinberg 抖动）。
//!
//! 与 Tauri `crates/qraft-tauri/src/media/png.rs` 同算法；本文件只保留压缩核心，
//! 不依赖 Tauri/AppError，输入输出均为 PNG 字节。

use std::collections::HashMap;

/// RGBA 像素缓冲（解码归一化产物）。
struct RgbaImage {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

/// 量化结果。
struct Quantized {
    palette_rgb: Vec<[u8; 3]>,
    indices: Vec<u8>,
    colors_used: usize,
    has_transparency: bool,
}

const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;

fn decode_png_rgba(bytes: &[u8]) -> Result<RgbaImage, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|error| format!("PNG 解析失败: {error}"))?;
    let (color_type, _) = reader.output_color_type();
    let info = reader.info();
    let width = info.width;
    let height = info.height;
    let channels: usize = match color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => {
            return Err("unsupported color type Indexed after expand".to_string());
        }
    };
    let row = reader.output_buffer_size();
    let mut buf = vec![0u8; row];
    let mut pixels = Vec::with_capacity((width as usize) * (height as usize) * 4);
    let frame = reader
        .next_frame(&mut buf)
        .map_err(|error| format!("PNG 解码失败: {error}"))?;
    for chunk in buf[..frame.buffer_size()].chunks_exact(channels) {
        match channels {
            1 => pixels.extend_from_slice(&[chunk[0], chunk[0], chunk[0], 255]),
            2 => pixels.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]),
            3 => pixels.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]),
            _ => pixels.extend_from_slice(&chunk[0..4]),
        }
    }
    Ok(RgbaImage {
        width,
        height,
        pixels,
    })
}

fn median_cut_palette(hist: &HashMap<[u8; 3], u32>, target_colors: usize) -> Vec<[u8; 3]> {
    struct Bucket {
        colors: Vec<[u8; 3]>,
        counts: Vec<u32>,
    }

    impl Bucket {
        fn channel_range(&self, ch: usize) -> u32 {
            let (mut min, mut max) = (u8::MAX, u8::MIN);
            for color in &self.colors {
                min = min.min(color[ch]);
                max = max.max(color[ch]);
            }
            u32::from(max) - u32::from(min)
        }

        fn average(&self) -> [u8; 3] {
            let (mut r, mut g, mut b, mut total) = (0u64, 0u64, 0u64, 0u64);
            for (color, count) in self.colors.iter().zip(self.counts.iter()) {
                let count = u64::from(*count);
                r += u64::from(color[0]) * count;
                g += u64::from(color[1]) * count;
                b += u64::from(color[2]) * count;
                total += count;
            }
            if total == 0 {
                return [0, 0, 0];
            }
            [(r / total) as u8, (g / total) as u8, (b / total) as u8]
        }

        fn split(&self) -> Option<(Self, Self)> {
            if self.colors.len() < 2 {
                return None;
            }
            let ch = (0..3).max_by_key(|&c| self.channel_range(c)).unwrap_or(0);
            let mut order: Vec<usize> = (0..self.colors.len()).collect();
            order.sort_by_key(|&index| self.colors[index][ch]);
            let total: u32 = self.counts.iter().sum();
            let mut acc = 0u32;
            let mut split_at = order.len() / 2;
            for (position, &index) in order.iter().enumerate() {
                acc += self.counts[index];
                if acc * 2 >= total {
                    split_at = position + 1;
                    break;
                }
            }
            if split_at >= order.len() || split_at == 0 {
                split_at = order.len() / 2;
            }
            let (low, high) = order.split_at(split_at);
            let make = |indexes: &[usize]| Self {
                colors: indexes.iter().map(|&i| self.colors[i]).collect(),
                counts: indexes.iter().map(|&i| self.counts[i]).collect(),
            };
            Some((make(low), make(high)))
        }
    }

    if hist.is_empty() {
        return Vec::new();
    }
    let initial = Bucket {
        colors: hist.keys().copied().collect(),
        counts: hist.values().copied().collect(),
    };
    let mut buckets = vec![initial];
    while buckets.len() < target_colors {
        let best = buckets
            .iter()
            .enumerate()
            .filter(|(_, bucket)| bucket.colors.len() >= 2)
            .max_by_key(|(_, bucket)| {
                let spread = (0..3)
                    .map(|channel| bucket.channel_range(channel))
                    .max()
                    .unwrap_or(0);
                let count: u32 = bucket.counts.iter().sum();
                u64::from(spread) * u64::from(count)
            });
        let Some((index, _)) = best else {
            break;
        };
        let bucket = buckets.swap_remove(index);
        if let Some((low, high)) = bucket.split() {
            buckets.push(low);
            buckets.push(high);
        } else {
            buckets.push(bucket);
            break;
        }
    }
    buckets.iter().map(Bucket::average).collect()
}

fn quantize(image: &RgbaImage, target_colors: usize, dither: bool) -> Quantized {
    let mut hist: HashMap<[u8; 3], u32> = HashMap::new();
    let pixel_count = (image.width as usize) * (image.height as usize);
    let mut has_transparency = false;
    for index in 0..pixel_count {
        let pixel = &image.pixels[index * 4..index * 4 + 4];
        if pixel[3] == 0 {
            has_transparency = true;
            continue;
        }
        *hist.entry([pixel[0], pixel[1], pixel[2]]).or_insert(0) += 1;
    }
    let budget = target_colors
        .saturating_sub(usize::from(has_transparency))
        .max(1);
    let quantized = median_cut_palette(&hist, budget);
    let palette_rgb: Vec<[u8; 3]> = if has_transparency {
        std::iter::once([0, 0, 0])
            .chain(quantized.iter().copied())
            .collect()
    } else {
        quantized
    };
    let nearest = |rgb: [u8; 3]| -> usize {
        let start = usize::from(has_transparency);
        let mut best = start.min(palette_rgb.len().saturating_sub(1));
        let mut best_distance = u32::MAX;
        for (index, color) in palette_rgb.iter().enumerate().skip(start) {
            let dr = i32::from(rgb[0]) - i32::from(color[0]);
            let dg = i32::from(rgb[1]) - i32::from(color[1]);
            let db = i32::from(rgb[2]) - i32::from(color[2]);
            let distance = u32::try_from(dr * dr + dg * dg + db * db).unwrap_or(u32::MAX);
            if distance < best_distance {
                best_distance = distance;
                best = index;
            }
        }
        best
    };

    let mut indices = vec![0u8; pixel_count];
    if dither {
        let width = image.width as usize;
        let height = image.height as usize;
        let mut error = vec![0i16; pixel_count.saturating_mul(3)];
        let at = |x: usize, y: usize| y * width + x;
        for y in 0..height {
            for x in 0..width {
                let index = at(x, y);
                let pixel = &image.pixels[index * 4..index * 4 + 4];
                if pixel[3] == 0 {
                    continue;
                }
                let mut want = [0i32; 3];
                for channel in 0..3 {
                    want[channel] = (i32::from(pixel[channel])
                        + i32::from(error[index * 3 + channel]))
                    .clamp(0, 255);
                }
                let chosen = nearest([want[0] as u8, want[1] as u8, want[2] as u8]);
                indices[index] = chosen as u8;
                let color = palette_rgb[chosen];
                let new_error = [
                    want[0] - i32::from(color[0]),
                    want[1] - i32::from(color[1]),
                    want[2] - i32::from(color[2]),
                ];
                let mut push = |ex: usize, ey: usize, weight: i32| {
                    if ex < width && ey < height {
                        let base = at(ex, ey) * 3;
                        for (channel, value) in new_error.iter().enumerate() {
                            error[base + channel] += ((value * weight) / 16) as i16;
                        }
                    }
                };
                push(x + 1, y, 7);
                if x > 0 {
                    push(x - 1, y + 1, 3);
                }
                push(x, y + 1, 5);
                push(x + 1, y + 1, 1);
            }
        }
    } else {
        for (index, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
            if pixel[3] == 0 {
                continue;
            }
            indices[index] = nearest([pixel[0], pixel[1], pixel[2]]) as u8;
        }
    }
    Quantized {
        colors_used: palette_rgb.len(),
        palette_rgb,
        indices,
        has_transparency,
    }
}

fn encode_indexed_png(image: &RgbaImage, quantized: &Quantized) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.width, image.height);
        encoder.set_color(png::ColorType::Indexed);
        encoder.set_depth(png::BitDepth::Eight);
        let mut palette = Vec::with_capacity(quantized.palette_rgb.len() * 3);
        for color in &quantized.palette_rgb {
            palette.extend_from_slice(&[color[0], color[1], color[2]]);
        }
        encoder.set_palette(palette);
        if quantized.has_transparency {
            let trns: Vec<u8> = std::iter::once(0u8)
                .chain(std::iter::repeat_n(
                    255u8,
                    quantized.palette_rgb.len().saturating_sub(1),
                ))
                .collect();
            encoder.set_trns(trns);
        }
        let mut writer = encoder
            .write_header()
            .map_err(|error| format!("PNG 编码头失败: {error}"))?;
        writer
            .write_image_data(&quantized.indices)
            .map_err(|error| format!("PNG 编码失败: {error}"))?;
        writer
            .finish()
            .map_err(|error| format!("PNG 收尾失败: {error}"))?;
    }
    Ok(out)
}

/// 有损压缩 PNG：调色板量化（可选抖动），返回 `(输出字节, 实际颜色数)`。
///
/// # Errors
///
/// 输入为空、超过 64 MiB、PNG 解析/编码失败时返回可读错误。
pub fn compress_lossy(bytes: &[u8], colors: u8, dither: bool) -> Result<(Vec<u8>, usize), String> {
    if bytes.is_empty() {
        return Err("empty png input".to_string());
    }
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(format!(
            "png too large: {} bytes (max {MAX_INPUT_BYTES})",
            bytes.len()
        ));
    }
    let image = decode_png_rgba(bytes)?;
    let colors = usize::from(colors).clamp(2, 255);
    let quantized = quantize(&image, colors, dither);
    let encoded = encode_indexed_png(&image, &quantized)?;
    Ok((encoded, quantized.colors_used))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_png() -> Vec<u8> {
        let (width, height) = (4u32, 2u32);
        let mut rgba = Vec::new();
        for _ in 0..height {
            for x in 0..width {
                if x % 2 == 0 {
                    rgba.extend_from_slice(&[200, 10, 10, 255]);
                } else {
                    rgba.extend_from_slice(&[10, 200, 10, 128]);
                }
            }
        }
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("header");
            writer.write_image_data(&rgba).expect("data");
            writer.finish().expect("finish");
        }
        out
    }

    #[test]
    fn lossy_quantizes_to_indexed_palette() {
        let input = tiny_png();
        let (output, colors) = compress_lossy(&input, 16, false).expect("compress");
        assert_eq!(colors, 2);
        assert_ne!(output.len(), 0);
        let decoder = png::Decoder::new(std::io::Cursor::new(&output[..]));
        let reader = decoder.read_info().expect("decode");
        assert_eq!(reader.info().color_type, png::ColorType::Indexed);
    }

    #[test]
    fn lossy_rejects_empty_input() {
        assert!(compress_lossy(b"", 16, false).is_err());
    }
}
