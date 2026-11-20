"""Folio's keyboard, the pure part: its keys, where it goes, how its keys are laid out."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import keysmodel as km
from duofolio.keysmodel import Panel

SIDE_BY_SIDE = [Panel("DSI-1", 0, 0, 538, 757), Panel("DSI-2", 564, 0, 538, 757)]
STACKED = [Panel("DSI-1", 0, 538, 757, 538), Panel("DSI-2", 0, 0, 757, 538)]


class Keys(unittest.TestCase):
    def test_the_letters_are_a_phone_s_four_rows(self):
        rows = km.rows(km.LETTERS)
        self.assertEqual(len(rows), 4)
        self.assertEqual([k.code for k in rows[0]], list(range(16, 26)))  # q .. p
        self.assertEqual([k.kind for k in rows[2]][0], "shift")
        self.assertEqual([k.kind for k in rows[2]][-1], "backspace")
        self.assertEqual([k.kind for k in rows[3]], ["page", "char", "space", "char", "enter"])
        for row in rows:
            self.assertLessEqual(sum(k.units for k in row), 10)

    def test_the_symbols_page_has_digits_and_their_shifted_signs(self):
        rows = km.rows(km.SYMBOLS)
        self.assertEqual([k.code for k in rows[0]], list(range(2, 12)))  # 1 .. 0
        self.assertTrue(all(k.shifted for k in rows[1]))  # ! @ # ... (Shift + the digit)
        self.assertEqual([k.code for k in rows[1]], list(range(2, 12)))
        self.assertTrue(all(km.typable(k.code) for row in rows for k in row if k.code))

    def test_what_a_key_shows(self):
        def lookup(code, shifted):
            return {(16, False): "q", (16, True): "Q", (2, True): "!"}.get((code, shifted), "")

        q = km.rows(km.LETTERS)[0][0]
        self.assertEqual(km.label(q, lookup, shift=False), "q")
        self.assertEqual(km.label(q, lookup, shift=True), "Q")
        bang = km.rows(km.SYMBOLS)[1][0]
        self.assertEqual(km.label(bang, lookup, shift=False), "!")
        self.assertEqual(km.label(km.rows(km.LETTERS)[3][0], lookup, False), "?123")
        self.assertEqual(km.label(km.rows(km.SYMBOLS)[3][0], lookup, False), "ABC")


class Placement(unittest.TestCase):
    def test_stacked_the_lower_panel_is_the_keyboard(self):
        (piece,) = km.pieces(STACKED, focus="DSI-2", arrange=km.SPLIT, share=0.4)
        self.assertEqual(
            (piece.output, piece.height, piece.half, piece.whole_panel), ("DSI-1", 538, "all", True)
        )
        self.assertFalse(piece.can_split)

    def test_side_by_side_split_puts_a_half_on_each_panel(self):
        left, right = km.pieces(SIDE_BY_SIDE, focus="DSI-2", arrange=km.SPLIT, share=0.4)
        self.assertEqual((left.output, left.half), ("DSI-1", "left"))
        self.assertEqual((right.output, right.half), ("DSI-2", "right"))
        self.assertEqual(left.height, round(757 * 0.4))
        self.assertTrue(left.hide and not left.arrange)  # hide on the left, the choice on the right
        self.assertTrue(right.arrange and not right.hide)

    def test_side_by_side_whole_on_the_panel_being_typed_on(self):
        (piece,) = km.pieces(SIDE_BY_SIDE, focus="DSI-2", arrange=km.WHOLE, share=0.4)
        self.assertEqual((piece.output, piece.half), ("DSI-2", "all"))
        self.assertTrue(piece.can_split and piece.hide and piece.arrange)

    def test_one_panel_the_full_width(self):
        (piece,) = km.pieces(SIDE_BY_SIDE[:1], focus="DSI-1", arrange=km.SPLIT, share=0.4)
        self.assertEqual((piece.output, piece.half, piece.can_split), ("DSI-1", "all", False))

    def test_the_size_stays_within_reason(self):
        (low,) = km.pieces(SIDE_BY_SIDE[:1], focus="DSI-1", arrange=km.WHOLE, share=0.05)
        (high,) = km.pieces(SIDE_BY_SIDE[:1], focus="DSI-1", arrange=km.WHOLE, share=0.95)
        self.assertEqual(low.height, round(757 * km.MIN_SHARE))
        self.assertEqual(high.height, round(757 * km.MAX_SHARE))

    def test_dragging_the_bar_sets_the_size(self):
        # the bar dragged 100 px up from a keyboard 300 high on a panel 757 high
        self.assertAlmostEqual(km.share_after_drag(300, -100, 757), 400 / 757)
        self.assertEqual(km.share_after_drag(300, 900, 757), km.MIN_SHARE)


class Layout(unittest.TestCase):
    def test_the_whole_keyboard_fills_its_width_below_the_bar(self):
        laid = km.lay_out(km.rows(km.LETTERS), 538, 300, "all")
        first = [k for k in laid if k.key.code == 16][0]  # q
        last = [k for k in laid if k.key.code == 25][0]  # p
        self.assertAlmostEqual(first.x, 0, delta=1)
        self.assertAlmostEqual(last.x + last.w, 538, delta=1)
        self.assertGreaterEqual(min(k.y for k in laid), km.BAR_H)
        self.assertAlmostEqual(max(k.y + k.h for k in laid), 300, delta=1)
        self.assertEqual(len(laid), sum(len(r) for r in km.rows(km.LETTERS)))

    def test_split_each_half_spreads_over_its_own_panel(self):
        rows = km.rows(km.LETTERS)
        left = km.lay_out(rows, 538, 300, "left")
        right = km.lay_out(rows, 538, 300, "right")
        left_codes = {k.key.code for k in left}
        right_codes = {k.key.code for k in right}
        self.assertIn(16, left_codes)  # q left
        self.assertIn(25, right_codes)  # p right
        self.assertNotIn(25, left_codes)
        # the top row: five keys on each panel, each across the panel
        top_left = sorted((k for k in left if k.key.code in range(16, 26)), key=lambda k: k.x)
        self.assertEqual(len(top_left), 5)
        self.assertAlmostEqual(top_left[-1].x + top_left[-1].w, 538, delta=1)
        # the space bar is cut in two: a part on each side
        self.assertTrue(any(k.key.kind == "space" for k in left))
        self.assertTrue(any(k.key.kind == "space" for k in right))

    def test_a_finger_finds_its_key(self):
        laid = km.lay_out(km.rows(km.LETTERS), 538, 300, "all")
        q = [k for k in laid if k.key.code == 16][0]
        self.assertIs(km.key_at(laid, q.x + 3, q.y + 3), q)
        self.assertIsNone(km.key_at(laid, 5, 5))  # the bar


class StackedWindows(unittest.TestCase):
    def test_the_lower_panel_s_windows_go_up_while_the_keyboard_is_there(self):
        windows = [
            {"id": 1, "placement": {"output": "DSI-1"}, "minimized": False},
            {"id": 2, "placement": "span", "minimized": False},
            {"id": 3, "placement": {"output": "DSI-2"}, "minimized": False},
            {"id": 4, "placement": {"output": "DSI-1"}, "minimized": True},
        ]
        # Only the window typed in goes up: moving the others would take the keyboard focus
        # from it (the keyboard went, came back, went: a loop seen on the phone).
        self.assertEqual(km.stacked_moves(windows, "DSI-1", "DSI-2", typing=1), [(1, "DSI-2", "DSI-1")])
        self.assertEqual(km.stacked_moves(windows, "DSI-1", "DSI-2", typing=2), [(2, "DSI-2", "span")])
        self.assertEqual(km.stacked_moves(windows, "DSI-1", "DSI-2", typing=3), [])  # up already
        self.assertEqual(km.stacked_moves(windows, "DSI-1", "DSI-2", typing=None), [])


def key(page, code=None, kind=None):
    return next(
        k
        for row in km.rows(page)
        for k in row
        if (code is None or k.code == code) and (kind is None or k.kind == kind)
    )


class Typing(unittest.TestCase):
    def test_a_letter_goes_down_and_up(self):
        t = km.Typist()
        q = key(km.LETTERS, 16)
        self.assertEqual(t.press(q, 0.0), [(16, True)])
        self.assertEqual(t.release(q, 0.1), [(16, False)])

    def test_shift_tapped_capitalises_the_next_letter_only(self):
        t = km.Typist()
        shift, q = key(km.LETTERS, kind="shift"), key(km.LETTERS, 16)
        self.assertEqual(t.press(shift, 0.0), [])
        self.assertEqual(t.release(shift, 0.05), [])
        self.assertTrue(t.shift)
        self.assertEqual(t.press(q, 1.0), [(km.LEFTSHIFT, True), (16, True)])
        self.assertEqual(t.release(q, 1.1), [(16, False), (km.LEFTSHIFT, False)])
        self.assertFalse(t.shift)
        self.assertEqual(t.press(q, 2.0), [(16, True)])

    def test_shift_tapped_twice_locks_it_until_tapped_again(self):
        t = km.Typist()
        shift, q = key(km.LETTERS, kind="shift"), key(km.LETTERS, 16)
        for when in (0.0, 0.2):
            t.press(shift, when)
            t.release(shift, when + 0.05)
        self.assertTrue(t.caps)
        for when in (1.0, 2.0):
            self.assertEqual(t.press(q, when)[0], (km.LEFTSHIFT, True))
            t.release(q, when + 0.1)
        self.assertTrue(t.shift)
        t.press(shift, 3.0)
        t.release(shift, 3.05)
        self.assertFalse(t.shift or t.caps)

    def test_a_sign_is_typed_with_shift_held(self):
        t = km.Typist()
        t.page = km.SYMBOLS
        bang = km.rows(km.SYMBOLS)[1][0]
        self.assertEqual(t.press(bang, 0.0), [(km.LEFTSHIFT, True), (2, True)])
        self.assertEqual(t.release(bang, 0.1), [(2, False), (km.LEFTSHIFT, False)])

    def test_the_page_key_turns_the_page(self):
        t = km.Typist()
        self.assertEqual(t.press(key(km.LETTERS, kind="page"), 0.0), [])
        t.release(key(km.LETTERS, kind="page"), 0.1)
        self.assertEqual(t.page, km.SYMBOLS)
        t.press(key(km.SYMBOLS, kind="page"), 1.0)
        t.release(key(km.SYMBOLS, kind="page"), 1.1)
        self.assertEqual(t.page, km.LETTERS)

    def test_everything_down_is_let_go(self):
        t = km.Typist()
        t.press(key(km.LETTERS, 16), 0.0)
        t.press(key(km.LETTERS, kind="backspace"), 0.0)
        self.assertEqual(sorted(t.release_all()), [(14, False), (16, False)])


class Settings(unittest.TestCase):
    def test_the_size_and_the_split_are_kept(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            home = __import__("pathlib").Path(d)
            self.assertEqual(
                km.load_settings(home), {"share": km.DEFAULT_SHARE, "arrange": km.SPLIT}
            )
            km.save_settings(home, {"share": 0.5, "arrange": km.WHOLE})
            self.assertEqual(km.load_settings(home), {"share": 0.5, "arrange": km.WHOLE})
            (home / km.SETTINGS).write_text("{nonsense")
            self.assertEqual(km.load_settings(home)["arrange"], km.SPLIT)

    def test_without_the_keymap_the_us_layout_s_labels(self):
        self.assertEqual(km.us_lookup(16, False), "q")
        self.assertEqual(km.us_lookup(16, True), "Q")
        self.assertEqual(km.us_lookup(2, True), "!")
        self.assertEqual(km.us_lookup(53, False), "/")


def presage_db(path):
    import sqlite3

    c = sqlite3.connect(path)
    c.execute("CREATE TABLE _1_gram (word TEXT, count INTEGER, UNIQUE(word))")
    c.execute("CREATE TABLE _2_gram (word_1 TEXT, word TEXT, count INTEGER, UNIQUE(word_1, word))")
    c.executemany(
        "INSERT INTO _1_gram VALUES (?, ?)",
        [("help", 29), ("held", 9), ("hello", 5), ("helped", 4), ("the", 100), ("you", 50)],
    )
    c.executemany(
        "INSERT INTO _2_gram VALUES (?, ?, ?)",
        [("thank", "you", 4), ("thank", "god", 1), ("say", "hello", 3)],
    )
    c.commit()
    c.close()


class Suggestions(unittest.TestCase):
    def setUp(self):
        import tempfile

        self.dir = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.dir.name, "db")
        presage_db(self.path)
        self.words = km.Words(self.path)

    def tearDown(self):
        self.dir.cleanup()

    def test_the_word_being_typed_is_completed_most_used_first(self):
        self.assertEqual(self.words.suggest("", "hel"), ["help", "held", "hello"])

    def test_after_a_word_its_usual_followers_come_first(self):
        self.assertEqual(self.words.suggest("say", "hel")[0], "hello")
        self.assertEqual(self.words.suggest("thank", ""), ["you", "god"])

    def test_without_the_database_nothing(self):
        self.assertEqual(km.Words("/nonexistent/db").suggest("", "hel"), [])


class Words(unittest.TestCase):
    def test_the_word_being_typed(self):
        w = km.WordTracker()
        for c in "Hel":
            w.typed(c)
        self.assertEqual((w.previous, w.current), ("", "Hel"))
        w.backspace()
        self.assertEqual(w.current, "He")
        w.typed(" ")
        w.typed("t")
        self.assertEqual((w.previous, w.current), ("he", "t"))
        w.reset()
        self.assertEqual((w.previous, w.current), ("", ""))

    def test_a_suggestion_replaces_the_word(self):
        def lookup(code, shifted):
            c = dict(zip(range(16, 26), "qwertyuiop"))
            c.update(zip(range(30, 39), "asdfghjkl"))
            c.update(zip(range(44, 51), "zxcvbnm"))
            ch = c.get(code, "")
            return ch.upper() if shifted else ch

        events = km.replace_word("Hel", "hello", lookup)
        backspaces = [e for e in events[:6]]
        self.assertEqual(backspaces, [(km.BACKSPACE, True), (km.BACKSPACE, False)] * 3)
        typed = events[6:]
        # Hello: the capital kept (Shift around h), then e l l o and a space
        self.assertEqual(
            typed[:4], [(km.LEFTSHIFT, True), (35, True), (35, False), (km.LEFTSHIFT, False)]
        )
        self.assertEqual(typed[-2:], [(km.SPACE, True), (km.SPACE, False)])
        self.assertEqual(len(typed), 4 + 4 * 2 + 2)


if __name__ == "__main__":
    unittest.main()
