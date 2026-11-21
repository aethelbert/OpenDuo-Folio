"""The app menu's list and the shade's tiles (pure)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.shademodel import (
    Readings,
    SettingTile,
    quick_icons,
    setting_tiles,
    shade_face,
    tile_columns,
)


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


class TileColumns(unittest.TestCase):
    def test_a_wide_panel_lays_the_settings_four_across(self):
        self.assertEqual(tile_columns(757, 538), 4)  # a panel of stacked ones, or one on its side
        self.assertEqual(tile_columns(538, 757), 2)  # upright
        self.assertEqual(tile_columns(0, 0), 2)  # not known yet
