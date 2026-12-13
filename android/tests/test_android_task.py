"""duo2-android-task's `fit`: a task Android placed on the shared display
beyond its own window is moved inside it (compositor/duo-wc/README.md
"Android apps", one display). The helper is root's and goes through
`waydroid shell`, so the bounds arithmetic (its fit_bounds function) is run
on its own here (python3 -m unittest discover -s tests, in android/)."""

import os
import re
import subprocess
import tempfile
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


class CalendarGrant(unittest.TestCase):
    """Root reads the calendar past Android's own permission, and every app may start this
    helper with sudo: only who holds the shell's grant for exactly these words gets events."""

    FROM, TO = "1765670400000", "1765843200000"

    def events(self, token):
        """The whole helper with stand-ins for what it calls: (exit status, what it printed)."""
        with tempfile.TemporaryDirectory() as tmp:
            stubs = {
                "id": "echo 0",
                "lxc-info": "echo RUNNING",
                "waydroid": 'case "$*" in *getprop*) echo 1 ;; *) echo "Row: 0 begin=1, end=2,'
                ' allDay=0, title=Dentist" ;; esac',
                # duoctl redeem ACTION, the token on standard input
                "duoctl": 'read -r t; [ "$1 $2" = "redeem events %s %s" ] && [ "$t" = right ]'
                % (self.FROM, self.TO),
            }
            for name, body in stubs.items():
                path = os.path.join(tmp, name)
                with open(path, "w") as f:
                    f.write("#!/bin/sh\n%s\n" % body)
                os.chmod(path, 0o755)
            with open(HELPER) as f:
                text = f.read()
            text = text.replace("PATH=/usr/sbin:", "PATH=%s:/usr/sbin:" % tmp)
            text = text.replace("/usr/local/bin/duoctl", os.path.join(tmp, "duoctl"))
            done = subprocess.run(
                ["sh", "-c", text, "sh", "events", self.FROM, self.TO],
                input=token,
                capture_output=True,
                text=True,
            )
            return done.returncode, done.stdout

    def test_the_shell_s_grant_reads_the_events(self):
        self.assertEqual(self.events("right\n"), (0, "1\t2\t0\tDentist\n"))

    def test_without_it_nothing_is_read(self):
        for token in ("", "\n", "wrong\n"):
            self.assertEqual(self.events(token), (6, ""), repr(token))


class Keyboard(unittest.TestCase):
    """`keyboard HEIGHT`: Android's stock keyboard as high as Folio's, which stands in for it in
    Android apps (the owner, 2026-12-13: "Is there no way to make this seamless?"). What the
    helper runs inside Android, run here with stand-ins for Android's `settings` and `cmd`."""

    STANDINS = r"""
settings() {
    case "$1 $2 $3" in
    "get secure default_input_method") echo "$IME" ;;
    "get secure show_ime_with_hard_keyboard") echo "$SHOW" ;;
    *) echo "settings $*" >&2 ;;
    esac
}
cmd() {
    case "$2" in
    lookup) echo "$HEIGHT" ;;
    *)
        echo "cmd $*" >&2
        case "$REFUSES $*" in
        "no "*config_default_keyboard_height*) for v; do :; done; HEIGHT=$((v / 256)).0px ;;
        esac
        ;;
    esac
}
"""

    LATIN = "com.android.inputmethod.latin/.LatinIME"

    def inside(self, height, ime=LATIN, show="1", now="500.0px", refuses="no"):
        script = helper_function("keyboard_script", "", height).stdout
        out = subprocess.run(
            ["sh", "-euc", self.STANDINS + script],
            env=dict(os.environ, IME=ime, SHOW=show, HEIGHT=now, REFUSES=refuses),
            capture_output=True,
            text=True,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        return out.stdout.strip(), out.stderr.splitlines()

    def test_sized_to_folio_s(self):
        said, did = self.inside(792)
        self.assertEqual(said, "folio")
        # its strip above the keys is 1 px: the keys get the rest (791 << 8)
        self.assertTrue(
            any("config_default_keyboard_height 0x05 0x00031700" in d for d in did), did
        )
        self.assertTrue(
            any("config_suggestions_strip_height 0x05 0x00000100" in d for d in did), did
        )
        # Android refuses other characters in an overlay's name
        for name in re.findall(r"--name (\S+)", "\n".join(did)):
            self.assertRegex(name, r"^[A-Za-z][A-Za-z0-9_.]*$")
        # never off in between: the app would jump under the typing
        self.assertFalse(any("disable" in d for d in did), did)
        self.assertEqual(did[-1], "cmd overlay enable com.android.shell:FolioKeyboardHeight")

    def test_nothing_to_do_when_it_has_the_height(self):
        self.assertEqual(self.inside(792, now="791.0px"), ("folio", []))

    def test_no_room_shows_nothing_of_it(self):
        # Android's own rule with a plugged keyboard: its window comes, empty.
        said, did = self.inside(0)
        self.assertEqual(said, "folio")
        self.assertEqual(did[0], "settings put secure show_ime_with_hard_keyboard 0")
        # Android's keyboard looks at that setting when its resources change: a height
        # other than the one it has (500), whatever it is
        self.assertTrue(
            any("config_default_keyboard_height 0x05 0x0001f500" in d for d in did), did
        )
        self.assertEqual(self.inside(0, show="0"), ("folio", []))

    def test_room_again_after_none(self):
        _, did = self.inside(792, show="0", now="791.0px")
        self.assertEqual(did[0], "settings put secure show_ime_with_hard_keyboard 1")
        # the height is the one it has: off and on is the change
        self.assertEqual(
            [d.split()[2] for d in did if d.endswith("com.android.shell:FolioKeyboardHeight")],
            ["disable", "enable"],
        )

    def test_another_keyboard_chosen_in_android_is_left_alone(self):
        gboard = "com.google.android.inputmethod.latin/com.android.inputmethod.latin.LatinIME"
        self.assertEqual(self.inside(792, ime=gboard), ("other", []))
        # ... and shows: "nothing with a plugged keyboard" was for Folio's
        self.assertEqual(
            self.inside(792, ime=gboard, show="0"),
            ("other", ["settings put secure show_ime_with_hard_keyboard 1"]),
        )

    def test_a_height_android_did_not_take_is_said(self):
        # else duo-wc would hide a keyboard of another height
        self.assertEqual(self.inside(792, refuses="yes")[0], "refused")
        self.assertEqual(self.inside(0, refuses="yes")[0], "refused")

    def test_the_height_is_checked(self):
        for good in ("0", "120", "792", "4000"):
            self.assertEqual(helper_function("check_height", "", good).returncode, 0, good)
        # below 120 Android's keyboard crashes
        for bad in ("", "-1", "1", "119", "4001", "07", "x", "792;id", "7 9"):
            self.assertNotEqual(helper_function("check_height", "", bad).returncode, 0, bad)


if __name__ == "__main__":
    unittest.main()
