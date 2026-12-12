"""duo2-android-task's `fit`: a task Android placed on the shared display
beyond its own window is moved inside it (compositor/duo-wc/README.md
"Android apps", one display). The helper is root's and goes through
`waydroid shell`, so the bounds arithmetic (its fit_bounds function) is run
on its own here (python3 -m unittest discover -s tests, in android/)."""

import os
import re
import subprocess
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
HELPER = os.path.join(os.path.dirname(HERE), "duo2-android-task")


def fit_bounds(*args):
    with open(HELPER) as f:
        text = f.read()
    body = re.search(r"^fit_bounds\(\) \{\n.*?^\}\n", text, re.S | re.M).group(0)
    out = subprocess.run(
        ["sh", "-c", body + 'fit_bounds "$@"', "sh"] + [str(a) for a in args],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return tuple(int(v) for v in out.split())


class FitBounds(unittest.TestCase):
    def test_inside_stays(self):
        # A medium window on one panel's display (1345 x 1772 px).
        self.assertEqual(fit_bounds(157, 189, 1187, 1534, 1345, 1772), (157, 189, 1187, 1534))

    def test_placed_on_the_span_display_comes_inside_its_panel(self):
        # Centred by Android on the two panels' display (2755 px wide): it
        # keeps its size and comes to the panel's right edge.
        self.assertEqual(fit_bounds(862, 189, 1892, 1534, 1345, 1772), (315, 189, 1345, 1534))

    def test_bigger_than_the_panel_is_shrunk(self):
        self.assertEqual(fit_bounds(0, 0, 2755, 2000, 1345, 1772), (0, 0, 1345, 1772))
        self.assertEqual(fit_bounds(-50, -20, 400, 300, 1345, 1772), (0, 0, 450, 320))

    def test_lower_on_the_taller_display(self):
        # Placed on a full-screen panel's display (2000 px high).
        self.assertEqual(fit_bounds(157, 900, 1187, 1990, 1345, 1772), (157, 682, 1187, 1772))


def helper_function(name, stdin="", *args):
    """Run one of the helper's shell functions on its own (it is root's and goes through
    `waydroid shell`, so the whole script cannot run here)."""
    with open(HELPER) as f:
        text = f.read()
    body = re.search(r"^%s\(\) \{\n.*?^\}\n" % name, text, re.S | re.M).group(0)
    return subprocess.run(
        ["sh", "-c", body + '%s "$@"' % name, "sh"] + [str(a) for a in args],
        input=stdin,
        capture_output=True,
        text=True,
    )


class Calendar(unittest.TestCase):
    """`events FROM TO`: the next events from Android's calendar (Outlook's synced ones), for
    Folio's Today (the owner, 2026-12-12)."""

    def rows(self, text):
        return helper_function("calendar_rows", text).stdout.splitlines()

    def test_rows_become_tab_separated_lines(self):
        out = self.rows(
            "Row: 0 begin=1765540800000, end=1765544400000, allDay=0, title=Design review\n"
            "Row: 1 begin=1765584000000, end=1765670400000, allDay=1, title=Holiday\n"
        )
        self.assertEqual(
            out,
            [
                "1765540800000\t1765544400000\t0\tDesign review",
                "1765584000000\t1765670400000\t1\tHoliday",
            ],
        )

    def test_a_title_keeps_its_commas_and_cannot_fake_the_fields(self):
        out = self.rows(
            "Row: 0 begin=1, end=2, allDay=0, title=Lunch, then begin=9, end=9, allDay=1\n"
        )
        self.assertEqual(out, ["1\t2\t0\tLunch, then begin=9, end=9, allDay=1"])

    def test_a_title_over_lines_or_with_tabs_is_one_line(self):
        out = self.rows(
            "Row: 0 begin=1, end=2, allDay=0, title=One\nTwo\tthree\nRow: 1 begin=3, end=4, allDay=0, title=x\n"
        )
        self.assertEqual(out, ["1\t2\t0\tOne Two three", "3\t4\t0\tx"])

    def test_nothing_or_nonsense_gives_nothing(self):
        self.assertEqual(self.rows("No result found.\n"), [])
        self.assertEqual(self.rows("Row: 0 begin=x, end=2, allDay=0, title=t\n"), [])
        self.assertEqual(self.rows("Error while accessing provider:com.android.calendar\n"), [])
        # a missing title (NULL) is empty; a long one is cut; at most 50 rows
        self.assertEqual(self.rows("Row: 0 begin=1, end=2, allDay=0, title=NULL\n"), ["1\t2\t0\t"])
        long_title = self.rows("Row: 0 begin=1, end=2, allDay=0, title=" + "a" * 500 + "\n")[0]
        self.assertEqual(len(long_title.split("\t")[3]), 200)
        many = "".join("Row: %d begin=1, end=2, allDay=0, title=t\n" % i for i in range(80))
        self.assertEqual(len(self.rows(many)), 50)

    def test_only_a_short_span_of_epoch_milliseconds(self):
        ok = lambda a, b: helper_function("check_span", "", a, b).returncode == 0  # noqa: E731
        self.assertTrue(ok(1765540800000, 1765540800000 + 2 * 86400000))
        self.assertFalse(ok(1765540800000, 1765540800000 + 9 * 86400000))  # over 8 days
        self.assertFalse(ok(1765540800000, 1765540800000))  # empty
        self.assertFalse(ok(1765544400000, 1765540800000))  # backwards
        for bad in ("", "-1", "12a", "1/2", "17655408000000000", "1765540800000;id"):
            self.assertFalse(ok(bad, 1765540800000), bad)
            self.assertFalse(ok(1765540800000, bad), bad)


if __name__ == "__main__":
    unittest.main()
