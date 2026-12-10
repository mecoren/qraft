import io

p = 'src/app.rs'
s = io.open(p, encoding='utf-8').read()

s = s.replace(
    '''    /// 剪贴板建议（工具 id + 原因），由窗口激活时刷新。
    #[allow(dead_code)]
    pub clipboard_tool: Option<&'static str>,
    #[allow(dead_code)]
    pub clipboard_reason: Option<String>,''',
    '''    /// 剪贴板建议（工具 id + 原因），由窗口激活时刷新。
    pub clipboard_tool: Option<&'static str>,
    pub clipboard_reason: Option<String>,
    /// 触发建议的剪贴板原文，打开建议工具时填入输入框。
    pub clipboard_text: String,''',
)
s = s.replace(
    '''            clipboard_tool: None,
            clipboard_reason: None,''',
    '''            clipboard_tool: None,
            clipboard_reason: None,
            clipboard_text: String::new(),''',
)

# set_file helper on QraftApp
anchor = '''    /// 全局快捷键；返回 true 表示消费。'''
helper = '''    /// 把文件送入当前工具；文本编辑器同时载入内容。
    pub fn set_file(&mut self, tool_id: &'static str, path: std::path::PathBuf) {
        if tool_id == "text_editor"
            && let Ok(text) = std::fs::read_to_string(&path)
        {
            self.tool_state(tool_id).input = TextEdit::new(text);
        }
        self.tool_state(tool_id).file = Some(path);
    }

    /// 打开剪贴板建议的工具并填入剪贴板文本。
    pub fn open_clipboard_suggestion(&mut self) {
        let Some(tool_id) = self.clipboard_tool.take() else {
            return;
        };
        let text = std::mem::take(&mut self.clipboard_text);
        self.clipboard_reason = None;
        self.open_tool(tool_id);
        if !text.is_empty() {
            let state = self.tool_state(tool_id);
            state.input = TextEdit::new(text);
        }
    }

'''
if anchor not in s:
    print('shortcut anchor missing')
else:
    s = s.replace(anchor, helper + anchor)

# root: window focus + drop + clipboard bar
old = '''    let base = col()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(theme.background)
        .child(titlebar)
        .child(body);'''
new = '''    let mut base = col()
        .key("app-root")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(theme.background)
        .child(titlebar);
    if let Some(tool_id) = app.clipboard_tool {
        base = base.child(clipboard_bar(app, &theme, tool_id));
    }
    let base = base
        .child(body)
        .on_window_focus(|app: &mut QraftApp, focused, tx| {
            if focused && app.prefs.smart_detection {
                tx.read_clipboard(|app: &mut QraftApp, content, _tx| {
                    let text = content.text().to_string();
                    let detection = crate::logic::clipboard_detect::detect(&text);
                    if let Some(first) = detection.first() {
                        app.clipboard_tool = Some(first.tool_id);
                        app.clipboard_reason = Some(first.reason.to_string());
                        app.clipboard_text = text;
                    } else {
                        app.clipboard_tool = None;
                        app.clipboard_reason = None;
                        app.clipboard_text.clear();
                    }
                });
            }
        })
        .on_drop_files(|app: &mut QraftApp, files, _tx| {
            let Some(path) = files.first().cloned() else {
                return;
            };
            if let Some(tool_id) = app.current_tool
                && crate::tools::fields::file_picker(tool_id).is_some()
            {
                app.set_file(tool_id, path);
            } else {
                app.open_tool("text_editor");
                app.set_file("text_editor", path);
            }
        });'''
if old not in s:
    print('base block missing')
else:
    s = s.replace(old, new)

# clipboard bar helper before view()
anchor = '''/// 根视图。'''
bar = '''/// 剪贴板建议条。
fn clipboard_bar(app: &QraftApp, theme: &Theme, tool_id: &'static str) -> El {
    let lang = app.lang;
    let entry = crate::catalog::by_id(tool_id);
    let reason = app
        .clipboard_reason
        .as_deref()
        .map_or_else(|| bi(lang, "检测到可处理的内容", "Clipboard content detected").to_string(), |key| {
            match key {
                "chrome.detect.reason_pem" => bi(lang, "剪贴板是一张证书", "The clipboard holds a certificate"),
                "chrome.detect.reason_key_pem" => bi(lang, "剪贴板是一段 PEM 密钥", "The clipboard holds a PEM key"),
                "chrome.detect.reason_jwt" => bi(lang, "剪贴板是一个 JWT", "The clipboard holds a JWT"),
                "chrome.detect.reason_timestamp" => bi(lang, "剪贴板像时间戳", "The clipboard looks like a timestamp"),
                "chrome.detect.reason_hash" => bi(lang, "剪贴板像哈希值", "The clipboard looks like a hash"),
                "chrome.detect.reason_url" => bi(lang, "剪贴板是一个 URL", "The clipboard holds a URL"),
                "chrome.detect.reason_json" => bi(lang, "剪贴板是 JSON", "The clipboard holds JSON"),
                "chrome.detect.reason_base64" => bi(lang, "剪贴板像 Base64", "The clipboard looks like Base64"),
                "chrome.detect.reason_url_encoded" => bi(lang, "剪贴板像 URL 编码文本", "The clipboard looks URL-encoded"),
                _ => bi(lang, "检测到可处理的内容", "Clipboard content detected"),
            }
            .to_string()
        });
    let name = entry.map_or(tool_id, |entry| crate::catalog::name(entry, lang));
    rune::row()
        .key("clipboard-bar")
        .w_full()
        .h(36.0)
        .shrink_0()
        .items_center()
        .gap(10.0)
        .px(12.0)
        .fill(theme.primary.alpha(if theme.light { 0.08 } else { 0.14 }))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.primary.alpha(0.25))
        .child(glyph(&crate::catalog::icons::Sparkles, 15.0, theme.primary))
        .child(
            rune::text(format!("{reason} · {}", name))
                .font(ui::SMALL)
                .color(theme.foreground)
                .grow(1.0)
                .truncate(),
        )
        .child(
            rune::row()
                .h(22.0)
                .items_center()
                .gap(4.0)
                .px(8.0)
                .radius(4.0)
                .fill(theme.primary)
                .cursor(rune::Cursor::Pointer)
                .on_press(|app: &mut QraftApp| app.open_clipboard_suggestion())
                .child(
                    rune::text(bi(lang, "打开", "Open"))
                        .font(ui::SMALL)
                        .color(theme.primary_foreground),
                ),
        )
        .child(
            rune::el()
                .key("clipboard-dismiss")
                .role("button")
                .label(bi(lang, "忽略", "Dismiss").to_string())
                .focusable(true)
                .size(22.0, 22.0)
                .center()
                .radius(4.0)
                .hover(theme.foreground.alpha(0.08))
                .on_press(|app: &mut QraftApp| {
                    app.clipboard_tool = None;
                    app.clipboard_reason = None;
                    app.clipboard_text.clear();
                })
                .child(glyph(&crate::catalog::icons::X, 12.0, theme.muted_foreground)),
        )
}

/// 根视图。'''
if anchor not in s:
    print('view anchor missing')
else:
    s = s.replace(anchor, bar)

io.open(p, 'w', encoding='utf-8').write(s)
print('done')
