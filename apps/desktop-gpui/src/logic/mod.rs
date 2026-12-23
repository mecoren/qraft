//! 工具纯逻辑（无 GPUI 依赖，可普通单测）。
//!
//! 这些工具在前端是纯 TypeScript 实现；GPUI 没有 WebView，逻辑在这里用 Rust
//! 重写并保持同语义。UI 只负责收集参数与展示，不在视图里写规则。

pub mod aes;
pub mod basic_auth;
pub mod clipboard_detect;
pub mod cron;
pub mod hmac;
pub mod html;
pub mod html_codec;
pub mod image_meta;
pub mod ipv4;
pub mod json_csv;
pub mod json_entity;
pub mod json_formats;
pub mod lang_service;
pub mod list_compare;
pub mod lorem;
pub mod markdown;
pub mod markdown_ext;
pub mod naming;
pub mod nanoid;
pub mod number_base;
pub mod office;
pub mod office_edit;
pub mod office_export;
pub mod office_layout;
pub mod password;
pub mod pdf;
pub mod pdf_edit;
pub mod pdf_form;
pub mod pdf_overlay;
pub mod pdf_render;
pub mod regex_data_generated;
pub mod regex_lab;
pub mod sql_fmt;
pub mod ulid;
pub mod units;
pub mod xml_fmt;
pub mod xsd;
pub mod yaml_fmt;

#[cfg(windows)]
pub mod video_decode;
