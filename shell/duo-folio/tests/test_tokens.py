"""Tests of the Folio tokens (colours and the mockup-to-logical size scale).

cd shell/duo-folio && python3 -m unittest discover -s tests
"""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import style, theme, tokens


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


class Colours(unittest.TestCase):
    """The interface's colours from Settings' colours.json (duo-wc reads the same file)."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.dir.name, "colours.json")
        self.addCleanup(self.dir.cleanup)
        # back to Night after each test (no file)
        self.addCleanup(tokens.apply_colours, os.path.join(self.dir.name, "none.json"))

    def write(self, data):
        with open(self.path, "w") as f:
            f.write(data if isinstance(data, str) else json.dumps(data))

    def test_no_file_is_night(self):
        self.assertFalse(tokens.apply_colours(self.path))
        self.assertEqual(tokens.SLAB, "#1B2440")
        self.assertEqual(tokens.TIDE, "#2E7D74")
        self.assertEqual(tokens.TIDE_LIGHT, "#4FC3B5")
        self.assertEqual(tokens.NIGHT, "#0F1526")

    def test_a_file_sets_the_roles_it_names(self):
        self.write({"preset": "plum", "accent": "#9c6ade", "surface": "#261B33"})
        self.assertTrue(tokens.apply_colours(self.path))
        self.assertEqual(tokens.TIDE, "#9C6ADE")
        self.assertEqual(tokens.SLAB, "#261B33")
        # what follows from them follows; the rest stays Night; paper stays paper
        self.assertNotEqual(tokens.TIDE_LIGHT, "#4FC3B5")
        self.assertRegex(tokens.TIDE_LIGHT, r"^#[0-9A-F]{6}$")
        self.assertEqual(tokens.TEXT, "#EEF1F7")
        self.assertEqual(tokens.PAPER, "#F3EFE6")
        # the same again: nothing changed
        self.assertFalse(tokens.apply_colours(self.path))

    def test_wrong_values_keep_night(self):
        self.write({"accent": "teal", "text": 12, "raised": "#000000"})
        tokens.apply_colours(self.path)
        self.assertEqual(tokens.TIDE, "#2E7D74")
        self.assertEqual(tokens.TEXT, "#EEF1F7")
        self.assertEqual(tokens.RAISED, "#000000")
        self.write("not json")
        tokens.apply_colours(self.path)
        self.assertEqual(tokens.RAISED, "#263152")

    def test_the_stylesheets_follow(self):
        self.write({"accent": "#9C6ADE", "surface": "#261B33"})
        tokens.apply_colours(self.path)
        self.assertIn("#261B33", style.css())
        self.assertIn("--accent-bg-color: #9C6ADE", theme.gtk4_css())
        # the pens are ink: their swatches keep the ink's colours
        self.assertIn(".folio-dot-tide { background: #2E7D74; }", style.css())
        self.assertIn(".folio-dot-amber { background: #E0A33A; }", style.css())

    def test_every_rounded_corner_is_8px(self):
        import re

        for css in (style.css(), theme.gtk4_css()):
            for value in re.findall(r"border-radius:\s*([^;]+);", css):
                self.assertIn(value.strip(), ("0", "0px", "8px", "2px"), value)


if __name__ == "__main__":
    unittest.main()
