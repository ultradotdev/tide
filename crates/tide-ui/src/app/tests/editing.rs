use super::*;

#[test]
fn search_in_files_finds_matches() {
    let (_home, mut app) = test_app();
    std::fs::write(app.workspace.join("search.txt"), "alpha\nneedle here\n").unwrap();
    app.spawn_search_in_files("needle");
    app.settle();
    let overlay = app.overlay.as_ref().unwrap();
    assert_eq!(overlay.base().items.len(), 1);
    assert!(overlay.base().items[0].value.contains("search.txt"));
}

#[test]
fn comments_and_uncomments_the_current_line() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("let value = 1;");
    app.comment_lines(CommentMode::Toggle);
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "// let value = 1;"
    );
    app.comment_lines(CommentMode::Toggle);
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "let value = 1;"
    );
}

#[test]
fn toggling_a_comment_keeps_tab_and_multibyte_indentation() {
    let (_home, mut app) = test_app();
    app.new_file();
    let original = "\t\tbuild: all\n\u{3000}value";
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text(original);
    app.workbench
        .active_editor_mut()
        .unwrap()
        .document
        .select_all();
    app.comment_lines(CommentMode::Toggle);
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "\t\t// build: all\n\u{3000}// value"
    );
    app.workbench
        .active_editor_mut()
        .unwrap()
        .document
        .select_all();
    app.comment_lines(CommentMode::Toggle);
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        original
    );
}

#[tokio::test]
async fn completed_background_syntax_requests_a_redraw_without_user_input() {
    let (home, mut app) = test_app_async();
    let file = home.path().join("workspace/idle-colors.ts");
    std::fs::write(&file, "// comment\nconst value = 'string';\n").unwrap();
    app.open_file(file);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if terminal.backend().buffer().content.windows(5).any(|cells| {
            cells.iter().map(|cell| cell.symbol()).collect::<String>() == "const"
                && cells[0].fg == ratatui::style::Color::Rgb(173, 140, 255)
        }) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "syntax did not schedule its own redraw"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
        if app.on_tick() {
            terminal.draw(|frame| app.draw(frame)).unwrap();
        }
    }
    app.shutdown().await;
}

#[tokio::test]
async fn native_typescript_document_receives_background_token_colors() {
    let (home, mut app) = test_app_async();
    let file = home.path().join("workspace/colors.ts");
    std::fs::write(&file, "// comment\nconst value = 'string';\n").unwrap();
    app.open_file(file);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let editor = app.workbench.active_editor().unwrap();
        let id = editor.document.syntax_id();
        let revision = editor.revision();
        if let Some(spans) = app.syntax.document_line(id, revision, 1) {
            assert!(
                spans
                    .iter()
                    .any(|span| span.text == "const" && span.fg.as_deref() == Some("#ad8cff")),
                "{spans:?}"
            );
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let buffer = terminal.backend().buffer();
            let found = buffer.content.windows(5).any(|cells| {
                cells.iter().map(|c| c.symbol()).collect::<String>() == "const"
                    && cells[0].fg == ratatui::style::Color::Rgb(173, 140, 255)
            });
            assert!(
                found,
                "ready syntax was not painted into the application frame"
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "syntax never became ready: id={id} revision={revision} ready={}",
            app.syntax.document_revision(id)
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
        app.on_tick();
    }
    app.shutdown().await;
}

#[test]
fn word_document_and_smart_home_motion_work_from_the_keyboard() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.focus = Focus::Main;
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("    let total_count = add(1, 2);\nnext line");
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    let cursor = |app: &App| {
        let position = app
            .workbench
            .active_editor()
            .unwrap()
            .document
            .cursor()
            .position;
        (position.line, position.column)
    };

    app.handle_key(key(KeyCode::Home, KeyModifiers::CONTROL));
    assert_eq!(cursor(&app), (0, 0));
    app.handle_key(key(KeyCode::Right, KeyModifiers::CONTROL));
    assert_eq!(cursor(&app), (0, 7), "skips the indent, then `let`");
    app.handle_key(key(KeyCode::Right, KeyModifiers::CONTROL));
    assert_eq!(cursor(&app), (0, 19), "underscores join a word");
    // Option+Right in iTerm2 and other terminals arrives as Alt+Right.
    app.handle_key(key(KeyCode::Right, KeyModifiers::ALT));
    assert_eq!(cursor(&app), (0, 21), "punctuation is its own word");
    // Option+Left in Terminal.app arrives as Alt+B.
    app.handle_key(key(KeyCode::Char('b'), KeyModifiers::ALT));
    assert_eq!(cursor(&app), (0, 20));
    app.handle_key(key(
        KeyCode::Left,
        KeyModifiers::CONTROL | KeyModifiers::SHIFT,
    ));
    assert_eq!(cursor(&app), (0, 8));
    let selection = app
        .workbench
        .active_editor()
        .unwrap()
        .document
        .selection_positions()
        .unwrap();
    assert_eq!((selection.0.column, selection.1.column), (8, 20));

    app.handle_key(key(KeyCode::End, KeyModifiers::NONE));
    app.handle_key(key(KeyCode::Right, KeyModifiers::CONTROL));
    assert_eq!(cursor(&app), (1, 0), "word motion crosses the line break");
    app.handle_key(key(KeyCode::End, KeyModifiers::CONTROL));
    assert_eq!(cursor(&app), (1, 9));

    app.handle_key(key(KeyCode::Backspace, KeyModifiers::ALT));
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "    let total_count = add(1, 2);\nnext "
    );

    app.handle_key(key(KeyCode::Up, KeyModifiers::NONE));
    app.handle_key(key(KeyCode::Home, KeyModifiers::NONE));
    assert_eq!(
        cursor(&app),
        (0, 4),
        "Home goes to the first non-blank first"
    );
    app.handle_key(key(KeyCode::Home, KeyModifiers::NONE));
    assert_eq!(cursor(&app), (0, 0), "and to column 0 on the second press");

    // Outside an editor, Alt+Left still moves pane focus.
    app.focus = Focus::Sidebar;
    assert!(app.resolve_binding("alt+left").is_some());
}

fn line_edit_app(mac: bool, text: &str) -> (tempfile::TempDir, App) {
    let (home, mut app) = test_app();
    app.mac = mac;
    app.new_file();
    app.focus = Focus::Main;
    app.workbench.active_editor_mut().unwrap().insert_text(text);
    (home, app)
}

fn cursor_at(app: &App) -> (usize, usize) {
    let position = app
        .workbench
        .active_editor()
        .unwrap()
        .document
        .cursor()
        .position;
    (position.line, position.column)
}

fn editor_text(app: &App) -> String {
    app.workbench.active_editor().unwrap().document.text()
}

#[test]
fn mac_terminal_keys_reach_the_line_start_and_end() {
    let (_home, mut app) = line_edit_app(true, "    let value = 1;\nnext");
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    app.handle_input_key(key(KeyCode::Up, KeyModifiers::NONE));
    assert_eq!(cursor_at(&app), (0, 4));

    // Ghostty sends Cmd+Left and Cmd+Right as Ctrl+A and Ctrl+E.
    app.handle_input_key(key(KeyCode::Char('e'), KeyModifiers::CONTROL));
    assert_eq!(cursor_at(&app), (0, 18));
    assert!(
        app.overlay.is_none(),
        "Ctrl+E moved instead of opening the palette"
    );
    app.handle_input_key(key(KeyCode::Char('a'), KeyModifiers::CONTROL));
    assert_eq!(cursor_at(&app), (0, 4), "first stop is the indent");
    let selection = app
        .workbench
        .active_editor()
        .unwrap()
        .document
        .selection_positions();
    assert!(
        selection.is_none_or(|(start, end)| start == end),
        "Ctrl+A moved instead of selecting all"
    );
    app.handle_input_key(key(KeyCode::Char('a'), KeyModifiers::CONTROL));
    assert_eq!(cursor_at(&app), (0, 0), "then column 0");

    // With the kitty keyboard protocol, Cmd arrives as Super.
    app.handle_input_key(key(KeyCode::Right, KeyModifiers::SUPER));
    assert_eq!(cursor_at(&app), (0, 18));
    app.handle_input_key(key(
        KeyCode::Left,
        KeyModifiers::SUPER | KeyModifiers::SHIFT,
    ));
    let selection = app
        .workbench
        .active_editor()
        .unwrap()
        .document
        .selection_positions()
        .unwrap();
    assert_eq!((selection.0.column, selection.1.column), (4, 18));
    app.handle_input_key(key(KeyCode::Right, KeyModifiers::NONE));
    app.handle_input_key(key(KeyCode::Left, KeyModifiers::SUPER));
    app.handle_input_key(key(
        KeyCode::Right,
        KeyModifiers::SUPER | KeyModifiers::SHIFT,
    ));
    let selection = app
        .workbench
        .active_editor()
        .unwrap()
        .document
        .selection_positions()
        .unwrap();
    assert_eq!((selection.0.column, selection.1.column), (4, 18));
}

#[test]
fn ctrl_a_and_ctrl_e_keep_their_meaning_off_macos_and_outside_the_editor() {
    let (_home, mut app) = line_edit_app(false, "alpha\nbeta");
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    app.handle_input_key(key(KeyCode::Char('a'), KeyModifiers::CONTROL));
    assert_eq!(
        app.workbench
            .active_editor()
            .unwrap()
            .document
            .selection_positions()
            .map(|(start, end)| ((start.line, start.column), (end.line, end.column))),
        Some(((0, 0), (1, 4))),
        "Ctrl+A selects everything off macOS"
    );
    app.handle_input_key(key(KeyCode::Char('e'), KeyModifiers::CONTROL));
    assert_eq!(
        app.overlay.as_ref().map(|overlay| overlay.kind().clone()),
        Some(ModalKind::CommandPalette)
    );

    // On macOS, outside the editor Ctrl+E still opens the palette.
    let (_home, mut app) = line_edit_app(true, "alpha");
    app.focus = Focus::Sidebar;
    assert_eq!(
        app.resolve_binding("ctrl+e"),
        Some(BindingAction::Run(Command::WorkbenchCommandPalette))
    );
    app.focus = Focus::Main;
    assert_eq!(
        app.resolve_binding("ctrl+e"),
        Some(BindingAction::Run(Command::EditorCursorLineEnd))
    );
}

#[test]
fn a_users_own_editor_binding_replaces_the_macos_line_keys() {
    let (_home, mut app) = line_edit_app(true, "alpha\nbeta");
    let user = Keybinding {
        key: "ctrl+a".into(),
        command: "edit.selectAll".into(),
        when: Some("editorFocus".into()),
        args: None,
    };
    app.keybindings = crate::app::preferences::merged_keybindings(std::slice::from_ref(&user));
    app.rebuild_keymap();
    app.handle_input_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL));
    assert!(
        app.workbench
            .active_editor()
            .unwrap()
            .document
            .selection_positions()
            .is_some_and(|(start, end)| start != end),
        "the user's Ctrl+A selects everything"
    );
}

#[test]
fn delete_to_line_start_and_end_join_lines_at_the_edge() {
    let (_home, mut app) = line_edit_app(false, "one two\nthree four");
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    // Cursor at the end of "three four"; Ctrl+U (Cmd+Backspace in Ghostty) clears it.
    app.handle_input_key(key(KeyCode::Left, KeyModifiers::ALT));
    app.handle_input_key(key(KeyCode::Char('u'), KeyModifiers::CONTROL));
    assert_eq!(editor_text(&app), "one two\nfour");
    assert_eq!(cursor_at(&app), (1, 0));
    // At column 0 it joins with the line above.
    app.handle_input_key(key(KeyCode::Char('u'), KeyModifiers::CONTROL));
    assert_eq!(editor_text(&app), "one twofour");
    assert_eq!(cursor_at(&app), (0, 7));

    // Cmd+Delete, with the kitty keyboard protocol, deletes to the line's end.
    app.handle_input_key(key(KeyCode::Left, KeyModifiers::ALT));
    assert_eq!(cursor_at(&app), (0, 4));
    app.handle_input_key(key(KeyCode::Delete, KeyModifiers::SUPER));
    assert_eq!(editor_text(&app), "one ");
    // Cmd+Backspace deletes back to column 0, past the indent.
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("\n  indented");
    app.handle_input_key(key(KeyCode::Backspace, KeyModifiers::SUPER));
    assert_eq!(editor_text(&app), "one \n");

    // One undo restores what one delete removed.
    app.execute_command(Command::EditUndo);
    assert_eq!(editor_text(&app), "one \n  indented");
}

#[test]
fn delete_to_line_edge_works_for_every_cursor_and_respects_read_only_help() {
    let (_home, mut app) = line_edit_app(false, "abc def\nghi jkl");
    app.workbench
        .active_editor_mut()
        .unwrap()
        .document
        .move_cursor_to(tide_core::Position::new(0, 3), false);
    app.execute_command(Command::EditorAddCursorBelow);
    app.execute_command(Command::EditorDeleteToLineEnd);
    assert_eq!(editor_text(&app), "abc\nghi");

    app.execute_command(Command::HelpEditor);
    let before = editor_text(&app);
    app.execute_command(Command::EditorDeleteToLineStart);
    assert_eq!(editor_text(&app), before, "help pages are read-only");
}

#[test]
fn the_find_bar_keeps_its_own_keys_on_macos() {
    let (_home, mut app) = line_edit_app(true, "document stays");
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    app.execute_command(Command::SearchFind);
    for ch in "query".chars() {
        app.handle_key(key(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(key(KeyCode::Char('a'), KeyModifiers::CONTROL));
    assert!(
        app.overlay.as_ref().unwrap().base().field_selected,
        "Ctrl+A selects the find field"
    );
    app.handle_key(key(KeyCode::Char('u'), KeyModifiers::CONTROL));
    app.handle_key(key(KeyCode::Backspace, KeyModifiers::SUPER));
    assert_eq!(app.overlay.as_ref().unwrap().input(), "");
    assert_eq!(editor_text(&app), "document stays");
    assert_eq!(cursor_at(&app), (0, 14));
}

#[test]
fn palette_hints_show_the_line_keys_that_work_here() {
    let ids = [
        "edit.selectAll",
        "editor.cursorLineStart",
        "editor.cursorLineEnd",
        "editor.deleteToLineStart",
        "workbench.commandPalette",
    ];
    let hint = |app: &App, id: &str| app.palette_keys(ids.into_iter()).get(id).cloned();
    let (_home, app) = line_edit_app(true, "text");
    assert_eq!(
        hint(&app, "editor.cursorLineStart").as_deref(),
        Some("Ctrl+A")
    );
    assert_eq!(
        hint(&app, "editor.cursorLineEnd").as_deref(),
        Some("Ctrl+E")
    );
    assert_eq!(
        hint(&app, "editor.deleteToLineStart").as_deref(),
        Some("Ctrl+U")
    );
    assert_ne!(hint(&app, "edit.selectAll").as_deref(), Some("Ctrl+A"));
    let (_home, app) = line_edit_app(false, "text");
    assert_eq!(hint(&app, "edit.selectAll").as_deref(), Some("Ctrl+A"));
    assert_ne!(
        hint(&app, "editor.cursorLineStart").as_deref(),
        Some("Ctrl+A")
    );
    assert_eq!(
        hint(&app, "editor.deleteToLineStart").as_deref(),
        Some("Ctrl+U")
    );
}

#[test]
fn line_keys_leave_a_markdown_preview_alone() {
    let (_home, mut app) = test_app();
    app.mac = true;
    let readme = app.workspace.join("README.md");
    std::fs::write(&readme, "# Title\n\nSome text\n").unwrap();
    app.open_file(&readme);
    app.focus = Focus::Main;
    assert!(app.workbench.active_editor().unwrap().is_previewing());
    let key = |code, modifiers| KeyEvent::new(code, modifiers);
    for event in [
        key(KeyCode::Char('u'), KeyModifiers::CONTROL),
        key(KeyCode::Char('e'), KeyModifiers::CONTROL),
        key(KeyCode::Backspace, KeyModifiers::SUPER),
        key(KeyCode::Delete, KeyModifiers::SUPER),
        key(KeyCode::Right, KeyModifiers::SUPER),
    ] {
        app.handle_input_key(event);
        let editor = app.workbench.active_editor().unwrap();
        assert!(editor.is_previewing(), "{event:?} left the preview");
        assert_eq!(editor.document.text(), "# Title\n\nSome text\n");
    }
}
