import io
p = 'src/app.rs'
s = io.open(p, encoding='utf-8').read()
old = '''    ("extensions", |app| {
        app.page = Page::Extensions;
    }),'''
new = '''    ("extensions", |app| {
        app.page = Page::Extensions;
    }),
    ("en", |app| {
        app.set_lang(Lang::EnUs);
    }),
    ("settings-tools", |app| {
        app.page = Page::Welcome;
        app.overlay = Some(Overlay::Settings);
        app.settings_section = SettingsSection::Tools;
    }),'''
if old not in s:
    print('scene anchor missing')
else:
    s = s.replace(old, new)
io.open(p, 'w', encoding='utf-8').write(s)
print('done')
