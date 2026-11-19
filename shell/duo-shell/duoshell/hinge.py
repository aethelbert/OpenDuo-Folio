"""Where a window spread over both panels meets the hinge (pure), for apps that lay out two
parts (a sidebar and a page, two notebook pages): the first part should end exactly at the
first panel's edge and the second start after the gap, never under it.

Only side by side (the book): in landscape, on one panel, or over stacked panels the app keeps
its own split (the owner).

A Wayland app knows its size, not its place: it is spanned when it is longer than a panel and
the gap along the panels' axis, and then it covers both panels from the first one's start (duo-wc
places a spanned window on the panels' bounding box, less the bars at its edges, crate state
Placement::Span). The panels come from duo-wc's get_outputs (a Read request, allowed for apps).
"""

from dataclasses import dataclass


@dataclass(frozen=True)
class Split:
    spanned: bool
    stacked: bool  # kept for callers; always False (stacked panels are not split)
    first: int  # logical px of the window on the first panel (left, or top)
    gap: int  # the hinge gap between the panels (logical px)


NONE = Split(False, False, 0, 0)


def panels_from(reply) -> list:
    """get_outputs' reply -> the outputs list (empty when there is none)."""
    if not isinstance(reply, dict):
        return []
    outputs = reply.get("outputs")
    return outputs if isinstance(outputs, list) else []


def split(width: int, height: int, panels: list) -> Split:
    """The split for a window of `width` x `height` given the panels ({name, x, y, w, h})."""
    try:
        two = sorted(panels, key=lambda p: (p["x"], p["y"]))[:2]
        if len(two) < 2:
            return NONE
        a, b = two
        if abs(b["y"] - a["y"]) > abs(b["x"] - a["x"]):
            # Stacked (the phone on its side): the app keeps its own split (the owner).
            return NONE
        box = b["x"] + b["w"] - a["x"]
        gap = max(0, int(b["x"] - (a["x"] + a["w"])))
        first_panel = a["w"]
    except (KeyError, TypeError):
        return NONE
    if width <= first_panel + gap:
        return NONE
    # What the window lacks of the whole box comes off the first part.
    return Split(True, False, int(first_panel - (box - width)), gap)
