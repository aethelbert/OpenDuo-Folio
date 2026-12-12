"""Folio's visual tokens: colours and the mockup-to-logical size scale.

The interface's colours start as Mica's, the design the owner chose on 2026-12-12
(Fluent's structure in modern paper's colours: warm mica, paper glass, ink, a
vermilion accent); the token names are older (Night's, the first design: NIGHT
is the glance surfaces' colour whatever it is now, TIDE the accent, AMBER the
attention colour). Paper is the Journal's, for ink. Sizes in the mockups were
drawn at 432x608 per panel; a panel is 538x757 logical px, so a mockup px is
1.245 logical px.

The interface's colours are the owner's to choose (Settings > Appearance writes
~/.config/duo-folio/colours.json; duo-wc reads the same file,
compositor/duo-wc/src/look.rs): `apply_colours` puts them in the tokens below,
and what is built from the tokens afterwards (the stylesheet, the apps' look)
follows. The Journal's paper keeps its own colours.
"""

import json
import os

NIGHT = "#F3F0EC"  # glance surfaces (between the background and the surfaces)
SLAB = "#FAF8F4"  # tiles, the surfaces
RAISED = "#FFFDFA"  # cards, raised keys and buttons
OFF = "#EEEAE6"  # behind everything
PAPER = "#F3EFE6"  # the Journal's sheet
WRITING = "#F7F4EC"  # the Journal's dotted writing area
DOTS = "#D9D1BF"  # its dots
INK = "#1E2B4F"  # text and the default pen
AMBER = "#B7791F"  # needs you (fills)
AMBER_TEXT = "#926119"  # its glyphs and text
TIDE = "#C43D18"  # the accent: in progress, chosen (fills)
TIDE_LIGHT = "#C43D18"  # the accent as text and glyphs
MIST = "#6B665E"  # secondary text
DIM = "#807C74"  # labels
PAPER_DIM = "#8C8573"  # labels on paper
TEXT = "#141414"  # text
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
# The default's (Mica's), as the tokens above start.
_DEFAULT = {token: globals()[token] for token in ROLES.values()}
# Night's, the first design's (a preset now), and its own shades of them.
_NIGHT = {
    "OFF": "#050810",
    "SLAB": "#1B2440",
    "RAISED": "#263152",
    "TEXT": "#EEF1F7",
    "MIST": "#A3ADC2",
    "TIDE": "#2E7D74",
    "AMBER": "#E0A33A",
}
_SHADES = {"NIGHT": "#0F1526", "DIM": "#7D879C", "TIDE_LIGHT": "#4FC3B5", "AMBER_TEXT": "#F2B54A"}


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


def _luma(colour: str) -> float:
    r, g, b = (int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5))
    return 0.299 * r + 0.587 * g + 0.114 * b


def is_light() -> bool:
    """Whether the interface's colours are light (dark text on a light ground)."""
    return _luma(OFF) > 0.5


def shades(roles: dict) -> dict:
    """The tokens that follow from the roles' tokens: Night's own shades where they are
    Night's; on a light ground the accent reads as it is and the attention colour darker, on
    a dark one both lighter."""
    same = {token: roles[token] == _NIGHT[token] for token in roles}
    out = {
        "NIGHT": _SHADES["NIGHT"]
        if same["OFF"] and same["SLAB"]
        else mix(roles["OFF"], roles["SLAB"], 0.4)
    }
    if _luma(roles["OFF"]) > 0.5:
        out["DIM"] = mix(roles["MIST"], roles["SLAB"], 0.15)
        out["TIDE_LIGHT"] = roles["TIDE"]
        out["AMBER_TEXT"] = mix(roles["AMBER"], "#000000", 0.2)
        return out
    out["DIM"] = (
        _SHADES["DIM"] if same["MIST"] and same["SLAB"] else mix(roles["MIST"], roles["SLAB"], 0.3)
    )
    out["TIDE_LIGHT"] = (
        _SHADES["TIDE_LIGHT"] if same["TIDE"] else mix(roles["TIDE"], "#FFFFFF", 0.35)
    )
    out["AMBER_TEXT"] = (
        _SHADES["AMBER_TEXT"] if same["AMBER"] else mix(roles["AMBER"], "#FFFFFF", 0.15)
    )
    return out


def read_colours(path: str | None = None) -> dict:
    """{role: "#RRGGBB"} from the file; a missing or wrong role (or file): the default's."""
    out = {role: _DEFAULT[token] for role, token in ROLES.items()}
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
    new.update(shades(new))
    tokens = globals()
    changed = any(tokens[k] != v for k, v in new.items())
    tokens.update(new)
    return changed
