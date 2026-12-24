#!/usr/bin/env python3
"""Build Tide's Ultra Vivid and Ultra Broadcast themes from ultra-design-tokens.

Usage: scripts/import-ultra-themes.py <path to an ultra-design-tokens checkout>

Writes config/themes/ultra-<palette>.json and
config/syntax-themes/ultra-<palette>.json for each palette below, and prints
the source and output hashes to record in config/theme-provenance.json and
config/theme-syntax-provenance.json. Ultra Dusk is not built here: Tide's copy
comes from docs/theme-builder/ultra-dusk-design-response.json.
"""

import hashlib
import json
import sys
from pathlib import Path

PALETTES = ["vivid", "broadcast"]

# Tide theme key -> design token (dotted key in themes/<palette>.json). These
# are the keys Tide reads (crates/tide-ui/src/palette.rs); every value comes
# from a token, so a token missing from the design system stops the import.
COLORS = {
    "editor.background": "editor.background",
    "editor.foreground": "editor.foreground",
    "editor.selectionBackground": "editor.selection",
    "editor.lineHighlightBackground": "editor.line-highlight",
    "editorBracketMatch.background": "editor.bracket-match",
    "editorCursor.foreground": "editor.cursor",
    "editorLineNumber.foreground": "editor.line-number",
    "editorLineNumber.activeForeground": "editor.line-number-active",
    "editorWidget.background": "chrome.popover-background",
    "editorWidget.foreground": "chrome.menu-foreground",
    "editorWidget.border": "chrome.popover-border",
    "sideBar.background": "surface.substrate",
    "sideBarSectionHeader.background": "surface.crest",
    "sideBarSectionHeader.foreground": "text.primary",
    "panel.border": "border.default",
    "focusBorder": "chrome.pane-divider-active",
    "tab.activeBackground": "chrome.tab-active-background",
    "tab.activeForeground": "chrome.tab-active-foreground",
    "tab.inactiveBackground": "chrome.tab-inactive-background",
    "tab.inactiveForeground": "chrome.tab-inactive-foreground",
    "statusBar.background": "chrome.statusbar-background",
    "statusBar.foreground": "chrome.statusbar-foreground",
    "statusBarItem.errorBackground": "role.danger.fill",
    "input.background": "control.input-background",
    "input.foreground": "control.input-foreground",
    "button.background": "role.primary.fill",
    "button.foreground": "role.primary.on-fill",
    "successForeground": "role.confirm.fill",
    "list.activeSelectionBackground": "state.surface-selected",
    "list.activeSelectionForeground": "text.primary",
    "descriptionForeground": "text.secondary",
    "editorError.foreground": "diagnostic.error-foreground",
    "editorWarning.foreground": "diagnostic.warning-foreground",
    "editorInfo.foreground": "diagnostic.info-foreground",
    "editorHint.foreground": "diagnostic.hint-foreground",
    "gitDecoration.addedResourceForeground": "vcs.added-foreground",
    "gitDecoration.modifiedResourceForeground": "vcs.modified-foreground",
    "gitDecoration.deletedResourceForeground": "vcs.removed-foreground",
    "gitDecoration.untrackedResourceForeground": "vcs.untracked",
    "terminal.background": "terminal.background",
    "terminal.foreground": "terminal.foreground",
}

ANSI = [
    "Black", "Red", "Green", "Yellow", "Blue", "Magenta", "Cyan", "White",
    "BrightBlack", "BrightRed", "BrightGreen", "BrightYellow", "BrightBlue",
    "BrightMagenta", "BrightCyan", "BrightWhite",
]


class Dim:
    """A color with no unfocused token: the design system's DIM rule (FOCUS.md)."""

    def __init__(self, token):
        self.token = token


# Overrides of COLORS per region and focus state, from the tokens' FOCUS.md. Keys that
# are not in COLORS are read only from here: the region's edge (`editorGroup.border`,
# `sideBar.border`, `dock.border`), the active tab's underline, the scrollbar and the
# section header states.
UNFOCUSED_INK = {
    "editorError.foreground": Dim("diagnostic.error-foreground"),
    "editorWarning.foreground": Dim("diagnostic.warning-foreground"),
    "editorInfo.foreground": Dim("diagnostic.info-foreground"),
    "editorHint.foreground": Dim("diagnostic.hint-foreground"),
    "gitDecoration.addedResourceForeground": Dim("vcs.added-foreground"),
    "gitDecoration.modifiedResourceForeground": Dim("vcs.modified-foreground"),
    "gitDecoration.deletedResourceForeground": Dim("vcs.removed-foreground"),
    "gitDecoration.untrackedResourceForeground": Dim("vcs.untracked"),
}

REGIONS = {
    "pane": {
        "editorGroup.border": "chrome.pane-divider-active",
        "dock.border": "chrome.dock-divider-focused",
        "tab.activeBorder": "chrome.tab-active-border",
        "scrollbar.background": "chrome.scrollbar-track",
        "scrollbarSlider.background": "chrome.scrollbar-thumb",
        "sideBar.background": "chrome.minimap-background",
    },
    "pane.unfocused": {
        "editor.background": "editor.background-unfocused",
        "editor.foreground": "editor.foreground-unfocused",
        "editor.selectionBackground": "editor.selection-inactive",
        "editor.lineHighlightBackground": "editor.line-highlight-unfocused",
        "editorBracketMatch.background": Dim("editor.bracket-match"),
        "editorCursor.foreground": "editor.cursor-unfocused",
        "editorLineNumber.foreground": "editor.line-number-unfocused",
        "editorLineNumber.activeForeground": "editor.line-number-active-unfocused",
        "focusBorder": "editor.cursor-unfocused",
        "panel.border": Dim("border.default"),
        "descriptionForeground": "chrome.pane-header-foreground-unfocused",
        "list.activeSelectionBackground": "editor.selection-inactive",
        "list.activeSelectionForeground": "editor.foreground-unfocused",
        "terminal.background": "terminal.background-unfocused",
        "terminal.foreground": "terminal.foreground-unfocused",
        "editorGroup.border": "chrome.pane-divider",
        "dock.border": "chrome.dock-divider",
        "tab.activeBackground": "chrome.tab-active-background-unfocused",
        "tab.activeForeground": "chrome.tab-active-foreground-unfocused",
        "tab.activeBorder": "chrome.tab-active-border-unfocused",
        "tab.inactiveBackground": "chrome.tab-inactive-background-unfocused",
        "tab.inactiveForeground": "chrome.tab-inactive-foreground-unfocused",
        "scrollbar.background": "chrome.scrollbar-track-unfocused",
        "scrollbarSlider.background": "chrome.scrollbar-thumb-unfocused",
        "sideBar.background": "chrome.minimap-background-unfocused",
        **UNFOCUSED_INK,
    },
    "sidebar": {
        "sideBar.background": "chrome.sidebar-background",
        "sideBar.border": "chrome.sidebar-divider-focused",
        "editor.foreground": "chrome.sidebar-foreground",
        "editorLineNumber.foreground": "chrome.sidebar-secondary-foreground",
        "descriptionForeground": "chrome.sidebar-footer-foreground",
        "list.activeSelectionBackground": "chrome.sidebar-list-selected-background",
        "list.activeSelectionForeground": "chrome.sidebar-list-selected-foreground",
        "sideBarSectionHeader.background": "chrome.sidebar-section-header-background",
        "sideBarSectionHeader.foreground": "chrome.sidebar-section-header-foreground",
        "sideBarSectionHeader.activeBackground": "chrome.sidebar-section-header-active-background",
        "sideBarSectionHeader.activeForeground": "chrome.sidebar-section-header-active-foreground",
        "sideBarSectionHeader.collapsedForeground": "chrome.sidebar-section-header-collapsed-foreground",
        "scrollbar.background": "chrome.scrollbar-track",
        "scrollbarSlider.background": "chrome.scrollbar-thumb",
    },
    "sidebar.unfocused": {
        "sideBar.background": "chrome.sidebar-background-unfocused",
        "sideBar.border": "chrome.sidebar-divider",
        "panel.border": Dim("border.default"),
        "editor.foreground": "chrome.sidebar-foreground-unfocused",
        "editorCursor.foreground": "chrome.sidebar-secondary-foreground-unfocused",
        "editorLineNumber.foreground": "chrome.sidebar-secondary-foreground-unfocused",
        "descriptionForeground": "chrome.sidebar-footer-foreground-unfocused",
        "list.activeSelectionBackground": "chrome.sidebar-list-selected-background-unfocused",
        "list.activeSelectionForeground": "chrome.sidebar-list-selected-foreground-unfocused",
        "sideBarSectionHeader.background": "chrome.sidebar-section-header-background-unfocused",
        "sideBarSectionHeader.foreground": "chrome.sidebar-section-header-foreground-unfocused",
        "sideBarSectionHeader.activeBackground": "chrome.sidebar-section-header-background-unfocused",
        "sideBarSectionHeader.activeForeground": "chrome.sidebar-section-header-foreground-unfocused",
        "sideBarSectionHeader.collapsedForeground": "chrome.sidebar-section-header-collapsed-foreground-unfocused",
        "scrollbar.background": "chrome.scrollbar-track-unfocused",
        "scrollbarSlider.background": "chrome.scrollbar-thumb-unfocused",
        **UNFOCUSED_INK,
    },
}

# What DIM pulls towards in each region.
DIM_TOWARDS = {
    "pane.unfocused": "editor.background-unfocused",
    "sidebar.unfocused": "chrome.sidebar-background-unfocused",
}


def ansi_token(name):
    bright = name.startswith("Bright")
    base = name.removeprefix("Bright").lower()
    return f"terminal.ansi-{'bright-' if bright else ''}{base}"


def oklab(color):
    r, g, b = (int(color[i:i + 2], 16) / 255 for i in (1, 3, 5))
    r, g, b = (c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in (r, g, b))
    l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    return (
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    )


def dim(color, background, keep):
    """DIM(c, B) = B + K * (c - B) in OKLab, as FOCUS.md defines it."""
    L, a, b = (bg + keep * (fg - bg) for fg, bg in zip(oklab(color), oklab(background)))
    l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3
    m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3
    s = (L - 0.0894841775 * a - 1.2914855480 * b) ** 3
    linear = (
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    )
    out = "#"
    for c in linear:
        c = min(1, max(0, c))
        c = 12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055
        out += f"{round(min(1, max(0, c)) * 255):02x}"
    return out


def unfocused_token_colors(source, data):
    """The unfocused rules, checked: same rules in the same order, one color per color,
    and every color what our DIM gives, so the colors dimmed here match the exports."""
    tokens, focused, unfocused = data["tokens"], data["tokenColors"], data["tokenColorsUnfocused"]
    background, keep = tokens["editor.background-unfocused"], float(tokens["focus.dim-keep"])
    if len(focused) != len(unfocused):
        sys.exit(f"{source}: tokenColorsUnfocused does not match tokenColors")
    for rule, dimmed in zip(focused, unfocused):
        color, expected = rule["settings"].get("foreground"), dimmed["settings"].get("foreground")
        if rule["scope"] != dimmed["scope"]:
            sys.exit(f"{source}: tokenColorsUnfocused has other scopes at {rule['scope']}")
        if color and dim(color, background, keep) != expected:
            sys.exit(f"{source}: {color} dims to {dim(color, background, keep)}, not {expected}")
    return unfocused


def region_colors(source, tokens):
    keep = float(tokens["focus.dim-keep"])
    regions = {}
    for region, roles in REGIONS.items():
        colors = {}
        for key, value in roles.items():
            token = value.token if isinstance(value, Dim) else value
            if token not in tokens:
                sys.exit(f"{source}: no token {token} for {region} {key}")
            colors[key] = tokens[token]
            if isinstance(value, Dim):
                colors[key] = dim(tokens[token], tokens[DIM_TOWARDS[region]], keep)
        if region == "sidebar.unfocused":
            # Tide's own file icons take these. Terminals never draw with this region.
            for name in ANSI:
                colors[f"terminal.ansi{name}"] = dim(
                    tokens[ansi_token(name)], tokens[DIM_TOWARDS[region]], keep)
        regions[region] = colors
    return regions


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n")


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    source = Path(sys.argv[1])
    root = Path(__file__).resolve().parent.parent
    for palette in PALETTES:
        source_file = source / "themes" / f"{palette}.json"
        data = json.loads(source_file.read_text())
        tokens = data["tokens"]
        colors = {}
        for key, token in COLORS.items():
            if token not in tokens:
                sys.exit(f"{source_file}: no token {token} for {key}")
            colors[key] = tokens[token]
        for name in ANSI:
            colors[f"terminal.ansi{name}"] = tokens[ansi_token(name)]
        theme_id = f"ultra-{palette}"
        theme_file = root / "config" / "themes" / f"{theme_id}.json"
        syntax_file = root / "config" / "syntax-themes" / f"{theme_id}.json"
        write_json(theme_file, {
            "name": data["name"],
            "type": data["type"],
            "colors": colors,
            "tokenColors": data["tokenColors"],
            "regionColors": region_colors(source_file, tokens),
            "unfocusedTokenColors": unfocused_token_colors(source_file, data),
        })
        write_json(syntax_file, {"themeId": theme_id, "tokenColors": data["tokenColors"]})
        print(f"{theme_id}: tokens v{data['version']}")
        print(f"  source {source_file.name} sha256 {sha256(source_file)}")
        print(f"  {theme_file.relative_to(root)} sha256 {sha256(theme_file)}")
        print(f"  {syntax_file.relative_to(root)} sha256 {sha256(syntax_file)}")


if __name__ == "__main__":
    main()
