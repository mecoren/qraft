//! 工具状态、字段规格与执行调度。
//!
//! 每个工具共享同一套「配置栏 + 输入/输出卡片」框架；差异由 `fields::fields`
//! 的声明与 `run::execute` 的纯函数承担。耗时工具在线程池执行，结果经
//! `AppHandle::update` 回写，UI 线程不阻塞。

#[cfg(test)]
mod tests;

pub mod backend;
pub mod documents;
pub mod editor;
pub mod fields;
pub mod media;
pub mod run;

use std::collections::BTreeMap;
use std::sync::OnceLock;
use std::time::Instant;

use rune::{AppHandle, TextEdit, Tx};
use rune_kit::NumberFieldState;
use serde_json::Value;

use crate::app::QraftApp;
use crate::prefs;

/// 工具输出预览（非文本结果）。
#[derive(Clone, Debug, Default)]
#[allow(dead_code)]
pub enum Preview {
    /// 无额外预览。
    #[default]
    None,
    /// 颜色色卡。
    Color(rune::Color),
    /// 可保存的二进制结果（图片、GIF）。
    File {
        bytes: Vec<u8>,
        name: String,
        filter: &'static str,
        extensions: &'static [&'static str],
    },
}

/// 一次执行的输出。
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub text: String,
    pub status: Option<String>,
    pub preview: Preview,
}

/// 单个工具的会话状态。
pub struct ToolState {
    pub id: &'static str,
    /// 文件类工具的输入路径（图片 / PDF / 视频 / 文件夹）。
    pub file: Option<std::path::PathBuf>,
    pub input: TextEdit,
    /// 第二个输入区（XML+XSD、A/B 比对）；UI 只在规格要求时渲染。
    pub second: TextEdit,
    pub output: TextEdit,
    pub output_text: String,
    pub error: Option<String>,
    pub status: Option<String>,
    pub running: bool,
    pub values: BTreeMap<&'static str, Value>,
    /// 数值控件的实时状态（`NumberFieldState` 自己保存输入文本）。
    pub numbers: BTreeMap<&'static str, NumberFieldState>,
    /// 文本/密钥控件的编辑器模型。
    pub texts: BTreeMap<&'static str, TextEdit>,
    pub open_select: Option<&'static str>,
    pub preview: Preview,
    /// PDF / Office 已解析文档；Markdown 不使用。
    pub document: Option<documents::LoadedDocument>,
    /// 文档原始字节数与扩展名（工具条展示）。
    pub document_bytes: usize,
    pub document_ext: String,
    /// PDF 当前页 / Office 当前工作表与幻灯片。
    pub page_index: usize,
    pub sheet_index: usize,
    pub slide_index: usize,
    /// Markdown 最近一次保存的正文（脏标记）。
    pub saved_text: String,
    /// 左右分栏比例（拖动后保留，双击分隔条复位 0.5）。
    pub split_ratio: f32,
}

impl ToolState {
    pub fn new(id: &'static str) -> Self {
        let mut values = BTreeMap::new();
        for field in fields::fields(id) {
            let default = match field.default {
                fields::FieldDefault::Bool(value) => Value::Bool(value),
                fields::FieldDefault::Text(value) => Value::String(value.to_string()),
                fields::FieldDefault::Number(value) => {
                    serde_json::Number::from_f64(value).map_or(Value::Null, Value::Number)
                }
            };
            values.insert(field.key, default);
        }
        let mut numbers = BTreeMap::new();
        let mut texts = BTreeMap::new();
        for field in fields::fields(id) {
            match field.kind {
                fields::FieldKind::Number { .. } => {
                    let value = match field.default {
                        fields::FieldDefault::Number(value) => Some(value),
                        _ => None,
                    };
                    numbers.insert(field.key, NumberFieldState::new(value));
                }
                fields::FieldKind::Text { .. } | fields::FieldKind::Secret { .. } => {
                    let value = match field.default {
                        fields::FieldDefault::Text(value) => value,
                        _ => "",
                    };
                    texts.insert(field.key, TextEdit::new(value));
                }
                _ => {}
            }
        }
        Self {
            id,
            file: None,
            input: TextEdit::new(""),
            second: TextEdit::new(""),
            output: TextEdit::new(""),
            numbers,
            texts,
            output_text: String::new(),
            error: None,
            status: None,
            running: false,
            values,
            open_select: None,
            preview: Preview::None,
            document: None,
            document_bytes: 0,
            document_ext: String::new(),
            page_index: 0,
            sheet_index: 0,
            slide_index: 0,
            saved_text: String::new(),
            split_ratio: 0.5,
        }
    }

    pub fn bool_value(&self, key: &str) -> bool {
        self.values
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    pub fn str_value(&self, key: &str) -> &str {
        self.values
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    pub fn set_value(&mut self, key: &'static str, value: Value) {
        self.values.insert(key, value);
    }

    /// 清空输入与输出。
    pub fn clear(&mut self) {
        self.file = None;
        self.input = TextEdit::new("");
        self.output = TextEdit::new("");
        self.output_text.clear();
        self.error = None;
        self.status = None;
        self.preview = Preview::None;
        self.document = None;
        self.document_bytes = 0;
        self.document_ext.clear();
        self.page_index = 0;
        self.sheet_index = 0;
        self.slide_index = 0;
        self.saved_text.clear();
    }

    /// 执行前快照：把数值/文本控件的最新值并回参数表。
    pub fn snapshot_values(&self) -> BTreeMap<&'static str, Value> {
        let mut values = self.values.clone();
        for (key, number) in &self.numbers {
            if let Some(value) = number.value() {
                values.insert(key, Value::from(value));
            }
        }
        for (key, text) in &self.texts {
            values.insert(key, Value::String(text.text.clone()));
        }
        values
    }
}

/// 工具状态表，按需创建（启动不构造 46 个编辑器）。
#[derive(Default)]
pub struct ToolStore {
    states: BTreeMap<&'static str, ToolState>,
}

impl ToolStore {
    pub fn ensure(&mut self, id: &'static str) -> &mut ToolState {
        self.states.entry(id).or_insert_with(|| ToolState::new(id))
    }

    pub fn get(&self, id: &str) -> Option<&ToolState> {
        self.states.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut ToolState> {
        self.states.get_mut(id)
    }
}

/// 编辑器状态栏统计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorStats {
    pub chars: usize,
    pub line: usize,
    pub column: usize,
    pub spaces: usize,
    pub crlf: bool,
}

pub fn stats(edit: &TextEdit) -> EditorStats {
    let text = &edit.text;
    let focus = edit.focus.min(text.len());
    let before = &text[..focus];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before.rfind('\n').map_or_else(
        || before.chars().count(),
        |index| before[index + 1..].chars().count(),
    ) + 1;
    EditorStats {
        chars: text.chars().count(),
        line,
        column,
        spaces: 2,
        crlf: text.contains("\r\n"),
    }
}

/// 后台执行当前工具。输入/参数在调用时快照，回写时按 id 查找状态。
pub fn execute_current(app: &mut QraftApp) {
    let Some(tool_id) = app.current_tool else {
        return;
    };
    let Some(state) = app.tools.get_mut(tool_id) else {
        return;
    };
    if state.running {
        return;
    }
    let input = if state.second.text.is_empty() {
        state.input.text.clone()
    } else {
        format!("{}\n---\n{}", state.input.text, state.second.text)
    };
    let values = state.snapshot_values();
    let file = state.file.clone();
    let tool_id = state.id;
    state.running = true;
    state.error = None;
    state.status = None;
    let handle = app.handle.clone();

    let spawned = rune::task::spawn("qraft tool execution", move || {
        let started = Instant::now();
        let result = run::execute(tool_id, &input, &values, file.as_deref());
        let duration_ms = started.elapsed().as_millis() as u64;
        if let Ok(outcome) = &result {
            prefs::append_history(tool_id, &input, &outcome.text, duration_ms);
        }
        if let Some(handle) = handle {
            apply_result(&handle, tool_id, result);
        }
    });
    if spawned.is_err()
        && let Some(state) = app.tools.get_mut(tool_id)
    {
        state.running = false;
        state.error = Some(
            crate::i18n::bi(app.lang, "后台线程启动失败", "failed to start worker").to_string(),
        );
    }
}

fn apply_result(
    handle: &AppHandle<QraftApp>,
    tool_id: &'static str,
    result: Result<Outcome, String>,
) {
    handle.update(move |app, tx| {
        let Some(state) = app.tools.get_mut(tool_id) else {
            return;
        };
        state.running = false;
        match result {
            Ok(outcome) => {
                state.output_text.clone_from(&outcome.text);
                state.output = TextEdit::new(outcome.text);
                state.status = outcome.status;
                state.preview = outcome.preview;
                state.error = None;
            }
            Err(error) => {
                state.error = Some(error);
                state.status = None;
            }
        }
        tx.instant();
    });
}

/// 复制当前工具输出。
pub fn copy_output(app: &mut QraftApp, tx: &mut Tx) {
    let Some(tool_id) = app.current_tool else {
        return;
    };
    let Some(state) = app.tools.get(tool_id) else {
        return;
    };
    if state.output_text.is_empty() {
        return;
    }
    let label = crate::i18n::bi(app.lang, "输出", "output").to_string();
    let text = state.output_text.clone();
    app.copy_with_toast(tx, &text, label);
}

/// 清空当前工具。
pub fn clear_current(app: &mut QraftApp) {
    let Some(tool_id) = app.current_tool else {
        return;
    };
    if let Some(state) = app.tools.get_mut(tool_id) {
        state.clear();
    }
}

/// 进程内共享的 tokio 运行时（qraft-core 的 async 工具执行）。
#[allow(clippy::expect_used)] // 运行时构建失败属于进程级不可恢复错误
pub fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("qraft-rune: tokio runtime")
    })
}

impl QraftApp {
    /// 输入编辑器（视图的 `on_edit` 闭包用）。
    pub fn tool_input_mut(&mut self, id: &'static str) -> &mut TextEdit {
        &mut self.tools.ensure(id).input
    }

    /// 第二个输入编辑器。
    pub fn tool_second_mut(&mut self, id: &'static str) -> &mut TextEdit {
        &mut self.tools.ensure(id).second
    }

    /// 输出编辑器（只读，仍需模型处理光标）。
    pub fn tool_output_mut(&mut self, id: &'static str) -> &mut TextEdit {
        &mut self.tools.ensure(id).output
    }

    /// 配置栏文本/密钥字段。
    pub fn tool_text_mut(&mut self, id: &'static str, key: &'static str) -> &mut TextEdit {
        let state = self.tools.ensure(id);
        state.texts.entry(key).or_insert_with(|| TextEdit::new(""))
    }
}
