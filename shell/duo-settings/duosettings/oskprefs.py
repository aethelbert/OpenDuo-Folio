"""Folio's on-screen keyboard's settings, as Settings > Keyboard reads and writes them.

The keyboard is duo-wc's own (compositor/duo-wc/src/fkplace.rs); it keeps its settings in
~/.config/duo-folio/keyboard.json and reads the file again when it comes up after another
writer changed it. This module changes only the parts Settings shows (the number row, the
Linux row, the theme) and keeps the rest (the modes and adjustments for each way of holding
the phone) as duo-wc wrote it.
"""

import json
import os

PATH = os.path.join(
    os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config"),
    "duo-folio",
    "keyboard.json",
)

PRESETS = [("night", "Night"), ("paper", "Paper"), ("glass", "Glass")]

# (name, #rrggbb or None: the theme's own)
KEY_COLOURS = [
    ("Theme's", None),
    ("Slate", "#263152"),
    ("Graphite", "#2B2D33"),
    ("Tide", "#2E7D74"),
    ("Paper", "#F7F4EC"),
    ("Plum", "#4A3150"),
]
ACCENTS = [
    ("Theme's", None),
    ("Tide", "#2E7D74"),
    ("Amber", "#E0A33A"),
    ("Blue", "#3584E4"),
    ("Rose", "#C0436B"),
]

THEME_DEFAULTS = {
    "preset": "night",
    "key": None,
    "accent": None,
    "key_alpha": 1.0,
    "blur": False,
    "blur_strength": 0.5,
    "tint": 0.6,
}


def _read(path: str) -> dict:
    try:
        with open(path) as f:
            data = json.load(f)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def load(path: str = PATH) -> dict:
    """The settings Settings shows, with their defaults filled in."""
    data = _read(path)
    theme = dict(THEME_DEFAULTS)
    if isinstance(data.get("theme"), dict):
        theme.update({k: v for k, v in data["theme"].items() if k in THEME_DEFAULTS})
    return {
        "numbers": data.get("numbers") if isinstance(data.get("numbers"), bool) else True,
        "ctrl_row": data.get("ctrl_row") if isinstance(data.get("ctrl_row"), bool) else True,
        "theme": theme,
    }


def update(path: str = PATH, theme: dict | None = None, **top) -> None:
    """Change these settings (the theme's keys given merged into it), the rest of the file
    kept; written whole, then renamed into place. A row set here is every type of keyboard's:
    what one's own menu had set for it alone goes."""
    data = _read(path)
    data.setdefault("v", 3)
    for entry in (data.get("contexts") or {}).values():
        for tweak in (entry.get("tweaks") or {}).values():
            for key in top:
                tweak.pop(key, None)
    current = load(path)
    for key, value in top.items():
        data[key] = value
    if theme:
        merged = dict(current["theme"])
        merged.update(theme)
        data["theme"] = merged
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(data, f)
    os.replace(tmp, path)


def index_of(choices: list, value) -> int:
    """The index of `value` among (name, value) `choices`; 0 (the theme's own) when it is not
    one of them."""
    for i, (_name, v) in enumerate(choices):
        if v == value:
            return i
    return 0
