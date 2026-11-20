"""Where Folio's keyboard goes and how its handles change it (keysplace, pure)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import keysplace as kp
from duofolio.keysmodel import Panel

TALL = [Panel("DSI-1", 0, 0, 538, 757)]
WIDE = [Panel("DSI-1", 0, 0, 757, 538)]
BOOK = [Panel("DSI-1", 0, 0, 538, 757), Panel("DSI-2", 564, 0, 538, 757)]
STACKED = [Panel("DSI-1", 0, 538, 757, 538), Panel("DSI-2", 0, 0, 757, 538)]


class Contexts(unittest.TestCase):
    def test_how_the_phone_is_held(self):
        self.assertEqual(kp.context(TALL), kp.TALL)
        self.assertEqual(kp.context(WIDE), kp.WIDE)
        self.assertEqual(kp.context(BOOK), kp.BOOK)
        self.assertEqual(kp.context(STACKED), kp.STACKED)

    def test_split_where_there_is_room_for_two_thumbs(self):
        self.assertEqual(kp.modes(kp.TALL), [kp.FULL, kp.FLOAT])
        for ctx in (kp.WIDE, kp.BOOK, kp.STACKED):
            self.assertEqual(kp.modes(ctx), [kp.FULL, kp.SPLIT, kp.FLOAT])

    def test_stacked_starts_as_the_whole_lower_screen(self):
        self.assertEqual(kp.default_tweak(kp.STACKED).height, 1.0)
        self.assertLess(kp.default_tweak(kp.TALL).height, 0.5)


def one(surfaces, half="all"):
    return [s for s in surfaces if s.half == half]


class Full(unittest.TestCase):
    def test_full_along_the_bottom_with_its_insets(self):
        t = kp.Tweak(height=0.4, bottom=20, left=10, right=30)
        surfaces, room = kp.surfaces(TALL, "DSI-1", kp.FULL, t)
        (s,) = surfaces
        self.assertEqual((s.output, s.x, s.w, s.h), ("DSI-1", 10, 538 - 40, round(757 * 0.4)))
        self.assertEqual(s.y, 757 - 20 - s.h)
        self.assertEqual(room, {"DSI-1": s.h + 20})  # the app shrinks above it
        self.assertFalse(s.floating)

    def test_stacked_full_is_the_lower_screen(self):
        surfaces, room = kp.surfaces(STACKED, "DSI-2", kp.FULL, kp.default_tweak(kp.STACKED))
        (s,) = surfaces
        self.assertEqual((s.output, s.x, s.y, s.w, s.h), ("DSI-1", 0, 0, 757, 538))

    def test_docked_at_the_bottom_it_keeps_the_handle_s_strip(self):
        # the handle (the swipe-up cue) shows below the keys, as on the Fold
        (s,), _ = kp.surfaces(TALL, "DSI-1", kp.FULL, kp.Tweak(height=0.4))
        self.assertEqual(s.nav, kp.NAV_H)
        (s,), _ = kp.surfaces(STACKED, "DSI-2", kp.SPLIT, kp.default_tweak(kp.STACKED))
        self.assertEqual(s.nav, kp.NAV_H)
        # lifted off the bottom, the app's own handle shows under it; floating, none
        (s,), _ = kp.surfaces(TALL, "DSI-1", kp.FULL, kp.Tweak(height=0.4, bottom=40))
        self.assertEqual(s.nav, 0)
        (s,), _ = kp.surfaces(TALL, "DSI-1", kp.FLOAT, kp.Tweak())
        self.assertEqual(s.nav, 0)

    def test_side_by_side_full_on_the_screen_typed_on(self):
        surfaces, _ = kp.surfaces(BOOK, "DSI-2", kp.FULL, kp.default_tweak(kp.BOOK))
        self.assertEqual([s.output for s in surfaces], ["DSI-2"])


class Split(unittest.TestCase):
    def test_a_wide_screen_splits_under_the_thumbs_on_one_keyboard(self):
        t = kp.Tweak(height=0.45, bottom=0, left=8, right=12, half=0.3)
        surfaces, room = kp.surfaces(WIDE, "DSI-1", kp.SPLIT, t)
        (s,) = surfaces  # one keyboard, joined through the middle
        self.assertEqual((s.half, s.x, s.w), ("split", 8, 757 - 20))
        self.assertEqual(s.split_w, round(757 * 0.3))  # each half's keys, at the edges
        self.assertGreater(s.w - 2 * s.split_w, 200)  # the background between them
        self.assertEqual(room, {"DSI-1": s.h})

    def test_stacked_split_on_the_lower_screen(self):
        surfaces, _ = kp.surfaces(STACKED, "DSI-2", kp.SPLIT, kp.default_tweak(kp.STACKED))
        self.assertEqual([(s.output, s.half) for s in surfaces], [("DSI-1", "split")])

    def test_side_by_side_a_half_on_each_screen(self):
        surfaces, room = kp.surfaces(BOOK, "DSI-1", kp.SPLIT, kp.default_tweak(kp.BOOK))
        self.assertEqual(
            {(s.output, s.half) for s in surfaces}, {("DSI-1", "left"), ("DSI-2", "right")}
        )
        self.assertEqual(set(room), {"DSI-1", "DSI-2"})

    def test_a_tall_screen_cannot_split(self):
        surfaces, _ = kp.surfaces(TALL, "DSI-1", kp.SPLIT, kp.default_tweak(kp.TALL))
        self.assertEqual([s.half for s in surfaces], ["all"])  # Full instead


class Float(unittest.TestCase):
    def test_floating_where_it_was_left_reserving_nothing(self):
        t = kp.Tweak(fx=40, fy=100, fw=360)
        surfaces, room = kp.surfaces(TALL, "DSI-1", kp.FLOAT, t)
        (s,) = surfaces
        self.assertTrue(s.floating)
        self.assertEqual((s.x, s.y, s.w), (40, 100, 360))
        self.assertEqual(room, {})

    def test_a_new_floating_keyboard_sits_low_in_the_middle(self):
        surfaces, _ = kp.surfaces(TALL, "DSI-1", kp.FLOAT, kp.Tweak())
        (s,) = surfaces
        self.assertAlmostEqual(s.x + s.w / 2, 538 / 2, delta=1)
        self.assertLess(757 - (s.y + s.h), 80)

    def test_it_stays_on_its_screen(self):
        surfaces, _ = kp.surfaces(TALL, "DSI-1", kp.FLOAT, kp.Tweak(fx=900, fy=-300, fw=360))
        (s,) = surfaces
        self.assertTrue(0 <= s.x and s.x + s.w <= 538 and 0 <= s.y)


class Handles(unittest.TestCase):
    def test_the_top_edge_sets_the_height(self):
        t = kp.drag(kp.Tweak(height=0.4), kp.FULL, "top", 0, -100, 538, 757)
        self.assertAlmostEqual(t.height, (757 * 0.4 + 100) / 757)

    def test_the_bottom_edge_lifts_it(self):
        t = kp.drag(kp.Tweak(bottom=0), kp.FULL, "bottom", 0, -40, 538, 757)
        self.assertEqual(t.bottom, 40)
        self.assertEqual(kp.drag(t, kp.FULL, "bottom", 0, 500, 538, 757).bottom, 0)

    def test_the_sides_pull_it_in(self):
        t = kp.drag(kp.Tweak(), kp.FULL, "left", 30, 0, 538, 757)
        t = kp.drag(t, kp.FULL, "right", -20, 0, 538, 757)
        self.assertEqual((t.left, t.right), (30, 20))

    def test_the_inner_edges_set_the_halves_width(self):
        t = kp.drag(kp.Tweak(half=0.3), kp.SPLIT, "inner-left", 75.7, 0, 757, 538)
        self.assertAlmostEqual(t.half, 0.4)
        t = kp.drag(kp.Tweak(half=0.3), kp.SPLIT, "inner-right", 75.7, 0, 757, 538)
        self.assertAlmostEqual(t.half, 0.2 if 0.2 >= kp.MIN_HALF else kp.MIN_HALF)

    def test_a_docked_one_moves_up_and_sideways_keeping_its_width(self):
        t = kp.drag(kp.Tweak(bottom=0, left=0, right=40), kp.FULL, "move", 25, -30, 538, 757)
        self.assertEqual((t.bottom, t.left, t.right), (30, 25, 15))
        # not past the screen's sides
        t = kp.drag(t, kp.FULL, "move", 500, 0, 538, 757)
        self.assertEqual((t.left, t.right), (40, 0))

    def test_a_floating_one_moves_and_grows(self):
        t = kp.drag(kp.Tweak(fx=40, fy=100, fw=300), kp.FLOAT, "move", 10, 20, 538, 757)
        self.assertEqual((t.fx, t.fy), (50, 120))
        t = kp.drag(t, kp.FLOAT, "corner", 50, 0, 538, 757)
        self.assertEqual(t.fw, 350)

    def test_nothing_goes_past_its_limits(self):
        t = kp.drag(kp.Tweak(height=0.4), kp.FULL, "top", 0, 2000, 538, 757)
        self.assertEqual(t.height, kp.MIN_HEIGHT)
        t = kp.drag(kp.Tweak(), kp.FULL, "left", 2000, 0, 538, 757)
        self.assertLessEqual(538 - t.left - t.right, 538)
        self.assertGreaterEqual(538 - t.left - t.right, kp.MIN_WIDTH_SHARE * 538 - 1)


class Kept(unittest.TestCase):
    def test_the_mode_and_tweaks_are_kept_per_way_of_holding(self):
        s = kp.Settings.load({})
        self.assertEqual(s.mode(kp.WIDE), kp.FULL)
        s.set_mode(kp.WIDE, kp.SPLIT)
        s.set_tweak(kp.WIDE, kp.Tweak(height=0.5))
        again = kp.Settings.load(s.dump())
        self.assertEqual(again.mode(kp.WIDE), kp.SPLIT)
        self.assertEqual(again.tweak(kp.WIDE).height, 0.5)
        self.assertEqual(again.mode(kp.TALL), kp.FULL)  # the others as they were
        self.assertEqual(
            kp.Settings.load({"contexts": {"wide": {"mode": "nonsense"}}}).mode(kp.WIDE), kp.FULL
        )


class Numbers(unittest.TestCase):
    def test_the_number_row_is_on_until_turned_off_and_kept(self):
        s = kp.Settings.load({})
        self.assertTrue(s.numbers)
        s.numbers = False
        self.assertFalse(kp.Settings.load(s.dump()).numbers)
        self.assertTrue(kp.Settings.load({"numbers": "nonsense"}).numbers)


class File(unittest.TestCase):
    def test_kept_in_a_file_and_a_broken_file_is_no_harm(self):
        import pathlib
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            home = pathlib.Path(d)
            self.assertEqual(kp.load(home).mode(kp.WIDE), kp.FULL)
            s = kp.load(home)
            s.set_mode(kp.WIDE, kp.FLOAT)
            kp.save(home, s)
            self.assertEqual(kp.load(home).mode(kp.WIDE), kp.FLOAT)
            (home / kp.SETTINGS).write_text("{nonsense")
            self.assertEqual(kp.load(home).mode(kp.WIDE), kp.FULL)


if __name__ == "__main__":
    unittest.main()
