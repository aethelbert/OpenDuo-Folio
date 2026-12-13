"""Settings > Date & time's clock (duosettings/clockformat.py), and the shell reads the same."""

import datetime
import os
import sys
import unittest

TOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, TOP)
from duosettings import clockformat  # noqa: E402

SHELL = os.path.join(os.path.dirname(TOP), "duo-shell")


class FakeSettings:
    def __init__(self, value=None):
        self.value = value

    def get_user_value(self, _key):
        if self.value is None:
            return None
        return type("V", (), {"get_string": lambda _s, v=self.value: v})()

    def set_string(self, _key, value):
        self.value = value

    def reset(self, _key):
        self.value = None


class ClockFormat(unittest.TestCase):
    def test_the_choice(self):
        s = FakeSettings()
        self.assertEqual(clockformat.chosen(s), "auto")
        for word, _title in clockformat.CHOICES:
            clockformat.choose(s, word)
            self.assertEqual(clockformat.chosen(s), word)
        self.assertIsNone(FakeSettings().value)
        self.assertEqual(clockformat.chosen(None), "auto")

    def test_the_time_as_shown(self):
        self.assertEqual(clockformat.text(17, 5, "24h"), "17:05")
        self.assertEqual(clockformat.text(17, 5, "12h"), "5:05 PM")
        self.assertEqual(clockformat.text(0, 5, "12h"), "12:05 AM")
        self.assertEqual(clockformat.text(17, 5, "auto", "%T"), "17:05")
        self.assertEqual(clockformat.text(17, 5, "auto", "%r"), "5:05 PM")

    @unittest.skipUnless(os.path.isdir(SHELL), "duo-shell is not here")
    def test_the_shell_writes_it_alike(self):
        sys.path.insert(0, SHELL)
        from duoshell import timefmt

        self.assertEqual((timefmt.SCHEMA, timefmt.KEY), (clockformat.SCHEMA, clockformat.KEY))
        for hour in range(24):
            t = datetime.datetime(2026, 12, 13, hour, 7)
            self.assertEqual(timefmt.clock(t, True), clockformat.text(hour, 7, "24h"))
            self.assertEqual(timefmt.clock(t, False), clockformat.text(hour, 7, "12h"))


if __name__ == "__main__":
    unittest.main()
