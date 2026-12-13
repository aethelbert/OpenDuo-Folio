"""What Folio's GTK screens and the apps are made of in each theme (duofolio/material.py)."""

import os
import re
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, os.path.join(HERE, "..", "..", "duo-settings"))
from duosettings import colourprefs as cp

from duofolio import material, tokens


def made(theme, scheme="light"):
    """(the theme's shades, its skins) in the theme's own colours."""
    shades = material.shades(theme, tokens.all_tokens(cp.Look(theme, scheme).colours()))
    return shades, material.skins(theme, shades)


class Material(unittest.TestCase):
    def test_every_theme_makes_everything(self):
        for theme in cp.THEMES:
            for scheme in cp.SCHEMES:
                shades, skins = made(theme, scheme)
                self.assertEqual(set(skins), set(material.SKINS), theme)
                for name, css in skins.items():
                    # whole: nothing of what GTK would draw by itself shows through
                    for part in ("background:", "border:", "box-shadow:", "color:"):
                        self.assertIn(part, css, (theme, name))
                for colour in shades.values():
                    self.assertRegex(colour, "^#[0-9A-F]{6}$")

    def test_what_is_on_reads(self):
        for theme in cp.THEMES:
            for scheme in cp.SCHEMES:
                shades, _skins = made(theme, scheme)
                # on the lightest and the darkest of a glossy fill as well
                for fill in ("accent", "accent_top", "accent_bottom"):
                    ratio = tokens.contrast(shades["on_accent"], shades[fill])
                    self.assertGreaterEqual(ratio, 3.4, (theme, scheme, fill))
                for ground in ("face", "top", "bottom", "card", "sheet", "well"):
                    ratio = tokens.contrast(shades["text"], shades[ground])
                    self.assertGreaterEqual(ratio, 7, (theme, scheme, ground))

    def test_a_slab_of_the_nineties_is_lit_from_the_top_left(self):
        for scheme in cp.SCHEMES:
            shades, skins = made("classic", scheme)
            self.assertGreater(tokens.luminance(shades["hi"]), tokens.luminance(shades["lo"]))
            self.assertIn("inset 1px 1px %s" % shades["hi"], skins["button"])
            self.assertIn("inset 1px 1px %s" % shades["lo"], skins["pressed"])  # pushed in

    def test_soft_things_stand_between_a_light_and_a_shadow(self):
        _shades, skins = made("neumorphic")
        self.assertEqual(
            len(re.findall(r"#[0-9A-F]{6}", skins["button"].split("box-shadow:")[1])), 2
        )
        self.assertNotIn("inset", skins["button"])
        self.assertEqual(skins["well"].count("inset"), 2)

    def test_glossy_flat_and_drawn(self):
        self.assertIn("linear-gradient", made("skeuomorphic")[1]["button"])
        for theme in ("affluent", "currier", "classic", "metronome", "ink", "neumorphic"):
            self.assertNotIn("gradient", "".join(made(theme)[1].values()), theme)
        self.assertNotIn("inset", "".join(made("metronome")[1].values()))
        shades, skins = made("ink")
        self.assertIn("solid %s" % shades["text"], skins["button"])

    def test_an_unknown_theme_is_affluent(self):
        t = tokens.all_tokens(cp.Look().colours())
        self.assertEqual(
            material.skins("vaporwave", material.shades("vaporwave", t)),
            material.skins("affluent", material.shades("affluent", t)),
        )


if __name__ == "__main__":
    unittest.main()
