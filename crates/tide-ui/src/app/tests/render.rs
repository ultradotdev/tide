use super::*;

#[test]
fn transient_write_feedback_keeps_space_when_document_metadata_is_long() {
    let (_home, mut app) = test_app();
    let file = app
        .workspace
        .join("an-extremely-long-file-name-that-must-not-hide-the-save-confirmation.rs");
    std::fs::write(&file, "content").unwrap();
    app.open_file(&file);
    app.set_status("Edited hunk staged; working file preserved");
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
    terminal.draw(|f| app.draw(f)).unwrap();
    let row = (0..120)
        .map(|x| terminal.backend().buffer()[(x, 39)].symbol())
        .collect::<String>();
    assert!(
        row.contains("Edited hunk staged") && row.contains("Ln 1, Col 1"),
        "{row}"
    );
}

#[test]
fn status_uses_active_document_selection_eol_and_settings_with_real_click_targets() {
    let (_home, mut app) = test_app();
    let file = app.workspace.join("status.rs");
    std::fs::write(&file, "hello\r\nworld\r\n").unwrap();
    app.open_file(&file);
    app.settings.set("editor.tabSize", serde_json::json!(8));
    app.settings
        .set("editor.insertSpaces", serde_json::json!(false));
    app.workbench
        .active_editor_mut()
        .unwrap()
        .document
        .set_selection(tide_core::Selection {
            anchor: Position::new(0, 0),
            active: Position::new(0, 3),
        });
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(160, 40)).unwrap();
    terminal.draw(|f| app.draw(f)).unwrap();
    let row = (0..160)
        .map(|x| terminal.backend().buffer()[(x, 39)].symbol())
        .collect::<String>();
    assert!(
        row.contains("Ln 1, Col 4")
            && row.contains("3 selected")
            && row.contains("Rust")
            && row.contains("Tab Size: 8")
            && row.contains("CRLF"),
        "{row}"
    );
    assert!(!row.contains("Files") && !row.contains("Agents"));
    click_hit(&mut app, |t| {
        *t == HitTarget::Command(Command::EditorGotoLine)
    });
    assert!(matches!(
        app.overlay.as_ref().unwrap().kind(),
        ModalKind::Prompt(PromptAction::GotoLine)
    ));
    app.overlay = None;
    app.new_file();
    terminal.draw(|f| app.draw(f)).unwrap();
    let row = (0..160)
        .map(|x| terminal.backend().buffer()[(x, 39)].symbol())
        .collect::<String>();
    assert!(
        row.contains("Untitled") && !row.contains("CRLF") && !row.contains("3 selected"),
        "{row}"
    );
}

#[test]
fn the_agents_footer_wraps_its_keys_and_errors_instead_of_clipping_them() {
    let (_home, mut app) = test_app();
    app.ai.agents_visible = true;
    app.focus = Focus::Agents;
    let footer = |app: &mut App| {
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let area = app.layout.agents_parts.unwrap().footer;
        let buffer = terminal.backend().buffer();
        (area.y..area.bottom())
            .map(|y| {
                (area.x..area.right())
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
    };
    let keys = footer(&mut app);
    assert!(keys.len() > 1, "{keys:?}");
    let text = keys.join(" ");
    for hint in ["/ search", "n new", "r refresh", "w workspace"] {
        assert!(text.contains(hint), "{hint} in {keys:?}");
    }

    app.ai.agents_error = Some("Codex native catalog: Codex app-server timed out".into());
    let error = footer(&mut app);
    let text = error.join(" ");
    assert!(text.contains("timed out"), "{error:?}");
    assert!(text.ends_with("r retry"), "{error:?}");

    // A long error is cut at three rows, visibly, and the list keeps its space.
    app.ai.agents_error = Some("word ".repeat(200));
    let long = footer(&mut app);
    assert_eq!(long.len(), 3, "{long:?}");
    assert!(long[2].ends_with('…'), "{long:?}");
}

#[test]
fn an_agent_status_wraps_instead_of_being_cut_off() {
    use tide_ai::cli::{CliProvider, DiscoveryState, ProviderDiscovery};
    let (_home, mut app) = test_app();
    app.ai.agents_visible = true;
    app.focus = Focus::Agents;
    let status = |app: &mut App, error: String| {
        app.ai.agent_reports.insert(
            CliProvider::Codex,
            ProviderDiscovery {
                provider: CliProvider::Codex,
                state: DiscoveryState::Error,
                sessions: Vec::new(),
                error: Some(error),
                notice: None,
            },
        );
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        let area = app
            .layout
            .hits
            .iter()
            .find(|(_, hit)| *hit == HitTarget::AgentStatus(CliProvider::Codex))
            .map(|(rect, _)| *rect)
            .unwrap();
        let buffer = terminal.backend().buffer();
        (area.y..area.bottom())
            .map(|y| {
                (area.x..area.right())
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim()
                    .to_owned()
            })
            .collect::<Vec<_>>()
    };
    let message = "Codex native catalog: Codex app-server metadata output limit exceeded";
    let lines = status(&mut app, message.into());
    assert!(lines.len() > 1, "{lines:?}");
    assert_eq!(lines.join(" "), message);

    // A very long one stops at four lines, visibly; Enter shows all of it.
    let lines = status(&mut app, "word ".repeat(200));
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert!(lines[3].ends_with('…'), "{lines:?}");
}

#[test]
fn constrained_workbench_frames_and_overlays_never_escape_the_viewport() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.split(SplitDirection::Vertical);
    app.ai.agents_visible = true;
    app.dock.visible = true;
    for (width, height) in [(1, 1), (10, 4), (20, 7), (40, 12), (82, 26)] {
        for focus in [
            Focus::Main,
            Focus::Sidebar,
            Focus::Agents,
            Focus::Dock,
            Focus::Status,
        ] {
            app.focus = focus;
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let bounds = Rect::new(0, 0, width, height);
            for (rect, hit) in &app.layout.hits {
                if !rect.is_empty() {
                    assert_eq!(rect.intersection(bounds), *rect, "{width}x{height} {hit:?}");
                }
            }
        }
    }
}

#[test]
fn word_wrap_renders_continuations_without_changing_content() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.sidebar_visible = false;
    let content = format!("{}END", "x".repeat(100));
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text(&content);
    app.settings
        .set("editor.wordWrap", serde_json::Value::String("off".into()));
    app.execute_command(Command::WorkbenchToggleWordWrap);
    let backend = ratatui::backend::TestBackend::new(50, 12);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let screen = (0..12)
        .map(|y| {
            (0..50)
                .map(|x| terminal.backend().buffer()[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    // A continuation may split the sentinel after a width change.
    assert!(
        screen
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .contains("END"),
        "{screen}"
    );
    assert_eq!(
        app.workbench.active_editor().unwrap().document.text(),
        content
    );
    assert!(app.workbench.active_editor().unwrap().word_wrap_enabled());
}

#[test]
fn renders_the_real_app() {
    let (_home, mut app) = test_app();
    app.new_file();
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("fn main() {}\n");
    let backend = ratatui::backend::TestBackend::new(100, 30);
    let mut terminal = ratatui::Terminal::new(backend).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    let text = crate::test_support::screen_text(&terminal);
    let rows = text.lines().collect::<Vec<_>>();
    let cells = |y: u16, x: u16, width: u16| {
        rows[y as usize]
            .chars()
            .skip(x as usize)
            .take(width as usize)
            .collect::<String>()
    };
    let sidebar = app.layout.sidebar.unwrap();
    assert!(
        cells(sidebar.y, sidebar.x, sidebar.width).starts_with(" ▼ Explorer"),
        "{text}"
    );
    let pane = first_pane(&app);
    let title = app.workbench.active_tab().unwrap().title();
    assert!(
        cells(pane.tab_bar.y, pane.tab_bar.x, pane.tab_bar.width).contains(&format!(" {title} ")),
        "{text}"
    );
    let first = cells(pane.content.y, pane.content.x, pane.content.width);
    let second = cells(pane.content.y + 1, pane.content.x, pane.content.width);
    let (number, code) = first.trim_start().split_once(' ').unwrap();
    assert_eq!(number, "1", "{first:?}");
    assert!(code.trim_start().starts_with("fn main() {}"), "{first:?}");
    assert_eq!(second.split_whitespace().next(), Some("2"), "{second:?}");
    assert!(!second.contains("fn"), "{second:?}");
    let cursor = app.workbench.active_editor().unwrap().cursor_screen();
    let (x, y) = cursor.expect("the focused editor shows its cursor");
    assert_eq!(y, pane.content.y + 1);
    assert_eq!(
        terminal.get_cursor_position().unwrap(),
        ratatui::layout::Position { x, y }
    );
}

fn first_pane(app: &App) -> PaneLayout {
    app.layout
        .main_items
        .iter()
        .find_map(|item| match item {
            MainItem::Pane(pane) => Some(*pane),
            MainItem::Divider(_) => None,
        })
        .expect("the workbench has a pane")
}

/// The region with keyboard focus draws at full strength; every other one recedes, and
/// only the focused region's edge takes the focus color.
#[test]
fn regions_without_focus_recede() {
    let (_home, mut app) = test_app();
    app.sidebar_visible = true;
    app.new_file();
    app.workbench
        .active_editor_mut()
        .unwrap()
        .insert_text("plain");
    app.split(SplitDirection::Vertical);
    app.dock.visible = true;
    let regions = app.regions;
    assert_ne!(regions.pane.background, regions.pane_unfocused.background);
    assert_ne!(regions.sidebar.sidebar, regions.sidebar_unfocused.sidebar);
    for focus in [Focus::Main, Focus::Sidebar, Focus::Dock, Focus::Status] {
        app.focus = focus;
        let buffer = drawn(&mut app, 160, 40);
        for item in &app.layout.main_items {
            match item {
                MainItem::Pane(pane) => {
                    let focused = focus == Focus::Main && pane.id == app.workbench.focused();
                    let probe = (pane.content.x + 2, pane.content.bottom() - 2);
                    let expected = regions.pane(focused);
                    assert_eq!(buffer[probe].bg, expected.background, "{focus:?}");
                    let tab = (pane.tab_bar.x..pane.tab_bar.right())
                        .map(|x| &buffer[(x, pane.tab_bar.y)])
                        .find(|cell| cell.modifier.contains(Modifier::BOLD))
                        .expect("an active tab");
                    assert_eq!(tab.fg, expected.tab_active_fg, "{focus:?}");
                    assert_eq!(Some(tab.underline_color), expected.tab_border);
                }
                MainItem::Divider(divider) => assert_eq!(
                    buffer[(divider.rect.x, divider.rect.y + 5)].fg,
                    regions.pane(focus == Focus::Main).divider,
                    "{focus:?}"
                ),
            }
        }
        let sidebar = app.layout.sidebar.unwrap();
        let expected = regions.sidebar(focus == Focus::Sidebar);
        let edge = &buffer[(sidebar.right() - 1, sidebar.y + 5)];
        assert_eq!((edge.fg, edge.bg), (expected.divider, expected.sidebar));
        let dock = app.layout.dock.unwrap();
        assert_eq!(
            buffer[(dock.x + 5, dock.y - 1)].fg,
            regions.pane(focus == Focus::Dock).dock_divider,
            "{focus:?}"
        );
        assert_eq!(
            buffer[(dock.x + 5, dock.bottom() - 1)].bg,
            regions.pane(focus == Focus::Dock).terminal_bg,
            "{focus:?}"
        );
    }
}

/// Each severity is underlined in its own color, receding with the pane, and the active
/// tab's underline is never taken for a diagnostic (which would draw it curly).
#[test]
fn diagnostics_are_underlined_by_severity_and_focus() {
    let (_home, mut app) = test_app();
    for theme in ["ultra-vivid", "ultra-broadcast"] {
        app.apply_theme(&app.themes.get(theme).cloned().unwrap());
        app.new_file();
        let editor = app.workbench.active_editor_mut().unwrap();
        editor.insert_text("aa bb cc dd");
        editor.set_diagnostic_ranges(
            (1..=4)
                .map(|severity| {
                    let start = usize::from(severity - 1) * 3;
                    let range =
                        tide_core::Range::new(Position::new(0, start), Position::new(0, start + 2));
                    (range, severity)
                })
                .collect(),
        );
        for focus in [Focus::Main, Focus::Sidebar] {
            app.focus = focus;
            drawn(&mut app, 120, 30);
            let palette = app.regions.pane(focus == Focus::Main);
            let found = app
                .layout
                .curly_cells
                .iter()
                .map(|(_, _, cell)| (cell.symbol(), cell.underline_color))
                .collect::<Vec<_>>();
            let expected = [
                ("a", palette.error),
                ("b", palette.warning),
                ("c", palette.info),
                ("d", palette.hint),
            ];
            assert_eq!(
                found,
                expected.iter().flat_map(|c| [*c, *c]).collect::<Vec<_>>(),
                "{theme} {focus:?}"
            );
        }
    }
}

/// A theme without region colors keeps its panes the same, whatever has focus.
#[test]
fn a_theme_without_region_colors_ignores_focus_in_content() {
    let (_home, mut app) = test_app();
    app.sidebar_visible = false;
    app.apply_theme(&app.themes.get("nord").cloned().unwrap());
    app.new_file();
    app.split(SplitDirection::Vertical);
    app.focus = Focus::Main;
    let buffer = drawn(&mut app, 100, 30);
    for item in &app.layout.main_items {
        match item {
            MainItem::Pane(pane) => assert_eq!(
                buffer[(pane.content.x + 2, pane.content.bottom() - 2)].bg,
                app.palette.background
            ),
            MainItem::Divider(divider) => {
                let cell = &buffer[(divider.rect.x, divider.rect.y + 5)];
                assert_eq!(
                    (cell.fg, cell.bg),
                    (app.palette.border, app.palette.background)
                );
            }
        }
    }
}

/// Key cells of the workbench, with the theme colors they are drawn in.
#[test]
fn workbench_regions_draw_in_theme_colors() {
    let (_home, app, terminal) = pinned_workbench(120, 40);
    let buffer = terminal.backend().buffer();
    let palette = app.palette;
    // Focus is in the main area, so the sidebar recedes.
    let side = app.regions.sidebar_unfocused;
    let sidebar = app.layout.sidebar.unwrap();
    let status = app.layout.status.unwrap();
    let pane = first_pane(&app);
    let find = |area: Rect, symbol: &str| {
        (area.x..area.right())
            .find(|x| buffer[(*x, area.y)].symbol() == symbol)
            .map(|x| (x, area.y))
            .unwrap_or_else(|| panic!("no {symbol:?} in {area:?}"))
    };
    let probes = [
        ("explorer header", find(sidebar, "E")),
        ("sidebar body", (sidebar.x + 1, sidebar.y + 6)),
        ("active tab", find(pane.tab_bar, "m")),
        ("line number", find(pane.content, "1")),
        ("status bar", find(status, ">")),
    ];
    let mut summary = String::new();
    for (name, (x, y)) in probes {
        let cell = &buffer[(x, y)];
        summary.push_str(&format!(
            "{name}: {:?} fg={:?} bg={:?} {:?}\n",
            cell.symbol(),
            cell.fg,
            cell.bg,
            cell.modifier
        ));
    }
    let cell = |(x, y): (u16, u16)| &buffer[(x, y)];
    assert!(app.layout.sections[0].focused);
    let header = cell(find(sidebar, "E"));
    assert_eq!(
        (header.fg, header.bg),
        (side.section_focused_fg, side.section_focused_bg)
    );
    assert!(header.modifier.contains(Modifier::BOLD));
    assert_eq!(cell((sidebar.x + 1, sidebar.y + 6)).bg, side.sidebar);
    assert_eq!(app.focus, Focus::Main);
    let host = app.regions.pane;
    let tab = cell(find(pane.tab_bar, "m"));
    assert_eq!((tab.fg, tab.bg), (host.tab_active_fg, host.tab_active));
    assert!(tab.modifier.contains(Modifier::BOLD));
    assert_ne!(
        cell(find(pane.content, "1")).fg,
        cell(find(pane.content, "=")).fg,
        "the gutter is not drawn like code"
    );
    // Word wrap is on by default; the cursor line still gets its background.
    assert_eq!(
        app.workbench
            .active_editor()
            .unwrap()
            .document
            .cursor()
            .position
            .line,
        0
    );
    assert_eq!(cell(find(pane.content, "1")).bg, palette.line_highlight);
    let item = cell(find(status, ">"));
    assert_eq!(
        (item.fg, item.bg),
        (palette.status_foreground, palette.status)
    );
    assert_ne!(palette.sidebar, palette.background);
    assert_ne!(palette.status, palette.background);
    insta::assert_snapshot!("workbench_styles_120x40", summary);
}

#[test]
fn snapshot_workbench_120x40() {
    insta::assert_snapshot!("app_120x40", snapshot_app(120, 40));
}

#[test]
fn snapshot_workbench_82x26() {
    insta::assert_snapshot!("app_82x26", snapshot_app(82, 26));
}

#[test]
fn snapshot_workbench_160x50() {
    insta::assert_snapshot!("app_160x50", snapshot_app(160, 50));
}

#[test]
fn snapshot_command_palette() {
    insta::assert_snapshot!(
        "modal_command_palette",
        snapshot_modal(120, 40, |app| app.open_command_palette())
    );
}

#[test]
fn snapshot_quick_open() {
    insta::assert_snapshot!(
        "modal_quick_open",
        snapshot_modal(120, 40, |app| {
            app.open_quick_open();
            app.settle();
        })
    );
}

#[test]
fn snapshot_goto_prompt() {
    insta::assert_snapshot!(
        "modal_goto_line",
        snapshot_modal(120, 40, |app| app.open_goto_prompt())
    );
}

#[test]
fn snapshot_save_as_browser() {
    insta::assert_snapshot!(
        "modal_save_as",
        snapshot_modal(120, 40, |app| {
            std::fs::write(app.workspace.join("README.md"), "# Tide").unwrap();
            app.open_save_as_prompt();
        })
    );
}

#[test]
fn snapshot_confirm() {
    insta::assert_snapshot!(
        "modal_confirm",
        snapshot_modal(120, 40, |app| {
            app.overlay = Some(modal::confirm(
                ConfirmAction::CloseDirty,
                "Unsaved Changes",
                "Discard changes in this tab?",
            ));
        })
    );
}

fn drawn(app: &mut App, width: u16, height: u16) -> ratatui::buffer::Buffer {
    let mut terminal =
        ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| app.draw(frame)).unwrap();
    terminal.backend().buffer().clone()
}

fn has_rgb(buffer: &ratatui::buffer::Buffer) -> bool {
    buffer.content.iter().any(|cell| {
        [cell.fg, cell.bg, cell.underline_color]
            .iter()
            .any(|color| matches!(color, ratatui::style::Color::Rgb(..)))
    })
}

#[test]
fn terminals_without_truecolor_get_the_256_color_palette() {
    let (_home, mut app) = test_app();
    assert!(has_rgb(&drawn(&mut app, 100, 30)));
    app.terminal = crate::display::TerminalTraits {
        truecolor: false,
        nerd_font: false,
        keyboard_protocol: false,
    };
    let buffer = drawn(&mut app, 100, 30);
    assert!(!has_rgb(&buffer));
    assert!(
        buffer
            .content
            .iter()
            .any(|cell| matches!(cell.bg, ratatui::style::Color::Indexed(16..)))
    );
    app.settings
        .set("tui.colorMode", serde_json::json!("truecolor"));
    assert!(has_rgb(&drawn(&mut app, 100, 30)));
    app.terminal = crate::display::TerminalTraits::FULL;
    app.settings.set("tui.colorMode", serde_json::json!("256"));
    assert!(!has_rgb(&drawn(&mut app, 100, 30)));
}

#[test]
fn icon_style_auto_follows_the_terminal() {
    let (_home, mut app) = test_app();
    assert_eq!(
        app.settings.get("tui.iconStyle"),
        Some(&serde_json::json!("auto"))
    );
    app.terminal.nerd_font = false;
    assert!(!app.nerd_icons());
    app.terminal.nerd_font = true;
    assert!(app.nerd_icons());
    app.settings
        .set("tui.iconStyle", serde_json::json!("ascii"));
    assert!(!app.nerd_icons());
    app.terminal.nerd_font = false;
    app.settings.set("tui.iconStyle", serde_json::json!("nerd"));
    assert!(app.nerd_icons());
}

#[test]
fn help_pages_render_as_formatted_text_that_fits_the_pane() {
    let (_home, mut app) = test_app();
    app.settings
        .set("editor.lineNumbers", serde_json::json!("on"));
    app.execute_command(Command::HelpWelcome);
    for width in [120, 70] {
        let buffer = drawn(&mut app, width, 40);
        let rows = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>();
        let screen = rows.join("\n");
        assert!(screen.contains("Welcome to Tide"), "{screen}");
        assert!(!screen.contains("# Welcome"), "{screen}");
        assert!(!screen.contains("| --- |"), "{screen}");
        assert!(!screen.contains("**"), "{screen}");
        let title = rows
            .iter()
            .find(|row| row.contains("Welcome to Tide"))
            .unwrap();
        assert!(
            !title
                .split("Welcome to Tide")
                .next()
                .unwrap()
                .chars()
                .any(|ch| ch.is_ascii_digit()),
            "no line numbers: {title}"
        );
        let editor = app.workbench.active_editor().unwrap();
        let laid_out = editor.help_width().unwrap();
        assert!(
            editor
                .document
                .lines()
                .iter()
                .all(|line| tide_core::display_width(line) <= laid_out),
            "every line fits {laid_out}"
        );
    }
}
