"""Tests of the ink model: strokes, smoothing and the page file shape."""

import math
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.strokes import (
    CARD_TEXT_MAX,
    MAX_CARDS,
    MAX_POINTS,
    Y_MAX,
    Card,
    Page,
    Point,
    Stroke,
    curve_segments,
    new_id,
    new_stroke,
    page_from_dict,
    page_to_dict,
    smooth,
    stroke_chunks,
    stroke_from_dict,
    stroke_to_dict,
)


def good():
    return {
        "id": "abc",
        "color": tokens.PEN_INK,
        "width": 0.004,
        "points": [[0.1, 0.2, 0.5], [0.3, 0.4, 0.9]],
    }


class Strokes(unittest.TestCase):
    def test_stroke_round_trip(self):
        marker = Stroke("m", tokens.INK_AMBER, 0.02, [Point(0.1, 0.2)], "marker")
        self.assertEqual(stroke_from_dict(stroke_to_dict(marker)), marker)
        self.assertEqual(stroke_from_dict({**stroke_to_dict(marker), "kind": "quill"}).kind, "pen")
        self.assertEqual(stroke_from_dict({**stroke_to_dict(marker), "kind": []}).kind, "pen")
        s = Stroke("s1", tokens.PEN_INK, 0.004, [Point(0.1, 0.2, 0.5), Point(0.3, 0.4, 0.9)])
        self.assertEqual(stroke_from_dict(stroke_to_dict(s)), s)

    def test_from_dict_rejects_bad_data(self):
        def broken(**change):
            d = good()
            d.update(change)
            return d

        missing = good()
        del missing["points"]
        bad = [
            missing,
            broken(points=[[0.1, "x", 0.5]]),
            broken(points=[[0.1, math.nan, 0.5]]),
            broken(points=[[math.inf, 0.1, 0.5]]),
            broken(points=[]),
            broken(points=[[0.5, 0.5, 0.5]] * (MAX_POINTS + 1)),
            broken(color=""),
            broken(color="red"),
            broken(width="thick"),
            broken(id=""),
            "not a dict",
        ]
        for d in bad:
            with self.assertRaises(ValueError, msg=repr(d)[:60]):
                stroke_from_dict(d)

    def test_coordinates_are_clamped(self):
        s = stroke_from_dict(good() | {"points": [[-1, 9, 3], [2, -5, -1]]})
        self.assertEqual(s.points[0], Point(0.0, Y_MAX, 1.0))
        self.assertEqual(s.points[1], Point(1.0, 0.0, 0.0))

    def test_points_without_pressure_get_the_default(self):
        s = stroke_from_dict(good() | {"points": [[0.1, 0.2]]})
        self.assertEqual(s.points[0].p, 0.5)

    def test_single_point_stroke_is_a_dot(self):
        p = Point(0.4, 0.6, 0.5)
        s = new_stroke(tokens.PEN_INK, 0.004, [p])
        self.assertTrue(s.is_dot)
        self.assertEqual(s.bbox(), (0.4, 0.6, 0.4, 0.6))
        self.assertEqual(smooth([p]), [p])

    def test_a_moving_stroke_is_not_a_dot(self):
        s = new_stroke(tokens.PEN_INK, 0.004, [Point(0.1, 0.1), Point(0.2, 0.3)])
        self.assertFalse(s.is_dot)
        self.assertEqual(s.bbox(), (0.1, 0.1, 0.2, 0.3))

    def test_smooth_keeps_the_ends_and_drops_duplicates(self):
        pts = [
            Point(0, 0),
            Point(0, 0),
            Point(0.0001, 0),
            Point(0.5, 0),
            Point(0.5, 0),
            Point(1, 0),
        ]
        self.assertEqual(smooth(pts), [Point(0, 0), Point(0.5, 0), Point(1, 0)])
        self.assertEqual(smooth([]), [])
        same = [Point(0.3, 0.3), Point(0.3, 0.3)]
        self.assertEqual(smooth(same), [Point(0.3, 0.3)])

    def test_new_ids_differ(self):
        self.assertNotEqual(new_id(), new_id())
        self.assertEqual(len(new_id()), 12)

    def test_page_round_trip_and_version(self):
        page = Page(3, "2026-11-19", [new_stroke(tokens.AMBER, 0.004, [Point(0.1, 0.1)])])
        d = page_to_dict(page)
        self.assertEqual(d["v"], 1)
        self.assertEqual(page_from_dict(d), page)
        with self.assertRaises(ValueError):
            page_from_dict(d | {"v": 2})
        with self.assertRaises(ValueError):
            page_from_dict(d | {"strokes": "nope"})
        with self.assertRaises(ValueError):
            page_from_dict(d | {"number": 0})


class PageCards(unittest.TestCase):
    """Cards placed from the hinge (an agenda item on the page): an optional list in the page
    file, so pages written before them load as they were."""

    def test_a_page_written_before_cards_loads_with_none(self):
        page = page_from_dict({"v": 1, "number": 2, "created": "2026-12-12", "strokes": []})
        self.assertEqual(page.cards, [])

    def test_cards_round_trip_and_a_page_without_any_writes_none(self):
        page = Page(3, "2026-12-12", [], [Card("c1", "14:00", "Design review", 0.06, 0.2)])
        self.assertEqual(page_from_dict(page_to_dict(page)), page)
        self.assertNotIn("cards", page_to_dict(Page(3, "2026-12-12", [])))

    def test_a_bad_card_is_dropped_not_the_page(self):
        stroke = stroke_to_dict(new_stroke(tokens.PEN_INK, 0.004, [Point(0.1, 0.1)]))
        good_card = {"id": "ok", "label": "09:30", "text": "Stand-up", "x": 0.1, "y": 0.2}
        d = {"v": 1, "number": 1, "created": "2026-12-12", "strokes": [stroke]}
        cards = [
            good_card,
            good_card | {"id": ""},
            "junk",
            good_card | {"id": "b", "label": 5},
            good_card | {"id": "c", "x": "0"},
            good_card | {"id": "d", "y": float("nan")},
        ]
        page = page_from_dict(d | {"cards": cards})
        self.assertEqual(len(page.strokes), 1)
        self.assertEqual([c.id for c in page.cards], ["ok"])
        self.assertEqual(page_from_dict(d | {"cards": "nope"}).cards, [])

    def test_a_card_is_one_short_line_kept_on_the_page(self):
        raw = {"id": "a", "label": "All\nday", "text": "x\ty " * 100, "x": 4, "y": -1}
        page = {"v": 1, "number": 1, "created": "2026-12-12", "strokes": []}
        card = page_from_dict(page | {"cards": [raw]}).cards[0]
        self.assertEqual(card.label, "All day")
        self.assertLessEqual(len(card.text), CARD_TEXT_MAX)
        self.assertNotIn("\t", card.text)
        self.assertEqual((card.x, card.y), (1.0, 0.0))
        many = [raw | {"id": "c%d" % i} for i in range(MAX_CARDS + 5)]
        self.assertEqual(len(page_from_dict(page | {"cards": many}).cards), MAX_CARDS)


class Curves(unittest.TestCase):
    """Ink is drawn as a smooth curve through its points (quadratic pieces from midpoint to
    midpoint, the point between them pulling the curve), not as straight segments that show
    corners wherever the pen moved fast."""

    def test_a_curve_from_the_first_point_to_the_last_through_the_midpoints(self):
        a, b, c = Point(0, 0, 0.2), Point(10, 0, 0.4), Point(10, 10, 0.6)
        segs = curve_segments([a, b, c])
        self.assertEqual(segs[0][0], (0, 0))  # starts at the first point
        self.assertEqual(segs[-1][2], (10, 10))  # ends at the last
        self.assertIn((5.0, 0.0), [seg[2] for seg in segs])  # through the midpoints
        self.assertIn((10.0, 5.0), [seg[2] for seg in segs])
        bend = next(seg for seg in segs if seg[0] == (5.0, 0.0))
        self.assertEqual(bend[1], (10, 0))  # the corner point pulls the curve, not touched
        for one, two in zip(segs, segs[1:]):
            self.assertEqual(one[2], two[0])  # one unbroken line
        self.assertTrue(all(0.2 <= seg[3] <= 0.6 for seg in segs))  # each piece's pressure

    def test_two_points_a_straight_line_one_point_nothing(self):
        segs = curve_segments([Point(0, 0, 0.5), Point(4, 0, 0.5)])
        self.assertEqual(
            [(seg[0], seg[2]) for seg in segs], [((0, 0), (2.0, 0.0)), ((2.0, 0.0), (4, 0))]
        )
        self.assertEqual(curve_segments([Point(1, 1, 0.5)]), [])


class WriterStaysWithinReaderLimits(unittest.TestCase):
    """The page the shell writes must be one its own reader accepts."""

    def test_a_very_long_stroke_is_split_into_strokes_the_reader_accepts(self):
        points = [
            Point((i % 1000) / 1000, 0.5 + (i // 1000) * 0.001) for i in range(MAX_POINTS + 5000)
        ]
        chunks = stroke_chunks(points)
        self.assertGreater(len(chunks), 1)
        self.assertTrue(all(1 <= len(c) <= MAX_POINTS for c in chunks))
        self.assertEqual(chunks[0][0], points[0])
        self.assertEqual(chunks[-1][-1], points[-1])
        for before, after in zip(chunks, chunks[1:]):  # the ink stays joined
            self.assertEqual(before[-1], after[0])
        page = Page(1, "2026-11-19", [new_stroke("#000000", 0.004, c) for c in chunks])
        self.assertEqual(len(page_from_dict(page_to_dict(page)).strokes), len(chunks))

    def test_a_short_stroke_is_one_chunk(self):
        points = [Point(0.1, 0.1), Point(0.2, 0.2)]
        self.assertEqual(stroke_chunks(points), [points])
        self.assertEqual(stroke_chunks([]), [])


if __name__ == "__main__":
    unittest.main()
