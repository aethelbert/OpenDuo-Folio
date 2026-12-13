"""Folio's on-screen keyboard's settings as the Settings app reads and writes them (oskprefs):
the file duo-wc keeps (~/.config/duo-folio/keyboard.json), its other parts left as they are."""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duosettings import oskprefs


class Prefs(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.dir.name, "duo-folio", "keyboard.json")

    def tearDown(self):
        self.dir.cleanup()

    def test_without_a_file_the_defaults(self):
        p = oskprefs.load(self.path)
        self.assertTrue(p["numbers"] and p["ctrl_row"])
        self.assertEqual(p["theme"]["preset"], "night")
        self.assertFalse(p["theme"]["blur"])

    def test_a_change_keeps_what_duo_wc_wrote(self):
        os.makedirs(os.path.dirname(self.path))
        kept = {
            "v": 3,
            "numbers": True,
            "contexts": {"stacked": {"mode": "split", "tweaks": {"split": {"height": 0.6}}}},
        }
        with open(self.path, "w") as f:
            json.dump(kept, f)
        oskprefs.update(self.path, theme={"preset": "glass", "blur": True}, ctrl_row=False)
        with open(self.path) as f:
            now = json.load(f)
        self.assertEqual(now["contexts"], kept["contexts"])
        self.assertEqual(
            (now["theme"]["preset"], now["theme"]["blur"], now["ctrl_row"]), ("glass", True, False)
        )
        # the theme's other values filled in, a second change keeps the first
        oskprefs.update(self.path, theme={"tint": 0.4})
        now = oskprefs.load(self.path)
        self.assertEqual((now["theme"]["preset"], now["theme"]["tint"]), ("glass", 0.4))

    def test_the_rows_set_here_are_every_type_s(self):
        # a type's own (its menu's) give way: the switch would do nothing for it otherwise
        os.makedirs(os.path.dirname(self.path))
        tweaks = {"split": {"height": 0.6, "numbers": False, "ctrl_row": False}, "full": {}}
        with open(self.path, "w") as f:
            json.dump({"v": 3, "contexts": {"wide": {"mode": "full", "tweaks": tweaks}}}, f)
        oskprefs.update(self.path, numbers=True)
        with open(self.path) as f:
            now = json.load(f)["contexts"]["wide"]["tweaks"]
        self.assertEqual(now, {"split": {"height": 0.6, "ctrl_row": False}, "full": {}})

    def test_a_broken_file_is_no_harm(self):
        os.makedirs(os.path.dirname(self.path))
        with open(self.path, "w") as f:
            f.write("{nonsense")
        self.assertEqual(oskprefs.load(self.path)["theme"]["preset"], "night")

    def test_the_colours_offered(self):
        self.assertEqual(oskprefs.KEY_COLOURS[0][1], None)  # the theme's own first
        self.assertTrue(
            all(c is None or c.startswith("#") and len(c) == 7 for _n, c in oskprefs.KEY_COLOURS)
        )
        self.assertEqual(oskprefs.index_of(oskprefs.ACCENTS, None), 0)
        self.assertEqual(oskprefs.index_of(oskprefs.ACCENTS, "#nonsense"), 0)


if __name__ == "__main__":
    unittest.main()
