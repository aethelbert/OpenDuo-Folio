"""Undo and redo for a page's strokes and cards: operations, not snapshots."""

from .strokes import Card, Page, Stroke


class History:
    def __init__(self, page: Page, limit: int = 100):
        self.page = page
        self.limit = limit
        self._undo: list[tuple] = []
        self._redo: list[tuple] = []

    @property
    def can_undo(self) -> bool:
        return bool(self._undo)

    @property
    def can_redo(self) -> bool:
        return bool(self._redo)

    def add(self, stroke: Stroke) -> None:
        self.page.strokes.append(stroke)
        self._push(("add", stroke))

    def remove(self, ids: list[str]) -> list[Stroke]:
        """Take strokes off the page; unknown ids are ignored (and nothing is recorded
        when none is known). Returns the removed strokes in page order."""
        wanted = set(ids)
        removed = [(i, s) for i, s in enumerate(self.page.strokes) if s.id in wanted]
        if not removed:
            return []
        self.page.strokes[:] = [s for s in self.page.strokes if s.id not in wanted]
        self._push(("remove", removed))
        return [s for _, s in removed]

    def put_back(self, strokes: list[Stroke]) -> None:
        """Strokes back on the page (a cleared page's ink), at the end, as one step."""
        if strokes:
            self.page.strokes.extend(strokes)
            self._push(("put", list(strokes)))

    def add_card(self, card: Card) -> None:
        """A card placed on the page (from the hinge)."""
        self.page.cards.append(card)
        self._push(("card", card))

    def remove_card(self, card_id: str) -> Card | None:
        """Take a card off the page; `None` (and nothing recorded) for an unknown id."""
        index = next((i for i, c in enumerate(self.page.cards) if c.id == card_id), None)
        if index is None:
            return None
        card = self.page.cards.pop(index)
        self._push(("uncard", index, card))
        return card

    def _drop_card(self, card_id: str) -> None:
        self.page.cards[:] = [c for c in self.page.cards if c.id != card_id]

    def undo(self) -> bool:
        if not self._undo:
            return False
        op = self._undo.pop()
        if op[0] == "card":
            self._drop_card(op[1].id)
        elif op[0] == "uncard":
            self.page.cards.insert(op[1], op[2])
        elif op[0] == "add":
            self._drop([op[1].id])
        elif op[0] == "put":
            self._drop([s.id for s in op[1]])
        else:
            for index, stroke in op[1]:  # ascending: each goes back where it was
                self.page.strokes.insert(index, stroke)
        self._redo.append(op)
        return True

    def redo(self) -> bool:
        if not self._redo:
            return False
        op = self._redo.pop()
        if op[0] == "card":
            self.page.cards.append(op[1])
        elif op[0] == "uncard":
            self._drop_card(op[2].id)
        elif op[0] == "add":
            self.page.strokes.append(op[1])
        elif op[0] == "put":
            self.page.strokes.extend(op[1])
        else:
            self._drop([s.id for _, s in op[1]])
        self._undo.append(op)
        return True

    def _drop(self, ids: list[str]) -> None:
        gone = set(ids)
        self.page.strokes[:] = [s for s in self.page.strokes if s.id not in gone]

    def _push(self, op: tuple) -> None:
        self._undo.append(op)
        self._redo.clear()
        if len(self._undo) > self.limit:
            del self._undo[0]
