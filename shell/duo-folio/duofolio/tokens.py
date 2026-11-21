"""Folio's visual tokens: colours and the mockup-to-logical size scale.

Colours are the mockups' (the Folio design canvas): Night for glancing, Paper
for ink. Sizes in the mockups were drawn at 432x608 per panel; a panel is
538x757 logical px, so a mockup px is 1.245 logical px.

The interface's colours are the owner's to choose (Settings > Appearance writes
~/.config/duo-folio/colours.json; duo-wc reads the same file,
compositor/duo-wc/src/look.rs): `apply_colours` puts them in the tokens below,
and what is built from the tokens afterwards (the stylesheet, the apps' look)
follows. The Journal's paper keeps its own colours.
"""

import json
import os

NIGHT = "#0F1526"  # glance surfaces
SLAB = "#1B2440"  # tiles on Night
RAISED = "#263152"  # raised keys, buttons on Night
OFF = "#050810"  # OLED black
PAPER = "#F3EFE6"  # the Journal's sheet
WRITING = "#F7F4EC"  # the Journal's dotted writing area
DOTS = "#D9D1BF"  # its dots
INK = "#1E2B4F"  # text and the default pen
AMBER = "#E0A33A"  # needs you (fills)
AMBER_TEXT = "#F2B54A"  # amber glyphs and text on dark
TIDE = "#2E7D74"  # in progress (fills)
TIDE_LIGHT = "#4FC3B5"  # tide on dark
MIST = "#A3ADC2"  # secondary text on dark
DIM = "#7D879C"  # labels on dark
PAPER_DIM = "#8C8573"  # labels on paper
TEXT = "#EEF1F7"  # text on dark
INK_AMBER = "#E0A33A"  # the amber pen (ink: not the interface's colours)
INK_TIDE = "#2E7D74"  # the tide pen

BAR_HEIGHT = 48  # the shell's bar (exclusive zone); the mockup's smaller bar is drawing scale
MOCKUP_TO_LOGICAL = 1.245


def px(mockup: float) -> int:
    """A size drawn in the mockups, in logical px."""
    return round(mockup * MOCKUP_TO_LOGICAL)


# -- the owner's colours --------------------------------------------------------

# The roles, as colours.json names them, and the token each one sets.
ROLES = {
    "background": "OFF",
    "surface": "SLAB",
    "raised": "RAISED",
    "text": "TEXT",
    "muted": "MIST",
    "accent": "TIDE",
    "attention": "AMBER",
}
# Night's, and the tokens that follow from them (Night's own shades of them).
_NIGHT = {token: globals()[token] for token in ROLES.values()}
_SHADES = {"NIGHT": NIGHT, "DIM": DIM, "TIDE_LIGHT": TIDE_LIGHT, "AMBER_TEXT": AMBER_TEXT}


def colours_path() -> str:
    """The colours file (Settings writes it)."""
    home = os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config")
    return os.path.join(home, "duo-folio", "colours.json")


def _hex(value) -> str | None:
    """`#RRGGBB` (upper case), or None."""
    if not isinstance(value, str):
        return None
    v = value.strip().lstrip("#")
    if len(v) != 6 or any(c not in "0123456789abcdefABCDEF" for c in v):
        return None
    return "#" + v.upper()


def mix(a: str, b: str, t: float) -> str:
    """Colour `a` towards `b` by `t` (0: a, 1: b)."""
    ca = [int(a[i : i + 2], 16) for i in (1, 3, 5)]
    cb = [int(b[i : i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join("%02X" % round(x + (y - x) * t) for x, y in zip(ca, cb, strict=True))


def read_colours(path: str | None = None) -> dict:
    """{role: "#RRGGBB"} from the file; a missing or wrong role (or file): Night's."""
    out = {role: _NIGHT[token] for role, token in ROLES.items()}
    try:
        with open(path or colours_path()) as f:
            data = json.load(f)
    except (OSError, ValueError):
        return out
    if isinstance(data, dict):
        for role in ROLES:
            value = _hex(data.get(role))
            if value:
                out[role] = value
    return out


def apply_colours(path: str | None = None) -> bool:
    """The owner's colours into the tokens; whether any token changed."""
    c = read_colours(path)
    new = {token: c[role] for role, token in ROLES.items()}
    same = {token: new[token] == _NIGHT[token] for token in new}
    new["NIGHT"] = (
        _SHADES["NIGHT"] if same["OFF"] and same["SLAB"] else mix(new["OFF"], new["SLAB"], 0.4)
    )
    new["DIM"] = (
        _SHADES["DIM"] if same["MIST"] and same["SLAB"] else mix(new["MIST"], new["SLAB"], 0.3)
    )
    new["TIDE_LIGHT"] = _SHADES["TIDE_LIGHT"] if same["TIDE"] else mix(new["TIDE"], "#FFFFFF", 0.35)
    new["AMBER_TEXT"] = (
        _SHADES["AMBER_TEXT"] if same["AMBER"] else mix(new["AMBER"], "#FFFFFF", 0.15)
    )
    tokens = globals()
    changed = any(tokens[k] != v for k, v in new.items())
    tokens.update(new)
    return changed
