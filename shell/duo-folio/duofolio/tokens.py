"""Folio's visual tokens: the theme's colours and type, and the mockup-to-logical size scale.

The theme is the owner's to choose (Settings > Appearance writes
~/.config/duo-folio/colours.json, shell/duo-settings duosettings/colourprefs.py;
duo-wc reads the same file, compositor/duo-wc/src/look.rs): `apply_colours` puts its colours
in the tokens below and its type and corners in `LOOK`, and what is built from them
afterwards (the stylesheet, material.py; the apps' look, theme.py) follows. Without a file
it is Affluent, light, as the tokens start.

The names are older than the themes: NIGHT is the glance surfaces' colour whatever it is
now, TIDE the accent, AMBER the attention colour. The Journal's paper is the theme's too,
dark in the dark; ink keeps the colour it was written in and is only shown lighter there
(`ink_shown`). Sizes in the mockups were drawn at 432x608 per panel; a panel is 538x757
logical px, so a mockup px is 1.245 logical px.
"""

import json
import os
import re
from dataclasses import dataclass

NIGHT = "#F5F5F5"  # glance surfaces (between the background and the surfaces)
SLAB = "#F9F9F9"  # tiles, the surfaces
RAISED = "#FFFFFF"  # cards, raised keys and buttons
OFF = "#F3F3F3"  # behind everything
PAPER = "#F9F9F9"  # the Journal's sheet
WRITING = "#FDFDFD"  # the Journal's dotted writing area
DOTS = "#D9D9D9"  # its dots
INK = "#1A1A1A"  # text on it
AMBER = "#9D5D00"  # needs you (fills)
ON_AMBER = "#FFFFFF"  # text and glyphs on it
AMBER_TEXT = "#7E4A00"  # its glyphs and text
TIDE = "#005FB8"  # the accent: in progress, chosen (fills)
TIDE_LIGHT = "#005FB8"  # the accent as text and glyphs
ON_TIDE = "#FFFFFF"  # text and glyphs on the accent's fills
PAPER_TIDE = "#005FB8"  # the accent on the Journal's paper
MIST = "#5D5D5D"  # secondary text
DIM = "#747474"  # labels
PAPER_DIM = "#5D5D5D"  # labels on paper
TEXT = "#1A1A1A"  # text
PEN_INK = "#1E2B4F"  # the ink pen (as it is kept in the page, whatever the theme)
INK_AMBER = "#E0A33A"  # the amber pen
INK_TIDE = "#2E7D74"  # the tide pen


@dataclass(frozen=True)
class Look:
    """The theme's name and what of it is not a colour."""

    theme: str = "affluent"
    corner: int = 8  # px, where the design says 8
    font: str = "Open Sans"  # the text's family
    display: str = "Open Sans"  # the date's and the clock's
    display_weight: int = 600
    display_scale: float = 0.82  # their size next to a book face's, which the sizes were set for


LOOK = Look()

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
# The default's, as the tokens above start.
_DEFAULT = {role: globals()[token] for role, token in ROLES.items()}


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


def luminance(colour: str) -> float:
    """WCAG's relative luminance."""
    ch = [int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    r, g, b = (c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in ch)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a: str, b: str) -> float:
    """WCAG's contrast ratio of two colours (1 to 21)."""
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def on(fill: str) -> str:
    """Text on `fill`: white or black, whichever reads better (Affluent's text on the accent:
    white on Micah's blue, black on Micah dark's light blue)."""
    return "#FFFFFF" if contrast(fill, "#FFFFFF") >= contrast(fill, "#000000") else "#000000"


def towards(colour: str, end: str, ground: str, ratio: float) -> str:
    """`colour` as it reads on `ground`: as it is, or towards `end` until its contrast is
    `ratio`."""
    for step in range(21):
        c = mix(colour, end, step / 20)
        if contrast(c, ground) >= ratio:
            return c
    return end


def ink_shown(colour: str) -> str:
    """How ink of `colour` is drawn on the Journal's paper: as it is by day; on dark paper light
    enough to read, the darkest ink as the paper's own text."""
    if is_light():
        return colour
    if luminance(colour) < 0.06:
        return INK
    return towards(colour, "#FFFFFF", WRITING, 3.5)


def is_light_ground(colour: str) -> bool:
    """Whether `colour` is a light ground (dark text on it)."""
    return _luma(colour) > 0.5


def is_light() -> bool:
    """Whether the interface's colours are light."""
    return is_light_ground(OFF)


def all_tokens(roles: dict, theme: str = "affluent") -> dict:
    """Every token from the roles' colours ({role: "#RRGGBB"}): the paper is the theme's surface,
    its writing area a little nearer its cards (Classic's is a well one writes on white in,
    Metronome's the plain ground); the accent and the attention colour as text are
    lighter or darker where they would not read on the grounds."""
    t = {token: roles[role] for role, token in ROLES.items()}
    light = is_light_ground(t["OFF"])
    end = "#000000" if light else "#FFFFFF"
    t["NIGHT"] = mix(t["OFF"], t["SLAB"], 0.4)
    t["PAPER"] = t["SLAB"]
    t["WRITING"] = mix(t["SLAB"], t["RAISED"], 0.6)
    if theme == "classic":
        t["WRITING"] = "#FFFFFF" if light else mix(t["SLAB"], "#000000", 0.5)
    elif theme == "metronome":
        t["WRITING"] = t["OFF"]
    t["DOTS"] = mix(t["WRITING"], t["TEXT"], 0.16)
    t["INK"] = t["TEXT"]
    t["PAPER_DIM"] = t["MIST"]
    t["DIM"] = mix(t["MIST"], t["SLAB"], 0.15)
    t["ON_TIDE"] = on(t["TIDE"])
    t["ON_AMBER"] = on(t["AMBER"])
    t["TIDE_LIGHT"] = towards(t["TIDE"], end, t["RAISED"], 4.5)
    t["PAPER_TIDE"] = t["TIDE_LIGHT"]
    t["AMBER_TEXT"] = towards(mix(t["AMBER"], end, 0.2), end, t["RAISED"], 4.5)
    return t


def _read(path: str | None) -> dict:
    try:
        with open(path or colours_path()) as f:
            data = json.load(f)
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def _roles(data) -> dict:
    """{role: "#RRGGBB"}; a missing or wrong one: the default's."""
    data = data if isinstance(data, dict) else {}
    return {role: _hex(data.get(role)) or _DEFAULT[role] for role in ROLES}


def read_look(data: dict) -> Look:
    """The theme and its type; a missing or wrong value: the default's."""
    d = Look()

    def family(key: str, default: str) -> str:
        name = data.get(key)  # it goes into stylesheets: a name and nothing else
        good = isinstance(name, str) and re.fullmatch(r"[A-Za-z0-9 ]{1,60}", name)
        return name if good else default

    def number(key: str, lo: float, hi: float, default):
        v = data.get(key)
        good = isinstance(v, (int, float)) and not isinstance(v, bool) and lo <= v <= hi
        return type(default)(v) if good else default

    theme = data.get("theme")
    return Look(
        theme=theme if isinstance(theme, str) and theme else d.theme,
        corner=number("corner", 0, 40, d.corner),
        font=family("font", d.font),
        display=family("display", d.display),
        display_weight=number("display_weight", 100, 900, d.display_weight),
        display_scale=number("display_scale", 0.5, 1.5, d.display_scale),
    )


def read_schemes(data: dict) -> dict:
    """The theme's tokens light and dark ({"light": {token: colour}, "dark": ...})."""
    both = data.get("schemes")
    both = both if isinstance(both, dict) else {}
    theme = read_look(data).theme
    now = all_tokens(_roles(data), theme)
    out = {}
    for scheme in ("light", "dark"):
        given = both.get(scheme)
        if isinstance(given, dict):
            out[scheme] = all_tokens(_roles(given), theme)
    if not out:  # no file, or one from before: what it says, and Affluent's other one
        light = is_light_ground(now["OFF"])
        out = {"light": now, "dark": now}
        out["dark" if light else "light"] = all_tokens(_AFFLUENT_DARK if light else _DEFAULT)
    return {s: out.get(s, now) for s in ("light", "dark")}


# Affluent's dark colours, for a file that names only the light ones (or no file).
_AFFLUENT_DARK = {
    "background": "#202020",
    "surface": "#2C2C2C",
    "raised": "#3A3A3A",
    "text": "#FFFFFF",
    "muted": "#C5C5C5",
    "accent": "#60CDFF",
    "attention": "#FCE100",
}


# Both schemes' tokens, for what changes with the one or the other by itself (the apps'
# stylesheet, theme.py).
SCHEMES = read_schemes({})


def apply_colours(path: str | None = None) -> bool:
    """The owner's theme into the tokens, `LOOK` and `SCHEMES`; whether anything changed."""
    data = _read(path)
    look = read_look(data)
    new: dict = all_tokens(_roles(data), look.theme)
    new.update(LOOK=look, SCHEMES=read_schemes(data))
    tokens = globals()
    changed = any(tokens[k] != v for k, v in new.items())
    tokens.update(new)
    return changed
