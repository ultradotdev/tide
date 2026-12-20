use super::*;

#[test]
fn outside_click_dismisses_lightweight_overlays_without_activating_the_host() {
    let (_home, mut app) = test_app();
    app.layout.screen = Rect::new(0, 0, 120, 40);
    let click = |column, row| MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    };
    let tabs = app.workbench.focused_pane().tabs.len();
    for kind in [
        ModalKind::CommandPalette,
        ModalKind::QuickOpen,
        ModalKind::Find,
        ModalKind::AllTabs,
        ModalKind::ThemePicker,
        ModalKind::Settings,
        ModalKind::SchemaTables,
        ModalKind::QueryHistory,
        ModalKind::Info,
        ModalKind::Completion,
        ModalKind::Prompt(PromptAction::GotoLine),
    ] {
        let mut modal = CommandPaletteModal::new(Vec::new());
        modal.base_mut().kind = kind.clone();
        // Also exercise the formerly click-through anchored hover path.
        if kind == ModalKind::Info {
            modal.base_mut().anchor = Some((50, 5));
        }
        let popup = modal.base().geometry(app.layout.screen);
        app.overlay = Some(Box::new(modal));
        app.layout.hits = vec![(Rect::new(0, 39, 1, 1), HitTarget::Command(Command::FileNew))];
        app.handle_mouse(click(popup.x, popup.y));
        assert!(app.overlay.is_some(), "border click dismissed {kind:?}");
        app.handle_mouse(click(0, 39));
        assert!(app.overlay.is_none(), "outside click retained {kind:?}");
        assert_eq!(app.workbench.focused_pane().tabs.len(), tabs);
    }
    app.search_cancel
        .store(false, std::sync::atomic::Ordering::Release);
    app.overlay = Some(Box::new(SearchResultsModal::new(Vec::new())));
    app.handle_mouse(click(0, 39));
    assert!(app.search_cancel.load(std::sync::atomic::Ordering::Acquire));
}

#[test]
fn outside_click_keeps_save_decisions_and_unsaved_forms_open() {
    let (_home, mut app) = test_app();
    app.layout.screen = Rect::new(0, 0, 120, 40);
    let outside = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 0,
        row: 39,
        modifiers: KeyModifiers::NONE,
    };
    for kind in [
        ModalKind::ConnectionForm,
        ModalKind::RowInsert,
        ModalKind::Prompt(PromptAction::EditRowCell("query".into(), "value".into())),
        ModalKind::Confirm(ConfirmAction::DeleteRow(Box::new(tide_db::RowMutation {
            connection_id: "connection".into(),
            query_id: "query".into(),
            target: tide_db::RowTarget {
                oid: 1,
                schema: "public".into(),
                table: "items".into(),
                primary_key: vec!["id".into()],
                columns: vec!["id".into()],
            },
            original: BTreeMap::new(),
            changes: BTreeMap::new(),
            delete: true,
        }))),
    ] {
        let mut modal = CommandPaletteModal::new(Vec::new());
        modal.base_mut().kind = kind.clone();
        app.overlay = Some(Box::new(modal));
        app.handle_mouse(outside);
        assert_eq!(*app.overlay.as_ref().unwrap().kind(), kind);
    }
    app.overlay = None;
    app.new_file();
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("keep this draft");
    app.close_active();
    let kind = app.overlay.as_ref().unwrap().kind().clone();
    app.handle_mouse(outside);
    assert_eq!(*app.overlay.as_ref().unwrap().kind(), kind);
    app.handle_modal_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    app.handle_mouse(outside);
    assert_eq!(*app.overlay.as_ref().unwrap().kind(), ModalKind::SaveAs);
    assert!(app.save_before.is_some());
    // An in-flight save can use an informational overlay instead of a form.
    app.overlay = Some(Box::new(InfoModal::new("Saving", "Waiting for write")));
    app.handle_mouse(outside);
    assert!(app.overlay.is_some());
    assert!(app.save_before.is_some());
    assert!(app.workbench.active_editor().unwrap().is_dirty());
    assert!(!app.should_quit);
}

#[test]
fn find_field_select_all_cut_and_paste_never_edit_the_underlying_document() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("document stays");
    app.execute_command(Command::SearchReplace);
    for ch in "old query".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL));
    app.handle_paste("new query");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "new query");
    app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for ch in "replacement".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL));
    app.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
    assert!(app.overlay.as_ref().unwrap().base().replacement.is_empty());
    assert_eq!(app.clipboard, "replacement");
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "document stays"
    );
}

#[test]
fn unified_find_preserves_fields_options_custom_bindings_and_invalid_regex_does_not_edit() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("foo FOO food foo");
    app.execute_command(Command::SearchReplace);
    for ch in "foo".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    for ch in ['c', 'w'] {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::ALT));
    }
    assert_eq!(app.overlay.as_ref().unwrap().base().search_matches, Some(2));
    app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for ch in "BAR".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.keybindings.push(Keybinding {
        key: "ctrl+j".into(),
        command: "search.replace".into(),
        when: Some("modalFocus".into()),
        args: None,
    });
    app.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
    assert!(!app.overlay.as_ref().unwrap().base().replace_mode);
    app.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
    assert!(app.overlay.as_ref().unwrap().base().replace_mode);
    assert_eq!(app.overlay.as_ref().unwrap().base().replacement, "BAR");
    app.handle_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL));
    assert!(!app.overlay.as_ref().unwrap().base().replace_mode);
    assert_eq!(app.overlay.as_ref().unwrap().input(), "foo");
    app.handle_key(KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL));
    assert!(app.overlay.as_ref().unwrap().base().replace_mode);

    app.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    app.handle_key(KeyEvent::new(KeyCode::Char('['), KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::ALT));
    assert!(app.overlay.as_ref().unwrap().base().message.is_some());
    app.overlay.as_mut().unwrap().base_mut().actions_focused = true;
    app.overlay.as_mut().unwrap().base_mut().action_index = 7;
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "foo FOO food foo"
    );
    app.overlay.as_mut().unwrap().base_mut().actions_focused = false;
    app.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
    for ch in "foo".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.overlay.as_mut().unwrap().base_mut().actions_focused = true;
    app.overlay.as_mut().unwrap().base_mut().action_index = 7;
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "BAR FOO food BAR"
    );
    app.execute_command(Command::EditUndo);
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "foo FOO food foo"
    );
}

#[test]
fn unified_replacement_keeps_selection_scope_around_length_changes() {
    let (_home, mut app) = test_app();
    app.new_file();
    let editor = app.workbench.active_editor_mut().unwrap();
    editor.insert_text("foo foo foo");
    editor.document.set_selection(tide_core::Selection {
        anchor: Position::new(0, 0),
        active: Position::new(0, 7),
    });
    app.execute_command(Command::SearchReplace);
    for ch in "foo".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::ALT));
    app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for ch in "longer".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.overlay.as_mut().unwrap().base_mut().actions_focused = true;
    app.overlay.as_mut().unwrap().base_mut().action_index = 7;
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "longer longer foo"
    );
    assert_eq!(
        app.search_options.selection.unwrap().end,
        Position::new(0, 13)
    );
}

#[test]
fn theme_picker_updates_the_palette() {
    let (_home, mut app) = test_app();
    app.execute_command(Command::WorkbenchSelectTheme);
    assert!(app.overlay.is_some());
    let before = app.palette.background;
    app.select_theme("dracula");
    assert_eq!(app.themes.selected_id(), "dracula");
    assert_ne!(app.palette.background, before);
}

#[test]
fn unified_replace_all_works_through_visible_controls_and_undo() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("foo 😀 foo");
    app.handle_key(KeyEvent::new(KeyCode::Char('h'), KeyModifiers::CONTROL));
    for ch in "foo".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.handle_key(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
    for ch in "bar".chars() {
        app.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    app.overlay.as_mut().unwrap().base_mut().actions_focused = true;
    app.overlay.as_mut().unwrap().base_mut().action_index = 7;
    app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "bar 😀 bar"
    );
    app.execute_command(Command::EditUndo);
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        "foo 😀 foo"
    );
}

#[test]
fn ctrl_k_opens_the_palette_immediately_without_waiting_for_a_chord() {
    let (_home, mut app) = test_app();
    app.handle_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL));
    assert!(matches!(
        app.overlay.as_ref().map(|modal| modal.kind()),
        Some(ModalKind::CommandPalette)
    ));
    assert!(app.pending_chord.is_none());
    app.handle_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    assert_eq!(app.overlay.as_ref().unwrap().input(), "s");
}

#[test]
fn command_palette_lists_every_routed_command_once_under_its_canonical_id() {
    let (_home, mut app) = test_app();
    app.execute_command(Command::WorkbenchCommandPalette);
    let items = &app.overlay.as_ref().unwrap().base().items;
    let listed = items
        .iter()
        .map(|item| item.value.parse::<Command>().unwrap())
        .collect::<Vec<_>>();
    let unique = listed.iter().collect::<std::collections::HashSet<_>>();
    assert_eq!(unique.len(), listed.len(), "an action is listed twice");
    for command in Command::ALL {
        assert!(
            unique.contains(command)
                || crate::catalog::PALETTE_PRIVATE
                    .iter()
                    .any(|(id, _)| *id == command.as_str()),
            "{command} is missing from the palette"
        );
    }
    for item in items {
        assert!(
            !crate::command_aliases::is_alias(&item.value),
            "{} is an alias",
            item.value
        );
    }
}

#[test]
fn quick_open_queues_early_enter_but_cancellation_or_further_typing_revokes_it() {
    let (_home, mut app) = test_app();
    let wanted = app.workspace.join("wanted.txt");
    std::fs::write(&wanted, "TARGET").unwrap();
    for action in ["open", "cancel", "cancel-button", "edit", "no-match"] {
        app.quick_open_generation += 1;
        let mut modal = modal::quick_open(Vec::new());
        modal.base_mut().loading = true;
        modal.base_mut().push_str(if action == "no-match" {
            "absent"
        } else {
            "wanted"
        });
        app.overlay = Some(modal);
        app.handle_modal_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.overlay.as_ref().unwrap().base().pending_submit);
        if action == "cancel" {
            app.handle_modal_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        }
        if action == "edit" {
            app.handle_modal_key(KeyEvent::new(KeyCode::Char('.'), KeyModifiers::NONE));
        }
        if action == "cancel-button" {
            let modal = app.overlay.as_mut().unwrap().base_mut();
            modal.actions_focused = true;
            modal.action_index = 1;
            app.handle_modal_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        }
        app.handle_background(AppEvent::QuickOpen {
            generation: app.quick_open_generation,
            files: vec![wanted.clone()],
        });
        match action {
            "open" => {
                assert!(app.overlay.is_none());
                assert_eq!(
                    app.workbench.active_editor().unwrap().path(),
                    Some(wanted.as_path())
                );
            }
            "cancel" | "cancel-button" => assert!(app.overlay.is_none()),
            _ => {
                let modal = app.overlay.as_ref().unwrap();
                assert_eq!(*modal.kind(), ModalKind::QuickOpen);
                assert!(!modal.base().loading);
                assert!(!modal.base().pending_submit);
            }
        }
    }
}

#[tokio::test]
async fn quick_open_runs_through_background_events() {
    let (_home, mut app) = test_app_async();
    let mut receiver = app.take_event_receiver().expect("receiver");
    app.open_quick_open();
    assert_eq!(*app.overlay.as_ref().unwrap().kind(), ModalKind::QuickOpen);
    app.handle_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::NONE));
    assert_eq!(app.overlay.as_ref().unwrap().base().input, "s");
    assert!(
        !app.workbench
            .active_editor()
            .is_some_and(EditorState::is_dirty)
    );
    tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let event = receiver.recv().await.expect("event channel closed");
            let quick_open = matches!(&event, AppEvent::QuickOpen { .. });
            app.handle_background(event);
            if quick_open {
                break;
            }
        }
    })
    .await
    .expect("quick open should complete");
    assert_eq!(app.overlay.as_ref().unwrap().base().input, "s");
    app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    app.handle_background(AppEvent::QuickOpen {
        generation: app.quick_open_generation,
        files: Vec::new(),
    });
    assert!(
        app.overlay.is_none(),
        "late scan reopened a canceled picker"
    );
    app.open_quick_open();
    assert!(matches!(
        app.overlay.as_ref().map(|modal| modal.kind()),
        Some(ModalKind::QuickOpen)
    ));
}

/// Opens the command palette, selects `id`'s entry and presses Enter.
pub(super) fn run_from_palette(app: &mut App, id: &str) {
    app.execute_command(Command::WorkbenchCommandPalette);
    let base = app.overlay.as_mut().unwrap().base_mut();
    let index = base
        .items
        .iter()
        .position(|item| item.value == id)
        .unwrap_or_else(|| panic!("{id} is not in the palette"));
    base.selected = base
        .filtered
        .iter()
        .position(|item| *item == index)
        .unwrap();
    app.handle_modal_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
}

#[test]
fn palette_panel_commands_reveal_their_panel_and_act_on_its_selection() {
    let (_home, mut app) = test_app();
    std::fs::write(app.workspace.join("notes.txt"), "notes").unwrap();
    app.file_tree.refresh();
    app.sidebar_visible = false;
    app.focus = Focus::Main;
    run_from_palette(&mut app, "fileTree.rename");
    assert!(app.sidebar_visible);
    assert_eq!(app.focus, Focus::Sidebar);
    assert_eq!(app.accordion.focused_section(), SectionId::Explorer);
    assert!(app.accordion.content_focus);
    assert!(matches!(
        app.overlay.as_ref().unwrap().kind(),
        ModalKind::Prompt(PromptAction::RenameFile(path)) if path.ends_with("notes.txt")
    ));
    app.overlay = None;

    // Navigation runs against the Explorer even from another region.
    app.focus = Focus::Main;
    app.file_tree.select_last();
    run_from_palette(&mut app, "fileTree.goToFirst");
    assert_eq!(app.file_tree.selected, 0);
    assert_eq!(app.focus, Focus::Sidebar);
}

#[test]
fn palette_panel_commands_explain_why_they_cannot_act() {
    let (_home, mut app) = test_app();
    let explorer = app
        .accordion
        .sections
        .iter()
        .position(|section| section.id == SectionId::Explorer)
        .unwrap();
    app.accordion.remove(explorer);
    app.focus = Focus::Main;
    for id in ["fileTree.rename", "fileTree.moveDown", "fileTree.refresh"] {
        app.status.clear();
        run_from_palette(&mut app, id);
        assert!(app.overlay.is_none(), "{id}");
        assert_eq!(app.focus, Focus::Main, "{id}");
        assert!(
            app.status.contains("Open the Explorer")
                && app.status.contains("Sidebar: Add Explorer"),
            "{id}: {}",
            app.status
        );
    }
    // Focus commands bring a removed panel back.
    app.execute_command(Command::WorkbenchFocusExplorer);
    assert_eq!(app.accordion.focused_section(), SectionId::Explorer);

    let cases = [
        (
            "gitPanel.stage",
            "Select a changed file in Source Control to stage it",
        ),
        (
            "gitPanel.discard",
            "Select a changed file in Source Control",
        ),
        ("gitPanel.moveDown", "Source Control has no changes"),
        ("outlinePanel.select", "The Outline has no symbols"),
        ("timelinePanel.copyHash", "The Timeline has no commits"),
        ("queryResults.sort", "Open a SQL editor and run a query"),
        ("terminal.next", "No bottom terminal tab is open"),
    ];
    for (id, expected) in cases {
        app.status.clear();
        app.focus = Focus::Main;
        run_from_palette(&mut app, id);
        assert!(app.overlay.is_none(), "{id}");
        assert!(app.status.contains(expected), "{id}: {}", app.status);
    }
    app.execute_command(Command::DatabaseNewQuery);
    run_from_palette(&mut app, "queryResults.goToLast");
    assert!(app.status.contains("Run a query first"), "{}", app.status);
}

#[test]
fn source_control_group_toggle_from_the_palette_keeps_the_section_open() {
    let (_home, mut app) = test_app();
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(&app.workspace)
        .args(["init", "-q", "-b", "main"])
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::write(app.workspace.join("new.txt"), "one\n").unwrap();
    with_ui!(app, |ui| app.git.refresh(ui));
    app.settle();
    let expanded = |app: &App| {
        app.accordion
            .sections
            .iter()
            .find(|section| section.id == SectionId::SourceControl)
            .unwrap()
            .expanded
    };
    run_from_palette(&mut app, "gitPanel.toggleSection");
    assert!(expanded(&app));
    assert_eq!(app.git.panel.collapsed.len(), 1);
    run_from_palette(&mut app, "gitPanel.toggleSection");
    assert!(expanded(&app));
    assert!(app.git.panel.collapsed.is_empty());
}

#[test]
fn quick_open_and_find_in_files_skip_git_and_excluded_folders_and_rank_file_names_first() {
    let (_home, app) = test_app();
    let root = &app.workspace;
    for path in [
        ".git/refs/heads/main",
        ".git/logs/HEAD",
        "node_modules/pkg/main.js",
        "src/main.rs",
        "src/domain/maintenance.rs",
        ".github/workflows/ci.yml",
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "needle\n").unwrap();
    }
    let files = collect_files(root, 10_000, &app.file_excludes());
    let listed = files
        .iter()
        .map(|path| path.strip_prefix(root).unwrap().display().to_string())
        .collect::<Vec<_>>();
    assert!(listed.contains(&"src/main.rs".to_owned()), "{listed:?}");
    assert!(
        listed.contains(&".github/workflows/ci.yml".to_owned()),
        "dotfiles that are not excluded stay listed: {listed:?}"
    );
    assert!(
        listed
            .iter()
            .all(|path| !path.starts_with(".git/") && !path.starts_with("node_modules/")),
        "{listed:?}"
    );

    let mut modal = modal::quick_open(file_items(&files, root));
    for ch in "main".chars() {
        modal.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
    assert_eq!(modal.base().selected_item().unwrap().label, "src/main.rs");

    let found = crate::workspace_search::search_excluding(
        root,
        "needle",
        &std::sync::atomic::AtomicBool::new(false),
        &app.file_excludes(),
    )
    .into_iter()
    .map(|item| item.label)
    .collect::<Vec<_>>()
    .join("\n");
    assert!(found.contains("src/main.rs"), "{found}");
    assert!(!found.contains(".git/"), "{found}");
    assert!(!found.contains("node_modules"), "{found}");
}

fn palette_search(app: &mut App, query: &str) -> Vec<String> {
    app.open_command_palette();
    let overlay = app.overlay.as_mut().unwrap();
    overlay.base_mut().push_str(query);
    let base = overlay.base();
    base.filtered
        .iter()
        .map(|index| base.items[*index].value.clone())
        .collect()
}

#[test]
fn the_palette_finds_common_commands_by_other_names() {
    let (_home, mut app) = test_app();
    for (query, command) in [
        ("new terminal", "terminal.new"),
        ("preferences", "workbench.openSettings"),
        ("keyboard shortcuts", "workbench.openKeybindings"),
        ("git commit", "git.commit"),
        ("new file", "file.new"),
        ("dark mode", "workbench.selectTheme"),
    ] {
        let found = palette_search(&mut app, query);
        assert_eq!(
            found.first().map(String::as_str),
            Some(command),
            "{query}: {found:?}"
        );
    }
    let found = palette_search(&mut app, "bottom terminal");
    let open = found.iter().position(|id| id == "terminal.new").unwrap();
    let close = found.iter().position(|id| id == "terminal.close").unwrap();
    assert!(open < close, "opening ranks above closing: {found:?}");
}

#[test]
fn recently_used_commands_rank_first_and_are_remembered() {
    let (home, mut app) = test_app();
    app.open_command_palette();
    let overlay = app.overlay.take().unwrap();
    app.submit_modal(overlay, Submitted::Command(Command::TerminalClose));
    let found = palette_search(&mut app, "bottom terminal");
    assert_eq!(found.first().map(String::as_str), Some("terminal.close"));
    app.overlay = None;
    let paths = Paths::from_env(home.path(), |_| None);
    assert_eq!(
        crate::app::overlays::load_recent_commands(&paths),
        ["terminal.close"]
    );
    let found = palette_search(&mut app, "");
    assert_eq!(found.first().map(String::as_str), Some("terminal.close"));
}

#[test]
fn the_palette_shows_each_commands_key_for_where_it_was_opened() {
    let (_home, mut app) = test_app();
    app.open_command_palette();
    let hint = |app: &App, id: &str| {
        app.overlay
            .as_ref()
            .unwrap()
            .base()
            .items
            .iter()
            .find(|item| item.value == id)
            .unwrap()
            .hint
            .clone()
    };
    assert_eq!(hint(&app, "workbench.commandPalette"), "Ctrl+K");
    assert_eq!(hint(&app, "file.save"), "Ctrl+S");
    // Source Control's single-letter keys only work in Source Control.
    assert_eq!(hint(&app, "gitPanel.stage"), "");
    // A key that resolves to another command in this context is not shown for it.
    for item in &app.overlay.as_ref().unwrap().base().items {
        if item.hint.is_empty() {
            continue;
        }
        let key = app
            .keybindings
            .iter()
            .find(|binding| {
                crate::help::display(&binding.key, cfg!(target_os = "macos")) == item.hint
                    && crate::command_aliases::canonical(&binding.command)
                        == crate::command_aliases::canonical(&item.value)
            })
            .unwrap_or_else(|| panic!("{} shows {}", item.value, item.hint));
        let resolved = app.resolve_binding(&key.key);
        assert!(
            matches!(resolved, Some(BindingAction::Run(command)) if crate::command_aliases::canonical(command.as_str()) == crate::command_aliases::canonical(&item.value)),
            "{} shows {} which runs {resolved:?}",
            item.value,
            item.hint
        );
    }
    app.overlay = None;
    app.execute_command(Command::TerminalNewInPane);
    assert!(app.focus_in_terminal());
    app.open_command_palette();
    let palette = hint(&app, "workbench.commandPalette");
    assert!(!palette.is_empty() && palette != "Ctrl+K", "{palette}");
}

fn type_keys(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.handle_modal_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
    }
}

fn numbered_file(app: &mut App, lines: usize) {
    let path = app.workspace.join("long.txt");
    let text = (1..=lines)
        .map(|n| format!("line {n}\n"))
        .collect::<String>();
    std::fs::write(&path, text).unwrap();
    app.open_file(&path);
}

fn draw_app(app: &mut App) {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 30)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
}

#[test]
fn go_to_line_replaces_the_prefilled_number_and_centres_an_offscreen_line() {
    let (_home, mut app) = test_app();
    numbered_file(&mut app, 200);
    draw_app(&mut app);
    app.open_goto_prompt();
    assert_eq!(app.overlay.as_ref().unwrap().input(), "1");
    assert!(app.overlay.as_ref().unwrap().base().field_selected);
    type_keys(&mut app, "134");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "134");
    app.handle_modal_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    draw_app(&mut app);
    let editor = app.workbench.active_editor().unwrap();
    assert_eq!(editor.document.cursor().position.line, 133);
    let height = usize::from(editor.text_area().height);
    assert!(height > 4);
    assert_eq!(editor.scroll_top, 133 - height / 2, "centred");

    // A line already on screen does not move the view.
    let top = editor.scroll_top;
    app.open_goto_prompt();
    type_keys(&mut app, &(top + 3).to_string());
    app.handle_modal_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    draw_app(&mut app);
    let editor = app.workbench.active_editor().unwrap();
    assert_eq!(editor.document.cursor().position.line, top + 2);
    assert_eq!(editor.scroll_top, top);
}

#[test]
fn prefilled_prompts_keep_their_value_when_you_move_into_it() {
    let (_home, mut app) = test_app();
    app.overlay = Some(modal::prompt(
        PromptAction::SaveSessionName,
        "Save Session As",
        "work",
    ));
    app.handle_modal_key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE));
    type_keys(&mut app, "-2");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "work-2");
    app.overlay = Some(modal::prompt(
        PromptAction::SaveSessionName,
        "Save Session As",
        "work",
    ));
    app.handle_modal_key(KeyEvent::new(KeyCode::Home, KeyModifiers::NONE));
    type_keys(&mut app, "my ");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "my work");
    app.overlay = Some(modal::prompt(
        PromptAction::SaveSessionName,
        "Save Session As",
        "work",
    ));
    app.handle_modal_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
    assert_eq!(app.overlay.as_ref().unwrap().input(), "");
    app.overlay = Some(modal::prompt(
        PromptAction::SaveSessionName,
        "Save Session As",
        "work",
    ));
    app.handle_paste("pasted");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "pasted");
}

#[test]
fn the_palette_shows_a_key_the_terminal_can_send() {
    let (_home, mut app) = test_app();
    let keys = |app: &App| app.palette_keys(["terminal.new"].into_iter())["terminal.new"].clone();
    app.terminal.keyboard_protocol = true;
    assert_eq!(keys(&app), "Ctrl+Shift+`");
    app.terminal.keyboard_protocol = false;
    assert_eq!(keys(&app), "Ctrl+Alt+T");
}

#[test]
fn ctrl_a_selects_and_ctrl_u_clears_the_text_of_the_palette_and_a_prompt() {
    let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
    let (_home, mut app) = test_app();
    app.execute_command(Command::WorkbenchCommandPalette);
    type_keys(&mut app, "split");
    app.handle_key(ctrl('a'));
    assert!(app.overlay.as_ref().unwrap().base().field_selected);
    draw_app(&mut app);
    type_keys(&mut app, "git");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "git");
    assert!(!app.overlay.as_ref().unwrap().base().field_selected);

    app.handle_key(ctrl('a'));
    app.handle_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE));
    assert_eq!(app.overlay.as_ref().unwrap().input(), "");

    type_keys(&mut app, "save");
    app.handle_key(ctrl('a'));
    app.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
    type_keys(&mut app, ">");
    assert_eq!(app.overlay.as_ref().unwrap().input(), ">save");

    app.handle_key(ctrl('u'));
    assert_eq!(app.overlay.as_ref().unwrap().input(), "");
    let base = app.overlay.as_ref().unwrap().base();
    assert_eq!(base.filtered.len(), base.items.len(), "clearing refilters");

    numbered_file(&mut app, 20);
    app.overlay = None;
    app.open_goto_prompt();
    app.handle_key(KeyEvent::new(KeyCode::End, KeyModifiers::NONE));
    type_keys(&mut app, "2");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "12");
    app.handle_key(ctrl('u'));
    type_keys(&mut app, "7");
    assert_eq!(app.overlay.as_ref().unwrap().input(), "7");
}

#[test]
fn ctrl_a_and_ctrl_u_leave_a_confirm_dialog_alone() {
    let mut modal = crate::modal::ConfirmModal::new(
        ConfirmAction::QuitBusy { restart: false },
        "Quit",
        "Quit Tide?",
    );
    let before = modal.base().action_index;
    for ch in ['a', 'u'] {
        let outcome = modal.handle_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL));
        assert!(matches!(outcome, ModalOutcome::None));
    }
    assert!(!modal.base().field_selected);
    assert_eq!(modal.base().action_index, before);
}
