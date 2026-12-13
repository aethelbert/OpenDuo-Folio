"""Folio's themes and colours, as Settings > Appearance reads and writes them.

One file, ~/.config/duo-folio/colours.json: the theme, light or dark, every colour spelled out by
its role (and under `schemes` for light and for dark), the type and the corners, so that those who
draw need no table of themes: duo-wc (the taskbar, the notifications, the app drawer, the
keyboard, multitasking; compositor/duo-wc/src/look.rs) and Folio's own screens and the apps' look
(shell/duo-folio duofolio/tokens.py), which add what a theme is made of by its name. Both follow
the file as it changes.

`own` keeps the colours changed by hand, by theme and by light or dark, so that Dark and Light
always switch, whatever was changed, and another theme is as it was drawn. An accent of one's own
is the accent day and night: as light as it has to be to show on the dark ground.

The file is replaced whole (written next to it, then renamed), so a reader never sees half of it.
"""

import json
import os
from dataclasses import dataclass, field

PATH = os.path.join(
    os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config"),
    "duo-folio",
    "colours.json",
)

SCHEMES = ("light", "dark")

# The roles, in the order Settings shows them, with what each one colours.
ROLES = {
    "accent": ("Accent", "Switches that are on, progress, what is chosen"),
    "attention": ("Attention", "What needs you"),
    "surface": ("Surfaces", "The notifications, the taskbar, the app drawer"),
    "raised": ("Cards and buttons", "Buttons, switches that are off, keys"),
    "background": ("Background", "Behind everything, the keyboard"),
    "text": ("Text", "Text and symbols"),
    "muted": ("Secondary text", "Times, hints, labels"),
}
# Those that are one's own day and night.
BOTH = ("accent", "attention")


@dataclass(frozen=True)
class Theme:
    """A theme as Settings shows it, and its colours by scheme and role."""

    title: str
    about: str
    colours: dict
    corner: int  # px, where the design says 8 (duo-wc's Theme::corner)
    font: str  # the text's family (duo-wc's glyphs.rs has the files)
    display: str  # the date's and the clock's, its weight, its size next to a book face's
    display_weight: int
    display_scale: float = 0.82


def _colours(background, surface, raised, text, muted, accent, attention) -> dict:
    return {
        "background": background,
        "surface": surface,
        "raised": raised,
        "text": text,
        "muted": muted,
        "accent": accent,
        "attention": attention,
    }


THEMES = {
    # Doors 11's grounds, layers and accents (duo-wc's Palette::AFFLUENT and ::AFFLUENT_DARK)
    "affluent": Theme(
        "Affluent",
        "Flat layers, thin edges, a little glass",
        {
            "light": _colours(
                "#F3F3F3", "#F9F9F9", "#FFFFFF", "#1A1A1A", "#5D5D5D", "#005FB8", "#9D5D00"
            ),
            "dark": _colours(
                "#202020", "#2C2C2C", "#3A3A3A", "#FFFFFF", "#C5C5C5", "#60CDFF", "#FCE100"
            ),
        },
        8,
        "Open Sans",
        "Open Sans",
        600,
    ),
    "skeuomorphic": Theme(
        "Skeuomorphic",
        "Linen, glossy buttons, engraved labels",
        {
            "light": _colours(
                "#C3C9D2", "#D5DAE1", "#EDEFF2", "#1C222B", "#434C5A", "#1F62C4", "#A33C0C"
            ),
            "dark": _colours(
                "#191A1D", "#2B2D32", "#42454C", "#F7F7F7", "#BFC3CB", "#3A82E6", "#F0A83C"
            ),
        },
        10,
        "Liberation Sans",
        "Liberation Sans",
        700,
    ),
    "neumorphic": Theme(
        "Neumorphic",
        "Pushed out of one soft ground, or pressed into it",
        {
            "light": _colours(
                "#E4E8EF", "#E4E8EF", "#E4E8EF", "#272E3B", "#515C70", "#3D5AF1", "#A8480A"
            ),
            "dark": _colours(
                "#2A2D34", "#2A2D34", "#2A2D34", "#EDEFF5", "#A9B1C1", "#8AA4FF", "#F0B24A"
            ),
        },
        15,
        "Manrope",
        "Manrope",
        700,
    ),
    # the Currier booklet: Folio's first paper, its ink and its tide
    "currier": Theme(
        "Currier",
        "Warm paper, ink and book type",
        {
            "light": _colours(
                "#E6E1D6", "#F3EFE6", "#FFFDF8", "#1E2B4F", "#615C4F", "#2E7D74", "#A0660A"
            ),
            "dark": _colours(
                "#1A1611", "#262019", "#352D23", "#F3EADA", "#BCAE98", "#62BFB0", "#E6AA45"
            ),
        },
        5,
        "Inter",
        "EB Garamond",
        400,
        1.0,
    ),
    "classic": Theme(
        "Doors 95",
        "Grey slabs, square and lit from the top left",
        {
            "light": _colours(
                "#C0C0C0", "#C0C0C0", "#C0C0C0", "#000000", "#3C3C3C", "#000080", "#800000"
            ),
            "dark": _colours(
                "#343434", "#343434", "#343434", "#FFFFFF", "#BEBEBE", "#6C9BE0", "#E8B64C"
            ),
        },
        0,
        "DejaVu Sans Condensed",
        "DejaVu Sans Condensed",
        700,
        0.78,
    ),
    "metronome": Theme(
        "Metronome",
        "Flat tiles and light type, no edges at all",
        {
            "light": _colours(
                "#FFFFFF", "#EFEFEF", "#DADADA", "#000000", "#4F4F4F", "#0050EF", "#A84300"
            ),
            "dark": _colours(
                "#000000", "#1B1B1B", "#333333", "#FFFFFF", "#B4B4B4", "#1BA1E2", "#F0A30A"
            ),
        },
        0,
        "Open Sans",
        "Open Sans",
        300,
        1.0,
    ),
    "ink": Theme(
        "Ink",
        "A fine black pen on white, filled in where it is on",
        {
            "light": _colours(
                "#FFFFFF", "#FFFFFF", "#FFFFFF", "#000000", "#4A4A4A", "#000000", "#000000"
            ),
            "dark": _colours(
                "#000000", "#000000", "#000000", "#FFFFFF", "#B8B8B8", "#FFFFFF", "#FFFFFF"
            ),
        },
        3,
        "JetBrains Mono",
        "JetBrains Mono",
        700,
        0.72,
    ),
}

# The theme without a file.
DEFAULT = "affluent"


def _luminance(colour: str) -> float:
    """WCAG's relative luminance."""
    ch = [int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    r, g, b = (c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in ch)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a: str, b: str) -> float:
    """WCAG's contrast ratio of two colours (1 to 21)."""
    hi, lo = sorted((_luminance(a), _luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def is_light(colours: dict) -> bool:
    """Whether the ground is light (dark text on it)."""
    v = _hex(colours.get("background")) or THEMES[DEFAULT].colours["light"]["background"]
    r, g, b = (int(v[i : i + 2], 16) / 255 for i in (1, 3, 5))
    return 0.299 * r + 0.587 * g + 0.114 * b > 0.5


def shown_on(colour: str, ground: str) -> str:
    """`colour`, or as much of it towards white or black as it takes to show on `ground` (3:1)."""
    end = "#FFFFFF" if _luminance(ground) < 0.18 else "#000000"
    for step in range(21):
        mixed = "#" + "".join(
            "%02X"
            % round(
                int(colour[i : i + 2], 16) * (1 - step / 20) + int(end[i : i + 2], 16) * step / 20
            )
            for i in (1, 3, 5)
        )
        if contrast(mixed, ground) >= 3.0:
            return mixed
    return end


def _hex(value) -> str | None:
    if not isinstance(value, str):
        return None
    v = value.strip().lstrip("#")
    if len(v) != 6 or any(c not in "0123456789abcdefABCDEF" for c in v):
        return None
    return "#" + v.upper()


def hex_of(red: float, green: float, blue: float) -> str:
    """#RRGGBB from 0..1 channels (a colour button's RGBA)."""
    return "#" + "".join("%02X" % round(min(1.0, max(0.0, c)) * 255) for c in (red, green, blue))


@dataclass
class Look:
    """The theme, light or dark, and the colours changed by hand ({theme: {scheme: {role: hex}}})."""

    theme: str = DEFAULT
    scheme: str = "light"
    own: dict = field(default_factory=dict)

    def _own(self, scheme: str) -> dict:
        return self.own.get(self.theme, {}).get(scheme, {})

    def colours(self, scheme: str | None = None) -> dict:
        """Every role's colour, now or in `scheme`."""
        scheme = scheme or self.scheme
        out = dict(THEMES[self.theme].colours[scheme])
        other = "dark" if scheme == "light" else "light"
        for role in BOTH:
            if role in self._own(other):
                out[role] = None  # below, when the ground is known
        out.update(self._own(scheme))
        for role, value in out.items():
            if value is None:
                out[role] = shown_on(self._own(other)[role], out["surface"])
        return out

    def set(self, role: str, colour: str) -> None:
        """`role` in a colour of one's own, for this theme, light or dark as it is."""
        value = _hex(colour)
        if role not in ROLES or value is None:
            return
        schemes = self.own.setdefault(self.theme, {})
        if role in BOTH:
            for scheme in SCHEMES:  # the last choice is the one for both
                schemes.get(scheme, {}).pop(role, None)
        if value == THEMES[self.theme].colours[self.scheme][role]:
            schemes.get(self.scheme, {}).pop(role, None)
        else:
            schemes.setdefault(self.scheme, {})[role] = value
        self._tidy()

    def reset(self) -> None:
        """This theme as it was drawn, light and dark."""
        self.own.pop(self.theme, None)

    def customised(self) -> bool:
        """Whether a colour of this theme was changed by hand."""
        return bool(self.own.get(self.theme))

    def _tidy(self) -> None:
        for theme in list(self.own):
            self.own[theme] = {s: c for s, c in self.own[theme].items() if c}
            if not self.own[theme]:
                del self.own[theme]


def _read_own(data) -> dict:
    own = {}
    for theme, schemes in data.items() if isinstance(data, dict) else ():
        for scheme, roles in schemes.items() if isinstance(schemes, dict) else ():
            if theme not in THEMES or scheme not in SCHEMES or not isinstance(roles, dict):
                continue
            kept = {r: _hex(v) for r, v in roles.items() if r in ROLES and _hex(v)}
            if kept:
                own.setdefault(theme, {})[scheme] = kept
    return own


def load(path: str = PATH) -> Look:
    """What the file says; what it lacks or gets wrong: the default's."""
    try:
        with open(path) as f:
            data = json.load(f)
    except (OSError, ValueError):
        return Look()
    if not isinstance(data, dict):
        return Look()
    if "theme" in data:
        theme = data["theme"] if data["theme"] in THEMES else DEFAULT
        scheme = data.get("scheme") if data.get("scheme") in SCHEMES else "light"
        return Look(theme, scheme, _read_own(data.get("own")))
    # from before the themes: Micah was the default, the rest one's own colours
    if data.get("preset") in ("mica", "mica-dark"):
        return Look(scheme="dark" if data["preset"] == "mica-dark" else "light")
    look = Look(scheme="light" if is_light(data) else "dark")
    for role in ROLES:
        if _hex(data.get(role)):
            look.set(role, data[role])
    return look


def save(look: Look, path: str = PATH) -> None:
    """Write the look, every colour spelled out."""
    theme = THEMES[look.theme]
    data = {
        "theme": look.theme,
        "scheme": look.scheme,
        **look.colours(),
        "schemes": {scheme: look.colours(scheme) for scheme in SCHEMES},
        "corner": theme.corner,
        "font": theme.font,
        "display": theme.display,
        "display_weight": theme.display_weight,
        "display_scale": theme.display_scale,
    }
    if look.own:
        data["own"] = look.own
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(data, f, indent=1)
        f.write("\n")
    os.replace(tmp, path)


def follow(scheme: str, path: str = PATH) -> Look | None:
    """The interface to `scheme` ("dark" or "light"). The look written, or None (it is)."""
    look = load(path)
    if look.scheme == scheme:
        return None
    look.scheme = scheme
    save(look, path)
    return look
