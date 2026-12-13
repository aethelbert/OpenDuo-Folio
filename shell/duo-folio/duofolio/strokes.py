"""The ink model: points, strokes and pages, and their file shape.

Coordinates are in page units: x runs 0..1 across the page's width and y
uses the same unit down the page (0..`Y_MAX`), so a stroke keeps its shape
on a panel of another size or rotation. Everything read from a file is
validated: a bad value raises `ValueError`, never anything else.
"""

import math
import re
import uuid
from dataclasses import dataclass, field

from . import tokens

MAX_POINTS = 20000  # per stroke
MAX_STROKES = 5000  # per page
Y_MAX = 4.0
MIN_WIDTH = 0.0005
MAX_WIDTH = 0.06  # the broadest marker is a little under it
VERSION = 1

PEN_COLORS = {"ink": tokens.PEN_INK, "amber": tokens.INK_AMBER, "tide": tokens.INK_TIDE}

# What draws a stroke: how much of what is under it it covers; its line at no pressure and what
# full pressure adds; a tap's radius (shares of its width). The same as duo-wc's (pentool.rs).
KINDS = {
    "pen": (1.0, 0.6, 0.8, 0.8),
    "pencil": (0.78, 0.35, 1.3, 0.7),
    "marker": (0.38, 1.0, 0.0, 0.5),
}

HEX = re.compile(r"^#[0-9A-Fa-f]{6}$")


@dataclass(frozen=True)
class Point:
    x: float
    y: float
    p: float = 0.5  # pressure, 0..1


@dataclass
class Stroke:
    id: str
    color: str
    width: float  # page units (a fraction of the page's width)
    points: list[Point] = field(default_factory=list)
    kind: str = "pen"  # KINDS

    def bbox(self) -> tuple[float, float, float, float]:
        xs = [p.x for p in self.points]
        ys = [p.y for p in self.points]
        return (min(xs), min(ys), max(xs), max(ys))

    @property
    def is_dot(self) -> bool:
        """A tap: every point is the same place."""
        first = self.points[0]
        return all(p.x == first.x and p.y == first.y for p in self.points)


def new_id() -> str:
    return uuid.uuid4().hex[:12]


def new_stroke(color: str, width: float, points: list[Point], kind: str = "pen") -> Stroke:
    return Stroke(new_id(), color, width, list(points), kind)


def _number(value, what: str) -> float:
    if isinstance(value, bool) or not isinstance(value, int | float):
        raise ValueError("%s is not a number: %r" % (what, value))
    try:
        number = float(value)  # an integer of 400 digits overflows here
    except OverflowError:
        raise ValueError("%s is out of range" % what) from None
    if not math.isfinite(number):
        raise ValueError("%s is not finite" % what)
    return number


def _clamp(value: float, low: float, high: float) -> float:
    return max(low, min(high, value))


def stroke_to_dict(s: Stroke) -> dict:
    d = {
        "id": s.id,
        "color": s.color,
        "width": s.width,
        "points": [[p.x, p.y, p.p] for p in s.points],
    }
    if s.kind != "pen":  # an optional key: a page written with the pen is as before
        d["kind"] = s.kind
    return d


def stroke_from_dict(d) -> Stroke:
    if not isinstance(d, dict):
        raise ValueError("a stroke is an object")
    sid = d.get("id")
    if not isinstance(sid, str) or not sid:
        raise ValueError("a stroke needs an id")
    color = d.get("color")
    if not isinstance(color, str) or not HEX.match(color):
        raise ValueError("a stroke's colour is #RRGGBB, not %r" % (color,))
    width = _clamp(_number(d.get("width"), "width"), MIN_WIDTH, MAX_WIDTH)
    raw = d.get("points")
    if not isinstance(raw, list) or not 1 <= len(raw) <= MAX_POINTS:
        raise ValueError("a stroke has 1..%d points" % MAX_POINTS)
    points = []
    for item in raw:
        if not isinstance(item, list | tuple) or len(item) not in (2, 3):
            raise ValueError("a point is [x, y] or [x, y, pressure]")
        x = _clamp(_number(item[0], "x"), 0.0, 1.0)
        y = _clamp(_number(item[1], "y"), 0.0, Y_MAX)
        p = _clamp(_number(item[2], "pressure"), 0.0, 1.0) if len(item) == 3 else 0.5
        points.append(Point(x, y, p))
    kind = d.get("kind")
    # (one of a later Folio's is drawn as the pen: no page is lost for it)
    known = isinstance(kind, str) and kind in KINDS
    return Stroke(sid, color, width, points, kind if known else "pen")


def smooth(points: list[Point], tolerance: float = 0.0015) -> list[Point]:
    """Drop points closer than `tolerance` to the last kept one; the first and
    last points stay (a non-empty input never gives an empty list)."""
    if not points:
        return []
    out = [points[0]]
    for p in points[1:]:
        last = out[-1]
        if math.hypot(p.x - last.x, p.y - last.y) >= tolerance:
            out.append(p)
    end = points[-1]
    if (end.x, end.y) != (out[-1].x, out[-1].y):
        out.append(end)
    return out


def curve_segments(points: list[Point]) -> list[tuple]:
    """The pieces of the smooth line through `points`, as (start, control, end, pressure):
    quadratic curves from midpoint to midpoint, each pulled by the point between them, a
    straight piece from the first point and to the last. One unbroken line; no corner where
    the pen moved fast between two samples."""
    if len(points) < 2:
        return []

    def mid(a, b):
        return ((a.x + b.x) / 2, (a.y + b.y) / 2)

    first, last = points[0], points[-1]
    start = mid(points[0], points[1])
    out = [((first.x, first.y), (first.x, first.y), start, (points[0].p + points[1].p) / 2)]
    for a, b, c in zip(points, points[1:], points[2:]):
        end = mid(b, c)
        out.append((start, (b.x, b.y), end, (a.p + 2 * b.p + c.p) / 4))
        start = end
    out.append((start, start, (last.x, last.y), (points[-2].p + last.p) / 2))
    return out


def stroke_chunks(points: list[Point], limit: int = MAX_POINTS) -> list[list[Point]]:
    """Split a long stroke so that each piece is one the reader accepts (at most `limit`
    points). Pieces share their joint point, so the ink stays connected."""
    if not points:
        return []
    chunks, start = [], 0
    while True:
        end = min(start + limit, len(points))
        chunks.append(points[start:end])
        if end == len(points):
            return chunks
        start = end - 1


MAX_CARDS = 50  # per page
CARD_LABEL_MAX = 20
CARD_TEXT_MAX = 80


@dataclass
class Card:
    """A small card on the page: an agenda item placed from the hinge (the canvas's 1 + 2).
    `label` is its time ("14:00", "All day"), `text` its title; `x`, `y` its top left in page
    units."""

    id: str
    label: str
    text: str
    x: float
    y: float


@dataclass
class Page:
    number: int
    created: str  # ISO date, YYYY-MM-DD
    strokes: list[Stroke] = field(default_factory=list)
    cards: list[Card] = field(default_factory=list)


def one_line(text: str, limit: int) -> str:
    """`text` as one line (any run of white space one space), at most `limit` characters."""
    return " ".join(text.split())[:limit]


def card_to_dict(c: Card) -> dict:
    return {"id": c.id, "label": c.label, "text": c.text, "x": c.x, "y": c.y}


def card_from_dict(d) -> Card:
    if not isinstance(d, dict):
        raise ValueError("a card is an object")
    cid, label, text = d.get("id"), d.get("label"), d.get("text")
    if not isinstance(cid, str) or not cid:
        raise ValueError("a card needs an id")
    if not isinstance(label, str) or not isinstance(text, str):
        raise ValueError("a card has a label and a text")
    x = _clamp(_number(d.get("x"), "x"), 0.0, 1.0)
    y = _clamp(_number(d.get("y"), "y"), 0.0, Y_MAX)
    return Card(cid, one_line(label, CARD_LABEL_MAX), one_line(text, CARD_TEXT_MAX), x, y)


def _cards(raw) -> list[Card]:
    """The page's cards: each bad one is left out (a card never costs the page its ink)."""
    if not isinstance(raw, list):
        return []
    out = []
    for item in raw:
        try:
            out.append(card_from_dict(item))
        except ValueError:
            continue
        if len(out) == MAX_CARDS:
            break
    return out


def page_to_dict(page: Page) -> dict:
    d = {
        "v": VERSION,
        "number": page.number,
        "created": page.created,
        "strokes": [stroke_to_dict(s) for s in page.strokes],
    }
    if page.cards:  # an optional key: a page without cards is written as before
        d["cards"] = [card_to_dict(c) for c in page.cards]
    return d


def page_from_dict(d) -> Page:
    if not isinstance(d, dict):
        raise ValueError("a page is an object")
    if d.get("v") != VERSION or isinstance(d.get("v"), bool):
        raise ValueError("unknown page version %r" % (d.get("v"),))
    number = d.get("number")
    if isinstance(number, bool) or not isinstance(number, int) or number < 1:
        raise ValueError("a page number is 1 or more")
    created = d.get("created")
    if not isinstance(created, str):
        raise ValueError("a page has a created date")
    raw = d.get("strokes")
    if not isinstance(raw, list) or len(raw) > MAX_STROKES:
        raise ValueError("a page has at most %d strokes" % MAX_STROKES)
    return Page(number, created, [stroke_from_dict(s) for s in raw], _cards(d.get("cards")))
