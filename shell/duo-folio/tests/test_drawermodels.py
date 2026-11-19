"""The app menu's list and the shade's tiles (pure)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.appmenu import AppEntry, menu_entries
from duofolio.shademodel import Tile, tiles


class Info:
    """What Gio.AppInfo offers the menu."""

    def __init__(self, app_id, name, show=True, icon="x-icon"):
        self._id, self._name, self._show, self._icon = app_id, name, show, icon

    def get_id(self):
        return self._id

    def get_display_name(self):
        return self._name

    def should_show(self):
        return self._show

    def icon_name(self):
        return self._icon


class AppMenu(unittest.TestCase):
    def test_sorted_by_name_hidden_ones_left_out(self):
        infos = [
            Info("org.b.desktop", "beta"),
            Info("org.a.desktop", "Alpha"),
            Info("org.h.desktop", "Hidden", show=False),
            Info("org.c.desktop", "Ceti"),
        ]
        got = menu_entries(infos, icon=lambda i: i.icon_name())
        self.assertEqual([e.name for e in got], ["Alpha", "beta", "Ceti"])
        self.assertEqual(got[0], AppEntry("org.a.desktop", "Alpha", "x-icon"))

    def test_duplicates_and_nameless_apps_are_dropped(self):
        infos = [
            Info("org.a.desktop", "Alpha"),
            Info("org.a.desktop", "Alpha"),
            Info("x.desktop", ""),
        ]
        self.assertEqual(len(menu_entries(infos, icon=lambda _i: None)), 1)

    def test_a_broken_app_info_does_not_empty_the_menu(self):
        class Broken(Info):
            def get_display_name(self):
                raise RuntimeError("bad desktop file")

        got = menu_entries([Broken("b.desktop", "B"), Info("a.desktop", "A")], icon=lambda _i: None)
        self.assertEqual([e.id for e in got], ["a.desktop"])


class Shade(unittest.TestCase):
    def test_tiles_follow_the_shell_state(self):
        state = {"bluetooth": True, "dnd": False, "airplane": False}
        got = {t.key: t for t in tiles(state, wifi_on=True)}
        self.assertEqual(list(got), ["wifi", "bluetooth", "dnd", "airplane"])
        self.assertTrue(got["wifi"].on and got["bluetooth"].on)
        self.assertFalse(got["dnd"].on or got["airplane"].on)
        self.assertIsInstance(got["wifi"], Tile)

    def test_unknown_states_show_off_and_wifi_unavailable_without_rfkill(self):
        got = {t.key: t for t in tiles({}, wifi_on=None)}
        self.assertFalse(got["wifi"].available)
        self.assertFalse(got["bluetooth"].on)
        self.assertTrue(got["dnd"].available)


if __name__ == "__main__":
    unittest.main()
