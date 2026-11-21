"""The lock screen's looks (lockclient.py paints, this decides): the classic black screen with
a blue glow and a centred clock, and Folio's: Night, an amber accent rule, the clock and the
date left-aligned and large. Pure, so it is tested without a display."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Style:
    background: tuple[float, float, float]
    accent: tuple[float, float, float]
    glow: bool
    align: str  # "centre" or "left"
    rule: bool  # an accent rule above the clock
    font: str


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
