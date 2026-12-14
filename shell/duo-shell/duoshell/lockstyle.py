"""The lock screen's looks (lockclient.py paints, this decides).

duo-wc draws the lock screen (compositor/duo-wc/src/lockscene.rs: the ground, the clock, the date,
the notifications, the hint, all that moves) and says in get_state's `lock` which panel the way in
is on and the interface's colours: `scene` makes of it the look duo-lock paints the rest with (the
PIN's keys, the emergency button, a call), on a clear surface.

With an older duo-wc, or one that does not answer, duo-lock paints all of it, still: the classic
black screen with a blue glow and a centred clock, or Folio's first look (Night, an amber rule, the
clock and the date left-aligned and large). Pure, so it is tested without a display."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Style:
    background: tuple[float, float, float]
    accent: tuple[float, float, float]
    glow: bool
    align: str  # "centre" or "left"
    rule: bool  # an accent rule above the clock
    font: str
    text: tuple[float, float, float] = (0.95, 0.953, 0.96)
    key: tuple[float, float, float, float] = (1.0, 1.0, 1.0, 0.12)
    key_held: tuple[float, float, float, float] = (1.0, 1.0, 1.0, 0.30)
    key_edge: tuple[float, float, float] | None = None
    key_text: tuple[float, float, float] = (1.0, 1.0, 1.0)
    on_accent: tuple[float, float, float] = (1.0, 1.0, 1.0)
    alert: tuple[float, float, float] = (1.0, 0.45, 0.45)
    corner: float | None = None  # of keys and buttons; None: round ones
    clear: bool = False  # duo-wc draws the ground, the clock, the notifications and the hint


@dataclass(frozen=True)
class Anchor:
    x: float
    clock_y: float
    date_y: float
    rule_y: float | None
    clock_size: float
    date_size: float
    align: str


STYLES = {
    "classic": Style((0.0, 0.0, 0.0), (0.208, 0.518, 0.894), True, "centre", False, "Cantarell"),
    "folio": Style(
        (0x0F / 255, 0x15 / 255, 0x26 / 255),
        (0xE0 / 255, 0xA3 / 255, 0x3A / 255),
        False,
        "left",
        True,
        "Manrope",
    ),
}


def get(name: str | None) -> Style:
    return STYLES.get(name or "", STYLES["classic"])


def anchor(style: Style, w: float, h: float) -> Anchor:
    """Where the clock and the date go on a w x h panel."""
    if style.align == "left":
        size = min(96.0, w * 0.26)  # the clock never outgrows a narrow panel
        # the rule above the clock keeps a margin from the top edge, also on its side
        clock_y = max(h * 0.21, size * 0.95 + h * 0.06)
        date_y = clock_y + max(28.0, size * 0.36)
        return Anchor(w * 0.09, clock_y, date_y, clock_y - size * 0.95, size, 18.0, "left")
    return Anchor(w / 2, h * 0.17, h * 0.225, None, 84.0, 17.0, "centre")


def roles(
    style: Style, panels: dict[str, tuple[float, float]], lit: list[str], swipe: bool
) -> dict[str, set[str]]:
    """What each lock panel shows: {panel: a set of "clock" (the clock and the date), "unlock"
    (the swipe hint, or the PIN dots and keypad; the emergency button) and "notes" (the
    notifications)}. `panels` are the panels' (x, y) in the compositor's layout.

    Classic: the clock and the way to unlock on every panel. Folio: one display over both
    panels (the owner, 2026-11-21): the clock on the first lit panel in reading order (the upper
    one stacked, the left one side by side; every panel counts while none is lit yet, as the
    screens come on after the lock is drawn), the way to unlock on the other one, and the
    notifications with it on a swipe lock, under the clock on a PIN lock (whose keypad fills
    the other panel). One panel lit has it all, but a PIN lock's notifications (no room)."""
    if style.align != "left":
        return {name: {"clock", "unlock"} for name in panels}
    candidates = [name for name in panels if name in lit] or list(panels)
    if not candidates:
        return {}
    clock = min(candidates, key=lambda name: (panels[name][1], panels[name][0]))
    out = {name: {"unlock"} for name in panels}
    if len(candidates) == 1:
        out[clock] = {"clock", "unlock", "notes"} if swipe else {"clock", "unlock"}
        return out
    out[clock] = {"clock"} if swipe else {"clock", "notes"}
    if swipe:
        for name in candidates:
            if name != clock:
                out[name].add("notes")
    return out


# -- on duo-wc's scene -------------------------------------------------------------------------

# The default theme's dark colours, for what duo-wc does not say.
DEFAULTS = {
    "background": "#202020",
    "raised": "#3A3A3A",
    "text": "#FFFFFF",
    "accent": "#60CDFF",
}
CORNER = 8.0
# The themes' text (duo-wc's glyphs.rs), by family.
FONTS = {
    "skeuomorphic": "Liberation Sans",
    "neumorphic": "Manrope",
    "currier": "Inter",
    "classic": "DejaVu Sans Condensed",
    "ink": "JetBrains Mono",
}


def _colour(value: object) -> tuple[float, float, float] | None:
    if not isinstance(value, str) or len(value) != 7 or value[0] != "#":
        return None
    try:
        return tuple(int(value[i : i + 2], 16) / 255 for i in (1, 3, 5))
    except ValueError:
        return None


def _mix(a: tuple, b: tuple, t: float) -> tuple[float, float, float]:
    return tuple(x + (y - x) * t for x, y in zip(a, b, strict=True))


def _light(c: tuple[float, float, float]) -> bool:
    """Whether black reads better on it than white."""

    def linear(v: float) -> float:
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    luminance = 0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
    return (luminance + 0.05) ** 2 > 1.05 * 0.05


def scene(state: object) -> tuple[dict[str, set[str]], Style] | None:
    """What duo-wc's get_state says of the lock screen it draws: what is on each panel ({panel: a
    set of "clock" and "unlock"}) and the look to paint the rest with. None: it draws none."""
    lock = state.get("lock") if isinstance(state, dict) else None
    if not isinstance(lock, dict) or lock.get("scene") is not True:
        return None
    on: dict[str, set[str]] = {}
    for part in ("clock", "unlock"):
        names = lock.get(part)
        for name in names if isinstance(names, list) else []:
            on.setdefault(str(name), set()).add(part)
    look = lock.get("look")
    look = look if isinstance(look, dict) else {}
    c = {role: _colour(look.get(role)) or _colour(default) for role, default in DEFAULTS.items()}
    corner = look.get("corner")
    raised, text = c["raised"], c["text"]
    light = _light(c["background"])
    style = Style(
        background=c["background"],
        accent=c["accent"],
        glow=False,
        align="left",
        rule=False,
        font=FONTS.get(str(look.get("theme")), "Open Sans"),
        text=text,
        key=(*raised, 1.0),
        key_held=(*_mix(raised, text, 0.2), 1.0),
        key_edge=_mix(raised, text, 0.12),
        key_text=text,
        on_accent=(0.0, 0.0, 0.0) if _light(c["accent"]) else (1.0, 1.0, 1.0),
        alert=(0xC4 / 255, 0x2B / 255, 0x1C / 255) if light else (1.0, 0x99 / 255, 0xA4 / 255),
        corner=float(corner) if isinstance(corner, (int, float)) else CORNER,
        clear=True,
    )
    return on, style
