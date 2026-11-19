"""Tests of the ink model: strokes, smoothing and the page file shape."""

import math
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.strokes import (
    MAX_POINTS,
    Y_MAX,
    Page,
    Point,
    Stroke,
    new_id,
    new_stroke,
    page_from_dict,
    page_to_dict,
    smooth,
    stroke_from_dict,
    stroke_to_dict,
)


def good():
    return {
        "id": "abc",
        "color": tokens.INK,
        "width": 0.004,
        "points": [[0.1, 0.2, 0.5], [0.3, 0.4, 0.9]],
    }


class Strokes(unittest.TestCase):
    def test_stroke_round_trip(self):
        s = Stroke("s1", tokens.INK, 0.004, [Point(0.1, 0.2, 0.5), Point(0.3, 0.4, 0.9)])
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
        s = new_stroke(tokens.INK, 0.004, [p])
        self.assertTrue(s.is_dot)
        self.assertEqual(s.bbox(), (0.4, 0.6, 0.4, 0.6))
        self.assertEqual(smooth([p]), [p])

    def test_a_moving_stroke_is_not_a_dot(self):
        s = new_stroke(tokens.INK, 0.004, [Point(0.1, 0.1), Point(0.2, 0.3)])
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


if __name__ == "__main__":
    unittest.main()
