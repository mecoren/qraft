import io
p = 'src/app.rs'
s = io.open(p, encoding='utf-8').read()
old = '''    ("json", |app| app.open_tool("json_formatter")),'''
new = '''    ("json", |app| app.open_tool("json_formatter")),
    ("qr", |app| {
        app.open_tool("qrcode_tool");
        let state = app.tool_state("qrcode_tool");
        state.input = TextEdit::new("https://qraft.dev");
    }),'''
if old not in s:
    print('scene anchor missing')
else:
    s = s.replace(old, new)
io.open(p, 'w', encoding='utf-8').write(s)
print('done')
