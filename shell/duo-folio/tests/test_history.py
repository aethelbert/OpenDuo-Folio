"""Tests of the undo history."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.history import History
from duofolio.strokes import Card, Page, Point, Stroke


def stroke(name):
    return Stroke(name, tokens.PEN_INK, 0.004, [Point(0.1, 0.1)])


def ids(page):
    return [s.id for s in page.strokes]


class HistoryTests(unittest.TestCase):
    def setUp(self):
        self.page = Page(1, "2026-11-19", [])
        self.h = History(self.page)

    def test_undo_redo_order(self):
        self.h.add(stroke("s1"))
        self.h.add(stroke("s2"))
        self.assertTrue(self.h.undo())
        self.assertEqual(ids(self.page), ["s1"])
        self.assertTrue(self.h.redo())
        self.assertEqual(ids(self.page), ["s1", "s2"])
        self.assertFalse(self.h.redo())

    def test_add_after_undo_clears_redo(self):
        self.h.add(stroke("s1"))
        self.h.undo()
        self.assertTrue(self.h.can_redo)
        self.h.add(stroke("s2"))
        self.assertFalse(self.h.can_redo)
        self.assertEqual(ids(self.page), ["s2"])

    def test_remove_is_undoable_and_restores_position(self):
        for n in ("a", "b", "c"):
            self.h.add(stroke(n))
        removed = self.h.remove(["a", "c"])
        self.assertEqual([s.id for s in removed], ["a", "c"])
        self.assertEqual(ids(self.page), ["b"])
        self.assertTrue(self.h.undo())
        self.assertEqual(ids(self.page), ["a", "b", "c"])
        self.assertTrue(self.h.redo())
        self.assertEqual(ids(self.page), ["b"])

    def test_unknown_ids_record_nothing(self):
        self.assertEqual(self.h.remove(["nope"]), [])
        self.assertFalse(self.h.can_undo)

    def test_limit(self):
        h = History(self.page, limit=3)
        for n in range(5):
            h.add(stroke("s%d" % n))
        self.assertEqual([h.undo() for _ in range(4)], [True, True, True, False])
        self.assertEqual(ids(self.page), ["s0", "s1"])


class PutBackTests(unittest.TestCase):
    """Cleared ink brought back: one step, undone and redone as one."""

    def test_put_back_is_one_step(self):
        page = Page(1, "2026-11-19", [stroke("new")])
        h = History(page)
        h.put_back([stroke("a"), stroke("b")])
        self.assertEqual(ids(page), ["new", "a", "b"])
        self.assertTrue(h.undo())
        self.assertEqual(ids(page), ["new"])
        self.assertTrue(h.redo())
        self.assertEqual(ids(page), ["new", "a", "b"])

    def test_nothing_to_put_back_records_nothing(self):
        h = History(Page(1, "2026-11-19", []))
        h.put_back([])
        self.assertFalse(h.can_undo)


class CardTests(unittest.TestCase):
    """A card placed from the hinge, or rubbed out, is one step undo takes back."""

    def setUp(self):
        self.page = Page(1, "2026-12-12", [])
        self.h = History(self.page)

    def test_placing_a_card_undoes_and_redoes(self):
        card = Card("c1", "14:00", "Design review", 0.05, 0.1)
        self.h.add_card(card)
        self.assertEqual(self.page.cards, [card])
        self.assertTrue(self.h.undo())
        self.assertEqual(self.page.cards, [])
        self.assertTrue(self.h.redo())
        self.assertEqual(self.page.cards, [card])

    def test_removing_a_card_puts_it_back_where_it_was(self):
        a, b = Card("a", "", "A", 0.1, 0.1), Card("b", "", "B", 0.1, 0.3)
        self.page.cards[:] = [a, b]
        self.assertIsNone(self.h.remove_card("nope"))
        self.assertFalse(self.h.can_undo)
        self.assertEqual(self.h.remove_card("a"), a)
        self.assertEqual(self.page.cards, [b])
        self.h.undo()
        self.assertEqual(self.page.cards, [a, b])
        self.h.redo()
        self.assertEqual(self.page.cards, [b])

    def test_strokes_and_cards_share_one_history(self):
        self.h.add(stroke("s1"))
        self.h.add_card(Card("c", "", "C", 0.1, 0.1))
        self.h.undo()
        self.assertEqual((ids(self.page), self.page.cards), (["s1"], []))


if __name__ == "__main__":
    unittest.main()
