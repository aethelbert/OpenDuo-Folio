"""Tests of the shell facade the notification daemon talks to."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.shellfacade import ShellFacade, desktop_app_info


class Monitor:
    def __init__(self, name):
        self.name = name

    def get_connector(self):
        return self.name


MONITORS = [Monitor("DSI-1"), Monitor("DSI-2")]


class FacadeTests(unittest.TestCase):
    def test_focus_output_prefers_the_keyboard_panel(self):
        state = {"keyboard_output": "DSI-2", "active_output": "DSI-1"}
        self.assertEqual(ShellFacade(lambda: state, lambda: MONITORS).focus_output(), "DSI-2")

    def test_focus_output_falls_back_to_active_then_first_monitor(self):
        self.assertEqual(
            ShellFacade(lambda: {"active_output": "DSI-1"}, lambda: MONITORS).focus_output(),
            "DSI-1",
        )
        self.assertEqual(ShellFacade(lambda: None, lambda: MONITORS).focus_output(), "DSI-1")
        self.assertIsNone(ShellFacade(lambda: None, lambda: []).focus_output())

    def test_monitor_named(self):
        facade = ShellFacade(lambda: None, lambda: MONITORS)
        self.assertIs(facade.monitor_named("DSI-2"), MONITORS[1])
        self.assertIsNone(facade.monitor_named("HDMI-A-1"))
        self.assertIsNone(facade.monitor_named(None))

    def test_always_lit_and_alarms_do_not_raise(self):
        facade = ShellFacade(lambda: None, lambda: [])
        self.assertTrue(facade.lit)
        facade.wake_for_alarm("notification 3")


class DesktopAppInfoTest(unittest.TestCase):
    def test_an_app_that_is_not_installed_is_none_not_an_exception(self):
        # PyGObject raises TypeError for Gio.DesktopAppInfo.new of a missing file; a tap on the
        # Messages slab or a notification on a phone without that app must not become a traceback.
        self.assertIsNone(desktop_app_info("duo-folio-no-such-app.desktop"))


if __name__ == "__main__":
    unittest.main()
