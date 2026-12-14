"""Folio's dock and app drawer settings as the Settings app reads and writes them (dockprefs):
the file duo-wc keeps (~/.config/duo-folio/dock.json, compositor/duo-wc/src/dockprefs.rs),
its other parts (the pinned apps the dock writes) left as they are."""

import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duosettings import dockprefs


class Prefs(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.dir.name, "duo-folio", "dock.json")

    def tearDown(self):
        self.dir.cleanup()

    def write(self, data):
        os.makedirs(os.path.dirname(self.path), exist_ok=True)
        with open(self.path, "w") as f:
            f.write(data if isinstance(data, str) else json.dumps(data))

    def test_defaults_match_duo_wc(self):
        # the same defaults as dockprefs.rs (Prefs::default)
        p = dockprefs.load(self.path)
        self.assertEqual(p["stacked"], (5, 8))
        self.assertEqual(p["side"], (4, 6))
        self.assertEqual(p["icon_size"], "medium")
        self.assertTrue(p["labels"])
        self.assertEqual(p["shape"], "squircle")  # one shape for every app (2026-12-12)
        self.assertEqual(p["hidden"], [])

    def test_update_keeps_other_keys(self):
        self.write({"v": 1, "pinned": ["a.desktop"], "future": {"x": 1}, "labels": False})
        dockprefs.update(self.path, icon_size="large", stacked=(6, 9), hidden=["b.desktop"])
        with open(self.path) as f:
            data = json.load(f)
        self.assertEqual(data["pinned"], ["a.desktop"])
        self.assertEqual(data["future"], {"x": 1})
        self.assertFalse(data["labels"])
        self.assertEqual(data["icon_size"], "large")
        self.assertEqual(data["grid"]["stacked"], {"columns": 6, "rows": 9})
        self.assertEqual(data["hidden"], ["b.desktop"])
        # the side-by-side grid untouched (its defaults written for duo-wc to read)
        self.assertEqual(dockprefs.load(self.path)["side"], (4, 6))
        self.assertFalse(os.path.exists(self.path + ".tmp"))

    def test_bad_file_gives_defaults(self):
        self.write("{not json")
        self.assertEqual(dockprefs.load(self.path)["stacked"], (5, 8))
        self.write(
            {
                "icon_size": "huge",
                "shape": "circle",
                "grid": {"stacked": {"columns": 0, "rows": 40}},
            }
        )
        p = dockprefs.load(self.path)
        self.assertEqual(p["icon_size"], "medium")
        self.assertEqual(p["shape"], "circle")
        self.assertEqual(p["stacked"], (5, 12))  # 0: the default; 40 kept to the most rows

    def test_the_dock_is_gone_its_pinned_apps_are_the_favourites(self):
        # the dock's own switch is not shown any more; its pinned apps stay (the favourites)
        self.write({"always": True, "pinned": ["a.desktop"]})
        self.assertNotIn("always", dockprefs.load(self.path))
        dockprefs.update(self.path, labels=False)
        with open(self.path) as f:
            self.assertEqual(json.load(f)["pinned"], ["a.desktop"])

    def test_the_dock_is_a_thin_line_beside_an_app_unless_told_otherwise(self):
        # dockprefs.rs's thin_beside_apps (crate::thinbar); the finger sets it too
        self.assertTrue(dockprefs.load(self.path)["thin_beside_apps"])
        self.write({"thin_beside_apps": "no", "thin_at_home": True})
        self.assertTrue(dockprefs.load(self.path)["thin_beside_apps"])
        dockprefs.update(self.path, thin_beside_apps=False)
        self.assertFalse(dockprefs.load(self.path)["thin_beside_apps"])
        with open(self.path) as f:
            self.assertTrue(json.load(f)["thin_at_home"], "what the finger set at home is kept")

    def test_choices_are_duo_wcs(self):
        self.assertEqual([v for v, _n in dockprefs.SIZES], ["small", "medium", "large"])
        self.assertEqual([v for v, _n in dockprefs.SHAPES], ["app", "squircle", "circle"])
        self.assertEqual((dockprefs.MIN_COLUMNS, dockprefs.MAX_COLUMNS), (3, 8))
        self.assertEqual((dockprefs.MIN_ROWS, dockprefs.MAX_ROWS), (3, 12))


if __name__ == "__main__":
    unittest.main()
