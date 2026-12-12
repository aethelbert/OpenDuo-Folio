"""duo2-android-mailto: a mail link (mailto:) from a Linux app opens a new message in Outlook
for Android. Run with a fake `waydroid` first on PATH that logs what it is asked (python3 -m unittest discover
-s tests, in android/)."""

import os
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
HANDLER = os.path.join(os.path.dirname(HERE), "duo2-android-mailto")
DESKTOP = os.path.join(os.path.dirname(HERE), "duo2-android-mailto.desktop")

# The fake: `status` says RUNNING once the session file is there; `app launch` makes it (as
# D-Bus activation of the session would); `prop get sys.boot_completed` says 1 when running.
FAKE = """#!/bin/sh
echo "$*" >>"$FAKE_LOG"
case "$1 $2" in
"status "*) [ -e "$FAKE_SESSION" ] && printf 'Session:\\tRUNNING\\n' || printf 'Session:\\tSTOPPED\\n' ;;
"app launch") touch "$FAKE_SESSION" ;;
"prop get") [ -e "$FAKE_SESSION" ] && echo 1 ;;
esac
exit 0
"""


class Mailto(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        bin_dir = os.path.join(self.dir.name, "bin")
        os.mkdir(bin_dir)
        fake = os.path.join(bin_dir, "waydroid")
        with open(fake, "w") as f:
            f.write(FAKE)
        os.chmod(fake, 0o755)
        self.log = os.path.join(self.dir.name, "log")
        self.session = os.path.join(self.dir.name, "session")
        self.env = dict(
            os.environ,
            PATH=bin_dir + os.pathsep + os.environ["PATH"],
            FAKE_LOG=self.log,
            FAKE_SESSION=self.session,
            DUO2_MAILTO_WAIT="5",
        )

    def run_handler(self, *args):
        return subprocess.run(
            ["sh", HANDLER, *args], env=self.env, capture_output=True, text=True, timeout=20
        )

    def calls(self):
        try:
            with open(self.log) as f:
                return f.read().splitlines()
        except OSError:
            return []

    def test_a_mail_link_opens_a_new_message_in_android(self):
        open(self.session, "w").close()
        link = "mailto:sam@example.org?subject=Design%20review"
        r = self.run_handler(link)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("app intent android.intent.action.SENDTO " + link, self.calls())
        self.assertNotIn("app launch com.microsoft.office.outlook", self.calls())

    def test_android_not_running_starts_with_outlook_first(self):
        r = self.run_handler("MAILTO:sam@example.org")
        self.assertEqual(r.returncode, 0, r.stderr)
        calls = self.calls()
        self.assertIn("app launch com.microsoft.office.outlook", calls)
        intent = calls.index("app intent android.intent.action.SENDTO MAILTO:sam@example.org")
        self.assertGreater(intent, calls.index("app launch com.microsoft.office.outlook"))

    def test_anything_but_a_one_line_mail_link_is_refused(self):
        for bad in ("", "https://example.org", "mailto:a@b\nam start x", "mailto:a\tb", "x" * 9000):
            r = self.run_handler(bad)
            self.assertEqual(r.returncode, 2, bad[:20])
        self.assertEqual(self.calls(), [])
        r = self.run_handler("mailto:" + "a" * 9000)
        self.assertEqual(r.returncode, 2)

    def test_its_desktop_entry_takes_mail_links_without_an_icon_of_its_own(self):
        with open(DESKTOP) as f:
            text = f.read()
        self.assertIn("MimeType=x-scheme-handler/mailto;", text)
        self.assertIn("Exec=duo2-android-mailto %u", text)
        self.assertIn("NoDisplay=true", text)


if __name__ == "__main__":
    unittest.main()
