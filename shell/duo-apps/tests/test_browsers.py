"""The browsers' extension (browsers/): its own tests under node, and what its parts must agree on."""

import hashlib
import json
import os
import shutil
import subprocess
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
BROWSERS = os.path.join(os.path.dirname(HERE), "browsers")


def load(*path):
    with open(os.path.join(BROWSERS, *path), encoding="utf-8") as f:
        return f.read()


class BrowsersTest(unittest.TestCase):
    @unittest.skipUnless(shutil.which("node"), "no node")
    def test_what_is_asked_for(self):
        run = subprocess.run(
            ["node", "--test", os.path.join(BROWSERS, "tests", "layout.test.mjs")],
            capture_output=True,
            text=True,
        )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_the_helper_answers_the_installed_extension_only(self):
        # an unpacked extension's id is its path's hash, in the letters a to p
        installed = "/usr/share/chromium/extensions/duo-web"
        self.assertIn("chromium=%s " % installed, load("install-files.sh"))
        digest = hashlib.sha256(installed.encode()).hexdigest()[:32]
        letters = "".join(chr(ord("a") + int(c, 16)) for c in digest)
        chromium = json.loads(load("host", "chromium.json"))
        self.assertEqual(chromium["allowed_origins"], ["chrome-extension://%s/" % letters])
        firefox = json.loads(load("host", "firefox.json"))
        manifest = json.loads(load("extension", "manifest.firefox.json"))
        gecko = manifest["browser_specific_settings"]["gecko"]["id"]
        self.assertEqual(firefox["allowed_extensions"], [gecko])
        self.assertEqual(firefox["name"], chromium["name"])
        self.assertIn('connectNative("%s")' % firefox["name"], load("extension", "background.js"))

    def test_a_firefox_profile_made_before_takes_it_at_its_next_start(self):
        # As Debian sets it, Firefox looks in no folder at its start: a profile from before the
        # extension only noticed it then and used it from the start after (2026-12-13).
        self.assertIn('pref("extensions.startupScanScopes", 8);', load("host", "firefox-prefs.js"))
        files = load("install-files.sh")
        self.assertIn("host/firefox-prefs.js /etc/firefox-esr/duo2-web.js", files)
        self.assertIn("/etc/firefox-esr/duo2-web.js", files.split("exit 0")[0], "--remove")


if __name__ == "__main__":
    unittest.main()
