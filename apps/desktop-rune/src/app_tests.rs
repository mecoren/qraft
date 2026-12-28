//! 壳层/工具视图的 headless 冒烟：46 个工具全部可渲染。

use rune::{Env, Runtime};

use crate::{app, catalog};

#[test]
fn every_tool_opens_and_renders() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-app-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    let mut count = 0;
    for entry in catalog::tools() {
        runtime.update(move |state, _| state.open_tool(entry.id));
        runtime.frame(0.0);
        assert!(
            runtime.find("tool-page").is_some(),
            "{} did not render a tool page",
            entry.id
        );
        count += 1;
    }
    assert_eq!(count, catalog::TOOL_COUNT);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn overlays_render() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-overlay-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    for overlay in [
        app::Overlay::Settings,
        app::Overlay::About,
        app::Overlay::Palette,
        app::Overlay::Search,
    ] {
        runtime.update(move |state, _| state.open_overlay(overlay));
        runtime.frame(0.0);
        assert!(
            runtime.find("settings-scrim").is_some()
                || runtime.find("about-scrim").is_some()
                || runtime.find("palette-scrim").is_some()
                || runtime.find("search-scrim").is_some()
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn narrow_window_overlays_stay_below_titlebar() {
    let dir =
        std::env::temp_dir().join(format!("qraft-rune-overlay-narrow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (800.0, 600.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    for (overlay, key) in [
        (app::Overlay::Settings, "settings"),
        (app::Overlay::About, "about"),
        (app::Overlay::Palette, "palette"),
        (app::Overlay::Search, "search"),
    ] {
        runtime.update(move |state, _| state.open_overlay(overlay));
        runtime.frame(0.0);
        let elements = runtime.elements();
        let surface = elements
            .iter()
            .find(|el| el.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("overlay surface {key} missing"));
        let rect = surface.rect;
        assert!(
            rect[1] >= crate::ui::TITLEBAR_HEIGHT - 0.5,
            "{key} should start below the titlebar: {rect:?}"
        );
        assert!(
            rect[1] + rect[3] <= 600.5 && rect[0] >= 0.0 && rect[0] + rect[2] <= 800.5,
            "{key} should stay inside the narrow window: {rect:?}"
        );
        runtime.update(|state, _| state.close_overlay());
        runtime.frame(0.0);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sidebar_context_menu_renders() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-menu-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.sidebar_menu = Some(("base64_codec", rune::PointerPress { x: 120.0, y: 240.0 }));
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("sidebar-tool-menu-menu").is_some(),
        "context menu did not mount"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_all_tabs_menu_appears_with_six_tabs() {
    let dir =
        std::env::temp_dir().join(format!("qraft-rune-tabs-menu-tests-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| state.open_tool("text_editor"));
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-tabs-menu-trigger").is_none(),
        "single tab must not show the all-tabs menu"
    );

    runtime.update(|state, _| {
        for _ in 0..6 {
            crate::tools::editor::new_tab(state);
        }
        state.editor.tabs_menu_open = true;
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-tabs-menu-trigger").is_some(),
        "six tabs must show the all-tabs trigger"
    );
    assert!(
        runtime.find("editor-tabs-menu-menu").is_some(),
        "open all-tabs menu did not mount"
    );
    for index in 0..7 {
        assert!(
            runtime.find(&format!("editor-all-tabs-{index}")).is_some(),
            "tab {index} missing from the all-tabs menu"
        );
    }
    assert!(
        runtime.find("editor-all-tabs-close").is_some(),
        "close-current item missing from the all-tabs menu"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn titlebar_menus_and_tab_context_menu_render() {
    let dir =
        std::env::temp_dir().join(format!("qraft-rune-titlebar-tests-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| state.open_tool("text_editor"));
    runtime.frame(0.0);
    assert!(
        runtime.find("titlebar").is_some(),
        "titlebar itself must be drawn"
    );
    assert!(
        runtime.find("titlebar-menu-file").is_some(),
        "text editor must show the File menu"
    );
    assert!(
        runtime.find("titlebar-menu-view").is_some(),
        "text editor must show the View menu"
    );
    runtime.update(|state, _| state.titlebar_menu = Some(app::TitlebarMenu::File));
    runtime.frame(0.0);
    assert!(
        runtime.find("titlebar-file-menu").is_some(),
        "open File menu did not mount"
    );
    for key in [
        "titlebar-item-new_file",
        "titlebar-item-open_file",
        "titlebar-item-open-folder",
        "titlebar-item-save_file",
        "titlebar-item-save_all",
        "titlebar-item-close_editor",
        "titlebar-item-close_all_editors",
    ] {
        assert!(runtime.find(key).is_some(), "File menu missing {key}");
    }
    runtime.update(|state, _| state.titlebar_menu = Some(app::TitlebarMenu::View));
    runtime.frame(0.0);
    assert!(
        runtime.find("titlebar-view-sidebar").is_some(),
        "View menu missing sidebar toggle"
    );

    runtime.update(|state, _| {
        state.open_tool("markdown_editor");
        state.titlebar_menu = None;
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("titlebar-menu-file").is_some(),
        "Markdown editor must show the File menu"
    );
    assert!(
        runtime.find("titlebar-menu-view").is_none(),
        "Markdown editor has no View menu"
    );

    runtime.update(|state, _| state.open_tool("base64_codec"));
    runtime.frame(0.0);
    assert!(
        runtime.find("titlebar-menu-file").is_none(),
        "other tools must not show editor menus"
    );

    runtime.update(|state, _| {
        state.open_tool("text_editor");
        let tab_id = state.editor.tabs[0].id;
        state.tab_menu = Some((tab_id, rune::PointerPress { x: 200.0, y: 160.0 }));
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-tab-menu-menu").is_some(),
        "tab context menu did not mount"
    );
    assert!(runtime.find("tab-pin").is_some(), "tab menu missing pin");
    assert!(
        runtime.find("tab-close-others").is_some(),
        "tab menu missing close-others"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn json_tree_view_renders_nodes() {
    let dir =
        std::env::temp_dir().join(format!("qraft-rune-json-tree-tests-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_tool("json_formatter");
        let json = state.tool_state("json_formatter");
        json.set_value("view", serde_json::json!("tree"));
        json.output_text = r##"{
            "name": "qraft",
            "items": [1, 2],
            "site": "https://example.com",
            "bg": "#ff8800",
            "created": "2026-12-22T01:02:03Z",
            "plain": "notepad.exe"
        }"##
        .to_string();
        json.output = rune::TextEdit::new(json.output_text.clone());
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("json-node-0").is_some(),
        "JSON tree root did not render"
    );
    assert!(
        runtime.find("json-node-1").is_some(),
        "JSON tree children did not render"
    );
    for path in ["$.site", "$.bg", "$.created"] {
        assert!(
            runtime.find(&format!("json-chip-{path}")).is_some(),
            "JSON leaf chip missing for {path}"
        );
    }
    assert!(
        runtime.find("json-chip-$.plain").is_none(),
        "ordinary string must not show an inferred chip"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn text_processor_renders_transform_groups_and_fields() {
    let dir =
        std::env::temp_dir().join(format!("qraft-rune-textproc-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_tool("json_minifier");
        assert_eq!(
            state.tool_state("json_minifier").str_value("extract"),
            "url"
        );
    });
    runtime.frame(0.0);

    for key in [
        "textop-转义",
        "textop-去空格",
        "textop-URL 编码",
        "textop-中文转 Unicode",
        "textop-snake_case",
        "textop-排序行",
        "textop-反转",
    ] {
        assert!(
            runtime.find(key).is_some(),
            "text processor missing transform button {key}"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_tree_and_modals_render() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-editor-tests-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("workspace").join("src")).expect("create test tree");
    std::fs::write(dir.join("workspace").join("main.rs"), "fn main() {}\n").expect("write");
    crate::prefs::set_test_data_dir(dir.clone());

    let root = dir.join("workspace");
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    {
        let root = root.clone();
        runtime.update(move |state, _| {
            state.open_tool("text_editor");
            state.editor.tree.add_root(&root);
            state.editor.tree.expand(&root.join("src"));
            state.editor_tree_menu = Some((
                root.clone(),
                true,
                rune::PointerPress { x: 120.0, y: 240.0 },
            ));
        });
    }
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-tree-menu-menu").is_some(),
        "tree context menu did not mount"
    );
    assert!(
        runtime.find("editor-tree-0").is_some(),
        "tree rows did not render"
    );

    {
        let root = root.clone();
        runtime.update(move |state, _| {
            state.editor_tree_menu = None;
            state.tree_prompt.open = true;
            state.tree_prompt.kind = crate::tools::editor::TreePromptKind::NewFile;
            state.tree_prompt.parent = root;
            state.tree_prompt.input = rune::TextEdit::new("new.txt");
        });
    }
    runtime.frame(0.0);
    assert!(
        runtime.find("tree-dialog").is_some(),
        "tree prompt did not render"
    );

    runtime.update(|state, _| {
        state.tree_prompt.open = false;
        state.editor.pending_close = Some(state.editor.active);
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-close-modal").is_some(),
        "dirty close modal did not render"
    );

    {
        let path = root.join("main.rs");
        runtime.update(move |state, _| {
            state.editor.pending_close = None;
            state.editor.external_change = Some(path);
        });
    }
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-external-banner").is_some(),
        "external change banner did not render"
    );

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_hover_card_and_sticky_scope_render() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-editor-hover-tests-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create hover test dir");
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    let long_text = format!("fn main() {{\n{}}}\n", "    let alpha = 1;\n".repeat(60));
    let alpha_offset = long_text.find("alpha").expect("alpha in test source");
    let hover_text = long_text.clone();
    runtime.update(move |state, _| {
        state.open_tool("text_editor");
        state
            .tools
            .get_mut("text_editor")
            .expect("editor state")
            .input = rune::TextEdit::new(long_text);
        let active = state.editor.active;
        if let Some(tab) = state.editor.tabs.get_mut(active) {
            tab.language = Some("rust".to_string());
        }
        state.editor.hover =
            crate::tools::editor::hover_info(&hover_text, alpha_offset, Some("rust"));
    });
    runtime.frame(0.0);
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-hover-card").is_some(),
        "hover card overlay did not mount after layout settled"
    );

    runtime.update(|state, _| {
        state.editor.layout.set_scroll_offset([0.0, 260.0]);
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-sticky-scope").is_some(),
        "sticky scope bar did not render after scrolling past fn header"
    );

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn typed_toasts_render() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-toast-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.notify_kind(
            "Copied".to_string(),
            "SGVsbG8=".to_string(),
            app::ToastKind::Success,
        );
    });
    runtime.frame(0.0);
    assert!(runtime.find("toast-stack").is_some(), "toast stack missing");
    assert!(runtime.find("toast-1").is_some(), "toast card missing");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn window_state_uses_restore_frame_when_maximized() {
    let placement = rune::WindowPlacement {
        position: (10, 20),
        content_position: (10, 52),
        content_size: (1200, 800),
        scale: 1.0,
        maximized: true,
        restore: Some(((100, 100), (1000, 700))),
        ..rune::WindowPlacement::default()
    };
    assert_eq!(
        app::window_state_from(&placement),
        crate::prefs::WindowState {
            x: 100,
            y: 100,
            width: 1000,
            height: 700,
            maximized: true,
        }
    );

    let normal = rune::WindowPlacement {
        maximized: false,
        restore: None,
        ..placement
    };
    assert_eq!(
        app::window_state_from(&normal),
        crate::prefs::WindowState {
            x: 10,
            y: 20,
            width: 1200,
            height: 800,
            maximized: false,
        }
    );
}

#[test]
fn text_search_groups_highlights_and_replaces() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-search-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    app.tool_state("text_editor").input = rune::TextEdit::new("alpha\nbeta alpha\n");
    app.search_query = rune::TextEdit::new("alpha");
    app.search_feature_mode = false;

    let hits = crate::ui::search::search_hits(&app);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].hint, "L1");
    assert_eq!(hits[1].hint, "L2");
    assert_eq!(hits[0].highlight, vec![(0, 5)]);
    assert_eq!(hits[1].highlight, vec![(5, 10)]);

    app.search_options.replace = rune::TextEdit::new("gamma");
    assert_eq!(crate::ui::search::replace_all(&mut app), 2);
    assert_eq!(
        app.tool_state("text_editor").input.text,
        "gamma\nbeta gamma\n"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn text_search_regex_replace_expands_capture_groups() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-search-regex-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    app.tool_state("text_editor").input = rune::TextEdit::new("alpha=1 beta=2\n");
    app.search_query = rune::TextEdit::new(r"(\w+)=(\d+)");
    app.search_options.regex = true;
    app.search_options.replace = rune::TextEdit::new("$2:$1");
    assert_eq!(crate::ui::search::replace_all(&mut app), 2);
    assert_eq!(app.tool_state("text_editor").input.text, "1:alpha 2:beta\n");

    // 普通模式保持字面量（`$2` 不展开）。
    app.tool_state("text_editor").input = rune::TextEdit::new("alpha alpha");
    app.search_query = rune::TextEdit::new("alpha");
    app.search_options.regex = false;
    app.search_options.replace = rune::TextEdit::new("$2");
    assert_eq!(crate::ui::search::replace_all(&mut app), 2);
    assert_eq!(app.tool_state("text_editor").input.text, "$2 $2");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn palette_is_grouped_tools_then_actions() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-palette-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let app = app::QraftApp::default();
    let hits = crate::ui::search::palette_hits(&app, "");
    assert_eq!(hits.len(), catalog::TOOL_COUNT + 5);
    assert_eq!(hits[0].kind, crate::ui::search::HitKind::Tool);
    let last_tool = hits
        .iter()
        .rposition(|hit| hit.kind == crate::ui::search::HitKind::Tool)
        .unwrap();
    assert!(
        hits[last_tool + 1..]
            .iter()
            .all(|hit| hit.kind == crate::ui::search::HitKind::Action)
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_tabs_switch_stash_and_close() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-editor-tabs-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    assert_eq!(app.editor.tabs.len(), 1);
    app.tool_state("text_editor").input = rune::TextEdit::new("first");
    app.editor.tabs[0].path = Some(dir.join("first.txt"));
    app.editor.tabs[0].name = "first.txt".to_string();

    crate::tools::editor::new_tab(&mut app);
    assert_eq!(app.editor.tabs.len(), 2);
    app.tool_state("text_editor").input = rune::TextEdit::new("second");

    crate::tools::editor::switch(&mut app, 0);
    assert_eq!(app.editor.active, 0);
    assert_eq!(app.tool_state("text_editor").input.text, "first");
    crate::tools::editor::switch(&mut app, 1);
    assert_eq!(app.tool_state("text_editor").input.text, "second");

    crate::tools::editor::close_tab(&mut app, 1);
    assert_eq!(app.editor.tabs.len(), 1);
    assert_eq!(app.tool_state("text_editor").input.text, "first");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_alt_digit_selects_tab_with_clamp() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-editor-alt-digit-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    crate::tools::editor::new_tab(&mut app);
    crate::tools::editor::new_tab(&mut app);
    assert_eq!(app.editor.tabs.len(), 3);
    assert_eq!(app.editor.active, 2);

    assert!(crate::tools::editor::select_tab_number(&mut app, 1));
    assert_eq!(app.editor.active, 0, "Alt+1 应直达第 1 个标签");
    assert!(crate::tools::editor::select_tab_number(&mut app, 9));
    assert_eq!(app.editor.active, 2, "超出标签数应夹到最后一个标签");
    assert!(!crate::tools::editor::select_tab_number(&mut app, 0));
    assert_eq!(app.editor.active, 2, "非法序号不应切换标签");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_close_right_and_close_saved_respect_pins_and_dirty() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-editor-close-right-{}",
        std::process::id()
    ));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    for index in 1..4 {
        crate::tools::editor::new_tab(&mut app);
        app.editor.tabs[index].name = format!("t{index}.rs");
        let body = format!("clean {index}");
        app.tool_state("text_editor").input = rune::TextEdit::new(&body);
        app.editor.tabs[index].saved = body;
    }
    crate::tools::editor::switch(&mut app, 0);
    app.editor.tabs[0].name = "t0.rs".to_string();
    app.tool_state("text_editor").input = rune::TextEdit::new("clean 0");
    app.editor.tabs[0].saved = "clean 0".to_string();
    app.editor.tabs[3].pinned = true;
    crate::tools::editor::close_right(&mut app, 0);
    let names: Vec<&str> = app
        .editor
        .tabs
        .iter()
        .map(|tab| tab.name.as_str())
        .collect();
    assert_eq!(names, vec!["t0.rs", "t3.rs"]);

    // 新增一个干净的未固定标签与一个脏的活动标签：关闭已保存只移除干净未固定项。
    crate::tools::editor::new_tab(&mut app);
    let last = app.editor.tabs.len() - 1;
    app.editor.tabs[last].name = "t4.rs".to_string();
    app.editor.tabs[last].saved = "clean 4".to_string();
    app.tool_state("text_editor").input = rune::TextEdit::new("clean 4");
    crate::tools::editor::new_tab(&mut app);
    let dirty_index = app.editor.tabs.len() - 1;
    app.editor.tabs[dirty_index].name = "dirty.rs".to_string();
    app.tool_state("text_editor").input = rune::TextEdit::new("unsaved body");
    crate::tools::editor::close_saved(&mut app);
    let names: Vec<&str> = app
        .editor
        .tabs
        .iter()
        .map(|tab| tab.name.as_str())
        .collect();
    assert_eq!(names, vec!["t3.rs", "dirty.rs"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_preview_local_image_opens_lightbox() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-md-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let png_path = dir.join("pic.png");
    let mut img = image::RgbaImage::new(8, 4);
    for px in img.pixels_mut() {
        *px = image::Rgba([90, 130, 230, 255]);
    }
    img.save(&png_path).expect("fixture png");
    let md_path = dir.join("doc.md");
    let source = "# Pic\n\n![示例图](pic.png)\n";

    let mut app = app::QraftApp::default();
    app.open_tool("markdown_editor");
    {
        let state = app.tool_state("markdown_editor");
        state.markdown_tabs = vec![crate::tools::documents::MarkdownTab {
            id: 1,
            title: "doc".to_string(),
            auto_title: Some("md-1".to_string()),
            pinned: false,
            path: Some(md_path.clone()),
            text: rune::TextEdit::new(source),
            saved_text: source.to_string(),
            saved_mtime: None,
            encoding: "utf-8".to_string(),
        }];
        state.markdown_active_tab = 0;
        state.markdown_next_id = 2;
        state.input = rune::TextEdit::new(source);
        state.saved_text = source.to_string();
        state.file = Some(md_path);
        state.markdown_view_mode = crate::tools::documents::MarkdownViewMode::Preview;
    }
    let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
    let preload = cache.file(&png_path, 360.0, 1.0);
    assert!(preload.wait().is_ok(), "fixture png should decode");
    app.image_cache = Some(std::rc::Rc::new(cache));

    let mut runtime = Runtime::new(app, app::view, (1200.0, 800.0), Env::new(false, 1.0));
    runtime.frame(0.0);
    assert!(
        runtime.find("md-image:pic.png").is_some(),
        "local markdown image should render with its key"
    );
    runtime.click("md-image:pic.png");
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert!(
            state.markdown_image.is_some(),
            "clicking the preview image should open the lightbox"
        );
    });
    assert!(
        runtime.find("image-preview").is_some(),
        "image lightbox preview should render"
    );
    runtime.update(|state, _| {
        state.markdown_image = None;
    });
    runtime.frame(0.0);
    assert!(runtime.find("image-preview").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_find_and_replace_all() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-editor-find-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    app.tool_state("text_editor").input = rune::TextEdit::new("alpha\nbeta alpha\n");
    app.editor.find.query = rune::TextEdit::new("alpha");
    assert_eq!(crate::tools::editor::matches(&app).unwrap().len(), 2);

    crate::tools::editor::find_step(&mut app, true);
    assert_eq!(app.tool_state("text_editor").input.focus, 5);

    app.editor.find.replace = rune::TextEdit::new("gamma");
    assert_eq!(crate::tools::editor::replace_all(&mut app), 2);
    assert_eq!(
        app.tool_state("text_editor").input.text,
        "gamma\nbeta gamma\n"
    );

    app.editor.find.regex = true;
    app.editor.find.query = rune::TextEdit::new("(");
    assert!(crate::tools::editor::matches(&app).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sidebar_toggle_settles_without_a_window() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-sidebar-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.prefs.sidebar_collapsed = false;
    app.sidebar_width = crate::ui::SIDEBAR_WIDTH;
    app.toggle_sidebar();
    assert!(app.prefs.sidebar_collapsed);
    assert_eq!(app.sidebar_width, crate::ui::SIDEBAR_COLLAPSED);
    app.toggle_sidebar();
    assert!(!app.prefs.sidebar_collapsed);
    assert_eq!(app.sidebar_width, crate::ui::SIDEBAR_WIDTH);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_tab_drag_reorders_tabs() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-tab-drag-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(|state, _| {
        state.open_tool("text_editor");
        // ensure_restored 会新建 1 个空白标签，再补 2 个凑够 3 个可拖动标签。
        crate::tools::editor::new_tab(state);
        crate::tools::editor::new_tab(state);
    });
    runtime.frame(0.0);

    // prefs 目录是进程级全局，其他用例可能并发写入恢复标签；因此按实际顺序断言，
    // 不依赖具体标签名/数量。
    let before = snapshot_tab_names(&mut runtime);
    assert!(before.len() >= 2, "need two tabs to drag, got {before:?}");
    let last_index = before.len() - 1;
    let first = runtime.find("editor-tab-0").expect("tab 0 rendered");
    let last = runtime
        .find(&format!("editor-tab-{last_index}"))
        .expect("last tab rendered");
    runtime.pointer_move(first.0, first.1);
    runtime.pointer_down(first.0, first.1);
    runtime.frame(0.0);
    // 第一次横向移动跨过阈值触发拖拽接管（交付 Down）；再移动一次才是 Move。
    runtime.pointer_move(first.0 + 24.0, first.1);
    runtime.frame(0.008);
    runtime.pointer_move(last.0 + 40.0, last.1);
    runtime.frame(0.016);
    runtime.pointer_up(last.0 + 40.0, last.1);
    runtime.frame(0.032);

    let after = snapshot_tab_names(&mut runtime);
    let mut expected = before[1..].to_vec();
    expected.push(before[0].clone());
    assert_eq!(
        after, expected,
        "dragging the first tab to the end should move it last"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn image_batch_queue_renders_for_both_tools() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-batch-ui-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    for tool_id in ["image_converter", "png_compressor"] {
        runtime.update(move |state, _| {
            state.open_tool(tool_id);
            crate::tools::batch::set_paths(
                state,
                tool_id,
                vec![
                    std::path::PathBuf::from("C:/tmp/one.png"),
                    std::path::PathBuf::from("C:/tmp/two.png"),
                ],
            );
        });
        runtime.frame(0.0);
        assert!(
            runtime.find("batch-item-0").is_some(),
            "{tool_id} did not render the batch queue"
        );
        assert!(
            runtime.find("batch-item-1").is_some(),
            "{tool_id} dropped the second queue item"
        );
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// 读取当前编辑器标签名（拖拽测试按实际恢复结果断言，避免进程级 prefs 目录竞态）。
fn snapshot_tab_names(runtime: &mut Runtime<app::QraftApp>) -> Vec<String> {
    let names = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = names.clone();
    runtime.update(move |state, _| {
        *sink.borrow_mut() = state
            .editor
            .tabs
            .iter()
            .map(|tab| tab.name.clone())
            .collect();
    });
    names.borrow().clone()
}

#[test]
fn editor_open_list_drag_reorders_tabs() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-list-drag-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(|state, _| {
        state.open_tool("text_editor");
        crate::tools::editor::new_tab(state);
        crate::tools::editor::new_tab(state);
    });
    runtime.frame(0.0);

    let before = snapshot_tab_names(&mut runtime);
    assert!(before.len() >= 2, "need two tabs to drag, got {before:?}");
    let last_index = before.len() - 1;
    let first = runtime
        .find("editor-tab-list-0")
        .expect("list row 0 rendered");
    let last = runtime
        .find(&format!("editor-tab-list-{last_index}"))
        .expect("list last row rendered");
    runtime.pointer_move(first.0, first.1);
    runtime.pointer_down(first.0, first.1);
    runtime.frame(0.0);
    // 纵向拖拽：第一次移动跨阈值接管（交付 Down），第二次移动才是 Move。
    runtime.pointer_move(first.0, first.1 + 20.0);
    runtime.frame(0.008);
    runtime.pointer_move(last.0, last.1 + 20.0);
    runtime.frame(0.016);
    runtime.pointer_up(last.0, last.1 + 20.0);
    runtime.frame(0.032);

    let after = snapshot_tab_names(&mut runtime);
    let mut expected = before[1..].to_vec();
    expected.push(before[0].clone());
    assert_eq!(
        after, expected,
        "dragging the first list row down should move it last"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn large_file_view_renders_rows_and_search_hits() {
    use std::fmt::Write as _;
    let dir = std::env::temp_dir().join(format!("qraft-rune-large-view-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let path = dir.join("server.log");
    let mut text = String::new();
    for line in 1..=300_u32 {
        let _ = writeln!(
            text,
            "2026-12-15T09:{:02}:{:02}Z INFO worker-{} handled request in {}ms",
            line % 60,
            (line * 7) % 60,
            line % 8,
            (line * 13) % 240
        );
    }
    std::fs::write(&path, text).expect("fixture");

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(move |state, _| {
        state.open_tool("text_editor");
        crate::tools::editor::open_large(state, path);
        let active = state.editor.active;
        if let Some(large) = state.editor.tabs[active].large.as_mut() {
            large.search_open = true;
            large.search = rune::TextEdit::new("worker-3");
            large.selected_line = Some(42);
        }
        crate::tools::large_file::start_search(state);
    });
    runtime.frame(0.0);
    runtime.frame(0.016);
    for _ in 0..200 {
        let ready = runtime.find("large-line-0").is_some();
        if ready {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        runtime.frame(0.016);
    }

    assert!(runtime.find("large-file-view").is_some(), "view renders");
    assert!(
        runtime.find("large-line-0").is_some(),
        "first virtual row mounted"
    );
    let mounted_rows = runtime
        .elements()
        .into_iter()
        .filter(|el| {
            el.key
                .as_deref()
                .is_some_and(|key| key.starts_with("large-line-"))
        })
        .count();
    assert!(
        mounted_rows > 0 && mounted_rows < 120,
        "virtual window should mount only visible rows out of 300, got {mounted_rows}"
    );
    assert!(
        runtime.find("large-line-299").is_none(),
        "far row must stay unmounted until scrolled into view"
    );
    assert!(
        runtime.find("large-search-input").is_some(),
        "search input mounted"
    );
    assert!(
        runtime.find("large-search-hits").is_some(),
        "hits panel mounted after synchronous search"
    );
    runtime.update(|state, tx| {
        let active = state.editor.active;
        let hits = state.editor.tabs[active]
            .large
            .as_ref()
            .map_or(0, |large| large.search_hits.len());
        assert!(hits > 0, "search should match worker-3 lines, got {hits}");
        crate::ui::editor_large::jump_to(state, tx, 120);
        assert_eq!(
            state.editor.tabs[active]
                .large
                .as_ref()
                .and_then(|large| large.selected_line),
            Some(120)
        );
    });
    runtime.frame(0.016);
    runtime.frame(0.016);
    assert!(
        runtime.find("large-line-119").is_some(),
        "goto 120 should mount row 119"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn large_file_actions_feedback_and_footer_alignment() {
    use std::fmt::Write as _;
    let dir = std::env::temp_dir().join(format!("qraft-rune-large-actions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let path = dir.join("server.log");
    let mut text = String::new();
    for line in 1..=300_u32 {
        let _ = writeln!(
            text,
            "2026-12-15T09:{:02}:{:02}Z INFO worker-{} handled request in {}ms",
            line % 60,
            (line * 7) % 60,
            line % 8,
            (line * 13) % 240
        );
    }
    std::fs::write(&path, text).expect("fixture");

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(move |state, _| {
        state.open_tool("text_editor");
        crate::tools::editor::open_large(state, path);
        let active = state.editor.active;
        if let Some(large) = state.editor.tabs[active].large.as_mut() {
            large.search_open = true;
        }
    });
    runtime.frame(0.0);
    for _ in 0..200 {
        if runtime.find("large-line-0").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        runtime.frame(0.016);
    }

    let find = |runtime: &Runtime<app::QraftApp>, key: &str| {
        runtime
            .elements()
            .into_iter()
            .find(|el| el.key.as_deref() == Some(key))
    };
    let copy = find(&runtime, "large-copy-line").expect("copy action");
    assert!(
        copy.disabled,
        "copy should be disabled without a selected line"
    );
    assert!(
        copy.opacity < 0.5,
        "disabled action should dim, got opacity {}",
        copy.opacity
    );
    let submit = find(&runtime, "large-search-submit").expect("search submit");
    assert!(
        submit.disabled,
        "search submit should be disabled for an empty query"
    );
    let toggle = find(&runtime, "large-search-toggle").expect("search toggle");
    assert!(!toggle.disabled, "search toggle stays enabled");
    let goto_go = find(&runtime, "large-goto-go").expect("go action");
    assert!(
        goto_go.disabled,
        "goto should be disabled without a valid line"
    );
    let goto_input = find(&runtime, "large-goto-input").expect("goto input");
    let input_center = goto_input.rect[1] + goto_input.rect[3] / 2.0;
    let button_center = goto_go.rect[1] + goto_go.rect[3] / 2.0;
    assert!(
        (input_center - button_center).abs() < 1.0,
        "goto controls should share a center line: input={:?} button={:?}",
        goto_input.rect,
        goto_go.rect
    );
    assert!(
        (goto_input.rect[3] - 20.0).abs() < 0.5 && (goto_go.rect[3] - 20.0).abs() < 0.5,
        "goto input and button should both be 20px tall: input={:?} button={:?}",
        goto_input.rect,
        goto_go.rect
    );

    runtime.click("large-search-case");
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let active = state.editor.active;
        let large = state.editor.tabs[active]
            .large
            .as_ref()
            .expect("large state");
        assert!(
            large.search_case,
            "clicking Aa should toggle case sensitivity"
        );
        assert_eq!(
            large.search_hits.len(),
            0,
            "empty query should not start a search"
        );
    });

    runtime.update(|state, _| {
        let active = state.editor.active;
        let large = state.editor.tabs[active]
            .large
            .as_mut()
            .expect("large state");
        large.search = rune::TextEdit::new("worker-3");
        large.search_case = false;
        large.selected_line = Some(42);
        large.goto = rune::TextEdit::new("120");
    });
    runtime.frame(0.0);
    let copy = find(&runtime, "large-copy-line").expect("copy action");
    assert!(
        !copy.disabled && copy.focusable,
        "copy should enable after selecting a line"
    );
    let submit = find(&runtime, "large-search-submit").expect("search submit");
    assert!(!submit.disabled, "search submit should enable with a query");
    let goto_go = find(&runtime, "large-goto-go").expect("go action");
    assert!(!goto_go.disabled, "goto should enable with a valid line");

    // 悬停过渡：指针移入动作按钮后 hover 进度应大于 0。
    let (hover_x, hover_y) = runtime
        .find("large-search-toggle")
        .expect("search toggle center");
    runtime.pointer_move(hover_x, hover_y);
    for _ in 0..40 {
        runtime.frame(0.016);
    }
    let hovered = find(&runtime, "large-search-toggle").expect("search toggle");
    assert!(
        hovered.hover > 0.0,
        "hover feedback should engage on actions, got {}",
        hovered.hover
    );

    runtime.click("large-search-submit");
    for _ in 0..40 {
        if runtime.find("large-search-hits").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        runtime.frame(0.016);
    }
    assert!(
        runtime.find("large-search-hits").is_some(),
        "clicking search should mount the hits panel"
    );
    let mut first_hit = None;
    runtime.update(|state, _| {
        let active = state.editor.active;
        first_hit = state.editor.tabs[active]
            .large
            .as_ref()
            .and_then(|large| large.search_hits.first().map(|hit| hit.line));
    });
    let first_hit = first_hit.expect("search hit");
    let hit_row = find(&runtime, &format!("large-hit-{first_hit}")).expect("first hit row");
    assert_eq!(hit_row.role, "button", "hit rows stay interactive buttons");
    runtime.click(&format!("large-hit-{first_hit}"));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let active = state.editor.active;
        assert_eq!(
            state.editor.tabs[active]
                .large
                .as_ref()
                .and_then(|large| large.selected_line),
            Some(first_hit),
            "clicking a hit row should jump to its line"
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_narrow_width_keeps_card_and_actions_inside_viewport() {
    use std::fmt::Write as _;
    let dir = std::env::temp_dir().join(format!("qraft-rune-editor-narrow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let nested = dir.join("a-very-long-directory-name-for-editor-breadcrumb-truncation");
    let _ = std::fs::create_dir_all(&nested);
    crate::prefs::set_test_data_dir(dir.clone());
    let path = nested.join("server.log");
    let mut text = String::new();
    for line in 1..=80_u32 {
        let _ = writeln!(text, "line {line} payload for narrow editor layout");
    }
    std::fs::write(&path, text).expect("fixture");

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (900.0, 640.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(move |state, _| {
        state.open_tool("text_editor");
        crate::tools::editor::open_large(state, path);
    });
    runtime.frame(0.0);
    for _ in 0..200 {
        if runtime.find("large-line-0").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        runtime.frame(0.016);
    }
    // 等 250ms 页面位移转场结束，再核对静止布局不超出视口。
    for _ in 0..24 {
        runtime.frame(0.016);
    }

    let elements = runtime.elements();
    let card = elements
        .iter()
        .find(|el| el.key.as_deref() == Some("text-editor-card"))
        .expect("editor card");
    assert!(
        card.rect[0] + card.rect[2] <= 900.5,
        "editor card should stay inside the 900px viewport: {:?}",
        card.rect
    );
    assert!(
        card.rect[2] >= 300.0,
        "editor card should keep a usable width: {:?}",
        card.rect
    );
    let crumb = elements
        .iter()
        .find(|el| el.key.as_deref() == Some("editor-breadcrumb"))
        .expect("breadcrumb");
    assert!(
        crumb.rect[0] + crumb.rect[2] <= card.rect[0] + card.rect[2] + 0.5,
        "breadcrumb should fit inside the card: {:?} vs {:?}",
        crumb.rect,
        card.rect
    );
    let toggle = elements
        .iter()
        .find(|el| el.key.as_deref() == Some("large-search-toggle"))
        .expect("search toggle");
    assert!(
        toggle.rect[0] + toggle.rect[2] <= 900.0,
        "header actions should stay visible: {:?}",
        toggle.rect
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn json_repair_report_bar_renders_and_closes() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-repair-ui-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut rt = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    rt.update(|state, _| {
        state.open_tool("json_formatter");
        let state = state.tool_state("json_formatter");
        state.input = rune::TextEdit::new(r#"{"a":1,}"#);
        state.repair_report = Some("已修复 1 处并写回输入".to_string());
    });
    rt.frame(0.0);
    assert!(rt.find("json-repair-report").is_some(), "报告条应渲染");
    rt.click("json-repair-close");
    rt.frame(0.0);
    assert!(
        rt.find("json-repair-report").is_none(),
        "关闭后报告条应消失"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn tooltip_wraps_at_420() {
    // `Runtime::new` 要求 `fn(&S, ...)`，状态用 `()` 仍是引用参数（lint 不适用）。
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn view(_: &(), cx: &mut rune::Cx<()>) -> rune::El {
        let theme = crate::theme::Theme::build(crate::theme::PaletteId::Obsidian, true, None);
        cx.help_look(crate::ui::help_look(&theme));
        let long = "这是一段用于验证换行宽度的长文案，覆盖多行渲染路径。".repeat(12);
        rune::el().w_full().h_full().child(
            rune::el()
                .key("tip-btn")
                .size(60.0, 24.0)
                .pin(Some(20.0), Some(20.0), None, None)
                .help(long),
        )
    }
    let mut rt = Runtime::new((), view, (800.0, 600.0), Env::new(true, 1.0));
    rt.frame(0.0);
    rt.pointer_move(30.0, 30.0);
    rt.frame(1.0 / 60.0);
    rt.frame(rt.help_delay + 0.1);
    let (text, rect) = rt.help_tooltip().expect("tooltip visible");
    assert!(text.starts_with("这是一段"), "{text}");
    assert!(rect[2] > 300.0, "应超过 rune 默认 300px 上限: {rect:?}");
    assert!(rect[2] <= 421.0, "应在 420px 处换行: {rect:?}");
    assert!(rect[3] > 22.0, "长文案应折行: {rect:?}");
}

#[test]
fn settings_overlay_is_modal_traps_focus_and_escape_closes() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-modal-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    let (x, y) = runtime.find("nav-settings").expect("nav-settings");
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(0.0);
    runtime.update(|app, _| assert_eq!(app.overlay, Some(app::Overlay::Settings)));
    assert_eq!(
        runtime.presented_focus_key(),
        Some("settings-close"),
        "模态打开后焦点应落到 autofocus 控件"
    );
    // 焦点被陷阱限制在浮层内：连续 Tab 不会落到背景侧栏。
    for _ in 0..24 {
        runtime.key(rune::KeyEvent {
            key: rune::Key::Tab,
            mods: rune::Mods::default(),
        });
        runtime.frame(0.0);
        let focus = runtime
            .presented_focus_key()
            .expect("模态打开期间焦点不应丢失");
        assert!(
            !matches!(
                focus,
                "nav-settings" | "nav-about" | "nav-extensions" | "sidebar-search"
            ),
            "焦点逃出模态落到背景控件: {focus}"
        );
    }
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|app, _| assert!(app.overlay.is_none(), "Escape 应关闭浮层"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sidebar_search_commits_ime_composition() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-sidebar-ime-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    let (x, y) = runtime.find("input").expect("sidebar search input");
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(0.0);
    assert_eq!(runtime.presented_focus_key(), Some("input"));

    runtime.ime(rune::Ime::Preedit("nihao".into(), Some((5, 5)), Vec::new()));
    runtime.frame(0.0);
    runtime.update(|app, _| {
        assert!(
            app.sidebar_query.text.is_empty(),
            "未上屏的组合文本不应写入查询值: {}",
            app.sidebar_query.text
        );
    });

    runtime.ime(rune::Ime::Commit("你好".into()));
    runtime.frame(0.0);
    runtime.update(|app, _| {
        assert_eq!(app.sidebar_query.text, "你好");
    });
    assert_eq!(runtime.presented_focus_key(), Some("input"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn app_view_tracks_system_contrast_and_increased_contrast() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-contrast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    let contrast = rune::SystemContrast {
        window: rune::theme::hex("#000000").expect("black"),
        text: rune::theme::hex("#FFFFFF").expect("white"),
        highlight: rune::theme::hex("#FFFF00").expect("yellow"),
        highlight_text: rune::theme::hex("#000000").expect("black"),
        disabled: rune::theme::hex("#C0C0C0").expect("gray"),
        button: rune::theme::hex("#101010").expect("button"),
        button_text: rune::theme::hex("#FFFFFF").expect("button text"),
        link: rune::theme::hex("#00FFFF").expect("cyan"),
    };

    runtime.set_system_increased_contrast(true);
    runtime.set_system_contrast(Some(contrast));
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let cache = app.theme_cache.borrow();
        let cache = cache.as_ref().expect("theme cache");
        assert!(cache.increased_contrast);
        assert_eq!(cache.contrast, Some(contrast));
        assert!(!cache.theme.light);
        assert_eq!(cache.theme.background.hex(), "#000000ff");
        assert_eq!(cache.theme.foreground.hex(), "#ffffffff");
        assert_eq!(cache.theme.primary.hex(), "#ffff00ff");
        assert!(cache.kit.is_increased_contrast());
        assert_eq!(cache.kit.forced, Some(contrast.highlight));
        assert_eq!(cache.kit.c.border_base.hex(), "#ffffffff");
    });

    runtime.set_system_increased_contrast(false);
    runtime.set_system_contrast(None);
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let cache = app.theme_cache.borrow();
        let cache = cache.as_ref().expect("theme cache");
        assert!(!cache.increased_contrast);
        assert!(cache.contrast.is_none());
        assert!(!cache.kit.is_increased_contrast());
        assert!(cache.kit.forced.is_none());
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn update_modal_is_modal_and_restores_focus_on_escape() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-update-modal-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|_, tx| tx.focus("nav-settings", true));
    runtime.frame(0.0);
    assert_eq!(runtime.presented_focus_key(), Some("nav-settings"));

    runtime.update(|app, _| {
        app.update = crate::update::UpdateStatus::Available(crate::update::UpdateInfo {
            version: "9.9.9".to_string(),
            notes: None,
            published: None,
            url: None,
            signature: None,
        });
        app.update_modal = true;
    });
    runtime.frame(0.0);
    assert_eq!(
        runtime.presented_focus_key(),
        Some("update-close"),
        "更新模态应聚焦 autofocus 控件"
    );
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|app, _| assert!(!app.update_modal, "Escape 应关闭更新模态"));
    assert_eq!(
        runtime.presented_focus_key(),
        Some("nav-settings"),
        "模态关闭后焦点应归还触发控件"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sidebar_search_escape_clears_and_down_focuses_first_hit() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-sidebar-keys-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    let (x, y) = runtime.find("input").expect("sidebar search input");
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(0.0);
    assert_eq!(
        runtime.presented_focus_key(),
        Some("input"),
        "点击侧栏搜索框后应聚焦输入框"
    );
    runtime.paste("base64");
    runtime.frame(0.0);
    assert_eq!(
        runtime.presented_focus_key(),
        Some("input"),
        "更新查询后输入框应保持焦点"
    );
    assert!(runtime.find("base64_codec").is_some(), "搜索命中行应渲染");
    runtime.key(rune::KeyEvent {
        key: rune::Key::Down,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(
        runtime.presented_focus_key(),
        Some("base64_codec"),
        "Down 应把焦点交给首个模糊命中工具行"
    );
    runtime.update(|_, tx| tx.focus("input", true));
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|app, _| assert!(app.sidebar_query.text.is_empty(), "Esc 应清空搜索"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn history_list_supports_home_end_page_keys() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-history-keys-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(app::QraftApp::open_history_page);
    runtime.update(|app, _| {
        app.history_rows = (0..15_u64)
            .map(|index| crate::prefs::HistoryRow {
                tool_id: "base64_codec".to_string(),
                input_summary: format!("in-{index}"),
                output_summary: "out".to_string(),
                timestamp: 1_700_000_000_000 + index,
                duration_ms: index,
            })
            .collect();
        app.history_selected = 0;
    });
    runtime.update(|_, tx| tx.focus("history-row-1700000000000", true));
    runtime.frame(0.0);
    runtime.update(|app, _| {
        assert_eq!(app.history_rows.len(), 15);
        assert_eq!(app.history_selected, 0);
    });
    assert_eq!(
        runtime.presented_focus_key(),
        Some("history-row-1700000000000"),
        "进入历史页应聚焦选中行"
    );
    let press = |runtime: &mut Runtime<app::QraftApp>, key: rune::Key| {
        runtime.key(rune::KeyEvent {
            key,
            mods: rune::Mods::default(),
        });
        runtime.frame(0.0);
    };
    press(&mut runtime, rune::Key::End);
    runtime.update(|app, _| assert_eq!(app.history_selected, 14));
    assert_eq!(
        runtime.presented_focus_key(),
        Some("history-row-1700000000014")
    );
    press(&mut runtime, rune::Key::Home);
    runtime.update(|app, _| assert_eq!(app.history_selected, 0));
    press(&mut runtime, rune::Key::PageDown);
    runtime.update(|app, _| assert_eq!(app.history_selected, 10));
    assert_eq!(
        runtime.presented_focus_key(),
        Some("history-row-1700000000010")
    );
    press(&mut runtime, rune::Key::PageUp);
    runtime.update(|app, _| assert_eq!(app.history_selected, 0));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn palette_shortcut_opens_modal_focuses_input_and_escape_closes() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-palette-modal-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Command('p'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    runtime.update(|app, _| assert_eq!(app.overlay, Some(app::Overlay::Palette)));
    assert_eq!(
        runtime.presented_focus_key(),
        Some("input"),
        "命令面板打开后应聚焦搜索输入框"
    );
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|app, _| assert!(app.overlay.is_none(), "Esc 应关闭命令面板"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn welcome_tool_grid_lays_out_two_columns_on_desktop() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-welcome-grid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);

    let cards: Vec<_> = runtime
        .elements()
        .into_iter()
        .filter(|el| {
            el.key
                .as_deref()
                .is_some_and(|key| key.starts_with("tool-card-"))
        })
        .collect();
    assert!(cards.len() >= 4, "欢迎页应渲染工具行");
    let first_row_y = cards[0].rect[1];
    let first_row: Vec<_> = cards
        .iter()
        .filter(|el| (el.rect[1] - first_row_y).abs() < 1.0)
        .collect();
    assert_eq!(
        first_row.len(),
        2,
        "欢迎页工具行应按 2 列排布: {:?}",
        first_row
            .iter()
            .map(|el| (el.key.clone(), el.rect))
            .collect::<Vec<_>>()
    );
    for card in &first_row {
        assert!(card.rect[2] < 520.0, "工具行不应横跨整行: {:?}", card.rect);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_tools_render_single_scroll_two_column_grid() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-tools-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_overlay(app::Overlay::Settings);
        state.settings_section = app::SettingsSection::Tools;
    });
    runtime.frame(0.0);

    let elements = runtime.elements();
    for key in [
        "settings-favorites",
        "settings-favorites-empty",
        "settings-recents",
        "settings-import",
        "settings-export-prefs",
        "settings-editor",
        "settings-all-tools",
    ] {
        assert!(
            elements.iter().any(|el| el.key.as_deref() == Some(key)),
            "settings tools missing {key}"
        );
    }
    let tools: Vec<_> = elements
        .iter()
        .filter(|el| {
            el.key
                .as_deref()
                .is_some_and(|key| key.starts_with("settings-tool-"))
        })
        .collect();
    assert_eq!(tools.len(), catalog::TOOL_COUNT, "all tools must render");
    let has_two_columns = tools.iter().any(|left| {
        tools.iter().any(|right| {
            left.key != right.key
                && (left.rect[1] - right.rect[1]).abs() < 1.0
                && (left.rect[0] - right.rect[0]).abs() > 40.0
        })
    });
    assert!(has_two_columns, "all tools should flow in two columns");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn extensions_page_renders_fixed_header_and_cards() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-extensions-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| state.open_page(app::Page::Extensions));
    runtime.frame(0.0);
    for key in [
        "extensions-page",
        "extensions-header",
        "extensions-scroll",
        "extensions-builtin",
        "extensions-third-party",
    ] {
        assert!(runtime.find(key).is_some(), "extensions page missing {key}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_theme_renders_palette_grid_and_custom_accent_panel() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-theme-grid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| state.open_overlay(app::Overlay::Settings));
    runtime.frame(0.0);

    let elements = runtime.elements();
    for key in [
        "settings-theme",
        "palette-system",
        "palette-obsidian",
        "palette-deep-sea",
        "palette-twilight",
        "palette-emerald-night",
        "palette-daylight",
        "palette-custom",
    ] {
        assert!(runtime.find(key).is_some(), "设置页缺少主题元素 {key}");
    }
    assert!(
        elements
            .iter()
            .all(|el| el.key.as_deref() != Some("custom-accent-panel")),
        "非 Custom 主题不应显示强调色面板"
    );

    runtime.update(|state, _| {
        state.set_palette(crate::theme::PaletteId::Custom);
        state.accent_input = rune::TextEdit::new("#10B981");
    });
    runtime.frame(0.0);
    assert!(runtime.find("custom-accent-panel").is_some());
    assert!(runtime.find("custom-accent-input").is_some());
    for index in 0..12 {
        assert!(
            runtime.find(&format!("accent-preset-{index}")).is_some(),
            "缺少预设强调色 {index}"
        );
    }

    runtime.update(|state, _| {
        assert!(state.set_custom_accent("#10b981"));
        assert!(!state.set_custom_accent("not-a-color"));
        assert_eq!(state.prefs.custom_accent, "#10b981");
        assert_eq!(
            state.custom_accent.map(rune::Color::hex),
            Some("#10b981ff".to_string())
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn settings_font_section_exposes_system_fonts_scale_and_weight() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-font-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_overlay(app::Overlay::Settings);
        state.settings_section = app::SettingsSection::Font;
    });
    runtime.frame(0.0);
    for prefix in ["font-ui", "font-code"] {
        assert!(
            runtime
                .elements()
                .iter()
                .any(|el| el.key.as_deref().is_some_and(|key| key.starts_with(prefix))),
            "字体设置缺少 {prefix} 选择器"
        );
    }
    for key in ["font-scale-control", "font-weight-control"] {
        assert!(runtime.find(key).is_some(), "字体设置缺少 {key}");
    }

    runtime.update(|state, _| {
        state.set_font_scale("large");
        state.set_font_weight("semibold");
        assert_eq!(state.prefs.font_scale, "large");
        assert_eq!(state.prefs.font_weight, "semibold");
        assert!((state.font_scale() - 1.125).abs() < f32::EPSILON);
    });

    runtime.update(|state, _| {
        state.set_font_scale("huge");
        state.set_font_weight("black");
        assert_eq!(state.prefs.font_scale, "large", "非法字号档位应被忽略");
        assert_eq!(state.prefs.font_weight, "semibold", "非法字重档位应被忽略");
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn feature_search_field_hits_carry_tool_and_settings_anchors() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-search-fields-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    let tool_hits = crate::ui::search::collect_hits(&app, "深展平", true);
    assert!(tool_hits.iter().any(|hit| matches!(
        hit.action,
        crate::ui::search::HitAction::ToolField("json_array_table", "deep_flatten")
    )));
    let setting_hits = crate::ui::search::collect_hits(&app, "字号", true);
    assert!(setting_hits.iter().any(|hit| matches!(
        hit.action,
        crate::ui::search::HitAction::SettingsField(
            app::SettingsSection::Font,
            "font-scale-control"
        )
    )));

    crate::ui::search::run_hit(
        &mut app,
        crate::ui::search::HitAction::ToolField("json_array_table", "deep_flatten"),
    );
    assert_eq!(app.current_tool, Some("json_array_table"));
    crate::ui::search::run_hit(
        &mut app,
        crate::ui::search::HitAction::SettingsField(
            app::SettingsSection::Font,
            "font-scale-control",
        ),
    );
    assert_eq!(app.settings_section, app::SettingsSection::Font);
    assert_eq!(app.overlay, Some(app::Overlay::Settings));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn office_ctrl_tab_cycles_document_tabs() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-office-tabs-keys-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_tool("office_editor");
        let sheet = crate::logic::office::OfficeDoc::Sheet(crate::logic::office::Workbook {
            sheets: vec![crate::logic::office::SheetData {
                name: "Data".to_string(),
                rows: vec![vec!["a".to_string()]],
                total_rows: 1,
                total_cols: 1,
                truncated: false,
            }],
            truncated: false,
        });
        let tab = |title: &str, path: &str| crate::tools::documents::OfficeTab {
            title: title.to_string(),
            path: Some(std::path::PathBuf::from(path)),
            bytes: vec![1],
            ext: "xlsx".to_string(),
            doc: sheet.clone(),
            layout: None,
            sheet_index: 0,
            slide_index: 0,
            edit_sheets: std::collections::BTreeMap::new(),
            office_edit_mode: false,
            input: String::new(),
            error: None,
            status: None,
        };
        let state = state.tool_state("office_editor");
        state.office_tabs = vec![tab("a.xlsx", "a.xlsx"), tab("b.xlsx", "b.xlsx")];
        state.active_office_tab = 0;
        state.document = Some(crate::tools::documents::LoadedDocument::Office(sheet));
        state.file = Some(std::path::PathBuf::from("a.xlsx"));
        state.office_bytes = vec![1];
        state.document_ext = "xlsx".to_string();
    });
    runtime.frame(0.0);

    let ctrl_tab = |shift: bool| rune::KeyEvent {
        key: rune::Key::Tab,
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            shift,
            ..rune::Mods::default()
        },
    };
    runtime.key(ctrl_tab(false));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(state.tool_state("office_editor").active_office_tab, 1);
    });
    runtime.key(ctrl_tab(true));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(state.tool_state("office_editor").active_office_tab, 0);
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_workspace_tabs_outline_and_modes_render() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-markdown-workspace-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);
    assert!(
        runtime.find("markdown-tabs").is_some(),
        "missing Markdown tabs"
    );
    assert!(
        runtime.find("markdown-outline").is_some(),
        "missing Markdown outline"
    );
    assert!(
        runtime.find("markdown-source-pane").is_some(),
        "missing Markdown source pane"
    );
    assert!(
        runtime.find("markdown-preview-pane").is_some(),
        "missing Markdown preview pane"
    );
    assert!(
        runtime.find("markdown-status").is_some(),
        "missing Markdown status bar"
    );
    assert!(
        runtime.find("md-copy-rich").is_some(),
        "missing rich copy action"
    );

    runtime.update(|state, _| {
        crate::tools::documents::new_markdown(state);
        crate::tools::documents::set_markdown_view_mode(
            state,
            crate::tools::documents::MarkdownViewMode::Preview,
        );
        crate::tools::documents::set_markdown_theme(
            state,
            crate::tools::documents::MarkdownTheme::Github,
        );
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let state = state.tool_state("markdown_editor");
        assert_eq!(state.markdown_tabs.len(), 2);
        assert_eq!(
            state.markdown_view_mode,
            crate::tools::documents::MarkdownViewMode::Preview
        );
        assert_eq!(
            state.markdown_theme,
            crate::tools::documents::MarkdownTheme::Github
        );
    });
    assert!(
        runtime.find("markdown-source-pane").is_none(),
        "preview-only mode must hide source pane"
    );
    assert!(runtime.find("markdown-preview-pane").is_some());

    runtime.update(|state, _| crate::tools::documents::toggle_markdown_outline(state));
    runtime.frame(0.0);
    assert!(
        runtime.find("markdown-outline").is_none(),
        "outline toggle must hide outline pane"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_find_shortcut_opens_bar_and_escape_closes() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-markdown-find-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let fs = state.tool_state("markdown_editor");
        fs.input = rune::TextEdit::new("# Find\nalpha beta alpha\n");
        fs.saved_text = fs.input.text.clone();
        crate::tools::documents::set_markdown_view_mode(
            state,
            crate::tools::documents::MarkdownViewMode::Preview,
        );
    });
    runtime.frame(0.0);

    runtime.key(rune::KeyEvent {
        key: rune::Key::Command('f'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("markdown-find-bar").is_some(),
        "Ctrl+F should open the Markdown find bar"
    );
    assert!(
        runtime.find("markdown-preview-pane").is_some(),
        "opening find from preview should keep the preview pane visible"
    );
    assert!(
        runtime.find("markdown-source-pane").is_none(),
        "preview find should not force a split view"
    );
    runtime.update(|state, _| {
        let find = &mut state.tool_state("markdown_editor").markdown_find;
        find.query = rune::TextEdit::new("alpha");
        find.show_replace = true;
        find.replace = rune::TextEdit::new("X");
    });
    runtime.frame(0.0);
    assert!(runtime.find("markdown-find-status").is_some());
    assert!(runtime.find("markdown-replace-all").is_some());
    runtime.update(|state, _| {
        assert_eq!(
            crate::tools::documents::markdown_replace_all(state),
            2,
            "replace all should update both matches"
        );
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(
            state.tool_state("markdown_editor").input.text,
            "# Find\nX beta X\n"
        );
    });

    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert!(
            !state.tool_state("markdown_editor").markdown_find.open,
            "Escape should close the find bar"
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_external_and_conflict_banners_render_actions() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-markdown-banners-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (800.0, 600.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let tab_id = state.tool_state("markdown_editor").markdown_tabs[0].id;
        state
            .tool_state("markdown_editor")
            .markdown_external
            .insert(tab_id);
    });
    runtime.frame(0.0);
    assert!(runtime.find("markdown-external-banner").is_some());
    assert!(runtime.find("markdown-external-reload").is_some());
    assert!(runtime.find("markdown-external-keep").is_some());
    let banner = runtime
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("markdown-external-banner"))
        .expect("external banner geometry");
    assert!(
        banner.rect[0] + banner.rect[2] <= 800.5 && banner.rect[1] + banner.rect[3] <= 600.5,
        "external banner must stay inside 800x600: {:?}",
        banner.rect
    );

    runtime.update(|state, _| {
        let tab_id = state.tool_state("markdown_editor").markdown_tabs[0].id;
        let editor = state.tool_state("markdown_editor");
        editor.markdown_external.clear();
        editor.markdown_conflict = Some(tab_id);
    });
    runtime.frame(0.0);
    assert!(runtime.find("markdown-conflict-banner").is_some());
    assert!(runtime.find("markdown-conflict-overwrite").is_some());
    assert!(runtime.find("markdown-conflict-reload").is_some());
    assert!(runtime.find("markdown-conflict-cancel").is_some());
    assert!(runtime.find("markdown-external-banner").is_none());
    let banner = runtime
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("markdown-conflict-banner"))
        .expect("conflict banner geometry");
    assert!(
        banner.rect[0] + banner.rect[2] <= 800.5 && banner.rect[1] + banner.rect[3] <= 600.5,
        "conflict banner must stay inside 800x600: {:?}",
        banner.rect
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_completion_bar_accepts_candidates_with_keyboard() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-editor-completion-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.update(|state, _| {
        state.open_tool("text_editor");
        let editor = state.tool_state("text_editor");
        let text = "let alphabet = 1;\nlet alpha = 2;\nal";
        editor.input = rune::TextEdit::new(text);
        editor.input.set_selection(text.len(), text.len());
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-complete").is_some());

    runtime.key(rune::KeyEvent {
        key: rune::Key::Command(' '),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-completion-bar").is_some());
    assert!(runtime.find("editor-completion-0").is_some());
    assert!(runtime.find("editor-completion-1").is_some());
    assert!(runtime.find("editor-completion-close").is_some());

    runtime.key(rune::KeyEvent {
        key: rune::Key::Down,
        mods: rune::Mods::default(),
    });
    runtime.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert!(
            state
                .tool_state("text_editor")
                .input
                .text
                .ends_with("\nalphabet")
        );
        assert!(!state.editor.completion.open);
    });
    assert!(runtime.find("editor-completion-bar").is_none());

    // 再次触发后 Esc 关闭但不改动正文。
    runtime.update(|state, _| {
        let editor = state.tool_state("text_editor");
        let text = "let alphabet = 1;\nlet alpha = 2;\nal";
        editor.input = rune::TextEdit::new(text);
        editor.input.set_selection(text.len(), text.len());
    });
    runtime.key(rune::KeyEvent {
        key: rune::Key::Command(' '),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-completion-bar").is_some());
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert!(!state.editor.completion.open);
        assert!(state.tool_state("text_editor").input.text.ends_with("\nal"));
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_language_service_definition_and_semantic_completion() {
    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-editor-language-service-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    let source = "fn helper() -> i32 { 1 }\nfn main() {\n    helper()\n}\n";
    let call_offset = source.rfind("helper").expect("call site") + 2;
    runtime.update(move |state, _| {
        state.open_tool("text_editor");
        let active = state.editor.active;
        if let Some(tab) = state.editor.tabs.get_mut(active) {
            tab.language = Some("rust".to_string());
        }
        let editor = state.tool_state("text_editor");
        editor.input = rune::TextEdit::new(source);
        editor.input.set_selection(call_offset, call_offset);
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-diagnostics-badge").is_some());
    assert!(runtime.find("editor-definition").is_some());

    runtime.key(rune::KeyEvent {
        key: rune::Key::Function(12),
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let input = &state.tool_state("text_editor").input;
        assert_eq!(
            (input.anchor, input.focus),
            (3, 9),
            "F12 应选中 helper 定义名（helper 位于 3..9）"
        );
    });

    // 语义补全：符号 format_json 优先于按长度排序的词法候选 formatter。
    let text = "fn format_json() {}\nlet formatter = 1;\nfo";
    runtime.update(|state, _| {
        let editor = state.tool_state("text_editor");
        editor.input = rune::TextEdit::new(text);
        editor.input.set_selection(text.len(), text.len());
    });
    runtime.key(rune::KeyEvent {
        key: rune::Key::Command(' '),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-completion-bar").is_some());
    runtime.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert!(
            state
                .tool_state("text_editor")
                .input
                .text
                .ends_with("\nformat_json"),
            "语言服务符号候选应排在词级候选前"
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_preview_virtualizes_long_documents() {
    use std::fmt::Write as _;

    let dir = std::env::temp_dir().join(format!(
        "qraft-rune-markdown-virtual-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let mut text = String::new();
        for index in 0..80 {
            let _ = writeln!(
                text,
                "## Section {index}\n\nParagraph {index} with body text.\n"
            );
        }
        state.tool_state("markdown_editor").input = rune::TextEdit::new(text);
        crate::tools::documents::set_markdown_view_mode(
            state,
            crate::tools::documents::MarkdownViewMode::Preview,
        );
    });
    runtime.frame(0.0);

    let elements = runtime.elements();
    let vblocks = elements
        .iter()
        .find(|el| !el.exiting && el.key.as_deref() == Some("vblocks"))
        .expect("long markdown preview should mount windowed blocks");
    let prefix = format!("{}/", vblocks.path);
    let mounted: Vec<&str> = elements
        .iter()
        .filter_map(|el| {
            if el.exiting {
                return None;
            }
            let rest = el.path.strip_prefix(&prefix)?;
            (!rest.contains('/')).then_some(rest)
        })
        .collect();
    assert!(!mounted.is_empty(), "first visible blocks should mount");
    assert!(
        mounted.len() < 40,
        "only visible blocks plus overscan should mount: {}",
        mounted.len()
    );
    assert!(
        !mounted.contains(&"b159"),
        "tail block should stay unmounted: {mounted:?}"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_workspace_keyboard_shortcuts() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-markdown-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);

    let command = |key: rune::Key, shift: bool| rune::KeyEvent {
        key,
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            shift,
            ..rune::Mods::default()
        },
    };

    runtime.key(command(rune::Key::Command('n'), false));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let state = state.tool_state("markdown_editor");
        assert_eq!(state.markdown_tabs.len(), 2);
        assert_eq!(state.markdown_active_tab, 1);
    });

    runtime.key(command(rune::Key::Tab, true));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(state.tool_state("markdown_editor").markdown_active_tab, 0);
    });
    runtime.key(command(rune::Key::Tab, false));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(state.tool_state("markdown_editor").markdown_active_tab, 1);
    });

    // 空白干净标签 Ctrl+W 直接关闭。
    runtime.key(command(rune::Key::Command('w'), false));
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let state = state.tool_state("markdown_editor");
        assert_eq!(state.markdown_tabs.len(), 1);
        assert_eq!(state.markdown_active_tab, 0);
    });

    // 示例文档处于未保存脏态：Ctrl+W 弹确认条，Esc 取消。
    runtime.key(command(rune::Key::Command('w'), false));
    runtime.frame(0.0);
    assert!(runtime.find("markdown-close-confirm").is_some());
    runtime.update(|state, _| {
        assert!(
            state
                .tool_state("markdown_editor")
                .markdown_close_confirm
                .is_some()
        );
    });
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert!(
            state
                .tool_state("markdown_editor")
                .markdown_close_confirm
                .is_none()
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn drop_overlay_renders_target_and_clears() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-drop-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_tool("json_formatter");
        state.drag_files_over = true;
        state.drag_drop_target = Some("markdown_editor");
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("drop-overlay").is_some(),
        "drag overlay should render"
    );
    assert!(
        runtime.find("drop-overlay-card").is_some(),
        "drag overlay card should render"
    );
    runtime.update(|state, _| {
        state.drag_files_over = false;
        state.drag_drop_target = None;
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("drop-overlay").is_none(),
        "drag overlay should clear"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn drop_target_routes_current_tool_or_extension() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-drop2-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp::default();
    app.open_tool("base64_codec");
    assert_eq!(
        app.drop_target_tool(Some(std::path::Path::new("note.md"))),
        "base64_codec",
        "current file tool takes precedence"
    );

    app.open_tool("json_formatter");
    assert_eq!(
        app.drop_target_tool(Some(std::path::Path::new("note.md"))),
        "markdown_editor"
    );
    assert_eq!(
        app.drop_target_tool(Some(std::path::Path::new("doc.pdf"))),
        "pdf_editor"
    );
    assert_eq!(
        app.drop_target_tool(Some(std::path::Path::new("mystery.bin"))),
        "text_editor"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn duplicate_and_folder_cards_render_in_headless_view() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-cards-tests-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_tool("duplicate_detector");
        let values = std::collections::BTreeMap::from([("stat_unique", serde_json::json!(true))]);
        let state = state.tool_state("duplicate_detector");
        state.input = rune::TextEdit::new("x\ny\nx\n");
        state.duplicates = Some(crate::tools::run::build_duplicates("x\ny\nx\n", &values));
    });
    runtime.frame(0.0);
    assert!(runtime.find("duplicates-card").is_some());
    assert!(runtime.find("duplicate-row-0").is_some());
    assert!(runtime.find("duplicate-row-1").is_some());

    runtime.update(|state, _| {
        state.open_tool("folder_analyzer");
        let state = state.tool_state("folder_analyzer");
        let mut report = crate::tools::FolderReport {
            mode: "scan".to_string(),
            total_files: 2,
            total_dirs: 1,
            total_bytes: 2048,
            ..crate::tools::FolderReport::default()
        };
        report.by_extension = vec![crate::tools::FolderExtensionStat {
            ext: "txt".to_string(),
            files: 2,
            bytes: 2048,
        }];
        state.folder_report = Some(report);
        state.folder_tab = 0;
    });
    runtime.frame(0.0);
    assert!(runtime.find("folder-report-card").is_some());
    assert!(runtime.find("folder-ext-row-0").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn compare_tabs_and_editor_history_render() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-compare-ui-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.prefs = crate::prefs::Prefs::default();
        state.open_tool("text_compare");
        crate::tools::compare::new_tab(state);
    });
    runtime.frame(0.0);
    assert!(runtime.find("compare-tabs").is_some());
    assert!(runtime.find("compare-tab-0").is_some());
    assert!(runtime.find("compare-tab-1").is_some());

    runtime.update(|state, _| {
        state.open_tool("text_editor");
        state.editor.history = Some(crate::tools::editor::EditorHistoryDialog {
            tab_id: 1,
            path: std::path::PathBuf::from("demo.txt"),
            items: Vec::new(),
            selected: None,
            confirm_clear: false,
        });
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-history-overlay").is_some());
    assert!(runtime.find("history-clear").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn launch_args_forward_relative_file_and_clipboard_tool_gate() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-launch-{}", std::process::id()));
    let _ = std::fs::create_dir_all(dir.join("data"));
    crate::prefs::set_test_data_dir(dir.join("data"));
    std::fs::write(dir.join("note.txt"), "forwarded file").expect("write");

    let mut app = app::QraftApp {
        prefs: crate::prefs::Prefs::default(),
        ..app::QraftApp::default()
    };
    let launch = rune::LaunchArgs::new(
        vec![std::ffi::OsString::from("note.txt")],
        Some(dir.clone()),
    );
    app.open_launch_args(&launch);
    assert_eq!(app.current_tool, Some("text_editor"));
    let state = app.tools.get("text_editor").expect("editor state");
    assert_eq!(state.input.text, "forwarded file");

    app.open_tool("image_converter");
    assert_eq!(app.clipboard_image_tool(), Some("image_converter"));
    app.open_tool("qrcode_tool");
    app.tool_state("qrcode_tool")
        .set_value("mode", serde_json::json!("generate"));
    assert_eq!(
        app.clipboard_image_tool(),
        Some("qrcode_tool"),
        "QR accepts pasted images in either mode and switches to scan"
    );
    app.tool_state("qrcode_tool")
        .set_value("mode", serde_json::json!("scan"));
    assert_eq!(app.clipboard_image_tool(), Some("qrcode_tool"));
    app.open_tool("json_formatter");
    assert_eq!(app.clipboard_image_tool(), None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn search_field_index_per_file_replace_and_pagination_reset() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-search2-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut app = app::QraftApp {
        prefs: crate::prefs::Prefs::default(),
        ..app::QraftApp::default()
    };
    let field_hits = crate::ui::search::collect_hits(&app, "忽略大小写", true);
    assert!(field_hits.iter().any(|hit| {
        hit.label == "忽略大小写"
            && hit
                .description
                .as_deref()
                .is_some_and(|desc| desc.contains("文本比较"))
    }));

    app.open_tool("text_editor");
    app.editor.tabs.clear();
    app.editor.active = 0;
    app.editor.restored = true;
    crate::tools::editor::new_tab(&mut app);
    app.tool_state("text_editor").input = rune::TextEdit::new("alpha alpha");
    crate::tools::editor::new_tab(&mut app);
    app.tool_state("text_editor").input = rune::TextEdit::new("alpha beta");
    let tab0 = app.editor.tabs[0].id;
    let tab1 = app.editor.tabs[1].id;
    app.search_query = rune::TextEdit::new("alpha");
    app.search_feature_mode = false;
    app.search_options.replace = rune::TextEdit::new("Z");
    assert_eq!(crate::ui::search::search_hits(&app).len(), 2);
    assert_eq!(crate::ui::search::replace_in_tab(&mut app, tab0), 2);
    assert_eq!(app.editor.tabs[0].text, "Z Z");
    assert_eq!(app.tool_state("text_editor").input.text, "alpha beta");
    assert_eq!(crate::ui::search::replace_in_tab(&mut app, tab1), 1);
    assert_eq!(app.tool_state("text_editor").input.text, "Z beta");

    app.search_page = 2;
    app.open_overlay(app::Overlay::Search);
    assert_eq!(app.search_page, 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn history_empty_state_offers_browse_action() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-history-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(app::QraftApp::open_history_page);
    runtime.frame(0.0);
    assert!(
        runtime.find("history-empty-browse").is_some(),
        "empty history should offer a browse action"
    );
    runtime.click("history-empty-browse");
    runtime.frame(0.0);
    runtime.update(|state, _| assert_eq!(state.page, app::Page::Welcome));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn history_clear_requires_second_confirmation() {
    let row = crate::prefs::HistoryRow {
        tool_id: "base64_codec".to_string(),
        input_summary: "aGVsbG8=".to_string(),
        output_summary: "hello".to_string(),
        timestamp: 1_700_000_000_000,
        duration_ms: 1,
    };
    let mut app = app::QraftApp {
        history_rows: vec![row],
        ..app::QraftApp::default()
    };
    assert!(!crate::ui::history::confirm_clear_history(&mut app));
    assert_eq!(
        app.history_rows.len(),
        1,
        "first press only arms confirmation"
    );
    assert!(app.history_confirm);

    assert!(crate::ui::history::confirm_clear_history(&mut app));
    assert_eq!(app.history_rows.len(), 0);
    assert!(!app.history_confirm);
}

#[test]
fn history_clear_skips_confirmation_when_disabled_and_respects_limit() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-history-prefs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    crate::prefs::append_history("base64_codec", "a", "b", 1);
    crate::prefs::append_history("base64_codec", "c", "d", 1);
    crate::prefs::append_history("base64_codec", "e", "f", 1);

    let mut app = app::QraftApp {
        prefs: crate::prefs::Prefs {
            history_max: 2,
            confirm_clear_history: false,
            ..crate::prefs::Prefs::default()
        },
        ..app::QraftApp::default()
    };
    app.refresh_history();
    assert_eq!(app.history_rows.len(), 2, "history_max should cap rows");
    assert!(
        crate::ui::history::confirm_clear_history(&mut app),
        "disabled confirmation should clear immediately"
    );
    assert_eq!(app.history_rows.len(), 0);
    assert!(!app.history_confirm);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leaving_history_or_opening_overlay_resets_clear_confirmation() {
    let mut app = app::QraftApp {
        history_confirm: true,
        ..app::QraftApp::default()
    };
    app.open_page(app::Page::Welcome);
    assert!(!app.history_confirm);

    app.history_confirm = true;
    app.open_overlay(app::Overlay::Settings);
    assert!(!app.history_confirm);
}

#[test]
fn clipboard_bar_renders_up_to_three_detection_chips() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-clipboard-bar-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let app = app::QraftApp {
        clipboard_text: "x".to_string(),
        clipboard_detections: vec![
            crate::logic::clipboard_detect::Detection {
                tool_id: "json_formatter",
                reason: "chrome.detect.reason_json",
            },
            crate::logic::clipboard_detect::Detection {
                tool_id: "base64_codec",
                reason: "chrome.detect.reason_base64",
            },
            crate::logic::clipboard_detect::Detection {
                tool_id: "hash_calculator",
                reason: "chrome.detect.reason_hash",
            },
            crate::logic::clipboard_detect::Detection {
                tool_id: "timestamp_converter",
                reason: "chrome.detect.reason_timestamp",
            },
        ],
        ..app::QraftApp::default()
    };
    let mut runtime = Runtime::new(app, app::view, (1200.0, 800.0), Env::new(false, 1.0));
    runtime.frame(0.0);
    assert!(runtime.find("clipboard-bar").is_some());
    assert!(runtime.find("clipboard-chip-json_formatter").is_some());
    assert!(runtime.find("clipboard-chip-base64_codec").is_some());
    assert!(runtime.find("clipboard-chip-hash_calculator").is_some());
    assert!(
        runtime.find("clipboard-chip-timestamp_converter").is_none(),
        "only the first three detections render"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn send_to_text_editor_opens_new_tab_and_reuses_it() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-send-to-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    app.tool_state("text_editor").input = rune::TextEdit::new("keep me");

    app.send_to("text_editor", "from tool".to_string(), 0);
    assert_eq!(app.editor.tabs.len(), 2, "send-to opens a new tab");
    assert_eq!(app.editor.tabs[0].text, "keep me", "existing tab preserved");
    assert_eq!(app.editor.tabs[app.editor.active].name, "来自其他工具");
    assert_eq!(app.editor.tabs[app.editor.active].text, "from tool");
    assert_eq!(app.tool_state("text_editor").input.text, "from tool");

    app.send_to("text_editor", "second".to_string(), 0);
    assert_eq!(app.editor.tabs.len(), 2, "same-title send-to tab is reused");
    assert_eq!(app.tool_state("text_editor").input.text, "second");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn qr_file_input_switches_to_scan_mode() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-qr-scan-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = app::QraftApp::default();
    assert_eq!(app.tool_state("qrcode_tool").str_value("mode"), "scan");
    app.tool_state("qrcode_tool")
        .set_value("mode", serde_json::json!("generate"));
    let path = dir.join("qr.png");
    std::fs::write(&path, b"not-an-image").expect("write fixture");
    app.set_file("qrcode_tool", path);
    assert_eq!(app.tool_state("qrcode_tool").str_value("mode"), "scan");
    assert!(app.tool_state("qrcode_tool").file.is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn page_panic_boundary_falls_back_and_recovers() {
    struct Broken {
        fail: bool,
    }
    let mut runtime = Runtime::new(
        Broken { fail: true },
        |state: &Broken, _cx: &mut rune::Cx<Broken>| {
            rune::col().key("shell").child(rune::panic_boundary(
                app::PAGE_PANIC_KEY,
                state.fail,
                || {
                    assert!(!state.fail, "boom");
                    rune::el().key("page-ok")
                },
                |report| {
                    let theme =
                        crate::theme::Theme::build(crate::theme::PaletteId::Daylight, false, None);
                    app::page_panic_fallback(&theme, crate::i18n::Lang::ZhCn, report)
                },
            ))
        },
        (600.0, 400.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    assert!(runtime.find("shell").is_some(), "shell survives page panic");
    assert!(runtime.find("page-panic-fallback").is_some());
    assert!(runtime.find("page-panic-retry").is_some());

    runtime.update(|state, _| state.fail = false);
    runtime.recover_panic_at(app::PAGE_PANIC_KEY);
    runtime.frame(0.016);
    assert!(runtime.find("page-ok").is_some());
    assert!(runtime.find("page-panic-fallback").is_none());
}

#[test]
fn window_panic_recovery_renders_fallback() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-panic-window-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let spec = rune::AppSpec::new(
        "panic-test",
        (480.0, 320.0),
        app::QraftApp::default,
        |_state: &app::QraftApp, _cx: &mut rune::Cx<app::QraftApp>| -> rune::El {
            panic!("boom");
        },
    );
    let mut runtime = rune::App::new(spec)
        .recover_panics_with(|state, report, cx| {
            app::window_panic_fallback(state, report, cx.system_dark())
        })
        .headless_runtime((480.0, 320.0), Env::new(false, 1.0));
    runtime.frame(0.0);
    assert!(runtime.find("window-panic-fallback").is_some());
    assert!(runtime.find("window-panic-retry").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn about_components_list_rune_deps_without_tauri_frontend() {
    let core: Vec<&str> = crate::ui::about_deps::CORE
        .iter()
        .map(|component| component.name)
        .collect();
    assert_eq!(core, ["rune", "rune-kit", "qraft-core", "qraft-runtime"]);
    let deps: Vec<&str> = crate::ui::about_deps::DEPENDENCIES
        .iter()
        .map(|component| component.name)
        .collect();
    assert!(deps.contains(&"tokio"));
    assert!(deps.contains(&"serde"));
    assert!(!deps.contains(&"react"));
    assert!(!deps.contains(&"tauri"));
    assert!(
        crate::ui::about_deps::DEPENDENCIES
            .iter()
            .all(|component| !component.license.is_empty() && !component.description_en.is_empty())
    );
}

#[test]
fn i18n_lookup_reads_shared_regex_template_labels() {
    assert_eq!(
        crate::i18n::lookup(crate::i18n::Lang::ZhCn, "tools.regex_tester.tpl_url"),
        Some("HTTP/HTTPS 网址")
    );
    assert_eq!(
        crate::i18n::lookup(crate::i18n::Lang::EnUs, "tools.regex_tester.tplcat_web"),
        Some("Web & Email")
    );
    assert_eq!(
        crate::i18n::lookup(crate::i18n::Lang::ZhCn, "missing.key"),
        None
    );
    let categories = crate::logic::regex_data::REGEX_TEMPLATES;
    assert!(categories.len() >= 5);
    for category in categories {
        let category_key = format!("tools.regex_tester.tplcat_{}", category.id);
        assert!(
            crate::i18n::lookup(crate::i18n::Lang::ZhCn, &category_key).is_some(),
            "missing category label {category_key}"
        );
        for template in category.templates {
            let key = format!("tools.regex_tester.tpl_{}", template.tpl_key);
            assert!(
                crate::i18n::lookup(crate::i18n::Lang::ZhCn, &key).is_some(),
                "missing template label {key}"
            );
        }
    }
}

#[test]
fn text_processor_renders_line_ops_and_word_frequency_actions() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-textproc-ui-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = app::QraftApp::default();
    app.open_tool("json_minifier");
    let mut runtime = Runtime::new(app, app::view, (1200.0, 800.0), Env::new(false, 1.0));
    runtime.frame(0.0);
    assert!(runtime.find("textop-词频").is_some());
    assert!(runtime.find("textop-删含字行").is_some());
    assert!(runtime.find("textop-加前缀").is_some());
    assert!(runtime.find("textop-行编号").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_minimap_renders_and_respects_preference() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-minimap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = app::QraftApp::default();
    app.prefs.editor_minimap = true;
    app.open_tool("text_editor");
    app.tool_state("text_editor").input =
        rune::TextEdit::new("fn main() {\n    let a = 1;\n    let b = 2;\n}\n");
    let mut runtime = Runtime::new(app, app::view, (1200.0, 800.0), Env::new(false, 1.0));
    runtime.frame(0.0);
    assert!(runtime.find("editor-minimap").is_some());
    assert!(runtime.find("editor-minimap-bucket-0").is_some());
    runtime.click("editor-minimap-bucket-48");
    runtime.frame(0.0);
    runtime.update(|state, _| {
        let caret = state.tool_state("text_editor").input.focus;
        assert!(caret > 0, "minimap click should move the caret");
    });
    runtime.update(|state, _| state.prefs.editor_minimap = false);
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-minimap").is_none(),
        "preference off hides the minimap"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_goto_bar_and_submit_jump_to_requested_line() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-goto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    app.tool_state("text_editor").input = rune::TextEdit::new("one\ntwo\nthree\nfour\n");
    let mut runtime = Runtime::new(app, app::view, (1200.0, 800.0), Env::new(false, 1.0));
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Command('g'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-goto-bar").is_some());
    assert!(
        runtime.presented_focus_key().is_some(),
        "goto bar input should take focus"
    );
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| assert!(!state.editor.goto.open));
    runtime.update(|state, tx| {
        crate::tools::editor::open_goto(state);
        state.editor.goto.input = rune::TextEdit::new("3");
        tx.focus_when_shown("editor-goto-input", true);
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert!(crate::tools::editor::submit_goto(state));
        let input = &state.tool_state("text_editor").input;
        assert_eq!(input.focus, 8, "line 3 starts at byte 8");
        assert_eq!((input.anchor, input.focus), (8, 8));
        assert!(!state.editor.goto.open);
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-goto-bar").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_find_bar_shows_match_counter() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-find-count-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    app.tool_state("text_editor").input = rune::TextEdit::new("alpha beta\nalpha gamma\n");
    app.tool_state("text_editor").input.focus = 3;
    app.editor.find.query = rune::TextEdit::new("alpha");
    let mut runtime = Runtime::new(app, app::view, (1200.0, 800.0), Env::new(false, 1.0));
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Command('f'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-find-status").is_some());
    assert!(
        runtime.presented_focus_key().is_some(),
        "find input should receive focus after Ctrl+F"
    );
    runtime.update(|state, _| {
        let ranges = crate::tools::editor::matches(state).expect("matches");
        assert_eq!(ranges.len(), 2);
        assert_eq!(
            crate::tools::editor::current_match_index(&ranges, 3),
            Some(0)
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_rich_mode_renders_edits_and_syncs_source() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-md-rich-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let doc = "# Hello\n\n**bold** text\n\n- item\n\n```rust\nfn main() {}\n```\n";
        {
            let state = app.tool_state("markdown_editor");
            state.input = rune::TextEdit::new(doc);
            state.markdown_tabs[0].text = rune::TextEdit::new(doc);
            state.markdown_tabs[0].saved_text = doc.to_string();
        }
        crate::tools::documents::set_markdown_view_mode(
            app,
            crate::tools::documents::MarkdownViewMode::Rich,
        );
        let state = app.tool_state("markdown_editor");
        assert_eq!(
            state.markdown_view_mode,
            crate::tools::documents::MarkdownViewMode::Rich
        );
        assert_eq!(state.markdown_rich_langs, vec!["rust".to_string()]);
    });
    runtime.frame(0.0);
    assert!(runtime.find("markdown-rich-pane").is_some());
    assert!(runtime.find("markdown-rich-editor").is_some());
    runtime.update(|app, _| {
        {
            let state = app.tool_state("markdown_editor");
            if let Some(rich) = state.texts.get_mut("markdown_rich") {
                let start = rich.text.find("text").unwrap_or(0);
                rich.set_selection(start, start + "text".len());
            }
        }
        crate::tools::documents::markdown_rich_toggle_mark(app, rune::Mark::Bold);
    });
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let text = app.tool_state("markdown_editor").input.text.clone();
        assert!(
            text.contains("**text**"),
            "rich edit should sync back: {text}"
        );
        crate::tools::documents::set_markdown_view_mode(
            app,
            crate::tools::documents::MarkdownViewMode::Split,
        );
        let state = app.tool_state("markdown_editor");
        assert_eq!(
            state.markdown_view_mode,
            crate::tools::documents::MarkdownViewMode::Split
        );
        assert!(!state.texts.contains_key("markdown_rich"));
        assert!(state.input.text.contains("**text**"));
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_rich_mode_supports_tables_and_html_blocks() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-md-rich-html-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let doc = "| a | b |\n| - | - |\n| 1 | 2 |\n";
        {
            let state = app.tool_state("markdown_editor");
            state.input = rune::TextEdit::new(doc);
            state.markdown_tabs[0].text = rune::TextEdit::new(doc);
        }
        crate::tools::documents::set_markdown_view_mode(
            app,
            crate::tools::documents::MarkdownViewMode::Rich,
        );
        let state = app.tool_state("markdown_editor");
        assert_eq!(
            state.markdown_view_mode,
            crate::tools::documents::MarkdownViewMode::Rich
        );
        assert!(state.texts.contains_key("markdown_rich"));
        assert!(
            state.input.text.contains("| a | b |"),
            "表格应可进入富文本模式并保持结构: {}",
            state.input.text
        );
    });
    runtime.frame(0.0);
    assert!(runtime.find("markdown-rich-pane").is_some());
    runtime.update(|app, _| {
        let doc = "<div>raw</div>\n";
        crate::tools::documents::set_markdown_view_mode(
            app,
            crate::tools::documents::MarkdownViewMode::Split,
        );
        {
            let state = app.tool_state("markdown_editor");
            state.input = rune::TextEdit::new(doc);
            state.markdown_tabs[0].text = rune::TextEdit::new(doc);
        }
        crate::tools::documents::set_markdown_view_mode(
            app,
            crate::tools::documents::MarkdownViewMode::Rich,
        );
        let state = app.tool_state("markdown_editor");
        assert_eq!(
            state.markdown_view_mode,
            crate::tools::documents::MarkdownViewMode::Rich
        );
        assert!(state.texts.contains_key("markdown_rich"));
        assert!(
            state
                .texts
                .get("markdown_rich")
                .is_some_and(|rich| rich.text.contains("<div>raw</div>")),
            "HTML 块应作为可编辑块保留在富文本模型中"
        );
        assert!(
            state.input.text.contains("<div>raw</div>"),
            "HTML 块应原样回写 Markdown 源码: {}",
            state.input.text
        );
        assert!(state.error.is_none());
    });
    runtime.frame(0.0);
    assert!(runtime.find("markdown-rich-pane").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn markdown_preview_front_matter_alerts_and_task_toggle() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-md-task-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.update(|state, _| state.open_tool("markdown_editor"));
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let doc = "---\ntitle: Demo\n---\n\n# Head\n\n> [!NOTE]\n> note body\n\n- [ ] task one\n";
        {
            let state = app.tool_state("markdown_editor");
            state.input = rune::TextEdit::new(doc);
            state.markdown_tabs[0].text = rune::TextEdit::new(doc);
            state.markdown_tabs[0].saved_text = doc.to_string();
        }
        crate::tools::documents::set_markdown_view_mode(
            app,
            crate::tools::documents::MarkdownViewMode::Preview,
        );
    });
    runtime.frame(0.0);
    assert!(runtime.find("markdown-front-matter").is_some());
    runtime.update(|app, _| {
        let lang = app.lang;
        let source = app.tool_state("markdown_editor").input.text.clone();
        let (_, preview) = crate::logic::markdown_ext::preview_markdown(&source, lang);
        let offsets = crate::logic::markdown_ext::task_marker_offsets(&preview);
        assert_eq!(offsets.len(), 1);
        crate::tools::documents::toggle_markdown_task(app, offsets[0], true);
    });
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let text = &app.tool_state("markdown_editor").input.text;
        assert!(text.contains("- [x] task one"), "{text}");
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn pdf_search_zoom_and_office_views_render() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-doc-views-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|app, _| {
        app.open_tool("pdf_editor");
        let doc = crate::logic::pdf::PdfDoc {
            page_count: 2,
            info: crate::logic::pdf::PdfInfo::default(),
            pages: vec![Ok("alpha beta".to_string()), Ok("gamma alpha".to_string())],
            page_sizes: vec![(595.0, 842.0); 2],
        };
        let state = app.tool_state("pdf_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Pdf(doc));
        state.document_ext = "pdf".to_string();
        state.page_index = 0;
        state.pdf_zoom = 1.0;
        state.pdf_find = rune::TextEdit::new("alpha");
    });
    runtime.frame(0.0);
    assert!(runtime.find("pdf-search-input").is_some());
    assert!(runtime.find("pdf-search-hit-0").is_some());
    assert!(runtime.find("pdf-search-hit-1").is_some());
    runtime.click("pdf-search-hit-1");
    runtime.frame(0.0);
    runtime.update(|app, _| {
        assert_eq!(app.tool_state("pdf_editor").page_index, 1);
    });
    runtime.click("pdf-zoom-in");
    runtime.frame(0.0);
    runtime.update(|app, _| {
        assert!((app.tool_state("pdf_editor").pdf_zoom - 1.25).abs() < 0.01);
    });

    runtime.update(|app, _| {
        use crate::logic::office::{OfficeDoc, WordBlock, WordDoc};
        app.open_tool("office_editor");
        let doc = OfficeDoc::Word(WordDoc {
            blocks: vec![
                WordBlock::Heading {
                    level: 1,
                    text: "Outline Title".to_string(),
                },
                WordBlock::Paragraph("Body paragraph".to_string()),
            ],
            truncated: false,
        });
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "docx".to_string();
        state.office_bytes = vec![1];
    });
    runtime.frame(0.0);
    assert!(runtime.find("office-word-outline").is_some());
    assert!(runtime.find("office-word-block-0").is_some());

    runtime.update(|app, _| {
        use crate::logic::office::{OfficeDoc, Slide, SlideImage, SlidesDoc};
        let doc = OfficeDoc::Slides(SlidesDoc {
            slides: vec![
                Slide {
                    title: "First".to_string(),
                    lines: vec!["one".to_string()],
                    images: vec![SlideImage {
                        bytes: vec![1, 2, 3],
                        alt: "diagram".to_string(),
                    }],
                },
                Slide {
                    title: "Second".to_string(),
                    lines: vec!["two".to_string()],
                    images: Vec::new(),
                },
            ],
            truncated: false,
        });
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "pptx".to_string();
        state.slide_index = 0;
    });
    runtime.frame(0.0);
    assert!(runtime.find("office-slide-canvas").is_some());
    assert!(
        runtime.find("office-slide-image-0").is_some(),
        "幻灯片嵌入图片应在画布中渲染"
    );
    let slide_a11y = runtime.accessibility_json().to_string();
    assert!(
        slide_a11y.contains("\"role\":\"image\"") && slide_a11y.contains("diagram"),
        "幻灯片图片应暴露 image 角色与 alt: {slide_a11y}"
    );
    runtime.click("office-slide-next");
    runtime.frame(0.0);
    runtime.update(|app, _| {
        assert_eq!(app.tool_state("office_editor").slide_index, 1);
    });

    runtime.update(|app, _| {
        use crate::logic::office::{OfficeDoc, SheetData, Workbook};
        let doc = OfficeDoc::Sheet(Workbook {
            sheets: vec![SheetData {
                name: "Data".to_string(),
                rows: vec![
                    vec!["A".to_string(), "B".to_string()],
                    vec!["1".to_string(), "2".to_string()],
                ],
                total_rows: 2,
                total_cols: 2,
                truncated: false,
            }],
            truncated: false,
        });
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "xlsx".to_string();
    });
    runtime.frame(0.0);
    assert!(runtime.find("office-sheet-header").is_some());
    assert!(runtime.find("office-row-number-0").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn office_word_layout_and_sheet_merge_render() {
    use crate::logic::office::{OfficeDoc, SheetData, WordBlock, WordDoc, Workbook};
    use crate::logic::office_layout::{
        Alignment, LayoutBlock, LayoutCell, LayoutParagraph, MergeRange, OfficeLayout, Run,
        RunStyle, SheetLayout, WordLayout,
    };
    let dir = std::env::temp_dir().join(format!("qraft-rune-office-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let run = |text: &str, style: RunStyle| Run {
        text: text.to_string(),
        style,
        image: None,
        image_width_pt: None,
        image_height_pt: None,
    };
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|app, _| {
        app.open_tool("office_editor");
        let doc = OfficeDoc::Word(WordDoc {
            blocks: vec![
                WordBlock::Heading {
                    level: 1,
                    text: "标题".to_string(),
                },
                WordBlock::Paragraph("正文".to_string()),
            ],
            truncated: false,
        });
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "docx".to_string();
        state.office_layout = Some(OfficeLayout {
            word: Some(WordLayout {
                blocks: vec![
                    LayoutBlock::Paragraph(LayoutParagraph {
                        level: 1,
                        align: Alignment::Center,
                        runs: vec![run(
                            "标题",
                            RunStyle {
                                bold: true,
                                size_half_points: Some(32),
                                color: Some("#1F4E79".to_string()),
                                ..RunStyle::default()
                            },
                        )],
                        ..LayoutParagraph::default()
                    }),
                    LayoutBlock::Table {
                        rows: vec![vec![LayoutCell {
                            span: 2,
                            v_merge: crate::logic::office_layout::VMerge::None,
                            shading: Some("#DDEBF7".to_string()),
                            paragraphs: vec![LayoutParagraph {
                                runs: vec![run("合并表头", RunStyle::default())],
                                ..LayoutParagraph::default()
                            }],
                        }]],
                        col_widths: vec![2400, 1200],
                    },
                ],
                images: std::collections::BTreeMap::new(),
                truncated: false,
            }),
            sheets: Vec::new(),
        });
    });
    runtime.frame(0.0);
    assert!(runtime.find("office-word-page").is_some());
    assert!(runtime.find("office-word-block-0").is_some());
    assert!(runtime.find("office-word-block-1").is_some());
    let a11y = runtime.accessibility_json().to_string();
    assert!(
        a11y.contains("\"role\":\"document\""),
        "Word 版式页应暴露 document 角色: {a11y}"
    );
    assert!(
        a11y.contains("\"role\":\"heading\"") && a11y.contains("标题"),
        "Word 标题段应暴露 heading 角色与文本: {a11y}"
    );

    runtime.update(|app, _| {
        let doc = OfficeDoc::Sheet(Workbook {
            sheets: vec![SheetData {
                name: "Data".to_string(),
                rows: vec![
                    vec!["A".to_string(), "B".to_string(), "C".to_string()],
                    vec!["1".to_string(), "2".to_string(), "3".to_string()],
                    vec!["x".to_string(), "y".to_string(), "z".to_string()],
                ],
                total_rows: 3,
                total_cols: 3,
                truncated: false,
            }],
            truncated: false,
        });
        let state = app.tool_state("office_editor");
        state.document = Some(crate::tools::documents::LoadedDocument::Office(doc));
        state.document_ext = "xlsx".to_string();
        state.office_layout = Some(OfficeLayout {
            word: None,
            sheets: vec![SheetLayout {
                col_widths: vec![12.0, 10.0, 8.0],
                merges: vec![
                    MergeRange {
                        row: 0,
                        col: 0,
                        row_span: 2,
                        col_span: 1,
                    },
                    MergeRange {
                        row: 2,
                        col: 0,
                        row_span: 1,
                        col_span: 2,
                    },
                ],
                formatted_cells: std::collections::BTreeMap::new(),
            }],
        });
    });
    runtime.frame(0.0);
    assert!(runtime.find("office-sheet-header").is_some());
    let merged_cell = runtime
        .elements()
        .into_iter()
        .find(|el| el.key.as_deref() == Some("office-cell-0-0"))
        .expect("行跨合并起始单元格");
    assert!(
        (merged_cell.rect[3] - 48.0).abs() < 0.5,
        "行跨合并起始格应按 row_span×24 整块绘制: {:?}",
        merged_cell.rect
    );
    assert!(
        runtime.find("office-cell-spacer-1-0").is_some(),
        "行跨合并覆盖格应渲染同宽占位"
    );
    assert!(runtime.find("office-cell-2-0").is_some());
    assert!(
        runtime.find("office-cell-2-1").is_none(),
        "同行跨列合并覆盖格不应重复渲染"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// N4 工具长尾 UI：JSON 树路径复制/展开折叠、精度告警、比较块复制、文本统计 7 项复制。
#[test]
fn tool_long_tail_actions_render_and_operate() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-n4-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.open_tool("json_formatter");
        let json = state.tool_state("json_formatter");
        json.set_value("view", serde_json::json!("tree"));
        json.output_text = "{\"a\":{\"b\":1},\"c\":[1,2]}".to_string();
        json.output = rune::TextEdit::new(json.output_text.clone());
    });
    runtime.frame(0.0);
    assert!(runtime.find("json-copy-$").is_some());
    assert!(runtime.find("json-copy-$.a").is_some());
    assert!(runtime.find("json-node-3").is_none());
    runtime.click("action-展开全部");
    runtime.frame(0.0);
    assert!(runtime.find("json-node-3").is_some());
    runtime.click("action-折叠全部");
    runtime.frame(0.0);
    assert!(runtime.find("json-node-3").is_none());

    runtime.update(|state, _| {
        let json = state.tool_state("json_formatter");
        json.set_value("view", serde_json::json!("text"));
        json.input = rune::TextEdit::new("{\"id\":9007199254740993}");
        json.output_text = "{\n  \"id\": 9007199254740992\n}".to_string();
        json.output = rune::TextEdit::new(json.output_text.clone());
    });
    runtime.frame(0.0);
    assert!(runtime.find("json-precision-warning").is_some());

    runtime.update(|state, _| {
        state.open_tool("json_minifier");
        let text = state.tool_state("json_minifier");
        text.input = rune::TextEdit::new("One. Two!\n\nThree?");
    });
    runtime.frame(0.0);
    assert!(runtime.find("text-input-stats-copy").is_some());
    assert!(runtime.find("text-output-stats-copy").is_some());

    runtime.update(|state, _| {
        state.open_tool("text_compare");
        let state = state.tool_state("text_compare");
        state.input = rune::TextEdit::new("a\nb\nc\n");
        state.second = rune::TextEdit::new("a\nB\nc\n");
        let values = state.snapshot_values();
        let input = format!("{}\n---\n{}", state.input.text, state.second.text);
        state.compare = crate::tools::run::build_compare(&input, &values);
    });
    runtime.frame(0.0);
    assert!(runtime.find("compare-copy-to-right").is_some());
    assert!(runtime.find("compare-copy-to-left").is_some());
    runtime.click("compare-copy-to-right");
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(state.tool_state("text_compare").second.text, "a\nb\nc\n");
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn update_modal_refuses_close_while_downloading_or_installing() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-update-busy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|state, _| {
        state.update = crate::update::UpdateStatus::Available(crate::update::UpdateInfo {
            version: "9.9.9".to_string(),
            notes: None,
            published: None,
            url: Some(
                "https://github.com/mecoren/qraft/releases/download/v9.9.9/app.exe".to_string(),
            ),
            signature: Some("sig".to_string()),
        });
        state.update_modal = true;
        state.update_download = crate::update::UpdateDownload::Downloading(40);
    });
    runtime.frame(0.0);
    assert!(runtime.find("update-close").is_some());
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| assert!(state.update_modal, "下载期间 Escape 不应关闭更新模态"));
    runtime.click("update-close");
    runtime.frame(0.0);
    runtime.update(|state, _| assert!(state.update_modal, "下载期间关闭按钮不应生效"));

    runtime.update(|state, _| state.update_download = crate::update::UpdateDownload::Installing);
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| assert!(state.update_modal, "安装期间 Escape 不应关闭更新模态"));

    runtime.update(|state, _| state.update_download = crate::update::UpdateDownload::Idle);
    runtime.frame(0.0);
    runtime.click("update-close");
    runtime.frame(0.0);
    runtime.update(|state, _| assert!(!state.update_modal, "空闲时关闭按钮应关闭更新模态"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn global_shortcut_keys_ignore_auto_repeat() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-key-repeat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.frame(0.0);
    let palette_chord = rune::KeyEvent {
        key: rune::Key::Command('p'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    };
    runtime.repeat_key(palette_chord.clone());
    runtime.frame(0.0);
    runtime.update(|state, _| assert!(state.overlay.is_none(), "按键连发不应重复触发全局快捷键"));
    runtime.key(palette_chord);
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(
            state.overlay,
            Some(app::Overlay::Palette),
            "正常按键应打开命令面板"
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn prefs_export_json_roundtrips_user_preferences() {
    let mut prefs = crate::prefs::Prefs {
        palette: "deep-sea".to_string(),
        favorites: vec!["json_formatter".to_string(), "base64_codec".to_string()],
        editor_minimap: false,
        ..crate::prefs::Prefs::default()
    };
    prefs
        .shortcuts
        .insert("toggle_settings".to_string(), "mod+shift+s".to_string());
    let exported = prefs.export_json().expect("prefs should serialize");
    let value: serde_json::Value = serde_json::from_str(&exported).expect("valid json");
    assert_eq!(value["palette"], "deep-sea");
    assert_eq!(value["favorites"][1], "base64_codec");
    assert_eq!(value["editorMinimap"], false);
    let restored: crate::prefs::Prefs = serde_json::from_str(&exported).expect("roundtrip");
    assert_eq!(restored.palette, prefs.palette);
    assert_eq!(restored.favorites, prefs.favorites);
    assert_eq!(restored.editor_minimap, prefs.editor_minimap);
    assert_eq!(restored.shortcut("toggle_settings"), "mod+shift+s");
}

#[test]
fn prefs_import_json_validates_and_applies_preferences() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-prefs-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let imported = crate::prefs::Prefs {
        language: "en-US".to_string(),
        palette: "twilight".to_string(),
        custom_accent: "#112233".to_string(),
        font_weight: "semibold".to_string(),
        favorites: vec!["json_formatter".to_string()],
        ..crate::prefs::Prefs::default()
    }
    .export_json()
    .expect("export");
    let window = crate::prefs::WindowState {
        x: 10,
        y: 20,
        width: 1200,
        height: 800,
        maximized: false,
    };
    let mut app = app::QraftApp::default();
    app.prefs.window = Some(window);
    app.import_prefs_json(&imported).expect("import");
    assert_eq!(app.lang.code(), "en-US");
    assert_eq!(app.palette, crate::theme::PaletteId::Twilight);
    assert_eq!(app.prefs.favorites, vec!["json_formatter".to_string()]);
    assert_eq!(app.prefs.window, Some(window), "窗口几何应保留当前值");
    assert_eq!(app.prefs.shortcut("toggle_settings"), "mod+comma");

    assert!(app.import_prefs_json("{not json").is_err());
    assert!(app.import_prefs_json("{\"palette\":\"daylight\"}").is_err());
    assert!(
        app.import_prefs_json("{\"version\":999}").is_err(),
        "未来版本必须拒绝"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn shell_exposes_navigation_tablist_and_alert_semantics() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-a11y-n5-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    let sidebar = runtime.accessibility_json().to_string();
    assert!(
        sidebar.contains("\"role\":\"navigation\""),
        "sidebar should expose navigation: {sidebar}"
    );
    assert!(
        sidebar.contains("\"name\":\"所有工具\""),
        "active nav row should keep its label"
    );
    assert!(
        sidebar.contains("\"current\""),
        "active nav row should expose current state"
    );

    runtime.click("nav-about");
    runtime.frame(0.0);
    let about = runtime.accessibility_json().to_string();
    assert!(
        about.contains("\"role\":\"tab-list\""),
        "about tabs should expose tablist: {about}"
    );
    assert!(
        about.contains("\"name\":\"关于标签\""),
        "tablist label should be exposed"
    );
    runtime.update(|state, _| state.close_overlay());
    runtime.frame(0.0);

    runtime.update(|state, _| {
        state.open_tool("base64_codec");
        state.tool_state("base64_codec").error = Some("测试错误".to_string());
    });
    runtime.frame(0.0);
    let alert = runtime.accessibility_json().to_string();
    assert!(
        alert.contains("\"role\":\"alert\""),
        "tool error banner should be an alert: {alert}"
    );
    assert!(
        alert.contains("测试错误"),
        "alert should keep the error text"
    );

    runtime.update(|state, _| {
        state.open_tool("json_formatter");
        let json = state.tool_state("json_formatter");
        json.new_doc();
        json.active_doc = 0;
    });
    runtime.frame(0.0);
    let tabs = runtime.accessibility_json().to_string();
    assert!(
        tabs.contains("\"name\":\"JSON 文档标签\""),
        "JSON tabs should be labelled"
    );
    runtime.update(|_, tx| tx.focus("json-doc-1", true));
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(
            state.tool_state("json_formatter").active_doc,
            1,
            "Enter on JSON tab should activate it"
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn about_changelog_cards_are_keyboard_activatable() {
    let dir =
        std::env::temp_dir().join(format!("qraft-rune-changelog-a11y-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("nav-about");
    runtime.frame(0.0);
    runtime.click("about-tab-更新日志");
    runtime.frame(0.0);
    assert!(runtime.find("about-version-0").is_some());
    runtime.update(|_, tx| tx.focus("about-version-0", true));
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime
        .update(|state, _| assert_eq!(state.about_version_open, None, "Enter 应折叠已展开版本卡"));
    runtime.key(rune::KeyEvent {
        key: rune::Key::Enter,
        mods: rune::Mods::default(),
    });
    runtime.frame(0.0);
    runtime.update(|state, _| {
        assert_eq!(state.about_version_open, Some(0), "再次 Enter 应展开版本卡");
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn welcome_quick_actions_open_palette_and_global_search() {
    let dir =
        std::env::temp_dir().join(format!("qraft-rune-welcome-actions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());

    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    assert!(runtime.find("welcome-open-palette").is_some());
    assert!(runtime.find("welcome-open-search").is_some());
    runtime.click("welcome-open-palette");
    runtime.frame(0.0);
    runtime.update(|state, _| assert_eq!(state.overlay, Some(app::Overlay::Palette)));
    runtime.update(|state, _| state.close_overlay());
    runtime.frame(0.0);
    runtime.click("welcome-open-search");
    runtime.frame(0.0);
    runtime.update(|state, _| assert_eq!(state.overlay, Some(app::Overlay::Search)));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn text_editor_markdown_view_modes_switch_and_remember_per_tab() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-md-editor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|app, _| {
        app.open_tool("text_editor");
        crate::tools::editor::open_path(
            app,
            dir.join("note.md"),
            "# Title\n\n**bold**\n\n```rust\nfn main() {}\n```\n",
        );
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-md-mode-edit").is_some());
    assert!(runtime.find("editor-md-mode-split").is_some());
    assert!(runtime.find("editor-md-mode-preview").is_some());

    runtime.click("editor-md-mode-preview");
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-md-preview").is_some(),
        "preview pane missing in preview mode"
    );
    assert!(
        runtime.find("text-editor-code").is_none(),
        "code editor should be hidden in preview mode"
    );

    runtime.click("editor-md-mode-split");
    runtime.frame(0.0);
    assert!(runtime.find("editor-md-split").is_some());
    assert!(runtime.find("editor-md-preview").is_some());

    let mut md_index = 0_usize;
    runtime.update(|app, _| md_index = app.editor.active);
    runtime.update(|app, _| {
        crate::tools::editor::new_tab(app);
    });
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-md-mode-edit").is_none(),
        "non-markdown tab must not show markdown mode control"
    );
    runtime.update(|app, _| crate::tools::editor::switch(app, md_index));
    runtime.frame(0.0);
    assert!(
        runtime.find("editor-md-mode-split").is_some()
            && runtime.find("editor-md-preview").is_some(),
        "per-tab markdown mode should be remembered"
    );
    runtime.click("editor-md-mode-edit");
    runtime.frame(0.0);
    assert!(runtime.find("text-editor-code").is_some());
    assert!(runtime.find("editor-md-preview").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_diagnostics_badge_jumps_to_first_diagnostic_line() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-editor-diag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|app, _| {
        app.open_tool("text_editor");
        crate::tools::editor::open_path(
            app,
            dir.join("broken.json"),
            "{\n  \"a\": ,\n  \"b\": 2\n}\n",
        );
    });
    runtime.frame(0.0);
    assert!(runtime.find("editor-diagnostics-badge").is_some());
    runtime.click("editor-diagnostics-badge");
    runtime.frame(0.0);
    runtime.update(|app, _| {
        let state = app.tool_state("text_editor");
        let line = crate::tools::editor::line_of_offset(&state.input.text, state.input.focus);
        assert!(
            line >= 1,
            "diagnostic badge should jump past first line, got {line}"
        );
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_word_wrap_toggle_is_per_tab() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-editor-wrap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut app = app::QraftApp::default();
    app.open_tool("text_editor");
    crate::tools::editor::new_tab(&mut app);
    let default_wrap = app.prefs.editor_word_wrap;
    assert_eq!(
        crate::tools::editor::effective_word_wrap(&app),
        default_wrap
    );
    let first = app.editor.active;
    crate::tools::editor::toggle_word_wrap(&mut app);
    assert_eq!(
        crate::tools::editor::effective_word_wrap(&app),
        !default_wrap
    );
    assert_eq!(app.editor.tabs[first].word_wrap, Some(!default_wrap));
    crate::tools::editor::new_tab(&mut app);
    assert_eq!(
        crate::tools::editor::effective_word_wrap(&app),
        default_wrap,
        "new tab follows global default"
    );
    crate::tools::editor::switch(&mut app, first);
    assert_eq!(
        crate::tools::editor::effective_word_wrap(&app),
        !default_wrap
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn root_ctrl_f_opens_global_search_while_editor_keeps_find() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-search-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.on_key = Some(app::QraftApp::on_key);
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Command('f'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    runtime.update(|app, _| assert_eq!(app.overlay, Some(app::Overlay::Search)));
    assert!(runtime.find("search-scrim").is_some());

    runtime.update(|app, _| {
        app.close_overlay();
        app.open_tool("text_editor");
        crate::tools::editor::new_tab(app);
    });
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Command('f'),
        mods: rune::Mods {
            cmd: true,
            ctrl: true,
            ..rune::Mods::default()
        },
    });
    runtime.frame(0.0);
    runtime.update(|app, _| assert_eq!(app.overlay, None));
    assert!(runtime.find("editor-find-input").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn history_page_shows_metadata_menu_and_empty_palette_action() {
    let dir = std::env::temp_dir().join(format!("qraft-rune-history-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let timestamp = 1_700_000_000_000_u64;
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|app, tx| {
        app.open_history_page(tx);
        app.history_rows = vec![crate::prefs::HistoryRow {
            tool_id: "base64_codec".to_string(),
            input_summary: "hello".to_string(),
            output_summary: "aGVsbG8=".to_string(),
            timestamp,
            duration_ms: 42,
        }];
        app.history_loaded = true;
        app.history_selected = 0;
        app.history_menu = Some((timestamp, rune::PointerPress { x: 240.0, y: 220.0 }));
    });
    runtime.frame(0.0);
    assert!(runtime.find(&format!("history-row-{timestamp}")).is_some());
    assert!(runtime.find("history-item-menu-menu").is_some());
    runtime.update(|app, _| {
        app.history_menu = None;
        app.history_rows.clear();
    });
    runtime.frame(0.0);
    assert!(runtime.find("history-empty-palette").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn palette_match_ranges_and_warning_toast() {
    assert_eq!(
        crate::ui::search::match_ranges("json", "JSON Formatter"),
        vec![(0, 4)]
    );
    assert_eq!(
        crate::ui::search::match_ranges("for", "JSON Formatter"),
        vec![(5, 8)]
    );
    assert_eq!(
        crate::ui::search::match_ranges("", "JSON"),
        Vec::<(usize, usize)>::new()
    );
    assert_eq!(
        crate::ui::search::match_ranges("xyz", "JSON"),
        Vec::<(usize, usize)>::new()
    );
    let dir = std::env::temp_dir().join(format!("qraft-rune-warning-toast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    crate::prefs::set_test_data_dir(dir.clone());
    let mut runtime = Runtime::new(
        app::QraftApp::default(),
        app::view,
        (1200.0, 800.0),
        Env::new(false, 1.0),
    );
    runtime.frame(0.0);
    runtime.update(|app, _| {
        app.notify_warning("No matches".to_string(), "Nothing replaced".to_string());
    });
    runtime.frame(0.0);
    assert!(runtime.find("toast-1").is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn editor_link_detection_handles_urls_emails_and_plain_words() {
    let text = "see https://example.com/a?b=1 and mail a@b.co now";
    assert_eq!(
        crate::tools::editor::link_at(text, text.find("https").unwrap()),
        Some("https://example.com/a?b=1".to_string())
    );
    assert_eq!(
        crate::tools::editor::link_at(text, text.find("a@b").unwrap()),
        Some("mailto:a@b.co".to_string())
    );
    assert_eq!(crate::tools::editor::link_at("notepad.exe", 2), None);
    assert_eq!(
        crate::tools::editor::link_at("mailto:dev@qraft.dev", 3),
        Some("mailto:dev@qraft.dev".to_string())
    );
}
