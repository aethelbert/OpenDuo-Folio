"""The app menu's list and the shade's tiles (pure)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.appmenu import AppEntry, matches, menu_entries, part_of
from duofolio.shademodel import Readings, SettingTile, quick_icons, setting_tiles, shade_face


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


class Search(unittest.TestCase):
    def test_a_name_matches_by_any_word_start_any_case(self):
        e = AppEntry("org.gnome.TextEditor.desktop", "Text Editor", None)
        self.assertTrue(matches(e, ""))  # nothing typed: everything
        self.assertTrue(matches(e, "text"))
        self.assertTrue(matches(e, "EDI"))  # a later word
        self.assertTrue(matches(e, "texted"))  # the id
        self.assertFalse(matches(e, "dit"))  # not the middle of a word
        self.assertFalse(matches(e, "calc"))


class Shade(unittest.TestCase):
    ALL = Readings(
        wifi=True,
        wifi_name="Home",
        bluetooth=True,
        dnd=False,
        airplane=False,
        torch=False,
        rotate_auto=True,
        finger_writes=False,
        mobile={"present": True, "state": "connected", "tech": "lte", "data": "on"},
    )

    def test_the_icon_row_is_the_mockups(self):
        row = quick_icons(self.ALL)
        self.assertEqual(
            [t.key for t in row], ["wifi", "bluetooth", "dnd", "torch", "rotate", "pen"]
        )
        on = {t.key for t in row if t.on}
        self.assertEqual(on, {"wifi", "bluetooth", "rotate"})
        self.assertTrue(next(t for t in row if t.key == "pen").accent)  # the pen tile is amber

    def test_every_setting_has_a_title_and_a_subtitle(self):
        tiles = {t.key: t for t in setting_tiles(self.ALL)}
        self.assertEqual(
            list(tiles), ["wifi", "bluetooth", "data", "airplane", "dnd", "torch", "rotate", "pen"]
        )
        self.assertEqual((tiles["wifi"].title, tiles["wifi"].subtitle), ("Wi-Fi", "Home"))
        self.assertEqual(tiles["data"].subtitle, "LTE")
        self.assertEqual(tiles["rotate"].subtitle, "Automatic")
        self.assertEqual(tiles["pen"].subtitle, "Pen only")
        self.assertEqual(tiles["dnd"].subtitle, "Off")
        self.assertIsInstance(tiles["wifi"], SettingTile)

    def test_what_the_phone_lacks_is_unavailable_not_missing(self):
        bare = Readings()
        tiles = {t.key: t for t in setting_tiles(bare)}
        self.assertFalse(tiles["wifi"].available)
        self.assertFalse(tiles["torch"].available)
        self.assertFalse(tiles["data"].available)
        self.assertEqual(tiles["data"].subtitle, "No SIM")
        self.assertTrue(tiles["dnd"].available)
        pen = setting_tiles(Readings(finger_writes=True))[-1]
        self.assertEqual((pen.key, pen.on, pen.subtitle), ("pen", True, "Ink anywhere"))


if __name__ == "__main__":
    unittest.main()


class ShadeFaces(unittest.TestCase):
    def test_side_by_side_notes_on_the_first_settings_on_the_second(self):
        self.assertEqual(shade_face("DSI-1", ("DSI-1", "DSI-2"), stacked=False), "notes")
        self.assertEqual(shade_face("DSI-2", ("DSI-1", "DSI-2"), stacked=False), "settings")

    def test_stacked_the_controls_on_the_upper_panel_notifications_below(self):
        # stacked roles: first = the upper panel, second = the lower one
        self.assertEqual(shade_face("DSI-2", ("DSI-2", "DSI-1"), stacked=True), "settings")
        self.assertEqual(shade_face("DSI-1", ("DSI-2", "DSI-1"), stacked=True), "notes")

    def test_one_panel_starts_on_the_notes(self):
        self.assertEqual(shade_face("DSI-1", ("DSI-1",), stacked=False), "notes")
        self.assertEqual(shade_face("DSI-1", ("DSI-1",), stacked=True), "notes")


class SpreadMenu(unittest.TestCase):
    def test_stacked_the_list_runs_on_from_the_upper_panel_to_the_lower(self):
        apps = list("abcde")
        self.assertEqual(part_of(apps, 0, 2), ["a", "b", "c"])
        self.assertEqual(part_of(apps, 1, 2), ["d", "e"])
        self.assertEqual(part_of(apps, 0, 1), apps)  # one panel: every app
        self.assertEqual(part_of([], 1, 2), [])
