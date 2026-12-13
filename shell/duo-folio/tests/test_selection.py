"""Tests of the eraser's and the lasso's hit tests."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.selection import MIN_LASSO_AREA, erase_hits, lasso_select, polygon_area
from duofolio.strokes import Point, Stroke


def stroke(name, *points):
    return Stroke(name, tokens.PEN_INK, 0.004, [Point(x, y) for x, y in points])


SQUARE = [(0.4, 0.4), (0.6, 0.4), (0.6, 0.6), (0.4, 0.6)]


class Erase(unittest.TestCase):
    def test_erase_hits_a_segment_not_only_points(self):
        line = stroke("line", (0, 0), (1, 0))
        self.assertEqual(erase_hits([line], 0.5, 0.01, 0.02), ["line"])
        self.assertEqual(erase_hits([line], 0.5, 0.1, 0.02), [])

    def test_erase_hits_a_dot(self):
        dot = stroke("dot", (0.3, 0.3))
        self.assertEqual(erase_hits([dot], 0.31, 0.3, 0.02), ["dot"])
        self.assertEqual(erase_hits([dot], 0.5, 0.5, 0.02), [])

    def test_hits_come_in_stroke_order(self):
        a = stroke("a", (0, 0), (1, 0))
        b = stroke("b", (0, 0.01), (1, 0.01))
        self.assertEqual(erase_hits([a, b], 0.5, 0.005, 0.02), ["a", "b"])


class Lasso(unittest.TestCase):
    def test_selects_inside_only(self):
        inside = stroke("in", (0.45, 0.45), (0.55, 0.55))
        outside = stroke("out", (0.1, 0.1), (0.2, 0.2))
        self.assertEqual(lasso_select([inside, outside], SQUARE), ["in"])

    def test_the_share_inside_must_be_at_least_sixty_percent(self):
        half = stroke("half", (0.5, 0.5), (0.9, 0.9))
        two_thirds = stroke("two", (0.45, 0.45), (0.55, 0.55), (0.9, 0.9))
        self.assertEqual(lasso_select([half], SQUARE), [])
        self.assertEqual(lasso_select([two_thirds], SQUARE), ["two"])

    def test_degenerate_lasso_selects_nothing(self):
        s = stroke("s", (0.5, 0.5), (0.52, 0.52))
        self.assertEqual(lasso_select([s], [(0.4, 0.4), (0.6, 0.6)]), [])
        self.assertEqual(lasso_select([s], [(0.1, 0.1), (0.2, 0.2), (0.3, 0.3)]), [])
        self.assertEqual(lasso_select([s], [(0.5, 0.5)] * 4), [])
        tiny = [(0.5, 0.5), (0.501, 0.5), (0.501, 0.501)]
        self.assertLess(polygon_area(tiny), MIN_LASSO_AREA)
        self.assertEqual(lasso_select([s], tiny), [])
        self.assertEqual(lasso_select([s], []), [])

    def test_polygon_area(self):
        self.assertAlmostEqual(polygon_area(SQUARE), 0.04)
        self.assertAlmostEqual(polygon_area(SQUARE[::-1]), 0.04)


if __name__ == "__main__":
    unittest.main()
