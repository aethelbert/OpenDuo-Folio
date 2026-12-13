"""The Folio look for every app the phone runs, from Folio's theme (one palette, one type):

- GTK 4 and libadwaita apps: ~/.config/gtk-4.0/gtk.css: libadwaita's colour variables, the
  theme's corners and type, and what its buttons, fields and cards are made of (material.py).
  The colours are the theme's light ones in a light app and its dark ones in a dark app, also
  while it runs (`live`): duo-appearance says which;
- GTK 3 apps (and what follows GTK 3's colours: Firefox's widgets, Chromium in GTK mode):
  ~/.config/gtk-3.0/gtk.css, in the interface's colours;
- Qt and KDE apps: ~/.config/kdeglobals [Colors:*] and the font, as the interface is;
- no window buttons in title bars (the gestures close and move windows) and the theme's type,
  through gsettings; the values before are kept and put back by `remove`.

`apply` keeps any file of the owner's it replaces as NAME.before-folio and `remove` puts it
back; `refresh` writes it all again when the theme is another. Stdlib only, run as the GUI user
(duo-folio-theme).
"""

import json
import pathlib
from collections.abc import Callable

from . import material, style, tokens

MARK = "/* Folio theme (shell/duo-folio, duo-folio-theme): written by Folio, removed by it */\n"
FILES = (".config/gtk-4.0/gtk.css", ".config/gtk-3.0/gtk.css", ".config/kdeglobals")
STATE = ".local/state/duo-folio/theme.json"


def settings() -> tuple:
    """(schema, key, value) of what goes through gsettings."""
    family = tokens.LOOK.font
    size = 10 if "Mono" in family else 11  # its letters are wide
    return (
        ("org.gnome.desktop.wm.preferences", "button-layout", ":"),
        ("org.gnome.desktop.interface", "font-name", "'%s %d'" % (family, size)),
    )


def palette(t: dict) -> dict:
    """An app's colours from a scheme's tokens (tokens.all_tokens): on a light ground the content
    and the cards are its brightest colour."""
    light = tokens.is_light_ground(t["OFF"])
    return {
        "window_bg": t["NIGHT"],
        "window_fg": t["TEXT"],
        "view_bg": t["RAISED"] if light else t["NIGHT"],
        "card_bg": t["RAISED"] if light else t["SLAB"],
        "raised": t["SLAB"] if light else t["RAISED"],
        "dim": t["MIST"],
        "accent_bg": t["TIDE"],
        "accent_fg": t["ON_TIDE"],
        "accent": t["TIDE_LIGHT"],
        "warning": t["AMBER"],
        "warning_fg": t["ON_AMBER"],
    }


def interface() -> dict:
    """The look in the interface's colours as they are now."""
    return palette(vars(tokens))


def live(light: str, dark: str) -> str:
    """A CSS colour that is `light` in a light app and `dark` in a dark one.

    GTK reads the stylesheet once, when an app starts, and has no media query for the scheme
    before 4.20 (Debian 13 has 4.18). libadwaita's own thumbnail colour is white in a light app
    and a dark grey in a dark one, and nothing here sets it: each channel goes to one end or the
    other by whether that is light. Other GTK 4 apps do not have it: the interface's scheme."""
    if light == dark:
        return light

    def channel(i: int) -> str:
        day, night = int(light[i : i + 2], 16), int(dark[i : i + 2], 16)
        if day == night:
            return str(day)
        sign = "r - 128" if day > night else "128 - r"
        return "clamp(%d, (%s) * 1000, %d)" % (min(day, night), sign, max(day, night))

    marker = "#FFFFFF" if tokens.is_light() else "#000000"
    return "rgb(from var(--thumbnail-bg-color, %s) %s %s %s)" % (
        marker,
        channel(1),
        channel(3),
        channel(5),
    )


def _both(light: dict, dark: dict) -> dict:
    return {name: live(light[name], dark[name]) for name in light}


def _vars(p: dict) -> dict:
    """libadwaita's colour variables (1.6+)."""
    return {
        "accent-bg-color": p["accent_bg"],
        "accent-fg-color": p["accent_fg"],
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
        "warning-bg-color": p["warning"],
        "warning-fg-color": p["warning_fg"],
        "window-radius": "0px",  # apps are square on the panels (the owner)
    }


# The plain buttons with a label: not those that are to be flat, coloured or on a picture.
_BUTTON = "button.text-button:not(.flat):not(.suggested-action):not(.destructive-action):not(.osd)"

_SHAPES = """/* the theme's type, corners and materials; windows are square */
window, dialog, popover { font-family: %(font)s; }
window { border-radius: 0; }
button, entry, spinbutton, .card, .boxed-list, popover > contents { border-radius: %(corner)dpx; }
headerbar { box-shadow: none; }
%(BUTTON)s { %(button)s }
%(BUTTON)s:active, %(BUTTON)s:checked { %(pressed)s }
button.suggested-action { %(on)s }
switch:checked > slider { background-color: var(--accent-fg-color); }
.card, .boxed-list { %(card)s }
entry { %(well)s }
"""


def gtk4_css() -> str:
    both = tokens.SCHEMES
    look = tokens.LOOK
    colours = _vars(_both(palette(both["light"]), palette(both["dark"])))
    shades = {s: material.shades(look.theme, both[s]) for s in both}
    for name, value in _both(shades["light"], shades["dark"]).items():
        colours["folio-" + name.replace("_", "-")] = value
    values = material.skins(
        look.theme, {n: "var(--folio-%s)" % n.replace("_", "-") for n in shades["light"]}
    )
    values.update(font=style.font(look.font), corner=look.corner, BUTTON=_BUTTON)
    css = MARK + ":root {\n%s}\n" % "".join("  --%s: %s;\n" % kv for kv in colours.items())
    css += _SHAPES % values
    # Classic's title bars are in its accent. Every theme says the same things of the same widgets:
    # a window that takes another theme while it runs (Settings) has nothing left of the last.
    title = ("accent", "on-accent") if look.theme == "classic" else ("ground", "text")
    css += "headerbar { background: var(--folio-%s); color: var(--folio-%s); }\n" % title
    return css


def gtk3_css() -> str:
    p = interface()
    names = {
        "theme_bg_color": p["window_bg"],
        "theme_fg_color": p["window_fg"],
        "theme_base_color": p["view_bg"],
        "theme_text_color": p["window_fg"],
        "theme_selected_bg_color": p["accent_bg"],
        "theme_selected_fg_color": p["accent_fg"],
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
    out = ["#" + MARK.strip("/* ").rstrip(" */\n"), "[General]", "ColorScheme=Folio"]
    family, size = settings()[1][2].strip("'").rsplit(" ", 1)
    out += ["font=%s,%s,-1,5,400,0,0,0,0,0,0,0,0,0,0,1" % (family, size), ""]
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
        "ForegroundNormal=%s" % _rgb(p["accent_fg"]),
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


def refresh(home: pathlib.Path, gsettings: Callable[..., str]) -> bool:
    """The theme changed (or the files are from another Folio): write the look again where it is
    on. Whether there was anything to do. GTK 4 apps take another theme when they start again
    (light and dark at once), GTK 3 apps all of it then, KDE apps when they are told."""
    if not applied(home):
        return False
    try:
        if (home / FILES[0]).read_text() == gtk4_css():
            return False
    except OSError:
        pass
    _write_files(home)
    for schema, key, value in settings():
        gsettings("set", schema, key, value)
    return True


def apply(home: pathlib.Path, gsettings: Callable[..., str]) -> None:
    """Write the Folio look; keep what it replaces (once) to put back later."""
    _write_files(home)
    state = home / STATE
    saved = {}
    if state.exists():
        saved = json.loads(state.read_text())
    for schema, key, value in settings():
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
        for schema, key, _value in settings():
            if saved.get(key):
                gsettings("set", schema, key, saved[key])
        state.unlink()
