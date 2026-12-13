"""Tests of the Folio tokens (colours and the mockup-to-logical size scale).

cd shell/duo-folio && python3 -m unittest discover -s tests
"""

import json
import os
import re
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from duofolio import strokes, style, theme, tokens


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


def settings_file(theme="fluent", scheme="light", **own):
    """What Settings writes (its own code: duosettings/colourprefs.py)."""
    sys.path.insert(0, os.path.join(HERE, "..", "..", "duo-settings"))
    from duosettings import colourprefs as cp

    look = cp.Look(theme, scheme)
    for role, colour in own.items():
        look.set(role, colour)
    path = os.path.join(tempfile.mkdtemp(), "colours.json")
    cp.save(look, path)
    with open(path) as f:
        return json.load(f)


THEMES = ("fluent", "skeuomorphic", "neumorphic", "courier", "classic", "metro", "ink")


class Colours(unittest.TestCase):
    """The theme and its colours from Settings' colours.json (duo-wc reads the same file)."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.dir.name, "colours.json")
        self.addCleanup(self.dir.cleanup)
        # back to the default after each test (no file)
        self.addCleanup(tokens.apply_colours, os.path.join(self.dir.name, "none.json"))

    def write(self, data):
        with open(self.path, "w") as f:
            f.write(data if isinstance(data, str) else json.dumps(data))

    def apply(self, *args, **own):
        self.write(settings_file(*args, **own))
        return tokens.apply_colours(self.path)

    def test_no_file_is_fluent_light(self):
        # the owner, 2026-12-13: "Lean more heavily towards Microsoft Fluent"
        self.assertFalse(tokens.apply_colours(self.path))
        self.assertFalse(self.apply(), "and is what Settings writes for it")
        self.assertEqual(
            (tokens.OFF, tokens.SLAB, tokens.RAISED), ("#F3F3F3", "#F9F9F9", "#FFFFFF")
        )
        self.assertEqual(
            (tokens.TEXT, tokens.TIDE, tokens.ON_TIDE), ("#1A1A1A", "#005FB8", "#FFFFFF")
        )
        self.assertTrue(tokens.is_light())
        look = tokens.LOOK
        self.assertEqual((look.theme, look.corner), ("fluent", 8))
        self.assertEqual(
            (look.font, look.display, look.display_weight), ("Open Sans",) * 2 + (600,)
        )

    def test_one_family_but_for_the_booklet(self):
        # the owner, 2026-12-13: "make the fonts more consistent ... The serif font is nice, but
        # a bit jarring"
        for name in THEMES:
            self.apply(name)
            look = tokens.LOOK
            self.assertEqual(look.font == look.display, name != "courier", name)
            css = style.css()
            self.assertIn('font-family: "%s"' % look.font, css, name)
            self.assertIn('font-family: "%s"' % look.display, css, name)
            self.assertIn('font-family: "%s"' % look.font, theme_css(), name)

    def test_the_paper_goes_dark_too(self):
        # system-wide: the Journal's page with the rest, its ink light on it
        for name in THEMES:
            self.apply(name, "dark")
            self.assertFalse(tokens.is_light())
            self.assertLess(tokens.luminance(tokens.WRITING), 0.1, name)
            for ink in (tokens.PEN_INK, tokens.INK_AMBER, tokens.INK_TIDE, "#000000"):
                shown = tokens.ink_shown(ink)
                self.assertGreaterEqual(tokens.contrast(shown, tokens.WRITING), 3.0, (name, ink))
            self.apply(name, "light")
            self.assertGreater(tokens.luminance(tokens.WRITING), 0.5, name)
            # by day ink is the colour it was written in
            self.assertEqual(tokens.ink_shown("#E0A33A"), "#E0A33A")
            self.assertEqual(tokens.ink_shown(tokens.PEN_INK), tokens.PEN_INK)

    def test_what_is_written_keeps_its_colour(self):
        # only how it is shown changes: the page's file has the pen's own colour
        self.apply("fluent", "dark")
        self.assertEqual(strokes.PEN_COLORS["ink"], "#1E2B4F")
        self.assertEqual(tokens.PEN_INK, "#1E2B4F")

    def test_everything_reads_in_every_theme(self):
        for name in THEMES:
            for scheme in ("light", "dark"):
                self.apply(name, scheme)
                where = (name, scheme)
                for ground in (tokens.PAPER, tokens.WRITING, tokens.NIGHT, tokens.RAISED):
                    self.assertGreaterEqual(tokens.contrast(tokens.INK, ground), 7, where)
                    self.assertGreaterEqual(tokens.contrast(tokens.PAPER_DIM, ground), 4.5, where)
                    self.assertGreaterEqual(tokens.contrast(tokens.TIDE_LIGHT, ground), 3, where)
                self.assertGreaterEqual(tokens.contrast(tokens.ON_TIDE, tokens.TIDE), 4, where)
                self.assertGreaterEqual(tokens.contrast(tokens.ON_AMBER, tokens.AMBER), 4, where)

    def test_a_file_sets_the_roles_it_names(self):
        self.write({"preset": "plum", "accent": "#9c6ade", "surface": "#261B33"})
        self.assertTrue(tokens.apply_colours(self.path))
        self.assertEqual((tokens.TIDE, tokens.SLAB), ("#9C6ADE", "#261B33"))
        self.assertEqual(tokens.TEXT, "#1A1A1A")  # the rest stays the default's
        self.assertFalse(tokens.apply_colours(self.path))  # the same again: nothing changed

    def test_wrong_values_keep_the_default(self):
        self.write(
            {"accent": "teal", "text": 12, "raised": "#000000", "corner": "x", "font": 7,
             "schemes": [1], "display_weight": None, "theme": {}}
        )  # fmt: skip
        tokens.apply_colours(self.path)
        self.assertEqual(
            (tokens.TIDE, tokens.TEXT, tokens.RAISED), ("#005FB8", "#1A1A1A", "#000000")
        )
        self.assertEqual(tokens.LOOK, tokens.Look())
        # a font's name goes into stylesheets: nothing else does
        self.write({"font": 'x"; } * { color: red', "display": "EB Garamond"})
        tokens.apply_colours(self.path)
        self.assertEqual((tokens.LOOK.font, tokens.LOOK.display), ("Open Sans", "EB Garamond"))
        self.write("not json")
        tokens.apply_colours(self.path)
        self.assertEqual(tokens.RAISED, "#FFFFFF")

    def test_the_pens_are_ink_whatever_the_accent(self):
        self.apply("fluent", "light", accent="#9C6ADE")
        self.assertIn(".folio-dot-tide { background: #2E7D74; }", style.css())
        self.assertIn(".folio-dot-amber { background: #E0A33A; }", style.css())
        self.apply("fluent", "dark")
        self.assertIn(
            ".folio-dot-ink { background: %s; }" % tokens.ink_shown("#1E2B4F"), style.css()
        )

    def test_corners_are_the_themes(self):
        for name, corner in (("fluent", "8px"), ("classic", "0px"), ("neumorphic", "15px")):
            self.apply(name)
            for css in (style.css(), theme_css()):
                for value in re.findall(r"border-radius:\s*([^;]+);", css):
                    self.assertIn(value.strip(), ("0", "0px", "2px", corner), (name, value))


def theme_css():
    return theme.gtk4_css()


if __name__ == "__main__":
    unittest.main()
