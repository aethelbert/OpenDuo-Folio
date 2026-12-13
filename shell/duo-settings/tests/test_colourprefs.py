"""Folio's themes and colours as Settings > Appearance reads and writes them (colourprefs.py).

cd shell/duo-settings && python3 -m unittest discover -s tests
"""

import json
import os
import re
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from duosettings import colourprefs as cp

LOOK_RS = os.path.join(HERE, "..", "..", "..", "compositor", "duo-wc", "src", "look.rs")


class Themes(unittest.TestCase):
    def test_seven_themes_affluent_first(self):
        # the owner, 2026-12-13: five named and two more of our own, Affluent by default; names
        # that wink at what they are after, never a brand's own
        self.assertEqual(
            list(cp.THEMES),
            ["affluent", "skeuomorphic", "neumorphic", "currier", "classic", "metronome", "ink"],
        )
        self.assertEqual(cp.DEFAULT, "affluent")

    def test_every_theme_has_every_role_light_and_dark(self):
        for name, theme in cp.THEMES.items():
            self.assertTrue(theme.title and theme.about, name)
            for scheme, light in (("light", True), ("dark", False)):
                colours = theme.colours[scheme]
                self.assertEqual(sorted(colours), sorted(cp.ROLES), (name, scheme))
                for role, value in colours.items():
                    self.assertRegex(value, r"^#[0-9A-F]{6}$", (name, scheme, role))
                self.assertEqual(cp.is_light(colours), light, (name, scheme))

    def test_every_theme_reads(self):
        for name, theme in cp.THEMES.items():
            for scheme, c in theme.colours.items():
                for ground in ("background", "surface", "raised"):
                    where = (name, scheme, ground)
                    self.assertGreaterEqual(cp.contrast(c["text"], c[ground]), 7.0, where)
                    self.assertGreaterEqual(cp.contrast(c["muted"], c[ground]), 4.5, where)
                # a switch that is on, the dot under the app in use
                for role in ("accent", "attention"):
                    self.assertGreaterEqual(
                        cp.contrast(c[role], c["surface"]), 3.0, (name, scheme, role)
                    )

    def test_duo_wc_knows_the_same_themes_and_the_same_default(self):
        with open(LOOK_RS) as f:
            rust = f.read()
        names = re.findall(r'Theme::\w+ => "(\w+)"', rust)
        self.assertEqual(names, list(cp.THEMES))
        for const, scheme in (("AFFLUENT", "light"), ("AFFLUENT_DARK", "dark")):
            body = re.search(r"const %s: Palette = Palette \{(.*?)\};" % const, rust, re.S).group(1)
            found = {r: "#" + v for r, v in re.findall(r"(\w+): rgb\(0x([0-9A-F]{6})\)", body)}
            self.assertEqual(found, cp.THEMES["affluent"].colours[scheme])

    def test_the_corners_are_duo_wcs(self):
        with open(LOOK_RS) as f:
            rust = f.read()
        body = re.search(r"pub fn corner\(self\) -> f64 \{(.*?)\n    \}", rust, re.S).group(1)
        corners = {}
        for names, value in re.findall(r"((?:Theme::\w+(?: \| )?)+) => ([\w.]+)", body):
            for name in re.findall(r"Theme::(\w+)", names):
                corners[name.lower()] = 8 if value == "CORNER" else int(float(value))
        self.assertEqual(corners, {name: t.corner for name, t in cp.THEMES.items()})


class File(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.path = os.path.join(self.dir.name, "duo-folio", "colours.json")

    def write(self, data):
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        with open(self.path, "w") as f:
            f.write(data if isinstance(data, str) else json.dumps(data))

    def data(self):
        with open(self.path) as f:
            return json.load(f)

    def test_no_file_is_affluent_light(self):
        look = cp.load(self.path)
        self.assertEqual((look.theme, look.scheme, look.own), ("affluent", "light", {}))
        self.assertEqual(look.colours(), cp.THEMES["affluent"].colours["light"])

    def test_a_theme_is_written_with_its_colours_spelled_out(self):
        # duo-wc and Folio's screens read the colours as they are: the table is only here
        look = cp.load(self.path)
        look.theme, look.scheme = "metronome", "dark"
        cp.save(look, self.path)
        data = self.data()
        self.assertEqual((data["theme"], data["scheme"]), ("metronome", "dark"))
        for role, value in cp.THEMES["metronome"].colours["dark"].items():
            self.assertEqual(data[role], value)
        self.assertEqual(cp.load(self.path), look)
        self.assertEqual(os.listdir(os.path.dirname(self.path)), ["colours.json"])

    def test_the_file_says_all_a_reader_needs(self):
        # Folio's screens and the apps' stylesheets have no table of themes either
        look = cp.Look("currier")
        look.set("accent", "#7A1FA2")
        cp.save(look, self.path)
        data = self.data()
        for scheme in cp.SCHEMES:
            self.assertEqual(
                data["schemes"][scheme], cp.Look("currier", scheme, look.own).colours()
            )
        self.assertEqual((data["font"], data["display"]), ("Inter", "EB Garamond"))
        self.assertEqual(data["corner"], 5)
        cp.save(cp.Look(), self.path)
        data = self.data()
        self.assertEqual((data["font"], data["display"]), ("Open Sans", "Open Sans"))
        self.assertEqual(data["display_weight"], 600)

    def test_dark_and_light_switch_every_theme(self):
        for name in cp.THEMES:
            look = cp.Look(theme=name)
            cp.save(look, self.path)
            self.assertEqual(cp.follow("dark", self.path).scheme, "dark")
            self.assertEqual(
                self.data()["background"], cp.THEMES[name].colours["dark"]["background"]
            )
            self.assertIsNone(cp.follow("dark", self.path), "already: nothing written")
            self.assertEqual(cp.follow("light", self.path).theme, name)

    def test_light_without_a_file_writes_none(self):
        self.assertIsNone(cp.follow("light", self.path))
        self.assertFalse(os.path.exists(self.path))

    def test_a_colour_of_ones_own_stays_with_its_theme(self):
        look = cp.load(self.path)
        look.set("surface", "#ABCDEF")
        cp.save(look, self.path)
        self.assertEqual(self.data()["surface"], "#ABCDEF")
        # dark has its own surfaces, and light has this one again
        cp.follow("dark", self.path)
        self.assertEqual(self.data()["surface"], cp.THEMES["affluent"].colours["dark"]["surface"])
        cp.follow("light", self.path)
        self.assertEqual(self.data()["surface"], "#ABCDEF")
        # another theme is as it was drawn; back again, so is the colour
        look = cp.load(self.path)
        look.theme = "currier"
        self.assertEqual(look.colours(), cp.THEMES["currier"].colours["light"])
        self.assertFalse(look.customised())
        look.theme = "affluent"
        self.assertEqual(look.colours()["surface"], "#ABCDEF")
        self.assertTrue(look.customised())

    def test_an_accent_of_ones_own_is_the_accent_day_and_night(self):
        look = cp.Look()
        look.set("accent", "#7A1FA2")
        look.scheme = "dark"
        night = look.colours()
        # the same colour, as light as it has to be to show on the dark ground
        self.assertGreaterEqual(cp.contrast(night["accent"], night["surface"]), 3.0)
        self.assertNotEqual(night["accent"], cp.THEMES["affluent"].colours["dark"]["accent"])
        look.scheme = "light"
        self.assertEqual(look.colours()["accent"], "#7A1FA2")

    def test_back_to_the_themes_own(self):
        look = cp.Look()
        look.set("accent", "#7A1FA2")
        look.set("text", "#000000")
        look.reset()
        self.assertEqual(look, cp.Look())
        # a colour put back by hand is no colour of one's own
        look.set("text", "#000000")
        look.set("text", cp.THEMES["affluent"].colours["light"]["text"])
        self.assertFalse(look.customised())

    def test_wrong_values_read_as_the_themes(self):
        self.write(
            {
                "theme": "metronome",
                "own": {"metronome": {"light": {"accent": "teal", "x": "#123456"}}},
            }
        )
        self.assertEqual(cp.load(self.path), cp.Look(theme="metronome"))
        for wrong in ("not json", "[1, 2]", {"theme": "vaporwave", "scheme": "dusk", "own": [3]}):
            self.write(wrong)
            self.assertEqual(cp.load(self.path), cp.Look())

    def test_a_file_from_before_the_themes(self):
        mica = {"background": "#EEEAE6", "surface": "#FAF8F4", "raised": "#FFFDFA",
                "text": "#141414", "muted": "#6B665E", "accent": "#005FB8",
                "attention": "#B7791F"}  # fmt: skip
        # Micah was the default, never chosen: the default now, light or dark
        self.write(dict(mica, preset="mica", accent="#C43D18"))
        self.assertEqual(cp.load(self.path), cp.Look())
        self.write(dict(mica, preset="mica-dark"))
        self.assertEqual(cp.load(self.path), cp.Look(scheme="dark"))
        # a colour changed by hand was: it stays, whatever it is
        self.write(dict(mica, preset="custom", accent="#C43D18"))
        look = cp.load(self.path)
        self.assertEqual((look.theme, look.scheme), ("affluent", "light"))
        self.assertEqual(look.colours()["accent"], "#C43D18")
        # and so does a dark palette of the old list, in the dark
        self.write({"preset": "plum", "background": "#0B0610", "accent": "#9C6ADE"})
        look = cp.load(self.path)
        self.assertEqual((look.scheme, look.colours()["background"]), ("dark", "#0B0610"))

    def test_hex_from_rgba(self):
        self.assertEqual(cp.hex_of(0.0, 0.5, 1.0), "#0080FF")
        self.assertEqual(cp.hex_of(1.2, -0.1, 0.0), "#FF0000")


if __name__ == "__main__":
    unittest.main()
