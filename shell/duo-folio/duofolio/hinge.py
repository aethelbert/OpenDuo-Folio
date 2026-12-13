"""The hinge: a pocket for what you clip on Today (an agenda item, a task's or a pin's ink)
until you place it on a page of the Journal (the canvas's 1 + 2, after the Currier booklet).

The pocket is a file of Folio's data (`hinge.json`, written atomically as the pages are), so
what was clipped is still there after a restart. A thing is clipped once (its `source`, such
as `event:<begin>:<title>` or `clip:<id>`, names it). Placing takes it out: ink goes onto the
page as new strokes (the clip keeps its own), an agenda item as a small card.

Placing finds room: under what the page already holds while that stays in view, else at the
top. Page units, as the strokes use (x 0..1 across the page, y in the same unit down it).
"""

import copy
import pathlib
from dataclasses import dataclass, field, replace

from .journalstore import atomic_write_json, read_or_aside
from .strokes import (
    MIN_WIDTH,
    Y_MAX,
    Card,
    Page,
    Point,
    Stroke,
    new_id,
    one_line,
    stroke_from_dict,
    stroke_to_dict,
)

VERSION = 1
TEXT_MAX = 80
LABEL_MAX = 20
MAX_ITEMS = 50
MARGIN = 0.05  # from the page's left and top
GAP = 0.03  # between what is there and what is placed
CARD_W = 0.42  # a placed card, of the page's width
CARD_H = 0.12  # tall enough for its two lines on a portrait page


@dataclass
class HingeItem:
    id: str
    source: str  # what was clipped: one item per source
    kind: str  # "event" | "ink"
    label: str  # an event's time ("14:00"), the ink's kind ("Task", "Pinned")
    text: str = ""  # an event's title
    strokes: list[Stroke] = field(default_factory=list)


def _item_to_dict(i: HingeItem) -> dict:
    return {
        "id": i.id,
        "source": i.source,
        "kind": i.kind,
        "label": i.label,
        "text": i.text,
        "strokes": [stroke_to_dict(s) for s in i.strokes],
    }


def _item_from_dict(d) -> HingeItem:
    if not isinstance(d, dict):
        raise ValueError("an item is an object")
    iid, source, kind = d.get("id"), d.get("source"), d.get("kind")
    label, text, raw = d.get("label"), d.get("text", ""), d.get("strokes", [])
    if not isinstance(iid, str) or not iid or not isinstance(source, str) or not source:
        raise ValueError("an item has an id and a source")
    if kind not in ("event", "ink"):
        raise ValueError("an item is an event or ink")
    if not isinstance(label, str) or not isinstance(text, str) or not isinstance(raw, list):
        raise ValueError("an item has a label, a text and strokes")
    strokes = [stroke_from_dict(s) for s in raw]
    if kind == "ink" and not strokes:
        raise ValueError("an ink item has strokes")
    return HingeItem(
        iid, source, kind, one_line(label, LABEL_MAX), one_line(text, TEXT_MAX), strokes
    )


def _items_from_data(data) -> list[HingeItem]:
    if not isinstance(data, dict) or data.get("v") != VERSION:
        raise ValueError("unknown hinge file")
    raw = data.get("items")
    if not isinstance(raw, list):
        raise ValueError("the hinge's items are a list")
    out = []
    for d in raw[:MAX_ITEMS]:
        try:
            out.append(_item_from_dict(d))
        except ValueError:
            continue  # one bad item does not empty the pocket
    return out


class HingeStore:
    def __init__(self, path: pathlib.Path):
        self.path = pathlib.Path(path)
        self._items: list[HingeItem] = read_or_aside(self.path, _items_from_data) or []

    def _save(self) -> None:
        atomic_write_json(
            self.path, {"v": VERSION, "items": [_item_to_dict(i) for i in self._items]}
        )

    def items(self) -> list[HingeItem]:
        """What the hinge holds, in the order it was clipped."""
        return list(self._items)

    def has(self, source: str) -> bool:
        return any(i.source == source for i in self._items)

    def _add(self, item: HingeItem) -> HingeItem | None:
        if self.has(item.source) or len(self._items) >= MAX_ITEMS:
            return None
        self._items.append(item)
        self._save()
        return item

    def add_event(self, source: str, label: str, text: str) -> HingeItem | None:
        """An agenda item; `None` when it is in the hinge already (or the hinge is full)."""
        item = HingeItem(
            new_id(), source, "event", one_line(label, LABEL_MAX), one_line(text, TEXT_MAX)
        )
        return self._add(item)

    def add_ink(self, source: str, label: str, strokes: list[Stroke]) -> HingeItem | None:
        """A task's or a pin's ink (a copy); `None` when it is in the hinge already."""
        if not strokes:
            return None
        item = HingeItem(new_id(), source, "ink", one_line(label, LABEL_MAX), "")
        item.strokes = copy.deepcopy(strokes)
        return self._add(item)

    def take(self, item_id: str) -> HingeItem | None:
        """Take an item out (it was placed); `None` for one the hinge does not hold."""
        item = next((i for i in self._items if i.id == item_id), None)
        if item is not None:
            self._items.remove(item)
            self._save()
        return item

    def take_source(self, source: str) -> HingeItem | None:
        """Take out what was clipped from `source` (its clip tapped again)."""
        item = next((i for i in self._items if i.source == source), None)
        return self.take(item.id) if item is not None else None


# -- placing -------------------------------------------------------------------------


def free_top(page: Page, height: float, visible: float) -> float:
    """Where something `height` tall goes down the page: under the lowest ink or card, while
    it stays within the `visible` part of the page; otherwise (and on an empty page) at the
    top."""
    bottoms = [s.bbox()[3] for s in page.strokes if s.points]
    bottoms += [c.y + CARD_H for c in page.cards]
    if not bottoms:
        return MARGIN
    y = max(MARGIN, max(bottoms) + GAP)
    return y if y + height <= visible else MARGIN


def place_ink(strokes: list[Stroke], page: Page, visible: float) -> list[Stroke]:
    """The clipped `strokes` as new strokes for `page`: at the left margin, where there is room
    (free_top), shrunk only when wider than the page."""
    pts = [p for s in strokes for p in s.points]
    if not pts:
        return []
    x0, y0 = min(p.x for p in pts), min(p.y for p in pts)
    x1, y1 = max(p.x for p in pts), max(p.y for p in pts)
    room = 1.0 - 2 * MARGIN
    k = min(1.0, room / (x1 - x0)) if x1 > x0 else 1.0
    top = free_top(page, (y1 - y0) * k, visible)

    def moved(p: Point) -> Point:
        x = min(1.0, max(0.0, MARGIN + (p.x - x0) * k))
        y = min(Y_MAX, max(0.0, top + (p.y - y0) * k))
        return Point(x, y, p.p)

    return [
        replace(
            s, id=new_id(), width=max(MIN_WIDTH, s.width * k), points=[moved(p) for p in s.points]
        )
        for s in strokes
    ]


def card_spot(page: Page, visible: float) -> tuple[float, float]:
    """Where a placed card's top left goes."""
    return (MARGIN, free_top(page, CARD_H, visible))


def card_at(cards: list[Card], x: float, y: float) -> Card | None:
    """The card under (x, y), the one placed last when they overlap (it is drawn on top)."""
    for c in reversed(cards):
        if c.x <= x <= c.x + CARD_W and c.y <= y <= c.y + CARD_H:
            return c
    return None


def facing_edge(journal: tuple[int, int], today: tuple[int, int] | None) -> str:
    """The Journal panel's edge that faces Today's panel ("top", "bottom", "left", "right"),
    from the panels' positions in the layout: the hinge between the screens. One panel by
    itself: its right edge."""
    if today is None or tuple(today) == tuple(journal):
        return "right"
    dx, dy = today[0] - journal[0], today[1] - journal[1]
    if abs(dy) > abs(dx):
        return "bottom" if dy > 0 else "top"
    return "right" if dx > 0 else "left"
