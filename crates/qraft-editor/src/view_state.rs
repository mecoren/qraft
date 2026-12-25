//! 文件编辑器视图状态的保存与恢复。
//!
//! 对应 rscode `editor/view_state.rs`（editorWithViewState.ts / editorPane.ts
//! `EditorMemento`，Apache-2.0）：每个资源按 LRU 保存最近 100 份视图状态
//! （光标、滚动位置与折叠），以及 `ICodeEditorViewState` 的 JSON 编解码。

use serde_json::{Value, json};

use crate::folding::{FoldSource, FoldingModel, LineMemento};
use crate::selection::{Position, Selection};

/// `Memento.COMMON_PREFIX` 与 `TEXT_FILE_EDITOR_ID`。
pub const STORAGE_KEY: &str = "memento/workbench.editors.files.textFileEditor";
/// `AbstractTextEditor.VIEW_STATE_PREFERENCE_KEY`。
pub const MEMENTO_KEY: &str = "textEditorViewState";
/// `AbstractEditorWithViewState` 给 `EditorMemento` 的上限。
pub const LIMIT: usize = 100;
const GROUP_ID: &str = "0";
const FOLDING_CONTRIBUTION: &str = "editor.contrib.folding";

/// `LRUCache<resource, MapGroupToMemento>`：最旧的在前。
#[derive(Default, Debug, PartialEq)]
#[allow(clippy::derive_partial_eq_without_eq)]
pub struct ViewStates {
    entries: Vec<(String, Value)>,
}

impl ViewStates {
    /// `doLoad`：按 memento 的缓存解析。
    #[must_use]
    pub fn from_memento(raw: &str) -> Self {
        Self::from_memento_key(raw, MEMENTO_KEY)
    }

    /// 读取指定 key 下的编辑器 memento。
    #[must_use]
    pub fn from_memento_key(raw: &str, key: &str) -> Self {
        let Ok(memento) = serde_json::from_str::<Value>(raw) else {
            return Self::default();
        };
        let mut states = Self::default();
        for entry in memento[key].as_array().into_iter().flatten() {
            if let (Some(resource), Some(groups)) = (entry[0].as_str(), entry.get(1)) {
                states.entries.push((resource.to_owned(), groups.clone()));
            }
        }
        states.entries.truncate(LIMIT);
        states
    }

    /// `saveState`：把缓存序列化进 memento。
    #[must_use]
    pub fn to_memento(&self) -> String {
        self.to_memento_key(MEMENTO_KEY)
    }

    /// 把缓存序列化到指定 key。
    #[must_use]
    pub fn to_memento_key(&self, key: &str) -> String {
        let entries: Vec<Value> = self
            .entries
            .iter()
            .map(|(resource, groups)| json!([resource, groups]))
            .collect();
        json!({ key: entries }).to_string()
    }

    /// `saveEditorState`：保存为最新条目，超出上限的最旧条目丢弃。
    pub fn save(&mut self, resource: &str, state: Value) {
        let mut groups = self.take(resource).unwrap_or_else(|| json!({}));
        groups[GROUP_ID] = state;
        self.entries.push((resource.to_owned(), groups));
        if self.entries.len() > LIMIT {
            self.entries.remove(0);
        }
    }

    /// `loadEditorState`：读取并把它移到最新（`Touch.AsNew`）。
    pub fn load(&mut self, resource: &str) -> Option<Value> {
        let groups = self.take(resource)?;
        let state = groups.get(GROUP_ID).cloned();
        self.entries.push((resource.to_owned(), groups));
        state
    }

    fn take(&mut self, resource: &str) -> Option<Value> {
        let index = self
            .entries
            .iter()
            .position(|(entry, _)| entry == resource)?;
        Some(self.entries.remove(index).1)
    }
}

/// 编码 `ICodeEditorViewState`：光标与折叠存为 1 基 UTF-16 位置，另存滚动位置。
#[must_use]
pub fn encode_view_state(
    lines: &[String],
    selections: &[Selection],
    folding: &FoldingModel,
    folded_imports: bool,
    scroll_left: f32,
    first_position: Position,
    first_position_delta_top: f32,
) -> Value {
    let position = |position: Position| {
        let line = lines.get(position.line).map_or("", String::as_str);
        json!({
            "lineNumber": position.line + 1,
            "column": utf16_column(line, position.column) + 1,
        })
    };
    let cursor_state: Vec<Value> = selections
        .iter()
        .map(|selection| {
            json!({
                "inSelectionMode": selection.anchor != selection.head,
                "selectionStart": position(selection.anchor),
                "position": position(selection.head),
            })
        })
        .collect();
    let mut folding_state = json!({
        "lineCount": lines.len(),
        "foldedImports": folded_imports,
    });
    if let Some(regions) = folding.get_memento(lines) {
        folding_state["collapsedRegions"] = regions.iter().map(line_memento_json).collect();
    }
    json!({
        "cursorState": cursor_state,
        "viewState": {
            "scrollLeft": f64::from(scroll_left),
            "firstPosition": position(first_position),
            "firstPositionDeltaTop": f64::from(first_position_delta_top),
        },
        "contributionsState": { FOLDING_CONTRIBUTION: folding_state },
    })
}

/// 解码后的视图状态。
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedViewState {
    pub selections: Vec<Selection>,
    pub folded_imports: bool,
    pub folding: Vec<LineMemento>,
    pub first_position: Position,
    pub first_position_delta_top: f32,
    pub scroll_left: f32,
}

/// 解码 `encode_view_state` 的输出；缺少 `cursorState` 或 `viewState` 时返回 `None`。
#[must_use]
pub fn decode_view_state(lines: &[String], state: &Value) -> Option<DecodedViewState> {
    let cursor_state = state["cursorState"].as_array()?;
    let view_state = state.get("viewState")?;
    let position_from_json = |position: &Value| -> Option<Position> {
        if lines.is_empty() {
            return None;
        }
        let line = (position["lineNumber"].as_u64()? as usize)
            .clamp(1, lines.len())
            .saturating_sub(1);
        let column = (position["column"].as_u64()? as usize).max(1) - 1;
        Some(Position::new(line, char_column(&lines[line], column)))
    };
    let selections: Vec<Selection> = cursor_state
        .iter()
        .filter_map(|cursor| {
            let head = position_from_json(&cursor["position"])?;
            let anchor = match cursor["inSelectionMode"].as_bool() {
                Some(true) => position_from_json(&cursor["selectionStart"])?,
                _ => head,
            };
            Some(Selection { anchor, head })
        })
        .collect();
    let folding_state = &state["contributionsState"][FOLDING_CONTRIBUTION];
    let folded_imports = folding_state["foldedImports"].as_bool().unwrap_or(false);
    let folding: Vec<LineMemento> = folding_state["collapsedRegions"]
        .as_array()
        .map(|regions| regions.iter().filter_map(line_memento_from_json).collect())
        .unwrap_or_default();
    let first_position = position_from_json(&view_state["firstPosition"])?;
    Some(DecodedViewState {
        selections,
        folded_imports,
        folding,
        first_position,
        first_position_delta_top: view_state["firstPositionDeltaTop"].as_f64().unwrap_or(0.0)
            as f32,
        scroll_left: view_state["scrollLeft"].as_f64().unwrap_or(0.0) as f32,
    })
}

fn line_memento_json(memento: &LineMemento) -> Value {
    let source = memento.source.map(|source| match source {
        FoldSource::Provider => 0,
        FoldSource::UserDefined => 1,
        FoldSource::Recovered => 2,
    });
    json!({
        "startLineNumber": memento.start,
        "endLineNumber": memento.end,
        "isCollapsed": memento.collapsed,
        "source": source,
        "checksum": memento.checksum,
    })
}

fn line_memento_from_json(value: &Value) -> Option<LineMemento> {
    let source = value["source"].as_u64().map(|source| match source {
        1 => FoldSource::UserDefined,
        2 => FoldSource::Recovered,
        _ => FoldSource::Provider,
    });
    Some(LineMemento {
        start: value["startLineNumber"].as_u64()? as usize,
        end: value["endLineNumber"].as_u64()? as usize,
        checksum: value["checksum"].as_u64().map(|checksum| checksum as u32),
        collapsed: value["isCollapsed"].as_bool(),
        source,
    })
}

/// `edit::utf16_column`：字符列到 UTF-16 列。
fn utf16_column(line: &str, column: usize) -> usize {
    line.chars().take(column).map(char::len_utf16).sum()
}

/// `edit::char_column`：UTF-16 列到字符列（落在代理对中间时取该字符之后）。
fn char_column(line: &str, column: usize) -> usize {
    let mut units = 0usize;
    for (index, ch) in line.chars().enumerate() {
        if units >= column {
            return index;
        }
        units += ch.len_utf16();
    }
    line.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_states_round_trip_through_the_memento_oldest_first() {
        let mut states = ViewStates::default();
        for index in 0..=LIMIT {
            states.save(&format!("file:///{index}"), json!({ "n": index }));
        }
        assert_eq!(states.load("file:///0"), None, "最旧的条目已被淘汰");
        assert_eq!(states.load("file:///1"), Some(json!({ "n": 1 })));
        let mut restored = ViewStates::from_memento(&states.to_memento());
        let memento: Value = serde_json::from_str(&states.to_memento()).unwrap();
        assert_eq!(
            memento["textEditorViewState"][LIMIT - 1],
            json!(["file:///1", { "0": { "n": 1 } }]),
            "读取后移到最新"
        );
        assert_eq!(restored.load("file:///2"), Some(json!({ "n": 2 })));
    }

    #[test]
    fn view_state_round_trips_cursors_folds_and_scroll() {
        let lines: Vec<String> = (0..40)
            .flat_map(|block| {
                [
                    format!("block {block}"),
                    "    a".to_string(),
                    "    b".to_string(),
                ]
            })
            .collect();
        let mut folding = FoldingModel::default();
        folding.update(
            vec![
                crate::folding::FoldRange::new(0, 2),
                crate::folding::FoldRange::new(3, 5),
            ],
            lines.len(),
        );
        folding.toggle(0);
        let selections = vec![Selection {
            anchor: Position::new(30, 1),
            head: Position::new(31, 3),
        }];
        let state = encode_view_state(
            &lines,
            &selections,
            &folding,
            false,
            0.0,
            Position::new(10, 0),
            5.0,
        );
        let decoded = decode_view_state(&lines, &state).expect("valid state");
        assert_eq!(decoded.selections, selections);
        assert_eq!(decoded.folding, folding.get_memento(&lines).unwrap());
        assert_eq!(decoded.first_position, Position::new(10, 0));
        assert_eq!(decoded.first_position_delta_top, 5.0);
        assert_eq!(decoded.scroll_left, 0.0);
    }

    #[test]
    fn utf16_columns_round_trip_for_surrogate_pairs() {
        let lines = vec!["a😀b".to_string()];
        let selection = Selection::caret(Position::new(0, 2));
        let state = encode_view_state(
            &lines,
            &[selection],
            &FoldingModel::default(),
            false,
            0.0,
            Position::new(0, 0),
            0.0,
        );
        assert_eq!(state["cursorState"][0]["position"]["column"], 4);
        let decoded = decode_view_state(&lines, &state).expect("valid state");
        assert_eq!(decoded.selections, vec![selection]);
    }
}
