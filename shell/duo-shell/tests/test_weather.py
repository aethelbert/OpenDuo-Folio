"""Tests of the weather's words (duoshell/weather.py; needs PyGObject, as the module does)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
try:
    from duoshell.weather import describe
except ImportError:
    describe = None


@unittest.skipIf(describe is None, "no PyGObject here")
class TestDescribe(unittest.TestCase):
    def test_the_sky_comes_before_the_comma(self):
        self.assertEqual(
            describe("21 \u00b0C", "Clear sky", "Lisbon"), ("21 \u00b0C", "Clear sky, Lisbon")
        )
        # a station that says nothing of the sky: the place is not taken for it
        self.assertEqual(describe("21 \u00b0C", None, "Lisbon"), ("21 \u00b0C", ", Lisbon"))

    def test_what_is_not_known(self):
        self.assertEqual(describe(None, "Clear sky", None), ("--", "Clear sky"))
        self.assertEqual(describe(None, None, None), ("--", ""))


if __name__ == "__main__":
    unittest.main()
