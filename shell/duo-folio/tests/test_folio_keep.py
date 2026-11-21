"""folio-keep (shell/duo-folio/folio-keep): Folio's development build kept through OpenDuo's
automatic night updates. Run here in a temporary root, with dpkg-query, systemctl and logger
stand-ins on the PATH."""

import os
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(os.path.dirname(HERE), "folio-keep")


class FolioKeep(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        self.bin = os.path.join(self.root, "fakebin")
        os.makedirs(self.bin)
        self.versions = os.path.join(self.root, "versions")
        self.log = os.path.join(self.root, "calls")
        self.fake(
            "dpkg-query",
            # dpkg-query -W -f=${Version} PACKAGE: the version from the versions file
            'pkg=$(eval echo "\\${$#}"); grep "^$pkg " "%s" | cut -d" " -f2' % self.versions,
        )
        self.fake("systemctl", 'echo "systemctl $*" >> "%s"' % self.log)
        self.fake("logger", 'echo "logger $*" >> "%s"' % self.log)
        self.set_versions("1")
        for path, text in (
            ("usr/local/lib/duo-shell/duo-shell", "folio shell"),
            ("usr/local/lib/duo-settings/duo-settings", "folio settings"),
            ("usr/local/lib/duo-wc/session", "folio session"),
            ("usr/local/bin/duo-wc", "folio duo-wc"),
            ("usr/local/bin/duoctl", "folio duoctl"),
        ):
            self.put(path, text)

    def tearDown(self):
        self.tmp.cleanup()

    def fake(self, name, body):
        path = os.path.join(self.bin, name)
        with open(path, "w") as f:
            f.write("#!/bin/sh\n" + body + "\n")
        os.chmod(path, 0o755)

    def put(self, rel, text):
        path = os.path.join(self.root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)

    def read(self, rel):
        with open(os.path.join(self.root, rel)) as f:
            return f.read()

    def set_versions(self, v):
        with open(self.versions, "w") as f:
            for pkg in ("openduo-duo-wc", "openduo-duo-shell", "openduo-duo-settings"):
                f.write("%s %s\n" % (pkg, v))

    def run_keep(self, *args):
        env = dict(os.environ, FOLIO_KEEP_ROOT=self.root, PATH=self.bin + ":" + os.environ["PATH"])
        return subprocess.run(["sh", SCRIPT, *args], env=env, capture_output=True, text=True)

    def calls(self):
        try:
            with open(self.log) as f:
                return f.read()
        except OSError:
            return ""

    def test_an_update_is_undone_and_the_session_restarted(self):
        self.assertEqual(self.run_keep("save").returncode, 0)
        # the night update installs the official packages over it
        self.set_versions("2")
        self.put("usr/local/lib/duo-shell/duo-shell", "official shell")
        self.put("usr/local/bin/duo-wc", "official duo-wc")
        r = self.run_keep("restore")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(self.read("usr/local/lib/duo-shell/duo-shell"), "folio shell")
        self.assertEqual(self.read("usr/local/bin/duo-wc"), "folio duo-wc")
        self.assertIn("systemctl restart duo-wc.service", self.calls())
        # the next night, nothing new: nothing happens
        os.remove(self.log)
        self.assertEqual(self.run_keep("restore").returncode, 0)
        self.assertEqual(self.calls(), "")

    def test_no_update_leaves_a_newer_dev_install_alone(self):
        self.run_keep("save")
        # a development install since the snapshot (not saved), and no package changed
        self.put("usr/local/bin/duo-wc", "newer folio duo-wc")
        self.assertEqual(self.run_keep("restore").returncode, 0)
        self.assertEqual(self.read("usr/local/bin/duo-wc"), "newer folio duo-wc")
        self.assertEqual(self.calls(), "")

    def test_without_a_snapshot_nothing_happens(self):
        self.set_versions("2")
        self.assertEqual(self.run_keep("restore").returncode, 0)
        self.assertEqual(self.calls(), "")

    def test_usage(self):
        self.assertNotEqual(self.run_keep("bogus").returncode, 0)


if __name__ == "__main__":
    unittest.main()
