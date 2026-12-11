//! 视频解码（Windows Media Foundation）。
//!
//! 把视频文件按目标帧率解码为 RGBA 帧，供 GIF 编码管线复用。使用系统自带
//! Media Foundation（H.264/HEVC/VP9 等取决于系统解码器），不打包外部 ffmpeg。
//!
//! 约束：
//! - 只读取第一路视频流；
//! - RGB32（BGRA 内存布局）输出，按 stride 符号处理上下翻转；
//! - 顺序解码并按时间戳抽帧，最多 `max_frames` 帧、扫描上限为帧数的 50 倍。

use std::path::Path;

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::Media::MediaFoundation::{
    IMFMediaBuffer, IMFSample, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE,
    MF_MT_SUBTYPE, MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFCreateAttributes,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFSTARTUP_LITE, MFShutdown,
    MFStartup, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{HSTRING, PCWSTR};

/// 解码结果（RGBA8，顶层行优先）。
pub struct DecodedVideo {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<Vec<u8>>,
    /// 抽帧间隔对应的毫秒数（`1000 / fps`）。
    pub delay_ms: u32,
}

/// 解码视频并按 `fps` 抽帧。
///
/// # Errors
///
/// Media Foundation 初始化失败、文件/解码器不受支持或缓冲不可读时返回错误。
pub fn decode_video(path: &Path, fps: u32, max_frames: usize) -> Result<DecodedVideo, String> {
    let fps = fps.max(1);
    let max_frames = max_frames.max(1);
    // SAFETY: COM/MF 生命周期在本函数内成对管理；解码失败也会走到清理。
    unsafe {
        let com = CoInitializeEx(None, COINIT_MULTITHREADED);
        let com_initialized = com.is_ok();
        if com.is_err() && com != RPC_E_CHANGED_MODE {
            return Err(format!("CoInitializeEx failed: 0x{:08X}", com.0));
        }

        if let Err(error) = MFStartup(MF_VERSION, MFSTARTUP_LITE) {
            if com_initialized {
                CoUninitialize();
            }
            return Err(format!("MFStartup: {error}"));
        }

        let result = decode_with_reader(path, fps, max_frames);
        let _ = MFShutdown();
        if com_initialized {
            CoUninitialize();
        }
        result
    }
}

unsafe fn decode_with_reader(
    path: &Path,
    fps: u32,
    max_frames: usize,
) -> Result<DecodedVideo, String> {
    let url = HSTRING::from(path.as_os_str());
    // 打开视频处理：允许 SourceReader 把任意解码输出转换为 RGB32。
    let mut attributes = None;
    unsafe { MFCreateAttributes(&raw mut attributes, 1) }
        .map_err(|error| format!("MFCreateAttributes: {error}"))?;
    let attributes = attributes.ok_or_else(|| "no source reader attributes".to_string())?;
    unsafe {
        attributes
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(|error| format!("enable video processing: {error}"))?;
    }
    // SAFETY: url 在调用期间有效；SourceReader 拥有自己的引用。
    let reader = unsafe { MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), &attributes) }
        .map_err(|error| format!("MFCreateSourceReaderFromURL: {error}"))?;

    let media_type =
        unsafe { MFCreateMediaType() }.map_err(|error| format!("MFCreateMediaType: {error}"))?;
    unsafe {
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|error| format!("SetGUID major: {error}"))?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(|error| format!("SetGUID subtype: {error}"))?;
    }
    let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0.cast_unsigned();
    unsafe { reader.SetCurrentMediaType(stream, None, &media_type) }
        .map_err(|error| format!("SetCurrentMediaType: {error}"))?;

    let current = unsafe { reader.GetCurrentMediaType(stream) }
        .map_err(|error| format!("GetCurrentMediaType: {error}"))?;
    let frame_size = unsafe { current.GetUINT64(&MF_MT_FRAME_SIZE) }
        .map_err(|error| format!("frame size: {error}"))?;
    let width = u32::try_from(frame_size >> 32).unwrap_or(0);
    let height = u32::try_from(frame_size & 0xffff_ffff).unwrap_or(0);
    if width == 0 || height == 0 {
        return Err("video has invalid frame size".to_string());
    }
    // 视频处理转换器输出的 RGB32 通常是 top-down；只有显式 stride 才按其符号。
    let stride = unsafe { current.GetUINT32(&MF_MT_DEFAULT_STRIDE) }.map_or_else(
        |_| -i32::try_from(width.saturating_mul(4)).unwrap_or(i32::MAX),
        u32::cast_signed,
    );

    let interval = 10_000_000i64 / i64::from(fps);
    let mut next_timestamp = 0i64;
    let mut frames = Vec::new();
    let mut scanned = 0usize;
    let scan_limit = max_frames.saturating_mul(50);

    loop {
        let mut flags = 0u32;
        let mut timestamp = 0i64;
        let mut actual_stream = 0u32;
        let mut sample: Option<IMFSample> = None;
        unsafe {
            reader.ReadSample(
                stream,
                0,
                Some(&raw mut actual_stream),
                Some(&raw mut flags),
                Some(&raw mut timestamp),
                Some(&raw mut sample),
            )
        }
        .map_err(|error| format!("ReadSample: {error}"))?;

        if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32) != 0 {
            break;
        }
        if flags & (MF_SOURCE_READERF_ERROR.0 as u32) != 0 {
            return Err("video decode error".to_string());
        }
        scanned += 1;
        if scanned > scan_limit {
            break;
        }
        let Some(sample) = sample else {
            continue;
        };
        if timestamp >= next_timestamp {
            frames.push(unsafe { copy_sample_rgba(&sample, width, height, stride) }?);
            next_timestamp = next_timestamp.saturating_add(interval);
            if frames.len() >= max_frames {
                break;
            }
        }
    }

    if frames.is_empty() {
        return Err("no decodable video frames".to_string());
    }
    Ok(DecodedVideo {
        width,
        height,
        frames,
        delay_ms: (1000 / fps.max(1)).max(10),
    })
}

unsafe fn copy_sample_rgba(
    sample: &IMFSample,
    width: u32,
    height: u32,
    stride: i32,
) -> Result<Vec<u8>, String> {
    let buffer: IMFMediaBuffer = unsafe { sample.ConvertToContiguousBuffer() }
        .map_err(|error| format!("ConvertToContiguousBuffer: {error}"))?;

    let mut data: *mut u8 = std::ptr::null_mut();
    let mut length = 0u32;
    unsafe { buffer.Lock(&raw mut data, None, Some(&raw mut length)) }
        .map_err(|error| format!("Lock: {error}"))?;
    if data.is_null() {
        return Err("locked buffer is null".to_string());
    }

    let width_usize = usize::try_from(width).unwrap_or(0);
    let height_usize = usize::try_from(height).unwrap_or(0);
    let abs_stride = usize::try_from(stride.unsigned_abs()).unwrap_or(width_usize * 4);
    if abs_stride < width_usize * 4
        || usize::try_from(length).unwrap_or(0) < abs_stride * height_usize
    {
        unsafe {
            let _ = buffer.Unlock();
        }
        return Err("video frame buffer is smaller than expected".to_string());
    }
    let row_bytes = width_usize * 4;
    let mut rgba = vec![0u8; width_usize * height_usize * 4];
    let top_down = stride < 0;

    for y in 0..height_usize {
        let src_row = if top_down { y } else { height_usize - 1 - y };
        let src = unsafe { data.add(src_row * abs_stride) };
        let dst_start = y * row_bytes;
        for x in 0..width_usize {
            let pixel = unsafe { src.add(x * 4) };
            let (b, g, r) = unsafe { (*pixel, *pixel.add(1), *pixel.add(2)) };
            let dst = dst_start + x * 4;
            rgba[dst] = r;
            rgba[dst + 1] = g;
            rgba[dst + 2] = b;
            rgba[dst + 3] = 255;
        }
    }

    unsafe { buffer.Unlock() }.map_err(|error| format!("Unlock: {error}"))?;
    Ok(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 手动验证：`QRAFT_VIDEO_TEST=<path> cargo test -p qraft-gpui decode_local_sample -- --nocapture`
    #[test]
    fn decode_local_sample() {
        let Ok(path) = std::env::var("QRAFT_VIDEO_TEST") else {
            return;
        };
        let decoded = decode_video(std::path::Path::new(&path), 15, 60).expect("decode video");
        assert_ne!(decoded.frames.len(), 0);
        eprintln!(
            "decoded {}x{} frames={} delay={}ms",
            decoded.width,
            decoded.height,
            decoded.frames.len(),
            decoded.delay_ms
        );
    }
}
