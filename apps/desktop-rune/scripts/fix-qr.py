import io

p = 'src/tools/run.rs'
s = io.open(p, encoding='utf-8').read()
start = s.find('#[allow(clippy::format_push_string)]\nfn qrcode(')
end = s.find('\nfn uuid(', start)
if start == -1 or end == -1:
    print('qrcode block not found', start, end)
    raise SystemExit(1)
new = '''fn qrcode(input: &str, values: &Values) -> Result<Outcome, String> {
    use qrcode::EcLevel;
    use qrcode::QrCode;

    if input.is_empty() {
        return ok("");
    }
    let ec = match param_str(values, "ec") {
        "L" => EcLevel::L,
        "Q" => EcLevel::Q,
        "H" => EcLevel::H,
        _ => EcLevel::M,
    };
    let code =
        QrCode::with_error_correction_level(input.as_bytes(), ec).map_err(|error| error.to_string())?;
    let modules = code.width();
    let margin = param_usize(values, "margin").min(16);
    let target = param_usize(values, "size").clamp(64, 1024);
    let cells = modules + margin * 2;
    let scale = (target / cells).max(2) as u32;
    let side = cells as u32 * scale;
    let mut pixels = vec![255_u8; side as usize * side as usize * 4];
    let colors = code.to_colors();
    for y in 0..modules {
        for x in 0..modules {
            if colors[y * modules + x] != qrcode::Color::Dark {
                continue;
            }
            let px = (x + margin) as u32 * scale;
            let py = (y + margin) as u32 * scale;
            for dy in 0..scale {
                for dx in 0..scale {
                    let offset = (((py + dy) * side + px + dx) * 4) as usize;
                    pixels[offset..offset + 4].copy_from_slice(&[0, 0, 0, 255]);
                }
            }
        }
    }
    let image = image::RgbaImage::from_raw(side, side, pixels)
        .ok_or_else(|| "QR image buffer size mismatch".to_string())?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    let bytes = cursor.into_inner();
    Ok(Outcome {
        text: format!(
            "{modules} × {modules} modules\\nEC: {}\\n{side} × {side} px\\n{} B",
            param_str(values, "ec"),
            bytes.len()
        ),
        status: Some(format!("{modules} modules · {} B", bytes.len())),
        preview: Preview::File {
            bytes,
            name: "qrcode.png".to_string(),
            filter: "PNG image",
            extensions: &["png"],
        },
    })
}
'''
s = s[:start] + new + s[end:]
io.open(p, 'w', encoding='utf-8').write(s)
print('qrcode replaced')
