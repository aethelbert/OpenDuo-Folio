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


def contrast(a, b):
    """WCAG's contrast ratio of two #RRGGBB colours."""

    def lum(c):
        ch = [int(c[i : i + 2], 16) / 255 for i in (1, 3, 5)]
        r, g, b = (x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in ch)
        return 0.2126 * r + 0.7152 * g + 0.0722 * b

    hi, lo = sorted((lum(a), lum(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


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
        # back to the default after each test (no file)
        self.addCleanup(tokens.apply_colours, os.path.join(self.dir.name, "none.json"))

    def write(self, data):
        with open(self.path, "w") as f:
            f.write(data if isinstance(data, str) else json.dumps(data))

    def test_no_file_is_mica_the_design_chosen(self):
        # the owner, 2026-12-12: "apply this new design"; the tokens start as it is
        self.assertFalse(tokens.apply_colours(self.path))
        self.assertEqual(tokens.OFF, "#EEEAE6")
        self.assertEqual(tokens.SLAB, "#FAF8F4")
        self.assertEqual(tokens.RAISED, "#FFFDFA")
        self.assertEqual(tokens.TEXT, "#141414")
        # the owner, 2026-12-12: "It's default to red, it should be that blue we discussed"
        self.assertEqual(tokens.TIDE, "#005FB8")
        self.assertTrue(tokens.is_light())
        # on a light ground the accent reads as it is, the attention colour darker
        self.assertEqual(tokens.TIDE_LIGHT, "#005FB8")
        self.assertLess(int(tokens.AMBER_TEXT[1:3], 16), int(tokens.AMBER[1:3], 16))
        # white on the blue (Fluent's text on the accent); the blue as it is on the paper
        self.assertEqual(tokens.ON_TIDE, "#FFFFFF")
        self.assertEqual(tokens.PAPER_TIDE, "#005FB8")

    def test_the_old_red_default_reads_as_the_blue(self):
        # Settings wrote Mica with its first accent: the owner never chose the red
        mica = {
            "preset": "mica",
            "background": "#EEEAE6",
            "surface": "#FAF8F4",
            "raised": "#FFFDFA",
            "text": "#141414",
            "muted": "#6B665E",
            "accent": "#C43D18",
            "attention": "#B7791F",
        }
        self.write(mica)
        self.assertFalse(tokens.apply_colours(self.path))  # the default, as with no file
        self.assertEqual(tokens.TIDE, "#005FB8")
        # chosen by hand: the red stays
        self.write(dict(mica, preset="custom"))
        self.assertTrue(tokens.apply_colours(self.path))
        self.assertEqual(tokens.TIDE, "#C43D18")

    def test_mica_dark(self):
        self.write(
            {
                "preset": "mica-dark",
                "background": "#202020",
                "surface": "#2B2B2B",
                "raised": "#323232",
                "text": "#FFFFFF",
                "muted": "#A8A8A8",
                "accent": "#60CDFF",
                "attention": "#E0A33A",
            }
        )
        self.assertTrue(tokens.apply_colours(self.path))
        self.assertFalse(tokens.is_light())
        self.assertEqual(tokens.TIDE, "#60CDFF")
        # black on the light blue (Fluent's dark theme), white would not read
        self.assertEqual(tokens.ON_TIDE, "#000000")
        self.assertGreaterEqual(contrast(tokens.ON_TIDE, tokens.TIDE), 4.5)
        # the Journal's paper stays paper: the accent darker there, so it reads
        self.assertEqual(tokens.PAPER, "#F3EFE6")
        self.assertGreaterEqual(contrast(tokens.PAPER_TIDE, tokens.PAPER), 3.0)
        # the apps' look: text on the accent black as well
        self.assertIn("--accent-fg-color: #000000", theme.gtk4_css())
        self.assertIn("@define-color theme_selected_fg_color #000000", theme.gtk3_css())
        self.assertIn(
            "[Colors:Selection]\nBackgroundNormal=96,205,255\nForegroundNormal=0,0,0",
            theme.kdeglobals(),
        )
        css = style.css()
        self.assertNotIn("color: #FFFFFF", css.split(".folio-place", 1)[1].split("}", 1)[0])

    def test_text_on_a_fill_reads(self):
        self.assertEqual(tokens.on("#005FB8"), "#FFFFFF")  # Mica's blue
        self.assertEqual(tokens.on("#60CDFF"), "#000000")  # Mica dark's
        self.assertEqual(tokens.on("#2E7D74"), "#FFFFFF")  # Night's tide
        self.assertEqual(tokens.on("#E0A33A"), "#000000")  # amber
        for colour in ("#005FB8", "#60CDFF", "#2E7D74", "#C43D18", "#9C6ADE", "#FFFF00"):
            self.assertGreaterEqual(contrast(tokens.on(colour), colour), 4.0, colour)

    def test_night_keeps_its_own_shades(self):
        self.write(
            {
                "background": "#050810",
                "surface": "#1B2440",
                "raised": "#263152",
                "text": "#EEF1F7",
                "muted": "#A3ADC2",
                "accent": "#2E7D74",
                "attention": "#E0A33A",
            }
        )
        self.assertTrue(tokens.apply_colours(self.path))
        self.assertFalse(tokens.is_light())
        self.assertEqual(tokens.NIGHT, "#0F1526")
        self.assertEqual(tokens.TIDE_LIGHT, "#4FC3B5")
        self.assertEqual(tokens.AMBER_TEXT, "#F2B54A")
        self.assertEqual(tokens.DIM, "#7D879C")

    def test_a_file_sets_the_roles_it_names(self):
        self.write({"preset": "plum", "accent": "#9c6ade", "surface": "#261B33"})
        self.assertTrue(tokens.apply_colours(self.path))
        self.assertEqual(tokens.TIDE, "#9C6ADE")
        self.assertEqual(tokens.SLAB, "#261B33")
        # what follows from them follows; the rest stays the default's; paper stays paper
        self.assertEqual(tokens.TIDE_LIGHT, "#9C6ADE")
        self.assertEqual(tokens.TEXT, "#141414")
        self.assertEqual(tokens.PAPER, "#F3EFE6")
        # the same again: nothing changed
        self.assertFalse(tokens.apply_colours(self.path))

    def test_wrong_values_keep_the_default(self):
        self.write({"accent": "teal", "text": 12, "raised": "#000000"})
        tokens.apply_colours(self.path)
        self.assertEqual(tokens.TIDE, "#005FB8")
        self.assertEqual(tokens.TEXT, "#141414")
        self.assertEqual(tokens.RAISED, "#000000")
        self.write("not json")
        tokens.apply_colours(self.path)
        self.assertEqual(tokens.RAISED, "#FFFDFA")

    def test_the_stylesheet_has_no_dark_only_colours(self):
        # light-on-dark greys of Night's that a light palette would lose
        css = style.css()
        for grey in ("#C3CADA", "#2C3756", "#1B1405"):
            self.assertNotIn(grey, css)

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
