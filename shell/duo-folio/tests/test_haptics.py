"""What Folio plays (feedbackd) for duo-wc's haptic events (duofolio/haptics.py).

cd shell/duo-folio && python3 -m unittest discover -s tests
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import haptics


class Feels(unittest.TestCase):
    def test_multitasking_and_a_closed_app_are_felt(self):
        # the phone's feedbackd theme (microsoft,surface-duo2.json) has both as vibrations
        self.assertEqual(haptics.event_for("overview"), "button-pressed")
        self.assertEqual(haptics.event_for("close"), "window-close")

    def test_a_taskbar_button_is_felt(self):
        # duo-wc's taskbar (2026-12-12): the launcher, multitasking, an app, the status
        self.assertEqual(haptics.event_for("tap"), "button-pressed")
        self.assertEqual(haptics.event_for("back"), "button-pressed")

    def test_a_screenshot_is_the_shutters(self):
        self.assertEqual(haptics.event_for("screenshot"), "screen-capture")

    def test_anything_else_plays_nothing(self):
        for feel in (None, "", "ring", 3, "phone-incoming-call"):
            self.assertIsNone(haptics.event_for(feel))

    def test_an_event_is_played_through_the_shell(self):
        played = []

        class Haptics:
            def trigger(self, name):
                played.append(name)

        class Shell:
            pass

        shell = Shell()
        shell.haptics = Haptics()
        self.assertTrue(haptics.play(shell, {"event": "haptic", "feel": "close"}))
        self.assertEqual(played, ["window-close"])
        # not a haptic event, or an unknown feel: nothing
        self.assertFalse(haptics.play(shell, {"event": "state"}))
        self.assertFalse(haptics.play(shell, {"event": "haptic", "feel": "boom"}))
        # no haptics on this shell: nothing, no error
        self.assertTrue(haptics.play(Shell(), {"event": "haptic", "feel": "overview"}))
        self.assertEqual(played, ["window-close"])


if __name__ == "__main__":
    unittest.main()
