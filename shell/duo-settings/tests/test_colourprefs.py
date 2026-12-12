"""Folio's interface colours as Settings > Appearance reads and writes them (colourprefs.py).

cd shell/duo-settings && python3 -m unittest discover -s tests
"""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duosettings import colourprefs as cp


def contrast(a, b):
    """WCAG's contrast ratio of two #RRGGBB colours."""

    def lum(c):
        ch = [int(c[i : i + 2], 16) / 255 for i in (1, 3, 5)]
        r, g, b = (x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in ch)
        return 0.2126 * r + 0.7152 * g + 0.0722 * b

    hi, lo = sorted((lum(a), lum(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


class Colours(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.path = os.path.join(self.dir.name, "duo-folio", "colours.json")

    def write(self, data):
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        with open(self.path, "w") as f:
            json.dump(data, f)

    def test_no_file_is_mica_the_design_chosen(self):
        # the owner, 2026-12-12: "apply this new design" (Fluent x modern paper)
        self.assertEqual(cp.load(self.path), cp.PRESETS["mica"][1])
        self.assertEqual(cp.preset_of(cp.load(self.path)), "mica")
        self.assertEqual(list(cp.PRESETS)[0], "mica")
        self.assertEqual(cp.DEFAULT, "mica")

    def test_light_and_dark_presets(self):
        self.assertTrue(cp.is_light(cp.PRESETS["mica"][1]))
        self.assertTrue(cp.is_light(cp.PRESETS["paper"][1]))
        self.assertFalse(cp.is_light(cp.PRESETS["mica-dark"][1]))
        self.assertFalse(cp.is_light(cp.PRESETS["night"][1]))
        self.assertFalse(cp.is_light(cp.PRESETS["ink"][1]))

    def test_every_preset_names_every_role_in_hex(self):
        for name, (label, colours) in cp.PRESETS.items():
            self.assertTrue(label, name)
            self.assertEqual(sorted(colours), sorted(cp.ROLES), name)
            for role, value in colours.items():
                self.assertRegex(value, r"^#[0-9A-F]{6}$", (name, role))
        # Mica, Mica dark and Night are duo-wc's own (compositor/duo-wc/src/look.rs
        # Palette::MICA, ::MICA_DARK, ::NIGHT)
        self.assertEqual(cp.PRESETS["mica"][1]["background"], "#EEEAE6")
        self.assertEqual(cp.PRESETS["mica-dark"][1]["background"], "#202020")
        self.assertEqual(cp.PRESETS["night"][1]["accent"], "#2E7D74")
        self.assertEqual(cp.PRESETS["night"][1]["surface"], "#1B2440")

    def test_save_and_load(self):
        colours = dict(cp.PRESETS["plum"][1])
        cp.save(colours, self.path)
        with open(self.path) as f:
            data = json.load(f)
        self.assertEqual(data["preset"], "plum")
        self.assertEqual(cp.load(self.path), colours)
        # one colour changed: no preset any more, the rest kept
        colours["accent"] = "#123456"
        cp.save(colours, self.path)
        self.assertEqual(cp.load(self.path)["accent"], "#123456")
        self.assertIsNone(cp.preset_of(cp.load(self.path)))
        with open(self.path) as f:
            self.assertEqual(json.load(f)["preset"], "custom")
        # nothing left behind but the file
        self.assertEqual(os.listdir(os.path.dirname(self.path)), ["colours.json"])

    def test_wrong_values_read_as_the_default(self):
        os.makedirs(os.path.dirname(self.path))
        with open(self.path, "w") as f:
            json.dump({"accent": "teal", "text": 3, "raised": "#abcdef"}, f)
        c = cp.load(self.path)
        self.assertEqual(c["accent"], "#005FB8")
        self.assertEqual(c["text"], cp.PRESETS["mica"][1]["text"])
        self.assertEqual(c["raised"], "#ABCDEF")
        with open(self.path, "w") as f:
            f.write("not json")
        self.assertEqual(cp.load(self.path), cp.PRESETS["mica"][1])

    def test_mica_is_blue(self):
        # the owner, 2026-12-12: "It's default to red, it should be that blue we discussed"
        # (the Fluent board's accent, Windows 11's light accent)
        self.assertEqual(cp.PRESETS["mica"][1]["accent"], "#005FB8")
        self.assertEqual(cp.load(self.path)["accent"], "#005FB8")

    def test_the_old_red_default_reads_as_the_blue(self):
        # a file Settings wrote with Mica before it was blue: the owner never chose the red
        old = dict(cp.PRESETS["mica"][1], accent="#C43D18")
        self.write(dict(old, preset="mica"))
        self.assertEqual(cp.load(self.path), cp.PRESETS["mica"][1])
        self.assertEqual(cp.preset_of(cp.load(self.path)), "mica")
        # the red chosen by hand, or another preset's file: as it is
        self.write(dict(old, preset="custom"))
        self.assertEqual(cp.load(self.path)["accent"], "#C43D18")
        self.write(dict(cp.PRESETS["ember"][1], accent="#C43D18", preset="ember"))
        self.assertEqual(cp.load(self.path)["accent"], "#C43D18")

    def test_mica_dark_is_micas_dark_theme(self):
        name, colours = cp.PRESETS["mica-dark"]
        self.assertEqual(name, "Mica dark")
        self.assertEqual(list(cp.PRESETS)[:2], ["mica", "mica-dark"])
        self.assertFalse(cp.is_light(colours))
        self.assertEqual(colours["accent"], "#60CDFF")  # Fluent's dark accent
        # text, secondary text, the accent and attention read on every ground (WCAG 4.5)
        for ground in ("background", "surface", "raised"):
            for role in ("text", "muted", "accent", "attention"):
                self.assertGreaterEqual(
                    contrast(colours[role], colours[ground]), 4.5, (role, ground)
                )

    def test_light_and_dark_pairs(self):
        self.assertEqual(cp.LIGHT_DARK, {"mica": "mica-dark"})
        for light, dark in cp.LIGHT_DARK.items():
            self.assertTrue(cp.is_light(cp.PRESETS[light][1]), light)
            self.assertFalse(cp.is_light(cp.PRESETS[dark][1]), dark)
        self.assertEqual(cp.counterpart("mica", "dark"), "mica-dark")
        self.assertEqual(cp.counterpart("mica", "light"), "mica")
        self.assertEqual(cp.counterpart("mica-dark", "light"), "mica")
        self.assertEqual(cp.counterpart("mica-dark", "dark"), "mica-dark")
        # a preset without a pair, or colours changed by hand: none
        self.assertIsNone(cp.counterpart("plum", "light"))
        self.assertIsNone(cp.counterpart("paper", "dark"))
        self.assertIsNone(cp.counterpart(None, "dark"))

    def test_dark_and_light_bring_the_interface_along(self):
        # no file (Mica): Dark writes Mica dark, Light Mica again
        self.assertEqual(cp.follow("dark", self.path), cp.PRESETS["mica-dark"][1])
        self.assertEqual(cp.load(self.path), cp.PRESETS["mica-dark"][1])
        with open(self.path) as f:
            self.assertEqual(json.load(f)["preset"], "mica-dark")
        self.assertIsNone(cp.follow("dark", self.path))  # already: nothing written
        self.assertEqual(cp.follow("light", self.path), cp.PRESETS["mica"][1])
        self.assertEqual(cp.load(self.path), cp.PRESETS["mica"][1])

    def test_custom_colours_are_never_overwritten(self):
        custom = dict(cp.PRESETS["mica"][1], accent="#123456")
        cp.save(custom, self.path)
        for scheme in ("dark", "light", "dark"):
            self.assertIsNone(cp.follow(scheme, self.path))
            self.assertEqual(cp.load(self.path), custom)
        with open(self.path) as f:
            self.assertEqual(json.load(f)["preset"], "custom")
        # a preset without a pair stays as well
        cp.save(cp.PRESETS["plum"][1], self.path)
        self.assertIsNone(cp.follow("light", self.path))
        self.assertEqual(cp.load(self.path), cp.PRESETS["plum"][1])

    def test_hex_from_rgba(self):
        self.assertEqual(cp.hex_of(0.0, 0.5, 1.0), "#0080FF")
        self.assertEqual(cp.hex_of(1.2, -0.1, 0.0), "#FF0000")


if __name__ == "__main__":
    unittest.main()
