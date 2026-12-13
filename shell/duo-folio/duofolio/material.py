"""What a theme's things are made of, for GTK: the declarations of a button, a well, a card in
each theme, as duo-wc draws them in its own (compositor/duo-wc/src/material.rs).

`shades` gives a theme's colours light or dark, every one spelled out; `skins` the CSS
declarations that use them. They are apart because the apps' stylesheet (theme.py) carries both
schemes in one file: it hands `skins` colours that change with the app's own light or dark.
"""

from .tokens import contrast, is_light_ground, mix

# What there is: something to press, the same held or chosen, the same on (the accent), something
# to write in, something that lies on the ground, something that floats over it.
SKINS = ("button", "pressed", "on", "well", "card", "sheet")

WHITE, BLACK = "#FFFFFF", "#000000"

# How far (px) what is thrown on the ground reaches: what lies in a list keeps as much room, or
# the list's edge cuts it off.
REACH = {"neumorphic": 8, "skeuomorphic": 3}


def shades(theme: str, t: dict) -> dict:
    """The colours `skins` uses, from a scheme's tokens (tokens.all_tokens)."""
    light = is_light_ground(t["OFF"])
    face, text, accent = t["RAISED"], t["TEXT"], t["TIDE"]
    # a card is the brightest there is on a light ground, a step up from a dark one
    card = t["RAISED"] if light else t["SLAB"]
    on_accent = t["ON_TIDE"]
    s = {
        "ground": t["NIGHT"],
        "sheet": t["SLAB"],
        "card": card,
        "face": face,
        "held": mix(face, text, 0.14),
        "text": text,
        "accent": accent,
        "on_accent": on_accent,
        "edge": mix(card, text, 0.1),
        "well": mix(t["SLAB"], t["RAISED"], 0.5),
        # the light's side and the other one
        "hi": mix(face, WHITE, 0.0 if light else 0.06),
        "mid": mix(face, BLACK, 0.4),
        "lo": mix(face, text if light else BLACK, 0.22),
        # a glossy fill from top to bottom
        "top": face,
        "bottom": face,
        "accent_top": accent,
        "accent_bottom": accent,
    }
    if theme == "skeuomorphic":
        s["top"] = mix(face, WHITE, 0.6 if light else 0.07)
        s["bottom"] = mix(face, BLACK, 0.1)
        # the gloss goes as far as the label on it still reads
        s["accent_top"] = next(
            c
            for c in (mix(accent, WHITE, k / 100) for k in (22, 16, 10, 5, 0))
            if contrast(c, on_accent) >= 3.4
        )
        s["accent_bottom"] = mix(accent, BLACK, 0.12)
        s["hi"] = mix(face, WHITE, 0.95 if light else 0.28)
        s["lo"] = mix(face, BLACK, 0.42)
        s["well"] = mix(t["SLAB"], BLACK if not light else WHITE, 0.3)
    elif theme == "neumorphic":
        s["hi"] = mix(face, WHITE, 0.95 if light else 0.07)
        s["lo"] = mix(face, BLACK, 0.2 if light else 0.5)
        s["well"] = face
    elif theme == "classic":
        s["hi"] = WHITE if light else "#9E9E9E"
        s["lo"] = "#0A0A0A" if light else BLACK
        s["well"] = WHITE if light else mix(t["SLAB"], BLACK, 0.5)
        s["held"] = face
    elif theme == "ink":
        s["held"] = mix(face, text, 0.18)
    return s


def _css(background: str, colour: str, border: str = "none", shadow: str = "none") -> str:
    return "background: %s; color: %s; border: %s; box-shadow: %s;" % (
        background,
        colour,
        border,
        shadow,
    )


def skins(theme: str, c: dict) -> dict:
    """{skin: declarations} in the colours `c` (shades' names; any CSS colour)."""
    made = {
        "skeuomorphic": _skeuomorphic,
        "neumorphic": _neumorphic,
        "currier": _currier,
        "classic": _classic,
        "metronome": _metronome,
        "ink": _ink,
    }.get(theme, _affluent)(c)
    return dict(zip(SKINS, made, strict=True))


def _affluent(c: dict) -> tuple:
    """Flat, a thin edge, the lower one of what one presses a little darker."""
    edge = "1px solid %(edge)s" % c
    pressable = edge + "; border-bottom-color: %(lo)s" % c
    return (
        _css(c["face"], c["text"], pressable),
        _css(c["held"], c["text"], edge),
        _css(c["accent"], c["on_accent"], "1px solid %(accent)s" % c),
        _css(c["well"], c["text"], edge),
        _css(c["card"], c["text"], edge),
        _css(c["sheet"], c["text"], edge, "0 8px 16px rgba(0, 0, 0, 0.14)"),
    )


def _skeuomorphic(c: dict) -> tuple:
    """Gloss over a bevel; everything casts a short hard shadow."""
    rim = "1px solid %(lo)s" % c
    stands = "inset 0 1px %(hi)s, 0 1px 3px rgba(0, 0, 0, 0.35)" % c
    sunk = "inset 0 1px 4px rgba(0, 0, 0, 0.4)"

    def glossy(top: str, bottom: str) -> str:
        return "linear-gradient(to bottom, %s, %s)" % (c[top], c[bottom])

    return (
        _css(glossy("top", "bottom"), c["text"], rim, stands),
        _css(glossy("bottom", "held"), c["text"], rim, sunk),
        _css(
            glossy("accent_top", "accent_bottom"),
            c["on_accent"],
            rim,
            "0 1px 3px rgba(0, 0, 0, 0.35)",
        ),
        _css(c["well"], c["text"], rim, sunk),
        _css(c["card"], c["text"], rim, stands),
        _css(c["sheet"], c["text"], rim, "0 10px 24px rgba(0, 0, 0, 0.45)"),
    )


def _neumorphic(c: dict) -> tuple:
    """Out of the ground, or into it: a shadow to the lower right, a light to the upper left."""
    out = "3px 3px 6px %(lo)s, -3px -3px 6px %(hi)s" % c
    into = "inset 3px 3px 6px %(lo)s, inset -3px -3px 6px %(hi)s" % c
    return (
        _css(c["face"], c["text"], shadow=out),
        _css(c["face"], c["text"], shadow=into),
        _css(c["accent"], c["on_accent"], shadow=out),
        _css(c["well"], c["text"], shadow=into),
        _css(c["card"], c["text"], shadow=out),
        _css(c["sheet"], c["text"], shadow="6px 6px 14px %(lo)s, -6px -6px 14px %(hi)s" % c),
    )


def _currier(c: dict) -> tuple:
    """Paper on paper: a thin edge, and what is pressed lies there like a card."""
    edge = "1px solid %(edge)s" % c
    lies = "0 1px 2px rgba(0, 0, 0, 0.16)"
    return (
        _css(c["face"], c["text"], edge, lies),
        _css(c["held"], c["text"], edge),
        _css(c["accent"], c["on_accent"], "1px solid %(accent)s" % c, lies),
        _css(c["well"], c["text"], edge),
        _css(c["card"], c["text"], edge, lies),
        _css(c["sheet"], c["text"], edge, "0 6px 14px rgba(0, 0, 0, 0.14)"),
    )


def _classic(c: dict) -> tuple:
    """A slab of the nineties, two steps at every edge; pushed in, the other way round."""

    def slab(hi: str, lo: str, inner: str) -> str:
        return "inset 1px 1px %s, inset -1px -1px %s, inset %s %s" % (
            c[hi],
            c[lo],
            inner,
            c["mid"],
        )

    up, down = slab("hi", "lo", "-2px -2px"), slab("lo", "hi", "2px 2px")
    return (
        _css(c["face"], c["text"], shadow=up),
        _css(c["held"], c["text"], shadow=down),
        _css(c["accent"], c["on_accent"], shadow=down),
        _css(c["well"], c["text"], shadow=down),
        _css(c["card"], c["text"], shadow=up),
        _css(c["sheet"], c["text"], shadow=up),
    )


def _metronome(c: dict) -> tuple:
    """Flat, and nothing else."""
    return (
        _css(c["face"], c["text"]),
        _css(c["held"], c["text"]),
        _css(c["accent"], c["on_accent"]),
        _css(c["face"], c["text"]),
        _css(c["sheet"], c["text"]),
        _css(c["sheet"], c["text"]),
    )


def _ink(c: dict) -> tuple:
    """A line around it; what is on is filled in."""
    line = "1px solid %(text)s" % c
    return (
        _css(c["face"], c["text"], line),
        _css(c["held"], c["text"], line),
        _css(c["accent"], c["on_accent"], line),
        _css(c["well"], c["text"], line),
        _css(c["card"], c["text"], line),
        _css(c["sheet"], c["text"], "2px solid %(text)s" % c),
    )
