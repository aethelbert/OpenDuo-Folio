"""The Folio look for every app the phone runs, from Folio's tokens (one palette):

- GTK 4 and libadwaita apps: ~/.config/gtk-4.0/gtk.css (libadwaita's colour variables and the
  older @define-color names): the interface's own colours for the style they are (light with
  Mica, the default), Night's or Paper's for the other one; duo-appearance keeps choosing which
  style, and Settings brings it along with the colours chosen;
- GTK 3 apps (and what follows GTK 3's colours: Firefox's widgets, Chromium in GTK mode):
  ~/.config/gtk-3.0/gtk.css, in the interface's colours;
- Qt and KDE apps: ~/.config/kdeglobals [Colors:*], in the interface's colours;
- no window buttons in title bars (the gestures close and move windows) and Folio's type, through
  gsettings; the values before are kept and put back by `remove`.

`apply` keeps any file of the owner's it replaces as NAME.before-folio and `remove` puts it
back. Stdlib only, run as the GUI user (duo-folio-theme).
"""

import json
import pathlib
from collections.abc import Callable

from . import tokens

MARK = "/* Folio theme (shell/duo-folio, duo-folio-theme): written by Folio, removed by it */\n"
FILES = (".config/gtk-4.0/gtk.css", ".config/gtk-3.0/gtk.css", ".config/kdeglobals")
STATE = ".local/state/duo-folio/theme.json"
SETTINGS = (
    ("org.gnome.desktop.wm.preferences", "button-layout", ":"),
    ("org.gnome.desktop.interface", "font-name", "'Inter 11'"),
)
FONT = "Inter, Manrope, Cantarell, sans-serif"


def interface() -> dict:
    """The look in the interface's colours (tokens.apply_colours), light or dark as they are:
    on a light ground the content and the cards are its brightest colour, the paper."""
    light = tokens.is_light()
    return {
        "window_bg": tokens.NIGHT,
        "window_fg": tokens.TEXT,
        "view_bg": tokens.RAISED if light else tokens.NIGHT,
        "card_bg": tokens.RAISED if light else tokens.SLAB,
        "raised": tokens.SLAB if light else tokens.RAISED,
        "dim": tokens.MIST,
        "accent_bg": tokens.TIDE,
        "accent": tokens.TIDE_LIGHT,
        "warning": tokens.AMBER,
    }


def dark() -> dict:
    """The dark look: the interface's colours if they are dark, else Night's with its accent."""
    if not tokens.is_light():
        return interface()
    return {
        "window_bg": "#0F1526",
        "window_fg": "#EEF1F7",
        "view_bg": "#0F1526",
        "card_bg": "#1B2440",
        "raised": "#263152",
        "dim": "#A3ADC2",
        "accent_bg": tokens.TIDE,
        "accent": tokens.mix(tokens.TIDE, "#FFFFFF", 0.35),
        "warning": tokens.AMBER,
    }


def light() -> dict:
    """The light look: the interface's colours if they are light, else paper with its accent."""
    if tokens.is_light():
        return interface()
    return {
        "window_bg": tokens.PAPER,
        "window_fg": tokens.INK,
        "view_bg": tokens.WRITING,
        "card_bg": "#FFFFFF",
        "raised": "#E8E2D4",
        "dim": tokens.PAPER_DIM,
        "accent_bg": tokens.TIDE,
        "accent": tokens.PAPER_TIDE,  # the accent as text on paper: darker if it is light
        "warning": tokens.AMBER,
    }


def _vars(p: dict) -> str:
    """libadwaita's colour variables (1.6+)."""
    pairs = {
        "accent-bg-color": p["accent_bg"],
        "accent-fg-color": tokens.on(p["accent_bg"]),
        "accent-color": p["accent"],
        "window-bg-color": p["window_bg"],
        "window-fg-color": p["window_fg"],
        "view-bg-color": p["view_bg"],
        "view-fg-color": p["window_fg"],
        "headerbar-bg-color": p["window_bg"],
        "headerbar-fg-color": p["window_fg"],
        "headerbar-backdrop-color": p["window_bg"],
        "headerbar-shade-color": "transparent",
        "sidebar-bg-color": p["card_bg"],
        "sidebar-fg-color": p["window_fg"],
        "secondary-sidebar-bg-color": p["card_bg"],
        "card-bg-color": p["card_bg"],
        "card-fg-color": p["window_fg"],
        "dialog-bg-color": p["card_bg"],
        "dialog-fg-color": p["window_fg"],
        "popover-bg-color": p["card_bg"],
        "popover-fg-color": p["window_fg"],
        "thumbnail-bg-color": p["card_bg"],
        "warning-bg-color": p["warning"],
        "window-radius": "0px",  # apps are square on the panels (the owner)
    }
    return "".join("  --%s: %s;\n" % kv for kv in pairs.items())


def _defines(p: dict) -> str:
    """The older named colours (libadwaita before 1.6, GTK 4 widgets that still read them)."""
    names = {
        "accent_bg_color": p["accent_bg"],
        "accent_color": p["accent"],
        "window_bg_color": p["window_bg"],
        "window_fg_color": p["window_fg"],
        "view_bg_color": p["view_bg"],
        "view_fg_color": p["window_fg"],
        "headerbar_bg_color": p["window_bg"],
        "headerbar_fg_color": p["window_fg"],
        "card_bg_color": p["card_bg"],
        "card_fg_color": p["window_fg"],
        "popover_bg_color": p["card_bg"],
        "dialog_bg_color": p["card_bg"],
        "sidebar_bg_color": p["card_bg"],
    }
    return "".join("@define-color %s %s;\n" % kv for kv in names.items())


def gtk4_css() -> str:
    shape = (
        "/* Folio's shapes: square windows, one 8 px radius for cards and buttons, the type */\n"
        "window, dialog, popover { font-family: " + FONT + "; }\n"
        "window { border-radius: 0; }\n"
        "button { border-radius: 8px; }\n"
        ".card, list.boxed-list, .boxed-list { border-radius: 8px; }\n"
        "headerbar { box-shadow: none; }\n"
    )
    return (
        MARK
        + _defines(interface())
        + ":root {\n"
        + _vars(interface())
        + "}\n"
        + "@media (prefers-color-scheme: dark) {\n:root {\n"
        + _vars(dark())
        + "}\n}\n"
        + "@media (prefers-color-scheme: light) {\n:root {\n"
        + _vars(light())
        + "}\n}\n"
        + shape
    )


def gtk3_css() -> str:
    p = interface()
    names = {
        "theme_bg_color": p["window_bg"],
        "theme_fg_color": p["window_fg"],
        "theme_base_color": p["view_bg"],
        "theme_text_color": p["window_fg"],
        "theme_selected_bg_color": p["accent_bg"],
        "theme_selected_fg_color": tokens.on(p["accent_bg"]),
        "insensitive_bg_color": p["card_bg"],
        "borders": p["raised"],
    }
    return MARK + "".join("@define-color %s %s;\n" % kv for kv in names.items())


def _rgb(hex_colour: str) -> str:
    h = hex_colour.lstrip("#")
    return ",".join(str(int(h[i : i + 2], 16)) for i in (0, 2, 4))


def kdeglobals() -> str:
    p = interface()
    groups = {
        "Window": (p["window_bg"], p["window_fg"]),
        "View": (p["view_bg"], p["window_fg"]),
        "Button": (p["raised"], p["window_fg"]),
        "Header": (p["window_bg"], p["window_fg"]),
        "Tooltip": (p["card_bg"], p["window_fg"]),
        "Complementary": (p["card_bg"], p["window_fg"]),
    }
    out = ["#" + MARK.strip("/* ").rstrip(" */\n"), "[General]", "ColorScheme=Folio", ""]
    for name, (bg, fg) in groups.items():
        out += [
            "[Colors:%s]" % name,
            "BackgroundNormal=%s" % _rgb(bg),
            "BackgroundAlternate=%s" % _rgb(p["card_bg"]),
            "ForegroundNormal=%s" % _rgb(fg),
            "ForegroundInactive=%s" % _rgb(p["dim"]),
            "DecorationFocus=%s" % _rgb(p["accent"]),
            "DecorationHover=%s" % _rgb(p["accent"]),
            "",
        ]
    out += [
        "[Colors:Selection]",
        "BackgroundNormal=%s" % _rgb(p["accent_bg"]),
        "ForegroundNormal=%s" % _rgb(tokens.on(p["accent_bg"])),
        "",
    ]
    return "\n".join(out)


CONTENT = {
    ".config/gtk-4.0/gtk.css": gtk4_css,
    ".config/gtk-3.0/gtk.css": gtk3_css,
    ".config/kdeglobals": kdeglobals,
}


def _ours(path: pathlib.Path) -> bool:
    try:
        return "Folio theme" in path.read_text().splitlines()[0]
    except (OSError, IndexError):
        return False


def applied(home: pathlib.Path) -> bool:
    """Whether the Folio look is on in `home` (Folio applies it at its first start there)."""
    return (home / STATE).exists()


def _write_files(home: pathlib.Path) -> None:
    for rel in FILES:
        path = home / rel
        backup = path.with_name(path.name + ".before-folio")
        if path.exists() and not _ours(path) and not backup.exists():
            path.rename(backup)
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(path.name + ".tmp-folio")
        tmp.write_text(CONTENT[rel]())
        tmp.replace(path)


def rewrite(home: pathlib.Path) -> bool:
    """The interface's colours changed: write the look's files again where it is on (the apps
    take it when they start again; GTK 4 apps that watch their stylesheet at once). Whether it
    was on."""
    if not applied(home):
        return False
    _write_files(home)
    return True


def apply(home: pathlib.Path, gsettings: Callable[..., str]) -> None:
    """Write the Folio look; keep what it replaces (once) to put back later."""
    _write_files(home)
    state = home / STATE
    saved = {}
    if state.exists():
        saved = json.loads(state.read_text())
    for schema, key, value in SETTINGS:
        if key not in saved:
            saved[key] = gsettings("get", schema, key).strip()
        gsettings("set", schema, key, value)
    state.parent.mkdir(parents=True, exist_ok=True)
    state.write_text(json.dumps(saved))


def remove(home: pathlib.Path, gsettings: Callable[..., str]) -> None:
    """Take the Folio look away and put back what was there before."""
    for rel in FILES:
        path = home / rel
        backup = path.with_name(path.name + ".before-folio")
        if _ours(path):
            path.unlink()
        if backup.exists() and not path.exists():
            backup.rename(path)
    state = home / STATE
    if state.exists():
        saved = json.loads(state.read_text())
        for schema, key, _value in SETTINGS:
            if saved.get(key):
                gsettings("set", schema, key, saved[key])
        state.unlink()
