#![allow(dead_code, clippy::all)]

//! 从 qraft-gpui 复用的纯逻辑模块（单一源，不复制）。
//!
//! 这些文件无 GPUI 依赖、只做纯函数计算；通过 `#[path]` 直接编译进本壳，
//! 与 Tauri/GPUI 版保持同语义。来源：`src-tauri/qraft-gpui/src/logic/`。

#[path = "../../../src-tauri/qraft-gpui/src/logic/aes.rs"]
pub mod aes;
#[path = "../../../src-tauri/qraft-gpui/src/logic/basic_auth.rs"]
pub mod basic_auth;
#[path = "../../../src-tauri/qraft-gpui/src/logic/clipboard_detect.rs"]
pub mod clipboard_detect;
#[path = "../../../src-tauri/qraft-gpui/src/logic/cron.rs"]
pub mod cron;
#[rustfmt::skip]
#[path = "../../../src-tauri/qraft-gpui/src/ui/tools/video_to_gif_gif.rs"]
pub mod gif_codec;
#[path = "../../../src-tauri/qraft-gpui/src/logic/hmac.rs"]
pub mod hmac;
#[path = "../../../src-tauri/qraft-gpui/src/logic/html_codec.rs"]
pub mod html_codec;
#[path = "../../../src-tauri/qraft-gpui/src/logic/image_meta.rs"]
pub mod image_meta;
#[path = "../../../src-tauri/qraft-gpui/src/logic/ipv4.rs"]
pub mod ipv4;
#[path = "../../../src-tauri/qraft-gpui/src/logic/json_csv.rs"]
pub mod json_csv;
#[path = "../../../src-tauri/qraft-gpui/src/logic/json_formats.rs"]
pub mod json_formats;
#[path = "../../../src-tauri/qraft-gpui/src/logic/list_compare.rs"]
pub mod list_compare;
#[path = "../../../src-tauri/qraft-gpui/src/logic/lorem.rs"]
pub mod lorem;
#[path = "../../../src-tauri/qraft-gpui/src/logic/nanoid.rs"]
pub mod nanoid;
#[path = "../../../src-tauri/qraft-gpui/src/logic/number_base.rs"]
pub mod number_base;
#[path = "../../../src-tauri/qraft-gpui/src/logic/password.rs"]
pub mod password;
#[path = "../../../src-tauri/qraft-gpui/src/logic/sql_fmt.rs"]
pub mod sql_fmt;
#[path = "../../../src-tauri/qraft-gpui/src/logic/ulid.rs"]
pub mod ulid;
#[cfg(windows)]
#[allow(unsafe_code)]
#[path = "../../../src-tauri/qraft-gpui/src/logic/video_decode.rs"]
pub mod video_decode;
#[path = "../../../src-tauri/qraft-gpui/src/logic/xml_fmt.rs"]
pub mod xml_fmt;
#[path = "../../../src-tauri/qraft-gpui/src/logic/xsd.rs"]
pub mod xsd;
#[path = "../../../src-tauri/qraft-gpui/src/logic/yaml_fmt.rs"]
pub mod yaml_fmt;
