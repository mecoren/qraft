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
    clippy::manual_let_else,
    clippy::cast_possible_wrap,
    clippy::option_if_let_else,
    clippy::match_bool,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::format_push_string,
    clippy::ifs_as_logical_ops,
    clippy::single_range_in_vec_init
)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod anchor_select;
pub mod auto_closing;
pub mod auto_indent;
pub mod brackets;
pub mod buffer;
pub mod caret_ops;
pub mod clipboard;
pub mod column;
pub mod comment_ops;
pub mod comments;
pub mod config;
pub mod css_color;
pub mod cursor;
pub mod cursor_ops;
pub mod cursor_undo;
pub mod decoration_types;
pub mod document;
pub mod drag_drop;
pub mod edit;
pub mod folding;
pub mod graphemes;
pub mod in_place_replace;
pub mod indentation;
pub mod injected;
pub mod line_ops;
pub mod links;
pub mod marker_decorations;
pub mod markers;
pub mod minimap;
pub mod replace;
pub mod sanitize;
pub mod search;
pub mod section_headers;
pub mod selection;
pub mod smart_select;
pub mod snippet;
pub mod snippet_session;
pub mod sticky_scroll;
pub mod text_ops;
pub mod tokens;
pub mod unicode_highlighter;
pub mod utf16_offsets;
pub mod view;
pub mod view_state;
pub mod view_zones;
pub mod whitespace;
pub mod word_operations;
pub mod word_wrap;

pub use auto_closing::{
    AutoClose, AutoClosedAction, CharacterPairs, Options as AutoClosingOptions,
    Pair as AutoClosingPair, TokenClass as AutoClosingTokenClass,
};
pub use auto_indent::{CompleteEnterAction, IndentAction, Strategy as AutoIndentStrategy};
pub use brackets::{BracketMatch, bracket_guide_column, matching_bracket};
pub use buffer::{BufferWindow, TextBuffer, WindowedBuffer};
pub use clipboard::{
    CopiedText, FontInfo as CopyFontInfo, HtmlToken, rich_text_to_copy, tokenize_line_to_html,
    tokenize_to_string,
};
pub use column::column_selections;
pub use comment_ops::LineCommentKind;
pub use comments::toggle_line_comments;
pub use config::{EditorConfig, Eol, Indentation, IndentationRules, LanguageConfig};
pub use css_color::{ColorDecorator, Rgba as CssColor, color_decorators, css_color};
pub use cursor::{
    column_from_visible, delete_all_left_range, delete_all_right_range, delete_left_range,
    delete_right_range, left, line_end, line_start, normalize_indentation, right, shift_line_edit,
    shift_lines, shifted_indent, tab_text, translate, vertical, visible_column_from_column,
};
pub use cursor_ops::ColumnSelectData;
pub use cursor_undo::CursorHistory;
pub use decoration_types::{
    ContentBox, ContentStyle, CssLength, CssValue, DecorationStyle, DecorationType, Stickiness,
    TextDecoration, decorations_from_numbers, decorations_from_options, hidden_text,
};
pub use document::TextDocument;
pub use edit::{AppliedChange, EditKind, MAX_LOGGED_EDITS, Replace, TextModel, track_offset};
pub use folding::{
    FoldDecoration, FoldRange, FoldSource, FoldingModel, FoldingRegions, LineMemento,
    compute_fold_ranges, hidden_range, last_shown_line, next_fold_line, parent_fold_line,
    previous_fold_line, set_collapse_state_at_level, set_collapse_state_for_rest,
    set_collapse_state_for_type, set_collapse_state_levels_down, set_collapse_state_levels_up,
    set_collapse_state_up, shown_neighbour, shown_position, toggle_collapse_state, tracked,
};
pub use graphemes::{next_char_length, prev_char_length};
pub use indentation::{
    active_indent_guide, active_indent_guide_for_lines, convert_indentation, detect_indentation,
    indent_guides, trim_trailing_whitespace,
};
pub use injected::{CursorStops, InjectedText, InjectedTextSet, LineLayout};
pub use links::{Link, compute_links, compute_links_in_line};
pub use marker_decorations::{
    MAX_MARKER_DECORATIONS, MarkerDecoration, decoration_range, track_markers, update_markers,
    validate as validate_marker_position,
};
pub use markers::{Marker, MarkerStatistics};
pub use minimap::{
    MinimapLayout, MinimapLayoutInfo, MinimapOptions, MinimapSampling, MinimapSide, MinimapSize,
};
pub use replace::{ReplacePattern, replace_with_case_preserved};
pub use sanitize::{
    count_unusual_line_terminators, has_unusual_line_terminators, is_unusual_line_terminator,
    strip_unusual_line_terminators,
};
pub use search::{
    FindMatch, FindOptions, find_byte_ranges, find_matches, find_matches_limited, replace_all,
    replace_all_with, replace_range,
};
pub use section_headers::{
    MARK_SECTION_HEADER_REGEX, RegionMarkers, SectionHeader, enclosing_section_headers,
    find_section_headers, fit_section_header, moved_section_headers,
};
pub use selection::{Position, Selection, normalize_selections};
pub use smart_select::selection_ranges as smart_selection_ranges;
pub use snippet::{SnippetSession, SnippetText, expand as expand_snippet};
pub use snippet_session::{
    Inserted as SnippetInserted, Placeholder as SnippetPlaceholder,
    SnippetSession as SnippetTabSession, starts_after_edits,
};
pub use sticky_scroll::{scope_end as sticky_scope_end, scope_headers as sticky_scope_headers};
pub use text_ops::{CaseTransform, transform_text};
pub use tokens::{LineTokens, Token, TokenKind, TokenProvider};
pub use utf16_offsets::Utf16Offsets;
pub use view::{
    Scrollbar, ScrollbarState, VerticalReveal, Viewport, clamp_scroll, reveal_line,
    scroll_top_to_reveal, scrollbar,
};
pub use view_state::{DecodedViewState, ViewStates, decode_view_state, encode_view_state};
pub use view_zones::{ViewZone, ViewZones};
pub use whitespace::whitespace_marks;
pub use word_operations::{
    DEFAULT_WORD_SEPARATORS, WordClassifier, WordNavigation, delete_inside_word,
    delete_word_left_range, delete_word_part_left, delete_word_part_right, delete_word_right_range,
    move_word_left, move_word_part_left, move_word_part_right, move_word_right,
    word as select_word, word_at_position,
};
pub use word_wrap::{
    WrappingIndent, char_width as display_char_width, column_at_visible, expand_tabs,
    visible_column as line_visible_column, wrap_line, wrap_line_with_indent,
};

/// 编辑器版本标识：模型内容每变一次递增。
pub type VersionId = u32;
