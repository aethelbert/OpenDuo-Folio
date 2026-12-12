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


class Colours(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.path = os.path.join(self.dir.name, "duo-folio", "colours.json")

    def test_no_file_is_mica_the_design_chosen(self):
        # the owner, 2026-12-12: "apply this new design" (Fluent x modern paper)
        self.assertEqual(cp.load(self.path), cp.PRESETS["mica"][1])
        self.assertEqual(cp.preset_of(cp.load(self.path)), "mica")
        self.assertEqual(list(cp.PRESETS)[0], "mica")
        self.assertEqual(cp.DEFAULT, "mica")

    def test_light_and_dark_presets(self):
        self.assertTrue(cp.is_light(cp.PRESETS["mica"][1]))
        self.assertTrue(cp.is_light(cp.PRESETS["paper"][1]))
        self.assertFalse(cp.is_light(cp.PRESETS["night"][1]))
        self.assertFalse(cp.is_light(cp.PRESETS["ink"][1]))

    def test_every_preset_names_every_role_in_hex(self):
        for name, (label, colours) in cp.PRESETS.items():
            self.assertTrue(label, name)
            self.assertEqual(sorted(colours), sorted(cp.ROLES), name)
            for role, value in colours.items():
                self.assertRegex(value, r"^#[0-9A-F]{6}$", (name, role))
        # Mica and Night are duo-wc's own (compositor/duo-wc/src/look.rs Palette::MICA, ::NIGHT)
        self.assertEqual(cp.PRESETS["mica"][1]["accent"], "#C43D18")
        self.assertEqual(cp.PRESETS["mica"][1]["background"], "#EEEAE6")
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
        self.assertEqual(c["accent"], "#C43D18")
        self.assertEqual(c["text"], cp.PRESETS["mica"][1]["text"])
        self.assertEqual(c["raised"], "#ABCDEF")
        with open(self.path, "w") as f:
            f.write("not json")
        self.assertEqual(cp.load(self.path), cp.PRESETS["mica"][1])

    def test_hex_from_rgba(self):
        self.assertEqual(cp.hex_of(0.0, 0.5, 1.0), "#0080FF")
        self.assertEqual(cp.hex_of(1.2, -0.1, 0.0), "#FF0000")


if __name__ == "__main__":
    unittest.main()
