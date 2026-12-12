"""Folio's interface colours, as Settings > Appearance reads and writes them.

One file, ~/.config/duo-folio/colours.json: a colour per role and the preset it came from
("custom" once a colour was changed by hand). duo-wc draws the shade, the dock, the app drawer,
the keyboard and multitasking in them (compositor/duo-wc/src/look.rs, read again within two
seconds); Folio's own screens and the apps' look follow too (shell/duo-folio duofolio/tokens.py).
A role missing or wrong in the file is the default's: Mica, the design the owner chose on
2026-12-12 (Fluent's structure in modern paper's colours), with the Fluent board's blue accent
(#005FB8, Windows 11's light accent; it was vermilion at first, and a file Settings wrote then
reads as the blue). Mica dark is its dark theme: Settings' Dark and Light switch between the two
(LIGHT_DARK, `follow`); colours changed by hand are never switched. The file is replaced whole
(written next to it, then renamed), so a reader never sees half of it.
"""

import json
import os

PATH = os.path.join(
    os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config"),
    "duo-folio",
    "colours.json",
)

# The roles, in the order Settings shows them, with what each one colours.
ROLES = {
    "accent": ("Accent", "Switches that are on, progress, what is chosen"),
    "attention": ("Attention", "What needs you, the pen"),
    "surface": ("Surfaces", "The shade, the dock, the app drawer"),
    "raised": ("Cards and buttons", "Notifications, tiles that are off, keys"),
    "background": ("Background", "Behind everything, the keyboard"),
    "text": ("Text", "Text and symbols"),
    "muted": ("Secondary text", "Times, hints, labels"),
}

PRESETS = {
    "mica": (
        "Mica",
        {
            "background": "#EEEAE6",
            "surface": "#FAF8F4",
            "raised": "#FFFDFA",
            "text": "#141414",
            "muted": "#6B665E",
            "accent": "#005FB8",
            "attention": "#B7791F",
        },
    ),
    # Mica's dark theme: Windows 11's dark Mica (a neutral #202020 ground, layers a step lighter,
    # white text) with Fluent's dark accent, the light blue that reads on it
    "mica-dark": (
        "Mica dark",
        {
            "background": "#202020",
            "surface": "#2B2B2B",
            "raised": "#323232",
            "text": "#FFFFFF",
            "muted": "#A8A8A8",
            "accent": "#60CDFF",
            "attention": "#E0A33A",
        },
    ),
    "night": (
        "Night",
        {
            "background": "#050810",
            "surface": "#1B2440",
            "raised": "#263152",
            "text": "#EEF1F7",
            "muted": "#A3ADC2",
            "accent": "#2E7D74",
            "attention": "#E0A33A",
        },
    ),
    "ink": (
        "Ink",
        {
            "background": "#000000",
            "surface": "#151515",
            "raised": "#262626",
            "text": "#F2F2F2",
            "muted": "#A0A0A0",
            "accent": "#3D7FE0",
            "attention": "#E8A33A",
        },
    ),
    "forest": (
        "Forest",
        {
            "background": "#04100B",
            "surface": "#13271E",
            "raised": "#1D392C",
            "text": "#ECF3EE",
            "muted": "#9DB5A8",
            "accent": "#3FA37A",
            "attention": "#E0A33A",
        },
    ),
    "plum": (
        "Plum",
        {
            "background": "#0B0610",
            "surface": "#221830",
            "raised": "#322446",
            "text": "#F1ECF6",
            "muted": "#B3A6C4",
            "accent": "#9C6ADE",
            "attention": "#E8A04A",
        },
    ),
    "ember": (
        "Ember",
        {
            "background": "#0F0705",
            "surface": "#2A1A14",
            "raised": "#3B271E",
            "text": "#F6EEEA",
            "muted": "#C2ACA2",
            "accent": "#D9653B",
            "attention": "#E8B33A",
        },
    ),
    "paper": (
        "Paper",
        {
            "background": "#E6E1D6",
            "surface": "#F3EFE6",
            "raised": "#FFFFFF",
            "text": "#1E2B4F",
            "muted": "#6B6658",
            "accent": "#2E7D74",
            "attention": "#C27C0E",
        },
    ),
}


# The colours without a file (or for what it lacks).
DEFAULT = "mica"

# Mica's accent before it was blue: a file that says Mica with it was written by Settings with
# the old default (the owner never chose the red), so it reads as Mica now.
OLD_MICA_ACCENT = "#C43D18"

# The presets with a light and a dark theme of one design: Dark and Light (Settings > Appearance,
# duo-appearance) switch the interface between them.
LIGHT_DARK = {"mica": "mica-dark"}


def is_light(colours: dict) -> bool:
    """Whether the ground is light (dark text on it): the apps then look light too."""
    v = _hex(colours.get("background")) or PRESETS[DEFAULT][1]["background"]
    r, g, b = (int(v[i : i + 2], 16) / 255 for i in (1, 3, 5))
    return 0.299 * r + 0.587 * g + 0.114 * b > 0.5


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


def load(path: str = PATH) -> dict:
    """{role: "#RRGGBB"}; what the file lacks or gets wrong: the default's."""
    out = dict(PRESETS[DEFAULT][1])
    try:
        with open(path) as f:
            data = json.load(f)
    except (OSError, ValueError):
        return out
    if isinstance(data, dict):
        for role in ROLES:
            value = _hex(data.get(role))
            if value:
                out[role] = value
        if data.get("preset") == DEFAULT and out["accent"] == OLD_MICA_ACCENT:
            out["accent"] = PRESETS[DEFAULT][1]["accent"]
    return out


def preset_of(colours: dict) -> str | None:
    """The preset these colours are, or None (changed by hand)."""
    for name, (_label, preset) in PRESETS.items():
        if all(colours.get(role) == value for role, value in preset.items()):
            return name
    return None


def counterpart(name: str | None, scheme: str) -> str | None:
    """The preset of `name`'s design for `scheme` ("dark" or "light"); None for a preset
    without a pair, or for colours changed by hand (name None)."""
    for light, dark in LIGHT_DARK.items():
        if name in (light, dark):
            return dark if scheme == "dark" else light
    return None


def follow(scheme: str, path: str = PATH) -> dict | None:
    """The interface to `scheme` ("dark" or "light"): a preset with a pair becomes its dark or
    light theme. The colours written, or None (already, or nothing to switch)."""
    colours = load(path)
    name = preset_of(colours)
    want = counterpart(name, scheme)
    if want is None or want == name:
        return None
    colours = dict(PRESETS[want][1])
    save(colours, path)
    return colours


def save(colours: dict, path: str = PATH) -> None:
    """Write every role (and the preset they are, or "custom")."""
    data = {"preset": preset_of(colours) or "custom"}
    data.update({role: _hex(colours.get(role)) or PRESETS[DEFAULT][1][role] for role in ROLES})
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(data, f, indent=1)
        f.write("\n")
    os.replace(tmp, path)
