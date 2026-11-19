"""Tests of the settings store."""

import os
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.settings import SettingsStore


class SettingsTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.path = pathlib.Path(self._tmp.name) / "conf" / "settings.json"

    def test_default_then_set_then_reload(self):
        s = SettingsStore(self.path)
        self.assertTrue(s.get("finger_writes", True))
        s.set("finger_writes", False)
        self.assertFalse(SettingsStore(self.path).get("finger_writes", True))

    def test_bad_file_is_set_aside_and_replaced(self):
        self.path.parent.mkdir(parents=True)
        self.path.write_text("[1, 2")
        s = SettingsStore(self.path)
        self.assertTrue(s.get("finger_writes", True))
        self.assertTrue((self.path.parent / "settings.json.bad").exists())

    def test_a_non_object_is_set_aside(self):
        self.path.parent.mkdir(parents=True)
        self.path.write_text("[1, 2]")
        SettingsStore(self.path)
        self.assertTrue((self.path.parent / "settings.json.bad").exists())


class FingerWrites(unittest.TestCase):
    def test_off_unless_the_owner_turns_it_on(self):
        # Only the pen writes by default; a finger writes only with the setting on.
        from duofolio.settings import finger_writes

        with tempfile.TemporaryDirectory() as tmp:
            store = SettingsStore(pathlib.Path(tmp) / "settings.json")
            self.assertFalse(finger_writes(store))
            store.set("finger_writes", True)
            self.assertTrue(finger_writes(store))


if __name__ == "__main__":
    unittest.main()
