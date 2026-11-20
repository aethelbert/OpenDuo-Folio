"""Folio's keyboard, the pure part: its keys, where it goes, how its keys are laid out."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import keysmodel as km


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


class Layout(unittest.TestCase):
    def test_the_whole_keyboard_fills_its_width_below_the_bar(self):
        laid = km.lay_out(km.rows(km.LETTERS), 538, 300)
        first = [k for k in laid if k.key.code == 16][0]  # q
        last = [k for k in laid if k.key.code == 25][0]  # p
        self.assertAlmostEqual(first.x, 0, delta=1)
        self.assertAlmostEqual(last.x + last.w, 538, delta=1)
        self.assertGreaterEqual(min(k.y for k in laid), km.BAR_H)
        self.assertAlmostEqual(max(k.y + k.h for k in laid), 300, delta=1)
        self.assertEqual(len(laid), sum(len(r) for r in km.rows(km.LETTERS)))

    def test_the_number_row_when_asked(self):
        rows = km.rows(km.LETTERS, numbers=True)
        self.assertEqual([k.code for k in rows[0]], list(range(2, 12)))  # 1 .. 0
        self.assertEqual([k.code for k in rows[1]], list(range(16, 26)))  # q .. p
        self.assertEqual(len(km.rows(km.LETTERS)), 4)  # without: as before
        # the symbols page has its digits already
        self.assertEqual(km.rows(km.SYMBOLS, numbers=True), km.rows(km.SYMBOLS))

    def test_a_finger_finds_its_key(self):
        laid = km.lay_out(km.rows(km.LETTERS), 538, 300)
        q = [k for k in laid if k.key.code == 16][0]
        self.assertIs(km.key_at(laid, q.x + 3, q.y + 3), q)
        self.assertIsNone(km.key_at(laid, 5, 5))  # the bar


class SplitLayout(unittest.TestCase):
    """The split keyboard as Samsung's on the Galaxy Z Fold (the owner's picture): a keyboard
    for each thumb, the left one against the left edge, the right one against the right edge;
    A-G and H-L in by half a key; Backspace after M, Return after the right space bar."""

    def visible(self, row):
        return [k for k in row if k.kind != "gap"]

    def test_the_letters_as_the_fold_splits_them(self):
        left, right = km.split_rows(km.LETTERS)
        self.assertEqual([k.code for k in left[0]], [16, 17, 18, 19, 20])  # q w e r t
        self.assertEqual([k.code for k in right[0]], [21, 22, 23, 24, 25])  # y u i o p
        self.assertEqual(left[1][0].kind, "gap")  # a .. g in by half a key
        self.assertEqual([k.code for k in self.visible(left[1])], [30, 31, 32, 33, 34])
        self.assertEqual(right[1][0].kind, "gap")
        self.assertEqual([k.code for k in self.visible(right[1])], [35, 36, 37, 38])  # h j k l
        self.assertEqual([k.kind for k in left[2]], ["shift", "char", "char", "char", "char"])
        self.assertEqual([k.code for k in left[2][1:]], [44, 45, 46, 47])  # z x c v
        b_to_m = self.visible(right[2])
        self.assertEqual([k.code for k in b_to_m[:3]], [48, 49, 50])
        self.assertEqual(b_to_m[3].kind, "backspace")
        self.assertEqual([k.kind for k in left[3]], ["page", "char", "space"])  # !#1 , space
        self.assertEqual(left[3][1].code, km.COMMA)
        self.assertEqual([k.kind for k in right[3]], ["space", "char", "enter"])  # space . enter
        self.assertEqual(right[3][1].code, km.DOT)
        every = [k.id for rows in (left, right) for row in rows for k in row]
        self.assertEqual(len(every), len(set(every)))  # a key's id is its own (pressed keys)

    def test_the_number_row_split(self):
        left, right = km.split_rows(km.LETTERS, numbers=True)
        self.assertEqual([k.code for k in left[0]], [2, 3, 4, 5, 6])  # 1 .. 5
        self.assertEqual([k.code for k in right[0]], [7, 8, 9, 10, 11])  # 6 .. 0
        self.assertEqual([k.code for k in left[1]], [16, 17, 18, 19, 20])

    def test_the_symbols_split_too(self):
        left, right = km.split_rows(km.SYMBOLS)
        self.assertEqual([k.code for k in left[0]], [2, 3, 4, 5, 6])  # 1 .. 5
        self.assertEqual([k.code for k in right[0]], [7, 8, 9, 10, 11])  # 6 .. 0
        self.assertIn("backspace", [k.kind for row in right for k in row])
        self.assertEqual(km.split_rows(km.SYMBOLS, numbers=True), (left, right))

    def test_both_halves_against_the_edges_joined_through_the_middle(self):
        left, right = km.split_rows(km.LETTERS)
        laid = km.lay_out_split(left, right, 757, 300, 230)
        self.assertNotIn("gap", [k.key.kind for k in laid])  # a gap is room, not a key
        on_left = [k for k in laid if k.x + k.w <= 230 + 1e-6]
        on_right = [k for k in laid if k.x >= 757 - 230 - 1e-6]
        self.assertEqual(len(on_left) + len(on_right), len(laid))  # nothing in the middle
        q = next(k for k in laid if k.key.code == 16)
        p = next(k for k in laid if k.key.code == 25)
        self.assertAlmostEqual(q.x, 0, delta=1e-6)  # against the left edge
        self.assertAlmostEqual(p.x + p.w, 757, delta=1e-6)  # against the right edge
        a = next(k for k in laid if k.key.code == 30)
        self.assertAlmostEqual(a.x - q.x, q.w / 2, delta=1e-6)  # in by half a key
        units = {round(k.w / k.key.units, 3) for k in laid}
        self.assertEqual(len(units), 1)  # the same key size on both sides
        self.assertGreaterEqual(min(k.y for k in laid), km.BAR_H)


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
        self.assertEqual(
            km.stacked_moves(windows, "DSI-1", "DSI-2", typing=1), [(1, "DSI-2", "DSI-1")]
        )
        self.assertEqual(
            km.stacked_moves(windows, "DSI-1", "DSI-2", typing=2), [(2, "DSI-2", "span")]
        )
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


class Labels(unittest.TestCase):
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
