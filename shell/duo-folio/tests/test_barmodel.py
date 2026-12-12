"""Tests of the status bar's content rules (pure)."""

import json
import os
import pathlib
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.barmodel import (
    GLYPH_LIMIT,
    PillItem,
    Waiting,
    WindowInfo,
    bar_content,
    battery_icon_name,
    content_roles,
    distinct_apps,
    front_window,
    home_margins,
    layout_roles,
    panel_roles,
    role_content,
    seconds_until_next_minute,
    windows_from_state,
)

FIXTURE = pathlib.Path(__file__).with_name("fixtures") / "get_state.json"
LEFT, RIGHT = "DSI-1", "DSI-2"


def win(**kw):
    base = dict(
        id=1, app_id="org.kde.konsole", title="Konsole", output=LEFT, spanned=False,
        focused=False, minimized=False,
    )  # fmt: skip
    return WindowInfo(**(base | kw))


class Fake:
    """What notifystore.Notification offers the bar."""

    def __init__(self, key, name, icon="mail-unread-symbolic"):
        self._key, self.app_name, self.icon = key, name, icon

    def key(self):
        return self._key


class Windows(unittest.TestCase):
    def test_windows_from_the_state_shape(self):
        state = json.loads(FIXTURE.read_text())
        windows = windows_from_state(state)
        self.assertEqual([w.id for w in windows], [1, 2, 4])  # the keyboard is an accessory
        konsole, kate, firefox = windows
        self.assertEqual((konsole.output, konsole.spanned, konsole.focused), (LEFT, False, True))
        self.assertEqual((kate.output, kate.spanned), (None, True))
        self.assertTrue(firefox.minimized)

    def test_tolerates_missing_and_odd_fields(self):
        state = {"windows": [{"id": 5}, {"id": "x"}, "junk", {"id": 6, "placement": 3}]}
        self.assertEqual([w.id for w in windows_from_state(state)], [5, 6])
        self.assertEqual(windows_from_state({}), [])

    def test_front_window_prefers_focus_then_active_output_then_none(self):
        focused = win(id=1, focused=True)
        other = win(id=2, output=RIGHT, focused=False)
        self.assertEqual(front_window([other, focused], RIGHT), focused)
        self.assertEqual(front_window([other], RIGHT), other)
        self.assertIsNone(front_window([other], LEFT))
        spanned = win(id=3, output=None, spanned=True)
        self.assertEqual(front_window([spanned], LEFT), spanned)
        self.assertIsNone(front_window([win(minimized=True)], LEFT))
        self.assertIsNone(front_window([], None))


class Bar(unittest.TestCase):
    def test_left_panel_has_clock_and_status_only(self):
        c = bar_content(LEFT, LEFT, RIGHT, win(), [Waiting("a", "A", "i")], True)
        self.assertTrue(c.clock and c.status)
        self.assertIsNone(c.pill_label)
        self.assertEqual((c.pill_items, c.glyphs, c.more), ((), (), 0))

    def test_right_panel_pill_names_the_window(self):
        c = bar_content(RIGHT, LEFT, RIGHT, win(), [], True)
        self.assertFalse(c.clock or c.status)
        self.assertEqual(c.pill_label, "Konsole")
        self.assertEqual([i.action for i in c.pill_items], ["move", "span", "close"])

    def test_a_spanned_window_fits_instead_of_moving(self):
        c = bar_content(RIGHT, LEFT, RIGHT, win(output=None, spanned=True, app_id="kate"), [], True)
        self.assertEqual(c.pill_label, "Kate")
        self.assertEqual([i.action for i in c.pill_items], ["fit", "close"])

    def test_no_window_is_home(self):
        on = bar_content(RIGHT, LEFT, RIGHT, None, [], True)
        self.assertEqual(on.pill_label, "Today")
        self.assertEqual(
            on.pill_items,
            (PillItem("settings", "Settings"), PillItem("finger_writes", "Finger writes ✓")),
        )
        off = bar_content(RIGHT, LEFT, RIGHT, None, [], False)
        self.assertEqual(off.pill_items[1], PillItem("finger_writes", "Finger writes"))

    def test_long_names_are_cut(self):
        c = bar_content(RIGHT, LEFT, RIGHT, win(app_id="", title="x" * 80), [], True)
        self.assertLessEqual(len(c.pill_label), 24)

    def test_glyph_burst(self):
        notes = []
        for i in range(50):
            app = i % 10
            if app < 3:  # three apps with no key and no name
                notes.append(Fake("", ""))
            else:
                notes.append(Fake("app%d" % app, "App %d" % app))
        apps = distinct_apps(notes)
        self.assertEqual(len(apps), 8)  # 7 named apps + one unnamed group
        self.assertEqual(sum(1 for a in apps if a.key == ""), 1)
        self.assertEqual(apps[0].key, "")  # newest first: first seen first
        c = bar_content(RIGHT, LEFT, RIGHT, None, apps, True)
        self.assertEqual(len(c.glyphs), GLYPH_LIMIT)
        self.assertEqual(c.more, 5)
        ten = [Waiting("k%d" % i, "n", "i") for i in range(10)]
        self.assertEqual(bar_content(RIGHT, LEFT, RIGHT, None, ten, True).more, 7)

    def test_icons_from_notifystore_become_text(self):
        class Real:
            def __init__(self, icon):
                self._icon, self.app_name = icon, "App"

            def key(self):
                return "k%s" % id(self)

            def icon(self):
                return self._icon

        icons = [
            ("file", "/tmp/a.png"),
            ("name", "mail-unread-symbolic"),
            ("desktop", "org.x.App"),
            None,
        ]
        got = [w.icon for w in distinct_apps([Real(i) for i in icons])]
        self.assertEqual(got, ["/tmp/a.png", "mail-unread-symbolic", "desktop:org.x.App", ""])

    def test_burst_of_real_notifications_groups_the_unnamed_once(self):
        # duo-shell's Notification.key() falls back to the notification id, never "": the fake
        # above hid that. 50 notifications from 10 apps, three of them with no name and no icon.
        sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "duo-shell"))
        from duoshell.notifystore import Notification

        notes = []
        for i in range(50):
            app = i % 10
            name = "" if app < 3 else "app%d" % app
            notes.append(Notification(i + 1, name, "", "hi", "", [], {}, -1, 0.0))
        apps = distinct_apps(notes)
        self.assertEqual(len(apps), 8)  # 7 named apps + one unnamed group
        self.assertEqual(sum(1 for a in apps if a.name == "Unknown"), 1)
        c = bar_content(RIGHT, LEFT, RIGHT, None, apps, True)
        self.assertEqual((len(c.glyphs), c.more), (GLYPH_LIMIT, 5))

    def test_the_clock_wakes_at_the_next_minute(self):
        self.assertEqual(seconds_until_next_minute(0.0), 60)
        self.assertEqual(seconds_until_next_minute(12.4), 48)
        self.assertEqual(seconds_until_next_minute(59.9), 1)  # never 0: no busy loop at :00
        self.assertEqual(seconds_until_next_minute(59.0), 1)

    def test_content_stays_on_its_screen_whatever_the_rotation(self):
        # the Journal on DSI-1, Today on DSI-2: by the screen, not by where it is laid out
        self.assertEqual(content_roles(["DSI-2", "DSI-1"]), ("DSI-1", "DSI-2"))
        self.assertEqual(content_roles(["DSI-1", "DSI-2", "DP-1"]), ("DSI-1", "DSI-2"))
        self.assertEqual(content_roles(["DSI-1"]), ("DSI-1", None))
        self.assertEqual(content_roles(["HDMI-A-1", "DP-1"]), ("DP-1", "HDMI-A-1"))
        self.assertEqual(content_roles([]), (None, None))

    def test_side_by_side_panels_split_the_bar(self):
        roles = layout_roles([("DSI-1", 0, 0), ("DSI-2", 600, 0)])
        self.assertEqual((roles.first, roles.second, roles.stacked), ("DSI-1", "DSI-2", False))
        self.assertEqual(roles.bar("DSI-1"), "status")
        self.assertEqual(roles.bar("DSI-2"), "menu")

    def test_stacked_panels_put_the_whole_bar_on_the_top_one(self):
        # landscape: one panel above the other; the top one may be either connector
        roles = layout_roles([("DSI-1", 0, 600), ("DSI-2", 0, 0)])
        self.assertEqual((roles.first, roles.second, roles.stacked), ("DSI-2", "DSI-1", True))
        self.assertEqual(roles.bar("DSI-2"), "all")
        self.assertEqual(roles.bar("DSI-1"), "none")
        self.assertEqual(roles.bar("HDMI-A-1"), "none")

    def test_with_the_taskbar_the_phones_panels_have_no_top_bar(self):
        # design E (the owner, 2026-12-12): the status is on duo-wc's taskbar at the absolute
        # bottom, the panels start with their content; a display plugged in keeps its rules
        for outputs in ([("DSI-1", 0, 0), ("DSI-2", 600, 0)], [("DSI-1", 0, 600), ("DSI-2", 0, 0)]):
            roles = layout_roles(outputs, taskbar=True)
            self.assertEqual((roles.bar("DSI-1"), roles.bar("DSI-2")), ("none", "none"))
        roles = layout_roles([("HDMI-A-1", 0, 0)], taskbar=True)
        self.assertEqual(roles.bar("HDMI-A-1"), "all")

    def test_the_home_screens_keep_clear_of_the_taskbar(self):
        # duo-wc's state names the taskbar's room per panel (events.rs `taskbar`)
        stacked = {"DSI-1": {"edge": "right", "room": 40}, "DSI-2": {"edge": "right", "room": 40}}
        self.assertEqual(
            home_margins(stacked, "DSI-2"), {"top": 0, "bottom": 0, "left": 0, "right": 40}
        )
        side = {"DSI-1": {"edge": "bottom", "room": 40}}
        self.assertEqual(home_margins(side, "DSI-1")["bottom"], 40)
        # a panel without it (the keyboard docked there, laptop mode), or nothing known: none
        self.assertEqual(set(home_margins(side, "DSI-2").values()), {0})
        self.assertEqual(set(home_margins(None, "DSI-1").values()), {0})
        # nonsense is ignored
        for bad in (
            {"edge": "middle", "room": 40},
            {"edge": "right", "room": "40"},
            {"edge": "right", "room": 4000},
            "x",
        ):
            self.assertEqual(set(home_margins({"DSI-1": bad}, "DSI-1").values()), {0})

    def test_one_panel_has_the_whole_bar(self):
        roles = layout_roles([("DSI-1", 0, 0)])
        self.assertEqual(roles.bar("DSI-1"), "all")

    def test_role_content(self):
        w = win(app_id="org.kde.konsole", title="Konsole")
        waiting = [Waiting("k%d" % i, "n", "i") for i in range(4)]
        all_ = role_content("all", w, waiting, True)
        self.assertTrue(all_.clock and all_.status)
        self.assertEqual(all_.pill_label, "Konsole")
        self.assertEqual((len(all_.glyphs), all_.more), (GLYPH_LIMIT, 1))
        none = role_content("none", w, waiting, True)
        self.assertFalse(none.clock or none.status or none.pill_label or none.glyphs)
        self.assertEqual(role_content("status", w, waiting, True).pill_label, None)
        self.assertTrue(role_content("menu", w, waiting, True).pill_label)

    def test_panel_roles_ignore_external_displays(self):
        both = [("DSI-1", 0), ("DSI-2", 600), ("DP-1", 1500)]
        self.assertEqual(panel_roles(both), ("DSI-1", "DSI-2"))
        self.assertEqual(panel_roles(list(reversed(both))), ("DSI-1", "DSI-2"))  # by position
        self.assertEqual(panel_roles([("DSI-2", 600), ("DSI-1", 0)]), ("DSI-1", "DSI-2"))

    def test_panel_roles_fall_back_without_phone_panels(self):
        self.assertEqual(panel_roles([("HDMI-A-1", 0), ("DP-1", 1920)]), ("HDMI-A-1", "DP-1"))
        self.assertEqual(panel_roles([("DSI-1", 0)]), ("DSI-1", "DSI-1"))
        self.assertEqual(panel_roles([]), (None, None))

    def test_unnamed_group_gets_a_name(self):
        apps = distinct_apps([Fake("", "")])
        self.assertEqual(apps[0].name, "Unknown")

    def test_other_outputs_get_a_bare_bar(self):
        c = bar_content("HDMI-A-1", LEFT, RIGHT, win(), [], True)
        self.assertFalse(c.clock or c.status)
        self.assertIsNone(c.pill_label)


class BatteryIcon(unittest.TestCase):
    def test_names_follow_the_adwaita_levels(self):
        self.assertEqual(battery_icon_name(78, False), "battery-level-80-symbolic")
        self.assertEqual(battery_icon_name(78, True), "battery-level-80-charging-symbolic")
        self.assertEqual(battery_icon_name(100, False), "battery-level-100-symbolic")
        self.assertEqual(battery_icon_name(100, True), "battery-level-100-charged-symbolic")
        self.assertEqual(battery_icon_name(3, False), "battery-level-0-symbolic")
        self.assertEqual(battery_icon_name(150, False), "battery-level-100-symbolic")
        self.assertEqual(battery_icon_name(None, False), "battery-missing-symbolic")


if __name__ == "__main__":
    unittest.main()
