"""Tests of the Folio tokens (colours and the mockup-to-logical size scale).

cd shell/duo-folio && python3 -m unittest discover -s tests
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens


class Tokens(unittest.TestCase):
    def test_colours_are_hex(self):
        names = [n for n in dir(tokens) if n.isupper() and isinstance(getattr(tokens, n), str)]
        self.assertGreaterEqual(len(names), 14)
        for name in names:
            self.assertRegex(getattr(tokens, name), r"^#[0-9A-F]{6}$", name)

    def test_mockup_sizes_scale_to_logical_pixels(self):
        self.assertEqual(tokens.px(432), 538)
        self.assertEqual(tokens.px(608), 757)
        self.assertEqual(tokens.px(30), 37)

    def test_bar_height_is_the_shells(self):
        self.assertEqual(tokens.BAR_HEIGHT, 48)


if __name__ == "__main__":
    unittest.main()
