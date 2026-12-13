"""Tests of the hinge: the pocket of clipped things (the canvas's 1 + 2) and placing them."""

import os
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.hinge import (
    CARD_H,
    CARD_W,
    MARGIN,
    HingeStore,
    card_at,
    card_spot,
    facing_edge,
    free_top,
    place_ink,
)
from duofolio.strokes import Card, Page, Point, Stroke, new_stroke


def ink(x0, y0, x1, y1):
    return new_stroke(tokens.PEN_INK, 0.004, [Point(x0, y0), Point(x1, y1)])


class Store(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.path = pathlib.Path(self._tmp.name) / "hinge.json"

    def test_clipped_things_are_kept_in_order_across_a_restart(self):
        store = HingeStore(self.path)
        store.add_event("event:1:Design review", "14:00", "Design review")
        stroke = ink(0.1, 0.1, 0.3, 0.2)
        store.add_ink("clip:abc", "Task", [stroke])
        items = HingeStore(self.path).items()
        self.assertEqual([i.kind for i in items], ["event", "ink"])
        self.assertEqual((items[0].label, items[0].text), ("14:00", "Design review"))
        self.assertEqual(items[1].label, "Task")
        self.assertEqual(items[1].strokes[0].points, stroke.points)

    def test_the_same_thing_twice_is_kept_once(self):
        store = HingeStore(self.path)
        self.assertIsNotNone(store.add_event("event:1:x", "09:30", "Stand-up"))
        self.assertIsNone(store.add_event("event:1:x", "09:30", "Stand-up"))
        self.assertEqual(len(store.items()), 1)
        self.assertTrue(store.has("event:1:x"))
        self.assertFalse(store.has("event:2:x"))

    def test_taking_one_out(self):
        store = HingeStore(self.path)
        item = store.add_event("event:1:x", "09:30", "Stand-up")
        self.assertIsNone(store.take("nope"))
        self.assertEqual(store.take(item.id), item)
        self.assertEqual(HingeStore(self.path).items(), [])

    def test_a_second_tap_on_the_clip_takes_it_out_by_what_it_clipped(self):
        store = HingeStore(self.path)
        store.add_event("event:1:x", "09:30", "Stand-up")
        self.assertIsNone(store.take_source("event:2:y"))
        self.assertEqual(store.take_source("event:1:x").text, "Stand-up")
        self.assertFalse(HingeStore(self.path).has("event:1:x"))

    def test_the_ink_is_a_copy(self):
        store = HingeStore(self.path)
        stroke = ink(0.1, 0.1, 0.3, 0.2)
        store.add_ink("clip:a", "Pinned", [stroke])
        stroke.points.append(Point(0.9, 0.9))
        self.assertEqual(len(store.items()[0].strokes[0].points), 2)

    def test_a_damaged_file_is_set_aside_and_the_hinge_is_empty(self):
        self.path.write_text("{not json")
        self.assertEqual(HingeStore(self.path).items(), [])
        self.assertTrue(self.path.with_name("hinge.json.bad").exists())
        self.path.write_text('{"v": 1, "items": [{"kind": "event"}]}')
        self.assertEqual(HingeStore(self.path).items(), [])

    def test_a_long_title_is_one_short_line(self):
        store = HingeStore(self.path)
        item = store.add_event("event:2:y", "All day", "a\nb" + "c" * 300)
        self.assertNotIn("\n", item.text)
        self.assertLessEqual(len(item.text), 80)


class Placing(unittest.TestCase):
    def test_on_an_empty_page_at_the_top(self):
        self.assertEqual(free_top(Page(1, "2026-12-12", []), 0.3, 1.2), MARGIN)

    def test_below_what_is_there_while_it_fits_else_at_the_top(self):
        page = Page(1, "2026-12-12", [ink(0.1, 0.1, 0.5, 0.4)])
        y = free_top(page, 0.2, 1.2)
        self.assertGreater(y, 0.4)
        self.assertLessEqual(y + 0.2, 1.2)
        self.assertEqual(free_top(page, 0.9, 1.2), MARGIN)  # no room below: at the top
        # a card counts as what is there
        page = Page(1, "2026-12-12", [], [Card("c", "09:30", "Stand-up", 0.1, 0.5)])
        self.assertGreater(free_top(page, 0.1, 1.2), 0.5 + CARD_H)

    def test_ink_goes_in_as_new_strokes_at_the_left_margin(self):
        clipped = [ink(0.5, 0.8, 0.7, 0.9), ink(0.55, 0.85, 0.6, 1.0)]
        page = Page(1, "2026-12-12", [ink(0.1, 0.1, 0.4, 0.3)])
        placed = place_ink(clipped, page, 1.2)
        self.assertEqual(len(placed), 2)
        self.assertTrue(all(isinstance(s, Stroke) for s in placed))
        self.assertTrue({s.id for s in placed}.isdisjoint({s.id for s in clipped}))
        xs = [p.x for s in placed for p in s.points]
        ys = [p.y for s in placed for p in s.points]
        self.assertAlmostEqual(min(xs), MARGIN)
        self.assertGreater(min(ys), 0.3)  # below the page's ink
        # the shape is kept: the same offsets between points
        self.assertAlmostEqual(placed[0].points[1].x - placed[0].points[0].x, 0.2)
        self.assertEqual([s.color for s in placed], [s.color for s in clipped])
        # the originals did not move
        self.assertEqual(clipped[0].points[0], Point(0.5, 0.8))

    def test_wide_ink_is_kept_on_the_page(self):
        placed = place_ink([ink(0.0, 0.1, 1.0, 0.2)], Page(1, "2026-12-12", []), 1.2)
        self.assertTrue(all(0.0 <= p.x <= 1.0 for s in placed for p in s.points))

    def test_a_card_goes_where_there_is_room(self):
        x, y = card_spot(Page(1, "2026-12-12", [ink(0.1, 0.1, 0.4, 0.3)]), 1.2)
        self.assertEqual(x, MARGIN)
        self.assertGreater(y, 0.3)
        self.assertLessEqual(CARD_W, 1.0 - MARGIN)


class Hits(unittest.TestCase):
    def test_the_card_under_a_point_the_last_placed_on_top(self):
        a = Card("a", "", "A", 0.1, 0.1)
        b = Card("b", "", "B", 0.1 + CARD_W / 2, 0.1)
        self.assertEqual(card_at([a, b], 0.12, 0.12), a)
        self.assertEqual(card_at([a, b], 0.1 + CARD_W / 2 + 0.01, 0.12), b)
        self.assertIsNone(card_at([a, b], 0.05, 0.05))
        self.assertIsNone(card_at([a], 0.12, 0.1 + CARD_H + 0.01))


class Edge(unittest.TestCase):
    """The hinge button sits on the Journal panel's edge that faces Today's panel."""

    def test_the_edge_towards_the_other_panel(self):
        self.assertEqual(facing_edge((0, 0), (538, 0)), "right")  # side by side
        self.assertEqual(facing_edge((538, 0), (0, 0)), "left")
        self.assertEqual(facing_edge((0, 538), (0, 0)), "top")  # stacked: Today above
        self.assertEqual(facing_edge((0, 0), (0, 538)), "bottom")
        self.assertEqual(facing_edge((0, 0), (0, 0)), "right")  # one panel: the right edge
        self.assertEqual(facing_edge((0, 0), None), "right")


if __name__ == "__main__":
    unittest.main()
