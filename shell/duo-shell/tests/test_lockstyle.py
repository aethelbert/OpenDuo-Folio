"""The lock screen's looks: palette and where the clock and date sit (pure)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from duoshell import lockstyle  # noqa: E402


class Styles(unittest.TestCase):
    def test_unknown_or_missing_name_is_the_classic_look(self):
        self.assertIs(lockstyle.get(None), lockstyle.get("classic"))
        self.assertIs(lockstyle.get("nonsense"), lockstyle.get("classic"))
        self.assertIs(lockstyle.get(""), lockstyle.get("classic"))

    def test_classic_is_black_with_a_centred_clock_and_a_glow(self):
        s = lockstyle.get("classic")
        self.assertEqual(s.background, (0.0, 0.0, 0.0))
        self.assertTrue(s.glow)
        self.assertEqual(s.align, "centre")

    def test_folio_is_night_with_a_left_clock_and_an_amber_accent(self):
        s = lockstyle.get("folio")
        self.assertEqual(s.align, "left")
        self.assertFalse(s.glow)
        self.assertTrue(s.rule)
        for channel, want in zip(s.background, (0x0F, 0x15, 0x26)):
            self.assertAlmostEqual(channel, want / 255, places=3)
        for channel, want in zip(s.accent, (0xE0, 0xA3, 0x3A)):
            self.assertAlmostEqual(channel, want / 255, places=3)

    def test_clock_and_date_anchor(self):
        classic = lockstyle.anchor(lockstyle.get("classic"), 538, 757)
        self.assertEqual(classic.x, 538 / 2)
        folio = lockstyle.anchor(lockstyle.get("folio"), 538, 757)
        self.assertAlmostEqual(folio.x, 538 * 0.09)
        self.assertLess(folio.clock_y, folio.date_y)
        self.assertLess(folio.rule_y, folio.clock_y - folio.clock_size * 0.6)  # the rule is above
        self.assertGreater(folio.clock_size, 80)

    def test_folio_rule_keeps_a_margin_in_landscape(self):
        # on its side (757 x 538) the rule sat 22 px from the top edge
        a = lockstyle.anchor(lockstyle.get("folio"), 757, 538)
        self.assertGreaterEqual(a.rule_y, 538 * 0.06)
        for w, h in ((757, 538), (538, 757)):  # the date clears the clock's baseline, both ways
            b = lockstyle.anchor(lockstyle.get("folio"), w, h)
            self.assertGreaterEqual(b.date_y - b.clock_y, 28)

    def test_folio_clock_fits_a_narrow_panel(self):
        # 12 characters of date at its size must not leave the panel: the clock scales down
        a = lockstyle.anchor(lockstyle.get("folio"), 300, 500)
        self.assertLessEqual(a.clock_size, 300 * 0.28)


STATE = {
    "locked": True,
    "lock": {
        "scene": True,
        "clock": ["DSI-1"],
        "unlock": ["DSI-2"],
        "look": {
            "theme": "affluent",
            "corner": 8.0,
            "background": "#202020",
            "surface": "#2C2C2C",
            "raised": "#3A3A3A",
            "text": "#FFFFFF",
            "muted": "#C5C5C5",
            "accent": "#60CDFF",
        },
    },
}


def state(**look):
    return {"lock": {**STATE["lock"], "look": {**STATE["lock"]["look"], **look}}}


class TheCompositorsScene(unittest.TestCase):
    """duo-wc draws the lock screen (crate::lockscene); duo-lock what it asks with, in the
    interface's colours, on the panels duo-wc names."""

    def test_an_older_compositor_has_none(self):
        for s in (None, {}, {"lock": None}, {"lock": {"scene": False}}, {"locked": True}, []):
            self.assertIsNone(lockstyle.scene(s))

    def test_the_panels_are_the_compositors(self):
        roles, _style = lockstyle.scene(STATE)
        self.assertEqual(roles, {"DSI-1": {"clock"}, "DSI-2": {"unlock"}})
        both = {"lock": {**STATE["lock"], "clock": ["DSI-2"], "unlock": ["DSI-2"]}}
        self.assertEqual(lockstyle.scene(both)[0], {"DSI-2": {"clock", "unlock"}})

    def test_the_colours_are_the_interfaces(self):
        _roles, style = lockstyle.scene(STATE)
        self.assertTrue(style.clear)
        self.assertEqual(style.background, (0x20 / 255,) * 3)
        self.assertEqual(style.text, (1.0, 1.0, 1.0))
        self.assertEqual(style.key, (0x3A / 255, 0x3A / 255, 0x3A / 255, 1.0))
        self.assertEqual(style.corner, 8.0)
        self.assertNotEqual(style.key, style.key_held)

    def test_the_word_on_the_accent_can_be_read(self):
        self.assertEqual(lockstyle.scene(STATE)[1].on_accent, (0.0, 0.0, 0.0))
        self.assertEqual(lockstyle.scene(state(accent="#005FB8"))[1].on_accent, (1.0, 1.0, 1.0))

    def test_the_type_is_the_themes(self):
        self.assertEqual(lockstyle.scene(STATE)[1].font, "Open Sans")
        self.assertEqual(lockstyle.scene(state(theme="ink"))[1].font, "JetBrains Mono")
        self.assertEqual(lockstyle.scene(state(theme="tomorrow"))[1].font, "Open Sans")

    def test_a_colour_it_cannot_read_is_the_defaults(self):
        _roles, style = lockstyle.scene(state(text="white", corner="round"))
        self.assertEqual((style.text, style.corner), ((1.0, 1.0, 1.0), 8.0))
        self.assertIsNotNone(lockstyle.scene({"lock": {"scene": True, "unlock": ["DSI-1"]}}))

    def test_without_it_the_lock_paints_all_of_it_as_before(self):
        for name in ("classic", "folio"):
            style = lockstyle.get(name)
            self.assertFalse(style.clear)
            self.assertIsNone(style.corner)
            self.assertEqual(style.key, (1.0, 1.0, 1.0, 0.12))


class Roles(unittest.TestCase):
    """What each lock panel shows: Folio's lock is one display over both panels (owner
    2026-11-21): the clock and the date once, on the upper panel stacked or the left one side
    by side; the way to unlock once, on the other panel; the notifications there too on a
    swipe lock (a PIN lock's keypad has that panel: they go under the clock)."""

    SIDE = {"DSI-1": (0.0, 0.0), "DSI-2": (538.0, 0.0)}
    STACKED = {"DSI-2": (0.0, 0.0), "DSI-1": (0.0, 538.0)}
    BOTH = ["DSI-1", "DSI-2"]

    def roles(self, style, panels, lit, swipe=True):
        return lockstyle.roles(lockstyle.get(style), panels, lit, swipe)

    def test_classic_shows_everything_on_every_panel(self):
        everything = {"clock", "unlock"}
        self.assertEqual(
            self.roles("classic", self.SIDE, self.BOTH), {"DSI-1": everything, "DSI-2": everything}
        )

    def test_folio_side_by_side_clock_left_unlock_and_notes_right(self):
        self.assertEqual(
            self.roles("folio", self.SIDE, self.BOTH),
            {"DSI-1": {"clock"}, "DSI-2": {"unlock", "notes"}},
        )

    def test_folio_stacked_clock_on_the_upper_panel(self):
        self.assertEqual(
            self.roles("folio", self.STACKED, self.BOTH),
            {"DSI-2": {"clock"}, "DSI-1": {"unlock", "notes"}},
        )

    def test_folio_pin_lock_notes_under_the_clock(self):
        self.assertEqual(
            self.roles("folio", self.SIDE, self.BOTH, swipe=False),
            {"DSI-1": {"clock", "notes"}, "DSI-2": {"unlock"}},
        )

    def test_folio_one_panel_lit_has_it_all(self):
        # folded back: the right panel alone
        self.assertEqual(
            self.roles("folio", self.SIDE, ["DSI-2"]),
            {"DSI-1": {"unlock"}, "DSI-2": {"clock", "unlock", "notes"}},
        )
        # a PIN lock's keypad leaves no room for notifications on one panel
        self.assertEqual(
            self.roles("folio", self.SIDE, ["DSI-2"], swipe=False)["DSI-2"], {"clock", "unlock"}
        )

    def test_folio_nothing_lit_yet_counts_every_panel(self):
        # the screens come on after the lock is drawn
        self.assertEqual(self.roles("folio", self.STACKED, [])["DSI-2"], {"clock"})

    def test_position_decides_not_the_name(self):
        swapped = {"DSI-1": (0.0, 0.0), "DSI-2": (0.0, 538.0)}  # DSI-1 upper
        self.assertEqual(self.roles("folio", swapped, self.BOTH)["DSI-1"], {"clock"})


if __name__ == "__main__":
    unittest.main()
