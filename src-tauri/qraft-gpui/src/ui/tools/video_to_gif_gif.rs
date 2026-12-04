//! GIF 纯逻辑(视频转 GIF 工具的编码侧,GPUI 壳本地实现)。
//!
//! - 编码:全部帧联合直方图中位切分(≤256 色)+ GIF LZW + NETSCAPE2.0 无限循环
//! - 解码:动画 GIF 逐帧解为 RGBA(处理帧偏移 / 透明 / 处置方式),供重编码与缩放
//! - 采样:按源帧间隔与目标帧率把片段起止时间映射为源帧索引
//!
//! 本模块不依赖 GPUI,可在测试中直接调用。像素域收窄(`u64→u8`、`usize→u16`)
//! 均由尺寸/帧数校验约束,统一关闭对应 pedantic 提示(与 Tauri 版 `media/gif.rs` 同口径)。
#![allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;

/// 单次编码允许的最大帧数。
pub const MAX_FRAMES: usize = 600;
/// 输出宽度/高度上限。
pub const MAX_DIM: u32 = 1920;
/// 全部帧累计像素上限(RGBA 约 83 MB),防止误选长片段撑爆内存。
const MAX_TOTAL_PIXELS: u64 = 1920 * 1080 * 10;

/// GIF 处理错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GifError {
    /// 没有可编码/可解码的帧。
    EmptyFrames,
    /// 帧数超过 [`MAX_FRAMES`]。
    TooManyFrames(usize),
    /// 宽高为 0 或超过 [`MAX_DIM`]。
    InvalidDimensions(u32, u32),
    /// 全部帧累计像素超过内存上限。
    TooManyPixels { width: u32, height: u32, frames: usize },
    /// 某帧 RGBA 字节数与宽高不符。
    FrameSizeMismatch { index: usize, expected: usize, actual: usize },
    /// GIF 解码失败。
    Decode(String),
    /// 图片文件解码失败。
    Image(String),
}

impl fmt::Display for GifError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrames => f.write_str("no frames"),
            Self::TooManyFrames(count) => {
                write!(f, "too many frames: {count} (max {MAX_FRAMES})")
            }
            Self::InvalidDimensions(width, height) => {
                write!(f, "invalid dimensions: {width}x{height}")
            }
            Self::TooManyPixels {
                width,
                height,
                frames,
            } => write!(f, "total pixels exceed limit: {width}x{height}x{frames}"),
            Self::FrameSizeMismatch {
                index,
                expected,
                actual,
            } => write!(f, "frame {index} size mismatch: {actual} != {expected}"),
            Self::Decode(message) | Self::Image(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for GifError {}

/// 编码结果。
#[derive(Debug, Clone)]
pub struct EncodeOutcome {
    /// GIF 文件字节。
    pub bytes: Vec<u8>,
    /// 帧数。
    pub frames: usize,
    /// 实际使用的调色板条目数。
    pub colors_used: usize,
    /// 编码耗时(ms)。
    pub elapsed_ms: u64,
}

/// 解码后的图片序列。
#[derive(Debug, Clone)]
pub struct DecodedImage {
    /// 逻辑屏幕宽度。
    pub width: u32,
    /// 逻辑屏幕高度。
    pub height: u32,
    /// 每帧 RGBA8(统一为逻辑屏幕尺寸)。
    pub frames: Vec<DecodedFrame>,
}

/// 解码后的单帧。
#[derive(Debug, Clone)]
pub struct DecodedFrame {
    /// RGBA8,长度 = `width * height * 4`。
    pub rgba: Vec<u8>,
    /// 帧延时(ms;GIF 的 0 延时按 100ms 处理)。
    pub delay_ms: u32,
}

impl DecodedImage {
}

/// LSB-first 写入一个 code(按 `code_size` 位)。
fn push_code(bits: &mut Vec<bool>, code: u16, size: u8) {
    for i in 0..size {
        bits.push((code >> i) & 1 == 1);
    }
}

/// 码长增长:`next_code` 达到 `2^code_size` 时 +1(上限 12)。
fn maybe_grow(next_code: u16, code_size: &mut u8) {
    if usize::from(next_code) + 1 == 1usize << *code_size && *code_size < 12 {
        *code_size += 1;
    }
}

/// GIF LZW 压缩(GIF89a 变长码;`min_code_size` 固定 8)。
fn lzw_compress(indices: &[u8]) -> Vec<u8> {
    let clear: u16 = 0x100;
    let end: u16 = 0x101;
    let mut dict: HashMap<(u16, u8), u16> = HashMap::new();
    let mut next_code: u16 = 0x102;
    let mut code_size: u8 = 9;

    let mut out_bits: Vec<bool> = Vec::new();

    push_code(&mut out_bits, clear, code_size);
    if !indices.is_empty() {
        let mut cur: u16 = u16::from(indices[0]);
        for &b in &indices[1..] {
            if let Some(&code) = dict.get(&(cur, b)) {
                cur = code;
                continue;
            }
            push_code(&mut out_bits, cur, code_size);
            dict.insert((cur, b), next_code);
            maybe_grow(next_code, &mut code_size);
            next_code += 1;
            if next_code == 0x1000 {
                push_code(&mut out_bits, clear, code_size);
                dict.clear();
                next_code = 0x102;
                code_size = 9;
            }
            cur = u16::from(b);
        }
        push_code(&mut out_bits, cur, code_size);
    }
    push_code(&mut out_bits, end, code_size);

    let mut out = Vec::with_capacity(out_bits.len() / 8 + 1);
    let mut byte = 0u8;
    let mut bit = 0u8;
    for b in out_bits {
        if b {
            byte |= 1 << bit;
        }
        bit += 1;
        if bit == 8 {
            out.push(byte);
            byte = 0;
            bit = 0;
        }
    }
    if bit > 0 {
        out.push(byte);
    }
    out
}

/// 全帧联合直方图 → 中位切分调色板(≤ `target_colors`,结果去重)。
fn median_cut_palette(hist: &HashMap<[u8; 3], u32>, target_colors: usize) -> Vec<[u8; 3]> {
    struct Bucket {
        colors: Vec<[u8; 3]>,
        counts: Vec<u32>,
    }

    impl Bucket {
        fn channel_range(&self, ch: usize) -> u32 {
            let (mut min, mut max) = (u8::MAX, u8::MIN);
            for c in &self.colors {
                min = min.min(c[ch]);
                max = max.max(c[ch]);
            }
            u32::from(max) - u32::from(min)
        }

        fn average(&self) -> [u8; 3] {
            let (mut r, mut g, mut b, mut total) = (0u64, 0u64, 0u64, 0u64);
            for (c, n) in self.colors.iter().zip(self.counts.iter()) {
                let n = u64::from(*n);
                r += u64::from(c[0]) * n;
                g += u64::from(c[1]) * n;
                b += u64::from(c[2]) * n;
                total += n;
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
            order.sort_by_key(|&i| self.colors[i][ch]);
            let total: u32 = self.counts.iter().sum();
            let mut acc = 0u32;
            let mut split_at = order.len() / 2;
            for (pos, &i) in order.iter().enumerate() {
                acc += self.counts[i];
                if acc * 2 >= total {
                    split_at = pos + 1;
                    break;
                }
            }
            if split_at >= order.len() || split_at == 0 {
                split_at = order.len() / 2;
            }
            let (lo_idx, hi_idx) = order.split_at(split_at);
            let mk = |idx: &[usize]| Self {
                colors: idx.iter().map(|&i| self.colors[i]).collect(),
                counts: idx.iter().map(|&i| self.counts[i]).collect(),
            };
            Some((mk(lo_idx), mk(hi_idx)))
        }
    }

    if hist.is_empty() {
        return vec![[0, 0, 0]];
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
            .filter(|(_, b)| b.colors.len() >= 2)
            .max_by_key(|(_, b)| {
                let spread = (0..3).map(|c| b.channel_range(c)).max().unwrap_or(0);
                let count: u32 = b.counts.iter().sum();
                u64::from(spread) * u64::from(count)
            });
        let Some((idx, _)) = best else { break };
        let bucket = buckets.swap_remove(idx);
        if let Some((a, b)) = bucket.split() {
            buckets.push(a);
            buckets.push(b);
        } else {
            buckets.push(bucket);
            break;
        }
    }

    let mut seen = HashSet::new();
    buckets
        .iter()
        .map(Bucket::average)
        .filter(|color| seen.insert(*color))
        .collect()
}

/// 像素映射到最近调色板索引(线性最近色;调用方带缓存)。
fn nearest_index(palette: &[[u8; 3]], rgb: [u8; 3]) -> u8 {
    let mut best = 0usize;
    let mut best_dist = u32::MAX;
    for (i, c) in palette.iter().enumerate() {
        let dr = i32::from(rgb[0]) - i32::from(c[0]);
        let dg = i32::from(rgb[1]) - i32::from(c[1]);
        let db = i32::from(rgb[2]) - i32::from(c[2]);
        let dist = u32::try_from(dr * dr + dg * dg + db * db).unwrap_or(u32::MAX);
        if dist < best_dist {
            best_dist = dist;
            best = i;
            if dist == 0 {
                break;
            }
        }
    }
    best as u8
}

/// 调色板条目数 → 颜色位深(2 的幂,规范要求)。
fn palette_size_pow2(entries: usize) -> usize {
    let mut n = 2usize;
    while n < entries {
        n *= 2;
    }
    n.clamp(2, 256)
}

/// 把一组 RGBA8 帧编码为 GIF89a(同步阻塞,调用方负责放到后台线程)。
///
/// `frames` 中每帧长度必须等于 `width * height * 4`;全部帧共享一个全局
/// 调色板(中位切分 ≤256 色),帧延时统一为 `frame_delay_ms`。
///
/// # Errors
///
/// 帧为空 / 帧数或尺寸超限 / 帧数据长度不符时返回 [`GifError`]。
#[allow(clippy::too_many_lines)] // 单一定长头部 + 逐帧写入,拆分会割裂 GIF 结构
pub fn encode_rgba_frames(
    width: u32,
    height: u32,
    frames: &[Vec<u8>],
    frame_delay_ms: u32,
) -> Result<EncodeOutcome, GifError> {
    let start = std::time::Instant::now();
    if frames.is_empty() {
        return Err(GifError::EmptyFrames);
    }
    if frames.len() > MAX_FRAMES {
        return Err(GifError::TooManyFrames(frames.len()));
    }
    if width == 0 || height == 0 || width > MAX_DIM || height > MAX_DIM {
        return Err(GifError::InvalidDimensions(width, height));
    }
    let pixels_per_frame = u64::from(width) * u64::from(height);
    if pixels_per_frame * frames.len() as u64 > MAX_TOTAL_PIXELS {
        return Err(GifError::TooManyPixels {
            width,
            height,
            frames: frames.len(),
        });
    }
    let expected = usize::try_from(pixels_per_frame * 4).unwrap_or(usize::MAX);
    for (index, frame) in frames.iter().enumerate() {
        if frame.len() != expected {
            return Err(GifError::FrameSizeMismatch {
                index,
                expected,
                actual: frame.len(),
            });
        }
    }

    let mut hist: HashMap<[u8; 3], u32> = HashMap::new();
    for frame in frames {
        for px in frame.as_chunks::<4>().0 {
            *hist.entry([px[0], px[1], px[2]]).or_insert(0) += 1;
        }
    }
    let palette = median_cut_palette(&hist, 256);
    let colors_used = palette.len();

    let mut out: Vec<u8> = Vec::with_capacity(64 * 1024);
    out.extend_from_slice(b"GIF89a");
    out.extend_from_slice(&(u16::try_from(width).unwrap_or(u16::MAX)).to_le_bytes());
    out.extend_from_slice(&(u16::try_from(height).unwrap_or(u16::MAX)).to_le_bytes());
    let table_size = palette_size_pow2(colors_used);
    let packed = 0x80u8 | 0x70 | ((table_size.trailing_zeros() as u8) - 1);
    out.push(packed);
    out.push(0);
    out.push(0);
    for i in 0..table_size {
        let color = palette.get(i).copied().unwrap_or([0, 0, 0]);
        out.extend_from_slice(&color);
    }

    out.extend_from_slice(&[0x21, 0xFF, 0x0B]);
    out.extend_from_slice(b"NETSCAPE2.0");
    out.extend_from_slice(&[0x03, 0x01, 0x00, 0x00, 0x00]);

    let delay_cs = (frame_delay_ms / 10).clamp(2, 600);
    let mut nearest_cache: HashMap<[u8; 3], u8> = HashMap::new();
    for frame in frames {
        out.extend_from_slice(&[0x21, 0xF9, 0x04]);
        out.push(0x00);
        out.extend_from_slice(&u16::try_from(delay_cs).unwrap_or(2).to_le_bytes());
        out.push(0xFF);
        out.push(0x00);

        out.push(0x2C);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(u16::try_from(width).unwrap_or(u16::MAX)).to_le_bytes());
        out.extend_from_slice(&(u16::try_from(height).unwrap_or(u16::MAX)).to_le_bytes());
        out.push(0x00);

        let indices: Vec<u8> = frame
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| {
                let rgb = [px[0], px[1], px[2]];
                *nearest_cache
                    .entry(rgb)
                    .or_insert_with(|| nearest_index(&palette, rgb))
            })
            .collect();
        out.push(0x08);
        let compressed = lzw_compress(&indices);
        for chunk in compressed.chunks(0xFF) {
            out.push(chunk.len() as u8);
            out.extend_from_slice(chunk);
        }
        out.push(0x00);
    }

    out.push(0x3B);

    Ok(EncodeOutcome {
        bytes: out,
        frames: frames.len(),
        colors_used,
        elapsed_ms: u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX),
    })
}

/// 按目标帧率从源时间轴采样帧索引。
///
/// `src_delay_ms` 是源帧间隔(动画 GIF 取平均延时,图片序列取 `1000/fps`);
/// `start_ms..end_ms` 为片段范围。返回的索引可能重复(目标帧率高于源帧率)。
/// 超出源范围的采样点被丢弃,输出帧数上限为 [`MAX_FRAMES`]。
#[must_use]
pub fn sample_indices(
    total_frames: usize,
    src_delay_ms: u32,
    target_fps: u32,
    start_ms: u64,
    end_ms: u64,
) -> Vec<usize> {
    if total_frames == 0 || target_fps == 0 || end_ms <= start_ms {
        return Vec::new();
    }
    let fps = u64::from(target_fps);
    let delay = u64::from(src_delay_ms.max(1));
    let mut time_num = u128::from(start_ms) * u128::from(fps);
    let end_num = u128::from(end_ms) * u128::from(fps);
    let mut out = Vec::new();
    while time_num < end_num && out.len() < MAX_FRAMES {
        let time_ms = time_num / u128::from(fps);
        let Ok(index) = usize::try_from(time_ms / u128::from(delay)) else {
            break;
        };
        if index >= total_frames {
            break;
        }
        out.push(index);
        time_num += 1000;
    }
    out
}

/// GIF 帧延时 → 毫秒(0 按 100ms 处理,与浏览器一致)。
fn delay_to_ms(delay: u16) -> u32 {
    if delay == 0 {
        100
    } else {
        u32::from(delay) * 10
    }
}

/// 把子帧矩形填充为不透明白色(处置方式 `Background`)。
fn fill_white(canvas: &mut [u8], width: u32, height: u32, rect: (u16, u16, u16, u16)) {
    let (left, top, fw, fh) = rect;
    let canvas_width = width as usize;
    let canvas_height = height as usize;
    for y in usize::from(top)..usize::from(top) + usize::from(fh) {
        if y >= canvas_height {
            break;
        }
        for x in usize::from(left)..usize::from(left) + usize::from(fw) {
            if x >= canvas_width {
                break;
            }
            let offset = (y * canvas_width + x) * 4;
            if let Some(px) = canvas.get_mut(offset..offset + 4) {
                px.fill(255);
            }
        }
    }
}

/// 把解码后的子帧叠加到画布(透明像素保留原画布内容)。
fn composite_frame(canvas: &mut [u8], width: u32, height: u32, frame: &gif::Frame<'_>) {
    let canvas_width = width as usize;
    let canvas_height = height as usize;
    let frame_width = usize::from(frame.width);
    for y in 0..usize::from(frame.height) {
        let canvas_y = usize::from(frame.top) + y;
        if canvas_y >= canvas_height {
            break;
        }
        for x in 0..frame_width {
            let canvas_x = usize::from(frame.left) + x;
            if canvas_x >= canvas_width {
                break;
            }
            let src = (y * frame_width + x) * 4;
            let Some(px) = frame.buffer.get(src..src + 4) else {
                continue;
            };
            if px[3] == 0 {
                continue;
            }
            let dst = (canvas_y * canvas_width + canvas_x) * 4;
            if let Some(out) = canvas.get_mut(dst..dst + 4) {
                out.copy_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
    }
}

/// 解码 GIF(静态或动画)为统一尺寸的 RGBA 帧序列。
///
/// 处理帧偏移、透明像素与 `Keep` / `Background` / `Previous` 三种处置方式;
/// 画布初始为不透明白色(本工具的编码器不保留透明通道)。
///
/// # Errors
///
/// 文件无法解析、尺寸为 0 或超过 [`MAX_FRAMES`] 时返回 [`GifError`]。
pub fn decode_gif(bytes: &[u8]) -> Result<DecodedImage, GifError> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options
        .read_info(std::io::Cursor::new(bytes))
        .map_err(|error| GifError::Decode(error.to_string()))?;
    let width = u32::from(decoder.width());
    let height = u32::from(decoder.height());
    if width == 0 || height == 0 {
        return Err(GifError::InvalidDimensions(width, height));
    }

    let mut canvas = vec![255u8; width as usize * height as usize * 4];
    let pixels_per_frame = u64::from(width) * u64::from(height);
    let mut previous_canvas: Option<Vec<u8>> = None;
    let mut pending_dispose: Option<(gif::DisposalMethod, (u16, u16, u16, u16))> = None;
    let mut frames = Vec::new();

    while let Some(frame) = decoder
        .read_next_frame()
        .map_err(|error| GifError::Decode(error.to_string()))?
    {
        if let Some((method, rect)) = pending_dispose.take() {
            match method {
                gif::DisposalMethod::Background => fill_white(&mut canvas, width, height, rect),
                gif::DisposalMethod::Previous => {
                    if let Some(previous) = previous_canvas.take() {
                        canvas = previous;
                    }
                }
                gif::DisposalMethod::Any | gif::DisposalMethod::Keep => {}
            }
        }
        previous_canvas = if frame.dispose == gif::DisposalMethod::Previous {
            Some(canvas.clone())
        } else {
            None
        };
        composite_frame(&mut canvas, width, height, frame);
        frames.push(DecodedFrame {
            rgba: canvas.clone(),
            delay_ms: delay_to_ms(frame.delay),
        });
        pending_dispose = Some((
            frame.dispose,
            (frame.left, frame.top, frame.width, frame.height),
        ));

        let frame_count = u64::try_from(frames.len()).unwrap_or(u64::MAX);
        if frame_count * pixels_per_frame > MAX_TOTAL_PIXELS {
            return Err(GifError::TooManyPixels {
                width,
                height,
                frames: frames.len(),
            });
        }
        if frames.len() >= MAX_FRAMES {
            break;
        }
    }

    // 第 MAX_FRAMES 帧之后仍可解出帧 → 超出上限;恰好在最后一帧则接受。
    if frames.len() == MAX_FRAMES
        && decoder
            .read_next_frame()
            .map_err(|error| GifError::Decode(error.to_string()))?
            .is_some()
    {
        return Err(GifError::TooManyFrames(MAX_FRAMES + 1));
    }

    if frames.is_empty() {
        return Err(GifError::EmptyFrames);
    }
    Ok(DecodedImage {
        width,
        height,
        frames,
    })
}

/// 读取普通图片文件为 RGBA8(仅取静态内容,动图只读首帧)。
///
/// # Errors
///
/// 文件不存在、格式不支持或解码失败时返回 [`GifError::Image`]。
pub fn load_image(path: &Path) -> Result<(u32, u32, Vec<u8>), GifError> {
    let image = image::open(path).map_err(|error| GifError::Image(error.to_string()))?;
    let width = image.width();
    let height = image.height();
    if width == 0 || height == 0 {
        return Err(GifError::InvalidDimensions(width, height));
    }
    Ok((width, height, image.into_rgba8().into_raw()))
}

/// 等比缩放到目标尺寸(同尺寸直接复制)。
///
/// # Errors
///
/// 源数据长度与宽高不符、目标尺寸为 0 时返回 [`GifError`]。
pub fn resize_rgba(
    width: u32,
    height: u32,
    data: &[u8],
    out_width: u32,
    out_height: u32,
) -> Result<Vec<u8>, GifError> {
    let expected = width as usize * height as usize * 4;
    if data.len() != expected {
        return Err(GifError::FrameSizeMismatch {
            index: 0,
            expected,
            actual: data.len(),
        });
    }
    if out_width == 0 || out_height == 0 {
        return Err(GifError::InvalidDimensions(out_width, out_height));
    }
    if width == out_width && height == out_height {
        return Ok(data.to_vec());
    }
    let source =
        image::RgbaImage::from_raw(width, height, data.to_vec()).ok_or({
            GifError::FrameSizeMismatch {
                index: 0,
                expected,
                actual: data.len(),
            }
        })?;
    let resized = image::imageops::resize(
        &source,
        out_width,
        out_height,
        image::imageops::FilterType::CatmullRom,
    );
    Ok(resized.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_frame(color: [u8; 3], width: u32, height: u32) -> Vec<u8> {
        let mut data = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            data.extend_from_slice(&[color[0], color[1], color[2], 255]);
        }
        data
    }

    #[test]
    fn test_gif_header_structure_and_round_trip() {
        let frames = vec![
            solid_frame([255, 0, 0], 4, 4),
            solid_frame([0, 0, 255], 4, 4),
        ];
        let outcome = encode_rgba_frames(4, 4, &frames, 100).expect("encode ok");
        assert_eq!(&outcome.bytes[0..6], b"GIF89a");
        assert_eq!(outcome.bytes[6], 4);
        assert_eq!(outcome.bytes[8], 4);
        assert!(outcome.bytes[10] & 0x80 != 0);
        assert_eq!(*outcome.bytes.last().expect("non-empty"), 0x3B);

        let table_size = 1usize << (usize::from(outcome.bytes[10] & 0x07) + 1);
        assert!(table_size <= 256);
        assert!(outcome.colors_used <= 256);
        assert!(outcome.colors_used >= 2);

        let has_netscape = outcome
            .bytes
            .windows(14)
            .any(|window| window == b"\x21\xFF\x0BNETSCAPE2.0");
        assert!(has_netscape);

        let decoded = decode_gif(&outcome.bytes).expect("decode ok");
        assert_eq!(decoded.width, 4);
        assert_eq!(decoded.height, 4);
        assert_eq!(decoded.frames.len(), 2);
        assert_eq!(decoded.frames[0].delay_ms, 100);
        assert_eq!(outcome.frames, 2);
    }

    #[test]
    fn test_median_cut_bounds_and_uniqueness() {
        let mut hist: HashMap<[u8; 3], u32> = HashMap::new();
        let mut state = 0x1234_5678u32;
        for _ in 0..1000 {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let r = (state >> 16) as u8;
            let g = (state >> 8) as u8;
            let b = state as u8;
            hist.insert([r, g, b], 1);
        }
        let palette = median_cut_palette(&hist, 256);
        assert!(palette.len() <= 256);
        assert_ne!(palette.len(), 0);
        let unique: HashSet<[u8; 3]> = palette.iter().copied().collect();
        assert_eq!(unique.len(), palette.len());
    }

    #[test]
    fn test_sample_indices_at_source_rate() {
        assert_eq!(
            sample_indices(10, 100, 10, 0, 1000),
            vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
        );
    }

    #[test]
    fn test_sample_indices_lower_fps_skips_frames() {
        assert_eq!(sample_indices(10, 100, 5, 0, 1000), vec![0, 2, 4, 6, 8]);
    }

    #[test]
    fn test_sample_indices_higher_fps_duplicates_frames() {
        let sampled = sample_indices(10, 100, 20, 0, 200);
        assert_eq!(sampled, vec![0, 0, 1, 1]);
    }

    #[test]
    fn test_sample_indices_start_and_end() {
        assert_eq!(sample_indices(10, 100, 10, 250, 750), vec![2, 3, 4, 5, 6]);
    }

    #[test]
    fn test_sample_indices_clamps_to_source_range() {
        assert_eq!(sample_indices(10, 100, 10, 800, 5000), vec![8, 9]);
    }

    #[test]
    fn test_sample_indices_empty_edges() {
        assert_eq!(sample_indices(0, 100, 10, 0, 1000).len(), 0);
        assert_eq!(sample_indices(10, 100, 0, 0, 1000).len(), 0);
        assert_eq!(sample_indices(10, 100, 10, 500, 500).len(), 0);
        assert_eq!(sample_indices(10, 100, 10, 800, 200).len(), 0);
        assert_eq!(sample_indices(10, 100, 10, 5000, 9000).len(), 0);
        // 源间隔为 0 时按 1ms 兜底:序列时长短于采样步长,只取到首帧。
        assert_eq!(sample_indices(5, 0, 10, 0, 500), vec![0]);
    }
}
