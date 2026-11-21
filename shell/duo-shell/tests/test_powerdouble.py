"""The power key pressed twice (duoshell/powerdouble.py): what the shell does for duo-wc's
`power_double` event."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from duoshell import powerdouble  # noqa: E402


class TestTorchValue(unittest.TestCase):
    def test_off_turns_on_at_full_torch_current(self):
        state = {"brightness": 0, "max": 200, "writable": True}
        self.assertEqual(powerdouble.torch_value(state), 200)

    def test_on_turns_off(self):
        state = {"brightness": 200, "max": 200, "writable": True}
        self.assertEqual(powerdouble.torch_value(state), 0)

    def test_no_led_or_no_access_writes_nothing(self):
        self.assertIsNone(powerdouble.torch_value(None))
        self.assertIsNone(powerdouble.torch_value({"brightness": 0, "max": 200, "writable": False}))


class TestCameraApp(unittest.TestCase):
    def test_snapshot_first(self):
        have = {"org.gnome.Snapshot.desktop", "org.gnome.Cheese.desktop"}
        self.assertEqual(powerdouble.camera_app(have.__contains__), "org.gnome.Snapshot.desktop")

    def test_cheese_when_no_snapshot(self):
        have = {"org.gnome.Cheese.desktop"}
        self.assertEqual(powerdouble.camera_app(have.__contains__), "org.gnome.Cheese.desktop")

    def test_none_installed(self):
        self.assertIsNone(powerdouble.camera_app(lambda _id: False))


class TestAction(unittest.TestCase):
    def test_known_actions(self):
        self.assertEqual(powerdouble.action({"event": "power_double", "action": "torch"}), "torch")
        self.assertEqual(
            powerdouble.action({"event": "power_double", "action": "camera"}), "camera"
        )

    def test_anything_else_is_ignored(self):
        self.assertIsNone(powerdouble.action({"event": "power_double", "action": "reboot"}))
        self.assertIsNone(powerdouble.action({"event": "power_double"}))


if __name__ == "__main__":
    unittest.main()
