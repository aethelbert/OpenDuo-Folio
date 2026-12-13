"""The pen one writes with, as duo-wc tells it (its `pen_tool` event and subscribe reply): the
pen's menu is duo-wc's (crate::penmenu, the side button), so the Journal shows no pens of its
own and only follows. What cannot be read leaves the pen as it was."""

from dataclasses import dataclass

from . import tokens
from .strokes import HEX, KINDS, MAX_WIDTH, MIN_WIDTH

TOOLS = {"draw": "pen", "eraser": "eraser", "lasso": "lasso"}  # duo-wc's word: the canvas's


@dataclass(frozen=True)
class PenTool:
    tool: str = "pen"  # "pen" | "eraser" | "lasso"
    kind: str = "pen"  # strokes.KINDS
    color: str = tokens.PEN_INK
    width: float = 0.005  # page units


def from_message(d) -> PenTool | None:
    """duo-wc's `pen_tool`; `None` for what is not one."""
    if not isinstance(d, dict):
        return None
    tool, kind, colour, line = d.get("tool"), d.get("kind"), d.get("colour"), d.get("line")
    if not all(isinstance(word, str) for word in (tool, kind, colour)):
        return None
    if tool not in TOOLS or kind not in KINDS or not HEX.match(colour):
        return None
    if isinstance(line, bool) or not isinstance(line, int | float):
        return None
    return PenTool(TOOLS[tool], kind, colour, min(MAX_WIDTH, max(MIN_WIDTH, float(line))))


def follow(message: dict, app: str, set_pen, undo) -> bool:
    """What `message` (an event of duo-wc's, or its subscribe reply) has for `app`'s pages:
    the pen for `set_pen`, or an `undo`. True when it was one of these events."""
    ok = message.get("ok")
    event = message.get("event")
    pen = from_message(
        message if event == "pen_tool" else ok.get("pen_tool") if isinstance(ok, dict) else None
    )
    if pen is not None:
        set_pen(pen)
    elif event == "pen_undo" and message.get("app") == app:
        undo()
    return event in ("pen_tool", "pen_undo")
