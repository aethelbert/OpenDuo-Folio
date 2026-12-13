"""Settings > Buttons (duosettings/buttons.py): the choices for the power key pressed twice are
the words duo-wc takes, and the helper lets the same through."""

import importlib.machinery
import importlib.util
import os
import re
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
TOP = os.path.dirname(HERE)
sys.path.insert(0, TOP)
from duosettings import buttons  # noqa: E402

loader = importlib.machinery.SourceFileLoader(
    "buttons_helper", os.path.join(TOP, "duo-settings-helper")
)
helper = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(helper)

RUST = os.path.join(TOP, "..", "..", "compositor", "duo-wc", "src", "powerkeys.rs")


class Words(unittest.TestCase):
    def test_the_defaults(self):
        self.assertEqual(buttons.current({}, {}), {"open": "camera", "shut": "torch"})
        self.assertEqual(buttons.current(None, None), {"open": "camera", "shut": "torch"})

    def test_what_duo_wc_says_comes_first_then_its_config(self):
        conf = {"power_twice_open": "dnd", "power_twice_shut": "off"}
        self.assertEqual(buttons.current({}, conf), {"open": "dnd", "shut": "off"})
        live = {"power_twice": {"open": "app:org.gnome.Clocks.desktop", "shut": "play"}}
        self.assertEqual(
            buttons.current(live, conf), {"open": "app:org.gnome.Clocks.desktop", "shut": "play"}
        )

    def test_a_word_of_neither_list_is_passed_over(self):
        live = {"power_twice": {"open": "reboot", "shut": "camera"}}
        self.assertEqual(buttons.current(live, {}), {"open": "camera", "shut": "torch"})
        self.assertIsNone(buttons.index(buttons.OPEN, "app"))
        self.assertIsNone(buttons.index(buttons.OPEN, None))

    def test_an_app(self):
        word = buttons.app_word("org.gnome.Clocks.desktop")
        self.assertEqual(word, "app:org.gnome.Clocks.desktop")
        self.assertEqual(buttons.app_of(word), "org.gnome.Clocks.desktop")
        self.assertEqual(buttons.OPEN[buttons.index(buttons.OPEN, word)][0], buttons.APP)
        for bad in ("a b.desktop", ".desktop", "x/../y.desktop", "x", "a" * 250 + ".desktop"):
            self.assertIsNone(buttons.app_word(bad), bad)
        self.assertIsNone(buttons.app_of("camera"))


class Helper(unittest.TestCase):
    def test_it_takes_every_choice(self):
        for choices, key in (
            (buttons.OPEN, "power_twice_open"),
            (buttons.SHUT, "power_twice_shut"),
        ):
            for word, _title in choices:
                word = "app:org.gnome.Clocks.desktop" if word == buttons.APP else word
                self.assertTrue(helper.WC_KEYS[key](word), (key, word))

    def test_and_nothing_else(self):
        for word in (
            "",
            "reboot",
            "app:",
            "app:x",
            "app:a b.desktop",
            "app:a.desktop\nx = y",
            "app",
        ):
            self.assertFalse(helper.WC_KEYS["power_twice_open"](word), word)
        for word in ("camera", "screenshot", "tasks", "app:a.desktop"):
            self.assertFalse(helper.WC_KEYS["power_twice_shut"](word), word)

    def test_it_is_applied_live_and_only_kept_once_duo_wc_took_it(self):
        request, build = helper.WC_LIVE["power_twice_open"]
        self.assertEqual((request, build("dnd")), ("set_power_twice", {"open": "dnd"}))
        request, build = helper.WC_LIVE["power_twice_shut"]
        self.assertEqual((request, build("off")), ("set_power_twice", {"shut": "off"}))
        self.assertEqual(helper.WC_NEW["power_twice_open"], "open")
        self.assertEqual(helper.WC_NEW["power_twice_shut"], "shut")


@unittest.skipUnless(os.path.exists(RUST), "duo-wc's source is not here")
class SameAsDuoWc(unittest.TestCase):
    def setUp(self):
        with open(RUST, encoding="utf-8") as f:
            self.rust = f.read()

    def test_the_words(self):
        body = self.rust.split("pub fn parse(word: &str)", 1)[1].split("_ =>", 1)[0]
        words = set(re.findall(r'"([a-z]+)" => Twice::', body))
        self.assertEqual(words, {w for w, _t in buttons.OPEN if w != buttons.APP})

    def test_the_camera_apps(self):
        body = self.rust.split("pub const CAMERAS", 1)[1].split("];", 1)[0]
        self.assertEqual(tuple(re.findall(r'"([^"]+\.desktop)"', body)), buttons.CAMERAS)


if __name__ == "__main__":
    unittest.main()
