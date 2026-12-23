use super::*;

#[test]
fn workspace_sessions_are_deduplicated_by_provider_and_canonical_id() {
    let (_home, app) = test_app();
    let child = app.workspace.join("child");
    std::fs::create_dir(&child).unwrap();
    let make = |provider: &str, cwd: &Path| CliSession {
        provider_id: provider.into(),
        session_id: "same-id".into(),
        title: "title".into(),
        cwd: Some(cwd.display().to_string()),
        model: None,
        updated_at: None,
    };
    let mut sessions = vec![
        make("claude-code", &child),
        make("claude-code", &child),
        make("codex", &child),
        make("codex", &app.workspace.with_file_name("outside")),
        make("codex", &app.workspace.join("child/../../outside")),
    ];
    normalize_workspace_sessions(&mut sessions, &app.workspace);
    assert_eq!(sessions.len(), 2);
    assert_ne!(sessions[0].provider_id, sessions[1].provider_id);
}

#[cfg(unix)]
#[test]
fn agents_mouse_collapses_providers_opens_sessions_and_preserves_collapse_state() {
    use std::os::unix::fs::PermissionsExt;
    let (_home, mut app) = test_app();
    let executable = app.workspace.join("fake-agent");
    std::fs::write(&executable, "#!/bin/sh\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    let provider = CliProvider::ClaudeCode;
    app.ai.cli_status = vec![CliStatus {
        provider,
        installed: true,
        executable: Some(executable),
    }];
    let session = CliSession {
        provider_id: provider.id().into(),
        session_id: "one-session".into(),
        title: "One session".into(),
        cwd: Some(app.workspace.display().to_string()),
        model: None,
        updated_at: None,
    };
    app.handle_background(AppEvent::Ai(AiEvent::Sessions(DiscoveryReport {
        sessions: vec![session.clone(), session],
        ..DiscoveryReport::default()
    })));
    assert_eq!(app.ai.agent_sessions.len(), 1);
    app.ai.agents_visible = true;
    app.focus = Focus::Agents;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 40)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    click_hit(&mut app, |target| {
        *target == HitTarget::AgentProvider(provider)
    });
    terminal.draw(|frame| app.draw(frame)).unwrap();
    assert!(
        !app.layout
            .hits
            .iter()
            .any(|(_, target)| matches!(target, HitTarget::AgentSession(_)))
    );
    assert!(app.with_ai(|ai, ui| ai.selected_session(ui)).is_none());
    click_hit(&mut app, |target| {
        *target == HitTarget::AgentProvider(provider)
    });
    terminal.draw(|frame| app.draw(frame)).unwrap();
    click_hit(&mut app, |target| *target == HitTarget::AgentSession(0));
    assert_eq!(app.focus, Focus::Agents);
    assert_eq!(app.ai.agent_row, 1);
    assert!(
        app.build_session().ai_cli_panes.is_empty(),
        "Single click only selects"
    );
    app.handle_input_key(KeyEvent::new(KeyCode::Null, KeyModifiers::NONE));
    click_hit(&mut app, |target| *target == HitTarget::AgentSession(0));
    assert!(
        app.build_session().ai_cli_panes.is_empty(),
        "Intervening keyboard input breaks a double click"
    );
    app.pointer.agent_click.as_mut().unwrap().4 = Instant::now() - Duration::from_millis(500);
    click_hit(&mut app, |target| *target == HitTarget::AgentSession(0));
    assert!(
        app.build_session().ai_cli_panes.is_empty(),
        "Two slow clicks must not open a session"
    );
    click_hit(&mut app, |target| *target == HitTarget::AgentSession(0));
    assert_eq!(app.build_session().ai_cli_panes.len(), 1);
    terminal.draw(|frame| app.draw(frame)).unwrap();
    click_hit(&mut app, |target| *target == HitTarget::AgentSession(0));
    assert_eq!(app.focus, Focus::Agents);
    click_hit(&mut app, |target| *target == HitTarget::AgentSession(0));
    assert_eq!(app.build_session().ai_cli_panes.len(), 1);
    app.force_close_active();
    app.with_ai(|ai, ui| ai.toggle_provider(provider, ui));
    let saved = app.build_session();
    let (_other_home, mut restored) = test_app();
    restored.restore_session(saved).unwrap();
    assert!(restored.ai.agent_collapsed.contains(provider.id()));
}

#[test]
fn agents_keyboard_follows_visible_rows_and_refresh_preserves_session_identity() {
    let (_home, mut app) = test_app();
    let provider = CliProvider::ClaudeCode;
    app.ai.cli_status = vec![CliStatus {
        provider,
        installed: true,
        executable: None,
    }];
    let make = |id: &str, timestamp: &str| CliSession {
        provider_id: provider.id().into(),
        session_id: id.into(),
        title: id.into(),
        cwd: Some(app.workspace.display().to_string()),
        model: None,
        updated_at: Some(timestamp.into()),
    };
    let a = make("a", "2026-02-01");
    let b = make("b", "2026-01-01");
    app.handle_background(AppEvent::Ai(AiEvent::Sessions(DiscoveryReport {
        sessions: vec![a.clone(), b.clone()],
        ..DiscoveryReport::default()
    })));
    app.focus = Focus::Agents;
    app.with_ai(|ai, ui| {
        ai.handle_agents_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), ui)
    });
    app.with_ai(|ai, ui| {
        ai.handle_agents_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), ui)
    });
    assert_eq!(
        app.with_ai(|ai, ui| ai.selected_session(ui)).unwrap().1,
        "b"
    );
    let mut newer_b = b;
    newer_b.updated_at = Some("2026-03-01".into());
    app.handle_background(AppEvent::Ai(AiEvent::Sessions(DiscoveryReport {
        sessions: vec![a, newer_b],
        ..DiscoveryReport::default()
    })));
    assert_eq!(
        app.with_ai(|ai, ui| ai.selected_session(ui)).unwrap().1,
        "b"
    );
    app.with_ai(|ai, ui| {
        ai.handle_agents_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE), ui)
    });
    assert_eq!(app.ai.rows(), vec![AgentRow::Provider(provider)]);
    assert!(app.with_ai(|ai, ui| ai.selected_session(ui)).is_none());
    app.with_ai(|ai, ui| {
        ai.handle_agents_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE), ui)
    });
    app.with_ai(|ai, ui| {
        ai.handle_agents_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE), ui)
    });
    assert_eq!(
        app.with_ai(|ai, ui| ai.selected_session(ui)).unwrap().1,
        "b"
    );
}

#[test]
fn provider_refresh_keeps_independent_caches_and_explicit_workspace_associations() {
    let (_home, mut app) = test_app();
    let make = |provider: CliProvider, id: &str, cwd: &Path| CliSession {
        provider_id: provider.id().into(),
        session_id: id.into(),
        title: id.into(),
        cwd: Some(cwd.display().to_string()),
        model: Some("fixture-model".into()),
        updated_at: None,
    };
    let claude = make(CliProvider::ClaudeCode, "claude-one", &app.workspace);
    let old = app.workspace.with_file_name("old-project");
    let codex = make(CliProvider::Codex, "codex-one", &old);
    app.with_ai(|ai, ui| {
        ai.merge_provider(
            ProviderDiscovery {
                provider: CliProvider::ClaudeCode,
                state: DiscoveryState::Ok,
                sessions: vec![claude],
                error: None,
                notice: None,
            },
            ui,
        )
    });
    app.with_ai(|ai, ui| {
        ai.merge_provider(
            ProviderDiscovery {
                provider: CliProvider::Codex,
                state: DiscoveryState::Ok,
                sessions: vec![codex],
                error: None,
                notice: None,
            },
            ui,
        )
    });
    assert_eq!(app.ai.agent_sessions.len(), 1);
    app.with_ai(|ai, ui| {
        ai.merge_provider(
            ProviderDiscovery {
                provider: CliProvider::ClaudeCode,
                state: DiscoveryState::Error,
                sessions: Vec::new(),
                error: Some("fixture timeout".into()),
                notice: None,
            },
            ui,
        )
    });
    assert_eq!(app.ai.agent_sessions.len(), 1);
    app.associate_agent_workspace(old.to_str().unwrap());
    assert_eq!(app.ai.agent_sessions.len(), 2);
    assert!(app.paths.settings_file.is_file());
    app.ai.agent_query = "codex".into();
    let matches = app
        .ai
        .rows()
        .into_iter()
        .filter_map(|row| match row {
            AgentRow::Session(index) => Some(&app.ai.agent_sessions[index]),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].session_id, "codex-one");
    app.with_ai(|ai, ui| {
        ai.merge_provider(
            ProviderDiscovery {
                provider: CliProvider::Codex,
                state: DiscoveryState::Ok,
                sessions: Vec::new(),
                error: None,
                notice: None,
            },
            ui,
        )
    });
    assert_eq!(app.ai.agent_sessions.len(), 1);
    assert_eq!(app.ai.agent_sessions[0].session_id, "claude-one");
}

#[test]
fn agents_search_paste_never_edits_the_underlying_buffer_and_picker_refreshes() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.focus = Focus::Agents;
    app.ai.agent_search = true;
    app.handle_paste("search 👩‍💻");
    assert_eq!(app.workbench.active_editor().unwrap().document.text(), "");
    assert_eq!(app.ai.agent_query, "search 👩‍💻");
    app.with_ai(|ai, ui| {
        ai.handle_agents_key(KeyEvent::new(KeyCode::Backspace, KeyModifiers::NONE), ui)
    });
    assert_eq!(app.ai.agent_query, "search ");
    app.with_ai(|ai, ui| ai.open_session_picker(ui));
    assert_eq!(app.overlay.as_ref().unwrap().base().items.len(), 0);
    let session = CliSession {
        provider_id: "codex".into(),
        session_id: "fresh-native".into(),
        title: "Fresh native".into(),
        cwd: Some(app.workspace.display().to_string()),
        model: None,
        updated_at: None,
    };
    app.with_ai(|ai, ui| {
        ai.merge_provider(
            ProviderDiscovery {
                provider: CliProvider::Codex,
                state: DiscoveryState::Ok,
                sessions: vec![session],
                error: None,
                notice: None,
            },
            ui,
        )
    });
    assert_eq!(app.overlay.as_ref().unwrap().base().items.len(), 1);
    assert_eq!(
        app.overlay.as_ref().unwrap().base().items[0].value,
        "codex\tfresh-native"
    );
}

#[cfg(unix)]
#[test]
fn fake_cli_providers_launch_dedupe_restore_and_close_without_duplicate_tabs() {
    use std::os::unix::fs::PermissionsExt;
    let (_home, mut app) = test_app();
    let executable = app.workspace.join("fake-agent");
    std::fs::write(
        &executable,
        "#!/bin/sh\nprintf agent-ready\nexec sleep 30\n",
    )
    .unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    for provider in ai_cli::CLI_PROVIDERS {
        app.ai.cli_status = vec![CliStatus {
            provider,
            installed: true,
            executable: Some(executable.clone()),
        }];
        app.with_ai(|ai, ui| ai.launch_cli(provider, Some("review-session"), ui));
        app.with_ai(|ai, ui| ai.launch_cli(provider, Some("review-session"), ui));
        let session = app.build_session();
        assert_eq!(session.ai_cli_panes.len(), 1);
        app.force_close_active();
        temp_env::with_var(
            provider.env_override(),
            Some(executable.as_os_str()),
            || app.restore_session(session).unwrap(),
        );
        assert_eq!(app.build_session().ai_cli_panes.len(), 1);
        app.force_close_active();
        assert!(app.build_session().ai_cli_panes.is_empty());
    }
}

#[test]
fn agents_sidebar_is_a_directional_focus_region() {
    let (_home, mut app) = test_app();
    app.ai.agents_visible = true;
    let backend = ratatui::backend::TestBackend::new(160, 40);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    app.focus = Focus::Main;
    app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::ALT));
    assert_eq!(app.focus, Focus::Agents);
    app.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::ALT));
    assert_eq!(app.focus, Focus::Main);
}

#[test]
fn session_state_records_the_agents_region() {
    let (_home, mut app) = test_app();
    app.ai.agents_visible = true;
    let session = app.build_session();
    assert!(session.ui.agents_sidebar_visible);
}

#[test]
fn a_cli_that_needs_signing_in_shows_a_calm_status_instead_of_an_error() {
    let (_home, mut app) = test_app();
    app.with_ai(|ai, ui| {
        ai.cli_status = vec![tide_ai::cli::CliStatus {
            provider: CliProvider::Gemini,
            installed: true,
            executable: Some(PathBuf::from("/usr/local/bin/gemini")),
        }];
        ai.merge_provider(
            ProviderDiscovery {
                provider: CliProvider::Gemini,
                state: DiscoveryState::Ok,
                sessions: Vec::new(),
                error: None,
                notice: Some("Please set an Auth method".into()),
            },
            ui,
        )
    });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 40)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let screen = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(ratatui::buffer::Cell::symbol)
        .collect::<String>();
    assert!(screen.contains("Not signed in"), "{screen}");
    assert!(!screen.contains("Gemini CLI (0) !"), "no error marker");
    app.with_ai(|ai, ui| ai.show_status(CliProvider::Gemini, ui));
    let message = app
        .overlay
        .as_ref()
        .unwrap()
        .base()
        .message
        .clone()
        .unwrap();
    assert!(message.contains("needs signing in"), "{message}");
    assert!(message.contains("Please set an Auth method"), "{message}");
}

#[test]
fn an_ineligible_account_is_not_shown_as_signed_out() {
    let (_home, mut app) = test_app();
    let notice = "Error authenticating: IneligibleTierError: this client is not supported";
    app.with_ai(|ai, ui| {
        ai.cli_status = vec![tide_ai::cli::CliStatus {
            provider: CliProvider::Gemini,
            installed: true,
            executable: Some(PathBuf::from("/usr/local/bin/gemini")),
        }];
        ai.merge_provider(
            ProviderDiscovery {
                provider: CliProvider::Gemini,
                state: DiscoveryState::Ok,
                sessions: Vec::new(),
                error: None,
                notice: Some(notice.into()),
            },
            ui,
        )
    });
    app.ai.agents_visible = true;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 40)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let screen = terminal
        .backend()
        .buffer()
        .content
        .iter()
        .map(ratatui::buffer::Cell::symbol)
        .collect::<String>();
    assert!(screen.contains("Account not eligible"), "{screen}");
    assert!(!screen.contains("Not signed in"), "{screen}");
    app.with_ai(|ai, ui| ai.show_status(CliProvider::Gemini, ui));
    let message = app
        .overlay
        .as_ref()
        .unwrap()
        .base()
        .message
        .clone()
        .unwrap();
    assert!(message.contains("account can't use it"), "{message}");
    assert!(message.contains("IneligibleTierError"), "{message}");
}

/// A version 7 UUID created `offset_ms` after `base`, as Codex makes its thread IDs.
fn codex_id(base: std::time::SystemTime, offset_ms: i64) -> String {
    let millis = i64::try_from(
        base.duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
        + offset_ms;
    let hex = format!("{millis:012x}");
    format!(
        "{}-{}-7000-8000-{:012x}",
        &hex[..8],
        &hex[8..12],
        offset_ms.unsigned_abs()
    )
}

#[cfg(unix)]
#[test]
fn a_new_codex_tab_starts_without_an_id_and_takes_the_session_codex_saves() {
    use std::os::unix::fs::PermissionsExt;
    let (_home, mut app) = test_app();
    let executable = app.workspace.join("fake-codex");
    std::fs::write(&executable, "#!/bin/sh\necho \"$@\"\nexec sleep 30\n").unwrap();
    std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
    app.ai.cli_status = vec![CliStatus {
        provider: CliProvider::Codex,
        installed: true,
        executable: Some(executable),
    }];
    // Codex used to be given an ID made through its app-server, which `codex resume` could
    // not open. It now starts plainly, in the workspace.
    app.with_ai(|ai, ui| ai.launch_cli(CliProvider::Codex, None, ui));
    let terminal = |app: &App| match app.workbench.active_tab() {
        Some(Tab::Terminal(terminal)) => (terminal.ai_session_id.clone(), terminal.title.clone()),
        _ => panic!("the Codex tab is not active"),
    };
    assert_eq!(terminal(&app), (None, "Codex".to_owned()));
    // Until Codex saves the session, the tab is not saved for restoring.
    assert!(app.build_session().ai_cli_panes.is_empty());

    let session = |id: String, cwd: &Path| CliSession {
        provider_id: "codex".into(),
        session_id: id,
        title: "fix the tests".into(),
        cwd: Some(cwd.display().to_string()),
        model: None,
        updated_at: None,
    };
    let now = std::time::SystemTime::now();
    let older = session(codex_id(now, -60_000), &app.workspace);
    let elsewhere = session(
        codex_id(now, 1_000),
        &app.workspace.with_file_name("elsewhere"),
    );
    let report = |sessions| {
        AppEvent::Ai(AiEvent::Sessions(DiscoveryReport {
            sessions,
            ..DiscoveryReport::default()
        }))
    };
    // A session from before the tab opened, or in another folder, is not this tab's.
    app.handle_background(report(vec![older.clone(), elsewhere.clone()]));
    assert_eq!(terminal(&app).0, None);

    // Two new sessions in the workspace could each be the tab's, so it takes neither.
    let first = session(codex_id(now, 1_000), &app.workspace);
    let second = session(codex_id(now, 2_000), &app.workspace);
    app.handle_background(report(vec![older.clone(), first.clone(), second]));
    assert_eq!(terminal(&app).0, None);

    app.handle_background(report(vec![older, elsewhere, first.clone()]));
    let (id, title) = terminal(&app);
    assert_eq!(id.as_deref(), Some(first.session_id.as_str()));
    assert_eq!(
        title,
        format!("Codex {}", crate::display::short_id(&first.session_id))
    );
    assert_eq!(app.build_session().ai_cli_panes.len(), 1);
}

fn many_sessions(app: &App, provider: CliProvider, count: usize) -> Vec<CliSession> {
    (0..count)
        .map(|index| CliSession {
            provider_id: provider.id().into(),
            session_id: format!("{}-{index:03}", provider.id()),
            title: format!("chat {index:03}"),
            cwd: Some(app.workspace.display().to_string()),
            model: None,
            // The first is the newest.
            updated_at: Some(format!(
                "2026-01-01T{:02}:{:02}:00Z",
                23 - index / 60,
                59 - index % 60
            )),
        })
        .collect()
}

fn report(provider: CliProvider, state: DiscoveryState, sessions: Vec<CliSession>) -> AppEvent {
    AppEvent::Ai(AiEvent::Provider(ProviderDiscovery {
        provider,
        state,
        sessions,
        error: None,
        notice: None,
    }))
}

fn shown_sessions(app: &App) -> Vec<String> {
    app.ai
        .rows()
        .into_iter()
        .filter_map(|row| match row {
            AgentRow::Session(index) => Some(app.ai.agent_sessions[index].session_id.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn agents_show_ten_sessions_each_and_more_on_request() {
    let (_home, mut app) = test_app();
    let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
    let claude = CliProvider::ClaudeCode;
    let sessions = many_sessions(&app, claude, 25);
    app.handle_background(report(claude, DiscoveryState::Ok, sessions.clone()));
    let codex = many_sessions(&app, CliProvider::Codex, 3);
    app.handle_background(report(CliProvider::Codex, DiscoveryState::Ok, codex));
    // Ten Claude sessions and every Codex one; only Claude has more.
    assert_eq!(shown_sessions(&app).len(), 13);
    assert_eq!(app.ai.rows()[11], AgentRow::More(claude, 15));
    assert_eq!(
        app.ai
            .rows()
            .iter()
            .filter(|row| matches!(row, AgentRow::More(..)))
            .count(),
        1
    );
    assert_eq!(
        app.ai.session_items().len(),
        28,
        "the picker lists them all"
    );

    // A refresh leaves the selection on the row, and Enter puts it on the first new session.
    app.ai.agent_row = 11;
    app.handle_background(report(claude, DiscoveryState::Ok, sessions));
    assert_eq!(app.ai.agent_row, 11);
    app.with_ai(|ai, ui| ai.handle_agents_key(key(KeyCode::Enter), ui));
    assert_eq!(
        app.with_ai(|ai, ui| ai.selected_session(ui)).unwrap().1,
        "claude-code-010"
    );
    assert_eq!(app.ai.rows()[21], AgentRow::More(claude, 5));

    // A click shows the rest.
    app.ai.agents_visible = true;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let screen = terminal.backend().to_string();
    assert!(screen.contains("Show 5 more (5 left)"), "{screen}");
    click_hit(&mut app, |hit| *hit == HitTarget::AgentMore(claude));
    assert_eq!(shown_sessions(&app).len(), 28);

    // Collapsing and expanding starts from ten again.
    app.with_ai(|ai, ui| ai.toggle_provider(claude, ui));
    app.with_ai(|ai, ui| ai.toggle_provider(claude, ui));
    assert_eq!(app.ai.rows()[11], AgentRow::More(claude, 15));

    // A search looks through the hidden ones too.
    app.ai.agent_query = "chat 02".into();
    assert_eq!(
        shown_sessions(&app),
        ["020", "021", "022", "023", "024"].map(|id| format!("claude-code-{id}"))
    );
}

#[test]
fn a_session_open_in_a_tab_shows_however_old_it_is() {
    let (_home, mut app) = test_app();
    let claude = CliProvider::ClaudeCode;
    let sessions = many_sessions(&app, claude, 25);
    app.handle_background(report(claude, DiscoveryState::Ok, sessions));
    app.ai.agent_row = 11;
    app.ai
        .set_open_sessions([(claude.id().to_owned(), "claude-code-020".to_owned())].into());
    assert_eq!(shown_sessions(&app).last().unwrap(), "claude-code-020");
    assert_eq!(app.ai.rows()[12], AgentRow::More(claude, 14));
    assert_eq!(app.ai.agent_row, 12, "the selection stays on Show more");
}

#[test]
fn the_newest_sessions_show_while_the_rest_are_listed() {
    let (_home, mut app) = test_app();
    let codex = CliProvider::Codex;
    app.ai.cli_status = vec![CliStatus {
        provider: codex,
        installed: true,
        executable: None,
    }];
    app.ai.agents_visible = true;
    app.ai.agents_loading = true;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(170, 40)).unwrap();
    let mut screen = |app: &mut App| {
        terminal.draw(|frame| app.draw(frame)).unwrap();
        terminal.backend().to_string()
    };
    let first = screen(&mut app);
    assert!(first.contains("Loading sessions…"), "{first}");

    let sessions = many_sessions(&app, codex, 25);
    app.handle_background(report(
        codex,
        DiscoveryState::Loading,
        sessions[..10].to_vec(),
    ));
    assert_eq!(shown_sessions(&app).len(), 10);
    assert!(screen(&mut app).contains("Codex (10+)"));

    app.handle_background(report(codex, DiscoveryState::Ok, sessions.clone()));
    assert!(screen(&mut app).contains("Codex (25)"));

    // Refreshing keeps the list as it is until the new one is complete.
    let stale = many_sessions(&app, codex, 30);
    app.handle_background(report(codex, DiscoveryState::Loading, stale));
    assert_eq!(app.ai.agent_sessions.len(), 25);
    app.handle_background(report(codex, DiscoveryState::Ok, sessions[..12].to_vec()));
    assert_eq!(app.ai.agent_sessions.len(), 12);
}
