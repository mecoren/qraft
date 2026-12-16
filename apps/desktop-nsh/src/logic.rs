//! 共享纯逻辑（无界面依赖）：直接通过 `#[path]` 复用 GPUI / Rune 的单一源，
//! 与 Tauri / GPUI / Rune 壳保持同语义。

#![allow(dead_code, clippy::all, clippy::pedantic, clippy::nursery)]

#[path = "../../desktop-gpui/src/logic/aes.rs"]
pub mod aes;
#[path = "../../desktop-gpui/src/logic/basic_auth.rs"]
pub mod basic_auth;
#[path = "../../desktop-gpui/src/logic/cron.rs"]
pub mod cron;
pub mod extra;
#[path = "../../desktop-gpui/src/logic/hmac.rs"]
pub mod hmac;
#[path = "../../desktop-gpui/src/logic/html_codec.rs"]
pub mod html_codec;
#[path = "../../desktop-gpui/src/logic/image_meta.rs"]
pub mod image_meta;
#[path = "../../desktop-gpui/src/logic/ipv4.rs"]
pub mod ipv4;
#[path = "../../desktop-gpui/src/logic/json_csv.rs"]
pub mod json_csv;
#[path = "../../desktop-gpui/src/logic/json_formats.rs"]
pub mod json_formats;
#[path = "../../desktop-gpui/src/logic/list_compare.rs"]
pub mod list_compare;
#[path = "../../desktop-gpui/src/logic/lorem.rs"]
pub mod lorem;
#[path = "../../desktop-gpui/src/logic/markdown.rs"]
pub mod markdown;
#[path = "../../desktop-gpui/src/logic/naming.rs"]
pub mod naming;
#[path = "../../desktop-gpui/src/logic/nanoid.rs"]
pub mod nanoid;
#[path = "../../desktop-gpui/src/logic/number_base.rs"]
pub mod number_base;
#[path = "../../desktop-gpui/src/logic/office.rs"]
pub mod office;
#[path = "../../desktop-gpui/src/logic/password.rs"]
pub mod password;
#[path = "../../desktop-gpui/src/logic/pdf.rs"]
pub mod pdf;
#[path = "../../desktop-gpui/src/logic/pdf_edit.rs"]
pub mod pdf_edit;
#[path = "../../desktop-gpui/src/logic/sql_fmt.rs"]
pub mod sql_fmt;
#[path = "../../desktop-rune/src/logic/text_ops.rs"]
pub mod text_ops;
#[path = "../../desktop-gpui/src/logic/ulid.rs"]
pub mod ulid;
#[cfg(target_os = "windows")]
#[path = "../../desktop-gpui/src/logic/video_decode.rs"]
pub mod video_decode;
#[rustfmt::skip]
#[path = "../../desktop-gpui/src/ui/tools/video_to_gif_gif.rs"]
pub mod video_gif;
#[path = "../../desktop-gpui/src/logic/xml_fmt.rs"]
pub mod xml_fmt;
#[path = "../../desktop-gpui/src/logic/xsd.rs"]
pub mod xsd;
#[path = "../../desktop-gpui/src/logic/yaml_fmt.rs"]
pub mod yaml_fmt;
