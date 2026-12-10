import io

def patch(path, pairs):
    s = io.open(path, encoding='utf-8').read()
    for old, new in pairs:
        if old not in s:
            print('MISS', path, old[:50])
            continue
        s = s.replace(old, new)
    io.open(path, 'w', encoding='utf-8').write(s)

patch('src/ui/tool_panel.rs', [
    ('.on_press_tx(move |app: &mut QraftApp, tx: &mut Tx| {\n            let mut options = FileDialogOptions {',
     '.on_press_tx(move |_app: &mut QraftApp, tx: &mut Tx| {\n            let mut options = FileDialogOptions {'),
])
patch('src/app.rs', [
    ('rune::text(format!("{reason} · {}", name))', 'rune::text(format!("{reason} · {name}"))'),
])
patch('src/tools/media.rs', [
    ('fn ok(text: impl Into<String>) -> Result<Outcome, String> {', '#[allow(clippy::unnecessary_wraps)]\nfn ok(text: impl Into<String>) -> Result<Outcome, String> {'),
    ('    largest.sort_by(|a, b| b.0.cmp(&a.0));', '    largest.sort_by_key(|entry| std::cmp::Reverse(entry.0));'),
    ('''            lines.push(format!(
                "Binary: {}.{}.{}.{}",
                format!("{:08b}", octets[0]),
                format!("{:08b}", octets[1]),
                format!("{:08b}", octets[2]),
                format!("{:08b}", octets[3])
            ));''',
     '''            lines.push(format!(
                "Binary: {:08b}.{:08b}.{:08b}.{:08b}",
                octets[0], octets[1], octets[2], octets[3]
            ));'''),
    ('        let convert =\n            |row: [f32; 3]| (row[0] * r + row[1] * g + row[2] * b).clamp(0.0, 255.0) as u8;',
     '        let convert = |row: [f32; 3]| {\n            row[0].mul_add(r, row[1].mul_add(g, row[2] * b)).clamp(0.0, 255.0) as u8\n        };'),
    ('        (width as u64 * u64::from(decoded.height) / u64::from(decoded.width.max(1))).max(2) as u32;',
     '        (u64::from(width) * u64::from(decoded.height) / u64::from(decoded.width.max(1))).max(2)\n            as u32;'),
])
patch('src/ui/search.rs', [
    ('''            app.palette_selected = Some(match app.palette_selected {
                Some(current) => (current + 1).min(len.saturating_sub(1)),
                None if len > 0 => 0,
                None => 0,
            });''',
     '''            app.palette_selected = Some(app.palette_selected.map_or(0, |current| {
                (current + 1).min(len.saturating_sub(1))
            }));'''),
    ('''            app.palette_selected = Some(match app.palette_selected {
                Some(current) => current.saturating_sub(1),
                None => len.saturating_sub(1),
            });''',
     '''            app.palette_selected = Some(
                app.palette_selected
                    .map_or(len.saturating_sub(1), |current| current.saturating_sub(1)),
            );'''),
])
print('done')
