import io
p = 'src/ui/tool_panel.rs'
s = io.open(p, encoding='utf-8').read()
s = s.replace(
    '    let header = card_header(bi(lang, "输出", "Output").to_string(), theme, actions);\n\n    let area = TextArea::new(&state.output)',
    '''    let header = card_header(bi(lang, "输出", "Output").to_string(), theme, actions);

    let image = if let Preview::File { bytes, name, .. } = &state.preview {
        if is_image_name(name) {
            app.image_cache
                .as_ref()
                .map(|cache| cache.load(bytes.clone()))
        } else {
            None
        }
    } else {
        None
    };
    if let Some(image) = image {
        return col()
            .key("output-card")
            .h_full()
            .min_h(0.0)
            .w_full()
            .radius(8.0)
            .fill(theme.card)
            .border(1.0, theme.border)
            .child(header)
            .child(
                rune::el()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(12.0)
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
            )
            .child(status_bar(stats(&state.output), theme));
    }

    let area = TextArea::new(&state.output)''',
)
s = s.replace(
    '''fn output_card(
    _app: &QraftApp,''',
    '''fn output_card(
    app: &QraftApp,''',
)
# helper at end of file
s += '''
fn is_image_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["png", "jpg", "jpeg", "webp", "gif", "bmp"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}
'''
io.open(p, 'w', encoding='utf-8').write(s)
print('preview patched')
