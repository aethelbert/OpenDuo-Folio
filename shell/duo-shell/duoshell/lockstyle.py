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


def clock_panels(style: Style, panels: dict[str, float], lit: list[str]) -> set[str]:
    """The lock panels that show the clock and the date. Classic: every panel. Folio: one, the
    rightmost lit panel (by its x in the compositor's layout), or the rightmost panel when none
    is lit yet (the screens come on after the lock is drawn)."""
    if style.align != "left":
        return set(panels)
    candidates = [name for name in panels if name in lit] or list(panels)
    if not candidates:
        return set()
    return {max(candidates, key=lambda name: panels[name])}
