#![allow(dead_code, clippy::all)]

//! 从 qraft-gpui 复用的纯逻辑模块（单一源，不复制）。
//!
//! 这些文件无 GPUI 依赖、只做纯函数计算；通过 `#[path]` 直接编译进本壳，
//! 与 Tauri/GPUI 版保持同语义。来源：`apps/desktop-gpui/src/logic/`。

#[path = "../../desktop-gpui/src/logic/aes.rs"]
pub mod aes;
#[path = "../../desktop-gpui/src/logic/basic_auth.rs"]
pub mod basic_auth;
#[path = "../../desktop-gpui/src/logic/clipboard_detect.rs"]
pub mod clipboard_detect;
#[path = "../../desktop-gpui/src/logic/cron.rs"]
pub mod cron;
pub mod cron_describe;
#[rustfmt::skip]
#[path = "../../desktop-gpui/src/ui/tools/video_to_gif_gif.rs"]
pub mod gif_codec;
#[path = "../../desktop-gpui/src/logic/hmac.rs"]
pub mod hmac;
pub mod html;
#[path = "../../desktop-gpui/src/logic/html_codec.rs"]
pub mod html_codec;
#[path = "../../desktop-gpui/src/logic/image_meta.rs"]
pub mod image_meta;
#[path = "../../desktop-gpui/src/logic/ipv4.rs"]
pub mod ipv4;
#[path = "../../desktop-gpui/src/logic/json_csv.rs"]
pub mod json_csv;
#[path = "../../desktop-gpui/src/logic/json_entity.rs"]
pub mod json_entity;
#[path = "../../desktop-gpui/src/logic/json_formats.rs"]
pub mod json_formats;
#[path = "../../desktop-gpui/src/ui/tools/json_ops.rs"]
pub mod json_ops;
/// JSON 语法诊断与修复（与 GPUI / Tauri 同一实现）。
#[path = "../../desktop-gpui/src/ui/tools/json_repair.rs"]
pub mod json_repair;
pub mod lang_service;
#[path = "../../desktop-gpui/src/logic/list_compare.rs"]
pub mod list_compare;
#[path = "../../desktop-gpui/src/logic/lorem.rs"]
pub mod lorem;
#[path = "../../desktop-gpui/src/logic/markdown.rs"]
pub mod markdown;
pub mod markdown_ext;
pub mod markdown_rich;
#[path = "../../desktop-gpui/src/logic/nanoid.rs"]
pub mod nanoid;
#[path = "../../desktop-gpui/src/logic/number_base.rs"]
pub mod number_base;
#[path = "../../desktop-gpui/src/logic/office.rs"]
pub mod office;
#[path = "../../desktop-gpui/src/logic/office_edit.rs"]
pub mod office_edit;
pub mod office_export;
pub mod office_layout;
#[path = "../../desktop-gpui/src/logic/password.rs"]
pub mod password;
#[path = "../../desktop-gpui/src/logic/pdf.rs"]
pub mod pdf;
/// PDF 页面提取 / 合并 / 页码范围解析（与 GPUI / Tauri 同一实现）。
#[path = "../../desktop-gpui/src/logic/pdf_edit.rs"]
pub mod pdf_edit;
/// PDF 表单域读写（与 GPUI / Tauri 同一实现）。
#[path = "../../desktop-gpui/src/logic/pdf_form.rs"]
pub mod pdf_form;
/// PDF 叠加标注（与 GPUI / Tauri 同一实现）。
#[path = "../../desktop-gpui/src/logic/pdf_overlay.rs"]
pub mod pdf_overlay;
/// PNG 有损量化（本壳自研，与 Tauri 中位切分同算法）。
pub mod png_quant;
#[path = "../../desktop-gpui/src/logic/regex_data_generated.rs"]
pub mod regex_data;
#[path = "../../desktop-gpui/src/logic/regex_lab.rs"]
pub mod regex_lab;
pub mod regex_reference;
#[path = "../../desktop-gpui/src/logic/sql_fmt.rs"]
pub mod sql_fmt;
/// 文本处理工具纯函数（legacy toolId `json_minifier`）。
pub mod text_ops;
#[path = "../../desktop-gpui/src/logic/ulid.rs"]
pub mod ulid;
#[cfg(windows)]
#[allow(unsafe_code)]
#[path = "../../desktop-gpui/src/logic/video_decode.rs"]
pub mod video_decode;
#[path = "../../desktop-gpui/src/logic/xml_fmt.rs"]
pub mod xml_fmt;
#[path = "../../desktop-gpui/src/logic/xsd.rs"]
pub mod xsd;
#[path = "../../desktop-gpui/src/logic/yaml_fmt.rs"]
pub mod yaml_fmt;
