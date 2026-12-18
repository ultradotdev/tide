//! The built-in keybindings must never give one key two commands at once.

use super::super::input::eval_when_with;
use crate::app::canonical_key;
use std::collections::BTreeMap;
use tide_config::Keybinding;

/// Contexts that name where focus is. At most one holds at a time.
const FOCUS: &[&str] = &[
    "editorFocus",
    "fileTreeFocus",
    "gitPanelFocus",
    "outlinePanelFocus",
    "timelinePanelFocus",
    "sqlEditorFocus",
    "queryResultsFocus",
    "agentsFocus",
    "terminalFocus",
];

/// Contexts that can hold alongside any focus.
const STATE: &[&str] = &[
    "modalFocus",
    "editorHasSelection",
    "editorHasMultipleCursors",
];

fn default_bindings() -> Vec<Keybinding> {
    let mut bindings = tide_config::builtin::keybindings();
    crate::catalog::install_bindings(&mut bindings);
    bindings
}

/// Every combination of one focus (or none) and the independent states.
fn contexts() -> Vec<(Option<&'static str>, Vec<&'static str>)> {
    let focuses = std::iter::once(None).chain(FOCUS.iter().copied().map(Some));
    focuses
        .flat_map(|focus| {
            (0..1u32 << STATE.len()).map(move |mask| {
                let states = STATE
                    .iter()
                    .enumerate()
                    .filter(|(bit, _)| mask & (1 << bit) != 0)
                    .map(|(_, name)| *name)
                    .collect();
                (focus, states)
            })
        })
        .collect()
}

#[test]
fn every_when_context_is_known_to_this_test() {
    for binding in default_bindings() {
        let Some(when) = binding.when.as_deref() else {
            continue;
        };
        for name in when
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .filter(|name| !name.is_empty())
        {
            assert!(
                FOCUS.contains(&name) || STATE.contains(&name),
                "{} uses `{name}`; add it to FOCUS or STATE in this test",
                binding.key
            );
        }
    }
}

/// Each key that runs two different commands in some context, described.
fn conflicts(bindings: &[Keybinding]) -> Vec<String> {
    let mut by_key: BTreeMap<String, Vec<&Keybinding>> = BTreeMap::new();
    for binding in bindings {
        by_key
            .entry(canonical_key(&binding.key))
            .or_default()
            .push(binding);
    }
    let mut conflicts = Vec::new();
    for (key, bindings) in &by_key {
        // Bindings without a context apply everywhere, and the last one silently wins.
        let global: Vec<_> = bindings.iter().filter(|b| b.when.is_none()).collect();
        if global.iter().any(|b| b.command != global[0].command) {
            let commands: Vec<_> = global.iter().map(|b| b.command.as_str()).collect();
            conflicts.push(format!("{key}: {commands:?} everywhere"));
        }
        // A binding with a context beats one without, but between two with contexts that
        // hold at once, the last one silently wins.
        let scoped: Vec<_> = bindings.iter().filter(|b| b.when.is_some()).collect();
        for (focus, states) in contexts() {
            let active = |name: &str| Some(name) == focus || states.contains(&name);
            let applying: Vec<_> = scoped
                .iter()
                .filter(|b| eval_when_with(b.when.as_deref().unwrap(), &active))
                .collect();
            if applying.iter().any(|b| b.command != applying[0].command) {
                let found: Vec<_> = applying
                    .iter()
                    .map(|b| format!("{} when {}", b.command, b.when.as_deref().unwrap()))
                    .collect();
                let conflict = format!("{key}: {found:?}");
                if !conflicts.contains(&conflict) {
                    conflicts.push(conflict);
                }
            }
        }
    }
    conflicts
}

#[test]
fn no_key_runs_two_commands_in_the_same_context() {
    let conflicts = conflicts(&default_bindings());
    assert!(
        conflicts.is_empty(),
        "keys bound to two commands at once:\n{}",
        conflicts.join("\n")
    );
}

#[test]
fn the_conflict_check_finds_overlapping_and_global_duplicates() {
    let binding = |key: &str, command: &str, when: Option<&str>| Keybinding {
        key: key.into(),
        command: command.into(),
        when: when.map(Into::into),
        args: None,
    };
    let bindings = [
        // Overlap: both hold while editing with no dialog open.
        binding("ctrl+alt+up", "editor.addCursorAbove", Some("editorFocus")),
        binding(
            "ctrl+alt+up",
            "editor.cursorLineStart",
            Some("editorFocus && !modalFocus"),
        ),
        // Two global bindings for one key.
        binding("ctrl+j", "file.save", None),
        binding("ctrl+j", "file.open", None),
        // Not conflicts: separate focuses, the same command twice, and a context
        // binding over a global one.
        binding(
            "ctrl+alt+down",
            "editor.addCursorBelow",
            Some("editorFocus"),
        ),
        binding(
            "ctrl+alt+down",
            "workbench.focusPaneDown",
            Some("!editorFocus"),
        ),
        binding("ctrl+b", "file.save", None),
        binding("ctrl+b", "file.save", None),
        binding("ctrl+m", "file.save", None),
        binding("ctrl+m", "file.open", Some("fileTreeFocus")),
    ];
    let found = conflicts(&bindings);
    assert_eq!(found.len(), 2, "{found:#?}");
    assert!(
        found[0].starts_with("ctrl+arrowup:") || found[0].starts_with("alt+ctrl+arrowup:"),
        "{found:#?}"
    );
    assert!(found[1].contains("everywhere"), "{found:#?}");
}
