"""Signal handlers on whatever GLib the system has (the phone's lacks GLibUnix.signal_add)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.signals import signal_adder


class Recorder:
    def __init__(self, name):
        self.name, self.calls = name, []

    def __call__(self, *args):
        self.calls.append(args)
        return 1


class Adder(unittest.TestCase):
    def test_new_glibunix_signal_add_is_used_first(self):
        unix = type("U", (), {})()
        unix.signal_add = Recorder("unix")
        glib = type("G", (), {})()
        glib.unix_signal_add = Recorder("glib")
        signal_adder(lambda: unix, glib)(0, 15, print)
        self.assertEqual(len(unix.signal_add.calls), 1)
        self.assertEqual(glib.unix_signal_add.calls, [])

    def test_glibunix_without_signal_add_falls_back_to_glib(self):
        # Debian trixie's GLibUnix typelib: the module is there, signal_add is not
        unix = type("U", (), {})()
        glib = type("G", (), {})()
        glib.unix_signal_add = Recorder("glib")
        signal_adder(lambda: unix, glib)(0, 15, print)
        self.assertEqual(len(glib.unix_signal_add.calls), 1)

    def test_no_glibunix_at_all_falls_back_to_glib(self):
        def missing():
            raise ImportError("no GLibUnix")

        glib = type("G", (), {})()
        glib.unix_signal_add = Recorder("glib")
        signal_adder(missing, glib)(0, 2, print)
        self.assertEqual(len(glib.unix_signal_add.calls), 1)


if __name__ == "__main__":
    unittest.main()
