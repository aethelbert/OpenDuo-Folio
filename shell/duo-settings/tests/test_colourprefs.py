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

    def test_no_file_is_night(self):
        self.assertEqual(cp.load(self.path), cp.PRESETS["night"][1])
        self.assertEqual(cp.preset_of(cp.load(self.path)), "night")

    def test_every_preset_names_every_role_in_hex(self):
        for name, (label, colours) in cp.PRESETS.items():
            self.assertTrue(label, name)
            self.assertEqual(sorted(colours), sorted(cp.ROLES), name)
            for role, value in colours.items():
                self.assertRegex(value, r"^#[0-9A-F]{6}$", (name, role))
        # Night is Folio's own (compositor/duo-wc/src/look.rs Palette::NIGHT, duofolio/tokens.py)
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

    def test_wrong_values_read_as_night(self):
        os.makedirs(os.path.dirname(self.path))
        with open(self.path, "w") as f:
            json.dump({"accent": "teal", "text": 3, "raised": "#abcdef"}, f)
        c = cp.load(self.path)
        self.assertEqual(c["accent"], "#2E7D74")
        self.assertEqual(c["text"], cp.PRESETS["night"][1]["text"])
        self.assertEqual(c["raised"], "#ABCDEF")
        with open(self.path, "w") as f:
            f.write("not json")
        self.assertEqual(cp.load(self.path), cp.PRESETS["night"][1])

    def test_hex_from_rgba(self):
        self.assertEqual(cp.hex_of(0.0, 0.5, 1.0), "#0080FF")
        self.assertEqual(cp.hex_of(1.2, -0.1, 0.0), "#FF0000")


if __name__ == "__main__":
    unittest.main()
