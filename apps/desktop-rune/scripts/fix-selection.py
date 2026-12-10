import io

p = 'src/app.rs'
s = io.open(p, encoding='utf-8').read()
s = s.replace('    pub palette_selected: usize,', '    pub palette_selected: Option<usize>,')
s = s.replace('            palette_selected: 0,', '            palette_selected: None,')
s = s.replace('''    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        if overlay == Overlay::Search {
            self.search_query = TextEdit::new("");
        } else if overlay == Overlay::Palette {
            self.palette_query = TextEdit::new("");
        }
    }''', '''    pub fn open_overlay(&mut self, overlay: Overlay) {
        self.overlay = Some(overlay);
        self.palette_selected = None;
        if overlay == Overlay::Search {
            self.search_query = TextEdit::new("");
        } else if overlay == Overlay::Palette {
            self.palette_query = TextEdit::new("");
        }
    }''')
io.open(p, 'w', encoding='utf-8').write(s)

p = 'src/ui/search.rs'
s = io.open(p, encoding='utf-8').read()
s = s.replace('let selected = index == app.palette_selected;', 'let selected = app.palette_selected == Some(index);')
s = s.replace('.on_change(|app: &mut QraftApp, _tx| app.palette_selected = 0)', '.on_change(|app: &mut QraftApp, _tx| app.palette_selected = None)')
s = s.replace('''pub fn handle_list_key(app: &mut QraftApp, event: &rune::KeyEvent, search: bool) -> bool {
    match event.key {
        rune::Key::Down => {
            app.palette_selected = app.palette_selected.saturating_add(1);
            true
        }
        rune::Key::Up => {
            app.palette_selected = app.palette_selected.saturating_sub(1);
            true
        }
        rune::Key::Enter => {
            let query = if search {
                app.search_query.text.clone()
            } else {
                app.palette_query.text.clone()
            };
            let hits = collect_hits(app, &query, true);
            if let Some(hit) = hits.get(app.palette_selected.min(hits.len().saturating_sub(1))) {
                run_hit(app, hit.action);
            }
            true
        }
        _ => false,
    }
}''', '''pub fn handle_list_key(app: &mut QraftApp, event: &rune::KeyEvent, search: bool) -> bool {
    let query = if search {
        app.search_query.text.clone()
    } else {
        app.palette_query.text.clone()
    };
    let len = collect_hits(app, &query, true).len();
    match event.key {
        rune::Key::Down => {
            app.palette_selected = Some(match app.palette_selected {
                Some(current) => (current + 1).min(len.saturating_sub(1)),
                None if len > 0 => 0,
                None => 0,
            });
            true
        }
        rune::Key::Up => {
            app.palette_selected = Some(match app.palette_selected {
                Some(current) => current.saturating_sub(1),
                None => len.saturating_sub(1),
            });
            true
        }
        rune::Key::Enter => {
            let hits = collect_hits(app, &query, true);
            if let Some(index) = app.palette_selected
                && let Some(hit) = hits.get(index)
            {
                run_hit(app, &hit.action);
            }
            true
        }
        _ => false,
    }
}''')
s = s.replace('pub fn run_hit(app: &mut QraftApp, action: HitAction) {', 'pub fn run_hit(app: &mut QraftApp, action: HitAction) {')
s = s.replace('            run_hit(app, action);\n        }));', '            run_hit(app, action);\n        }));')
io.open(p, 'w', encoding='utf-8').write(s)

p = 'src/ui/palette.rs'
s = io.open(p, encoding='utf-8').read()
s = s.replace('let selected = index == app.palette_selected;', 'let selected = app.palette_selected == Some(index);')
s = s.replace('.on_change(|app: &mut QraftApp, _tx| app.palette_selected = 0)', '.on_change(|app: &mut QraftApp, _tx| app.palette_selected = None)')
s = s.replace('run_hit(app, action);', 'run_hit(app, *action);')
io.open(p, 'w', encoding='utf-8').write(s)
print('done')
