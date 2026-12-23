# Tide by Ultra.dev

_v0.14.4_

## Terminal-Native Agentic IDE

**Code, Git, databases, terminal, editing, agent CLIs and more, all in one terminal-native workspace.**

Tide combines a code editor, Git tools, PostgreSQL, shells and external coding agents in a persistent terminal workspace. The application is a native Rust executable, and its maintainer tooling is a Rust `cargo xtask` crate.

![Tide editing a Rust project: Explorer and Source Control on the left, the editor with uncommitted changes marked in the gutter, a terminal running the program below it, and the Agents sidebar on the right](docs/images/tide-workspace.png)

Releases for macOS and Linux are published on [GitHub Releases](https://github.com/ultradotdev/tide/releases).

## Install

Prebuilt releases support macOS 14 or later (Apple silicon and Intel) and Linux with glibc 2.35 or later (Ubuntu 22.04 and newer, ARM64 and x64). macOS executables are Developer ID signed and notarized. Every release archive is listed in the release's `SHA256SUMS` and has a GitHub build attestation; Linux executables are not code-signed.

Older Linux distributions and musl-based ones such as Alpine can't run the prebuilt Linux builds; [build from source](#build-from-source) there instead. Windows isn't supported yet: install the Linux build inside [WSL](https://learn.microsoft.com/windows/wsl/install) and run Tide from a WSL terminal.

### Homebrew (macOS and Linux)

```sh
brew install ultradotdev/tap/tide
brew update && brew upgrade tide  # Update
brew uninstall tide               # Remove; settings, sessions and history are kept
```

Homebrew owns that copy: run from it, `tide --uninstall` refuses and names `brew uninstall tide` instead. Use one installation method at a time, so a single `tide` is on your PATH.

### Install script

```sh
curl -fsSL https://github.com/ultradotdev/tide/releases/latest/download/install.sh | sh
```

The script installs the latest GitHub release into `~/.local/lib/tide/releases/` with the launcher `~/.local/bin/tide`. It checks the archive against the release's `SHA256SUMS`, on macOS the Developer ID signature and Apple notarization, and, when an authenticated GitHub CLI (`gh`) is available, the GitHub build attestation. To install a specific version, run that release's script with its version:

```sh
curl -fsSL https://github.com/ultradotdev/tide/releases/download/v0.14.4/install.sh | sh -s -- --version 0.14.4
```

Re-run the script to update; the previous release is retained for `install.sh --rollback`. Remove a script installation with `tide --uninstall` (add `--purge` to also remove Tide user data after confirmation), or `curl -fsSL https://github.com/ultradotdev/tide/releases/latest/download/uninstall.sh | sh`.

### Build from source

Requirements: Git, the pinned Rust toolchain in `rust-toolchain.toml`, a C compiler/linker, and macOS or Linux. On macOS install Xcode Command Line Tools. Linux source builds need the usual C development tools and headers.

From this checkout:

```sh
cargo build --locked --release -p tide
./target/release/tide .
```

Or let Cargo build and install it to `~/.cargo/bin` in one step. The `tide` crate on crates.io is an unrelated project, so install from this repository:

```sh
cargo install --locked --git https://github.com/ultradotdev/tide tide
```

Use the optimized release build for everyday use. `cargo run --locked -p tide -- .` runs a debug build, which has substantially more runtime overhead. The executable embeds its configuration catalogs, syntax grammars and themes and needs no separate runtime.

To install a source build through the same managed installer:

```sh
./install-from-source.sh
# Or install an already built, trusted local executable:
./install.sh --binary "$PWD/target/release/tide"
~/.local/bin/tide .
```

Managed installs use `~/.local/lib/tide/releases/` and `~/.local/bin/tide`. Each update retains the previous active build. The installer refuses foreign launchers, changed payloads and concurrent activation. Local installs leave shell startup files unchanged. Add `~/.local/bin` to your PATH if needed.

```sh
./install.sh --rollback
tide --uninstall             # Keeps settings, sessions, history and credentials
tide --uninstall --purge     # Requires confirmation before removing Tide user data
```

See [getting started](docs/getting-started.md) for prefixes, rollback and where Tide keeps your data.

## In the workspace

- **Edit:** syntax highlighting, undo/redo, multicursor editing, folding, find/replace, word wrap, minimap, outline and installed language servers.
- **Arrange:** split main panes, move tabs, resize/collapse sidebars and the terminal dock, scroll overflowing tabs or choose from the tab menu.
- **Navigate:** Explorer file-type icons, folder expansion, proportional scrollbars, Source Control, Timeline and provider accordions.
- **Use Git:** review diffs, stage, unstage, commit, inspect history and run repository actions from the palette. Discard and other destructive operations request confirmation.
- **Query PostgreSQL:** saved connections, schema browsing, SQL completion, history/favorites, sortable results, export and eligible row changes. Results currently occupy the lower part of their SQL tab.
- **Run real tools:** shells and external coding agents share the native PTY and terminal emulator. Their authentication and native history stay provider-owned.
- **Choose a theme:** 13 built-in themes, Ultra Dusk by default, plus user theme files. See [theme attribution](docs/THEME_ATTRIBUTION.md).

| External CLI | Executable |
| --- | --- |
| Claude Code | `claude` |
| Codex | `codex` |
| Gemini CLI | `gemini` |
| Antigravity CLI | `agy` |
| OpenCode | `opencode` |

## Start here

1. Open a repository with `tide .`.
2. Use `Ctrl+P` to find a file and `Ctrl+S` to save it.
3. Open the command palette with `Ctrl+K`. `Ctrl+Shift+P` and `F1` also work. While a terminal has focus, every Ctrl+letter key goes to the program running there, so use `F1`.
4. Use `F6` to cycle regions and `F7` / `F8` to cycle main panes. Split panes and move tabs through their menus or palette commands.
5. Open a shell, a query, or an available agent from Add Tab. The Agents sidebar groups workspace sessions by provider and focuses sessions already open.

The [generated keyboard reference](docs/reference/keyboard-shortcuts.md) lists effective defaults, including context-specific controls and terminal-safe alternatives. The [command reference](docs/reference/commands.md) lists routed commands and compatibility aliases.

## Measurements

The 0.10.0 release was measured with Rust 1.97.1 release builds, a 4,377,826-byte Rust fixture and 100 cursor-movement samples:

| CI runner | First frame | Cursor latency, p95 | Palette opening |
| --- | --- | --- | --- |
| macOS ARM64 | 91.94 ms | 1.20 ms | 1.77 ms |
| Linux x64 | 80.32 ms | 1.39 ms | 1.77 ms |

These are synthetic fixture measurements on shared CI runners. They are not a controlled benchmark or a promise about every machine. Reproduce the workload after building with `cargo xtask measure-rust-performance --binary target/release/tide`.

| 0.10.0 target | Executable | Download archive |
| --- | --- | --- |
| macOS ARM64, signed | 25.92 MiB | 10.02 MiB |
| macOS x64, signed | 27.09 MiB | 10.80 MiB |
| Linux ARM64 | 29.52 MiB | 11.29 MiB |
| Linux x64 | 30.80 MiB | 11.19 MiB |

## Privacy

Tide has no telemetry and no account. The only network request it makes on its own is the update check: at most once a day, at startup, one HTTPS request to GitHub for the latest release. Set `update.checkAutomatically` to `false` in your settings, or `TIDE_NO_UPDATE_CHECK=1` in the environment, to turn it off. The tools you run inside Tide, such as language servers, Git remotes, databases and agent CLIs, make their own connections.

## Documentation

- [Getting started and installation](docs/getting-started.md)
- [Workbench](docs/features/workbench.md), [editor](docs/features/editor.md), [Git](docs/features/git.md), [terminal](docs/features/terminal.md)
- [PostgreSQL](docs/features/postgresql.md), [external agents](docs/features/ai.md), [themes](docs/features/themes.md)
- [Configuration and storage](docs/reference/configuration.md), [troubleshooting](docs/troubleshooting.md)
- [Architecture](docs/architecture/overview.md), [contributing](CONTRIBUTING.md), [security policy](SECURITY.md)
- Release notes: [0.14.4](docs/v0.14.4.md), [0.14.3](docs/v0.14.3.md), [0.14.2](docs/v0.14.2.md), [0.14.1](docs/v0.14.1.md), [0.14.0](docs/v0.14.0.md), [0.13.2](docs/v0.13.2.md), [0.13.1](docs/v0.13.1.md), [0.13.0](docs/v0.13.0.md), [0.12.2](docs/v0.12.2.md), [0.12.1](docs/v0.12.1.md), [0.12.0](docs/v0.12.0.md), [0.11.1](docs/v0.11.1.md), [0.11.0](docs/v0.11.0.md), [0.10.0](docs/v0.10.0.md)

## Development

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

Maintainer documentation, release and verification tooling runs through `cargo xtask` (`cargo xtask --help` lists every task). See [CONTRIBUTING.md](CONTRIBUTING.md) for generation and validation.

Tide is licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE).
