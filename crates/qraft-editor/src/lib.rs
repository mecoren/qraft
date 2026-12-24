//! Qraft 可复用代码编辑器模型。
//!
//! 模块划分与 rscode `native/crates/app/src/editor` 对齐，但去掉 GPUI、Workbench、
//! 扩展宿主与 VS Code 设置系统的依赖，只保留纯数据与算法，供 GPUI 组件和其他壳共享。
//!
//! 移植自 rscode（Apache-2.0，Copyright (c) 2026 - present Artur Rok）与
//! Visual Studio Code（MIT，Copyright (c) 2015 - present Microsoft Corporation），
//! 详见仓库根 `THIRD_PARTY_NOTICES.md`。

#![allow(
    clippy::missing_const_for_fn,
    clippy::must_use_candidate,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::assigning_clones,
    clippy::doc_markdown,
    clippy::items_after_statements,
    clippy::needless_pass_by_value,
    clippy::manual_let_else
)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod brackets;
pub mod buffer;
pub mod column;
pub mod comments;
pub mod config;
pub mod document;
pub mod edit;
pub mod folding;
pub mod graphemes;
pub mod indentation;
pub mod injected;
pub mod minimap;
pub mod replace;
pub mod sanitize;
pub mod search;
pub mod selection;
pub mod smart_select;
pub mod snippet;
pub mod sticky_scroll;
pub mod text_ops;
pub mod tokens;
pub mod view;
pub mod word_wrap;

pub use brackets::{BracketMatch, matching_bracket};
pub use buffer::{BufferWindow, TextBuffer, WindowedBuffer};
pub use column::column_selections;
pub use comments::toggle_line_comments;
pub use config::{EditorConfig, Eol, Indentation, LanguageConfig};
pub use document::TextDocument;
pub use edit::{AppliedChange, Replace, TextModel};
pub use folding::{FoldRange, FoldSource, FoldingModel, FoldingRegions, compute_fold_ranges};
pub use graphemes::{next_char_length, prev_char_length};
pub use indentation::{
    active_indent_guide, convert_indentation, detect_indentation, indent_guides,
    trim_trailing_whitespace,
};
pub use injected::{CursorStops, InjectedText, InjectedTextSet};
pub use replace::{ReplacePattern, replace_with_case_preserved};
pub use sanitize::{
    count_unusual_line_terminators, has_unusual_line_terminators, is_unusual_line_terminator,
    strip_unusual_line_terminators,
};
pub use search::{
    FindMatch, FindOptions, find_byte_ranges, find_matches, find_matches_limited, replace_all,
    replace_all_with, replace_range,
};
pub use selection::{Position, Selection, normalize_selections};
pub use smart_select::selection_ranges as smart_selection_ranges;
pub use snippet::{SnippetSession, SnippetText, expand as expand_snippet};
pub use sticky_scroll::{scope_end as sticky_scope_end, scope_headers as sticky_scope_headers};
pub use text_ops::{CaseTransform, transform_text};
pub use tokens::{LineTokens, Token, TokenKind, TokenProvider};
pub use view::{Scrollbar, Viewport, clamp_scroll, reveal_line, scrollbar};
pub use word_wrap::{
    char_width as display_char_width, column_at_visible, expand_tabs,
    visible_column as line_visible_column, wrap_line,
};

/// 编辑器版本标识：模型内容每变一次递增。
pub type VersionId = u32;
