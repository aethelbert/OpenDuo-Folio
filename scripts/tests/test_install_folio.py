"""scripts/install-folio.sh, the one script for people who are not technical,
against the pretend phone (tests/fakephone.py). The whole way needs the WOA
Project's files on this machine (test_install_openduo.py)."""

import json
import os
import shutil
import subprocess
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import test_install_openduo as base  # noqa: E402

SCRIPTS = os.path.dirname(HERE)
SCRIPT = os.path.join(SCRIPTS, "install-folio.sh")
ZIP = "Folio-for-Surface-Duo-2.zip"
LAST = "surface/duo2/duo2:12/2023.501.541/202305010541:user/release-keys"


class Folio(base.PhoneCase):
    def setUp(self):
        super().setUp()
        self.state["unlocked"] = "no"
        self.state["android"] = {
            "ro.product.model": "Surface Duo 2",
            "ro.build.fingerprint": LAST,
            "sys.oem_unlock_allowed": "1",
            "sys.boot_completed": "1",
            "battery": 88,
        }
        self.write_state()
        photos = os.path.join(self.phone, "sdcard", "DCIM", "Camera")
        os.makedirs(photos)
        os.makedirs(os.path.join(self.phone, "sdcard", "My letters"))
        with open(os.path.join(self.phone, "sdcard", "My letters", "one.txt"), "w") as f:
            f.write("dear")
        os.makedirs(os.path.join(self.phone, "sdcard", "Android", "data"))
        with open(os.path.join(photos, "a photo.jpg"), "wb") as f:
            f.write(b"jpeg" * 1000)
        # what scripts/build-release.sh puts up, small
        for what in (self.rootfs, self.esp):
            subprocess.run(["xz", "-k", what], check=True)
        for s in ("install-openduo.sh", "udev-rules.sh", "backup-userdata.sh", "install-folio.sh"):
            shutil.copy(os.path.join(SCRIPTS, s), self.images)
        names = sorted(os.listdir(self.images))
        with open(os.path.join(self.images, "SHA256SUMS"), "w") as f:
            for n in names:
                if n != "SHA256SUMS":
                    f.write("%s  %s\n" % (base.sha(os.path.join(self.images, n)), n))
        self.zip = os.path.join(self.t, ZIP)
        with zipfile.ZipFile(self.zip, "w") as z:
            for n in names:
                if not n.endswith(".img"):
                    z.write(os.path.join(self.images, n), "folio/" + n)
        self.page = os.path.join(self.t, "releases.json")
        self.publish("sha256:" + base.sha(self.zip))
        self.dir = os.path.join(self.t, "Folio")
        self.rules = os.path.join(self.t, "51-surface-duo.rules")
        open(self.rules, "w").close()

    def publish(self, digest):
        asset = {
            "name": ZIP,
            "size": os.path.getsize(self.zip),
            "digest": digest,
            "browser_download_url": "file://" + self.zip,
        }
        notes = {"tag_name": "notes", "assets": []}
        with open(self.page, "w") as f:
            json.dump([notes, {"tag_name": "preview", "assets": [asset]}], f)

    def change(self, **kw):
        self.state.update(kw)
        self.write_state()

    def folio(self, *args, say="", more=None, script=SCRIPT):
        env = dict(
            os.environ,
            FAKEPHONE=self.phone,
            PATH=self.bin + ":" + os.environ["PATH"],
            XDG_CACHE_HOME=os.path.join(self.t, "cache"),
            FOLIO_RELEASES="file://" + self.page,
            FOLIO_POLL="0.05",
            FOLIO_WAIT="200",
            FOLIO_NEED_GB="0",
            OPENDUO_UDEV_RULES=self.rules,
        )
        env.update(more or {})
        cmd = ["bash", script, "--folder", self.dir, *args]
        r = subprocess.run(
            cmd, env=env, input=say, capture_output=True, text=True, timeout=300, cwd=self.t
        )
        self.assertNotIn(base.SERIAL, r.stdout + r.stderr)
        self.assert_never_other()
        return r

    def woa_files(self):  # in the installer's own place for them
        files = base.woa_dir()
        if not files:
            self.skipTest("the WOA Project's files are not on this machine (OPENDUO_TEST_WOA)")
        if isinstance(files, str):
            files = {n: os.path.join(files, n) for n in os.listdir(files)}
        d = os.path.join(self.t, "cache", "openduo", "woa")
        os.makedirs(d)
        for name, path in files.items():
            os.symlink(path, os.path.join(d, name))

    def untouched(self):
        for line in self.log():
            for word in ("reboot", "flashing", " boot ", "exec-in", "push"):
                self.assertNotIn(word, line)

    # --- only looking ------------------------------------------------------------

    def test_check_when_all_is_ready(self):
        r = self.folio("--check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("Ready", r.stdout)
        self.untouched()
        self.assertFalse(os.path.exists(self.dir))

    def test_check_names_everything_that_is_missing(self):
        self.state["android"].update(
            {
                "battery": 41,
                "sys.oem_unlock_allowed": "0",
                "ro.build.fingerprint": "surface/duo2/duo2:12/2022.715.114/2:user/release-keys",
            }
        )
        self.write_state()
        r = self.folio("--check")
        self.assertEqual(r.returncode, 1)
        for text in ("41 %", "OEM unlocking", "2022.715.114"):
            self.assertIn(text, r.stdout)
        self.untouched()

    def test_check_without_a_phone(self):
        self.change(mode="off")
        r = self.folio("--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("USB debugging", r.stdout)

    # --- the whole way --------------------------------------------------------------

    def test_the_whole_way(self):
        self.woa_files()
        self.change(unauthorized=3)
        r = self.folio(say="y\ny\nERASE\nyes\n")
        self.assertEqual(r.returncode, 0, r.stdout[-3000:] + r.stderr)
        st = self.read_state()
        parts = {p["name"]: p["num"] for p in st["sda"]}
        for name, image in (("esp", self.esp), ("linux", self.rootfs)):
            on_phone = os.path.join(self.phone, "blk", "sda%d" % parts[name])
            self.assertEqual(base.sha(on_phone), base.sha(image))
        with open(os.path.join(self.dir, "my-files/sdcard/DCIM/Camera/a photo.jpg"), "rb") as f:
            self.assertEqual(f.read(), b"jpeg" * 1000)
        self.assertTrue(os.path.exists(os.path.join(self.dir, "phone-backup/modemst1.img")))
        log = self.log()
        at = [
            next(i for i, line in enumerate(log) if want in line)
            for want in (" pull -a ", "%s reboot" % base.SERIAL, "reboot bootloader")
        ]
        at.append(next(i for i, line in enumerate(log) if "flashing unlock" in line))
        self.assertEqual(at, sorted(at))
        self.assertIn("Allow", r.stdout)
        self.assertNotIn("still locked", r.stdout)
        # it waited for the restart to be over
        restart = log.index("adb -s %s reboot" % base.SERIAL)
        done = next(i for i, line in enumerate(log) if i > restart and "boot_completed" in line)
        self.assertGreaterEqual(sum("adb devices" in x for x in log[restart:done]), 6)
        self.assertIn("only Volume Down", r.stdout)

    def test_an_unlocked_phone_goes_straight_to_the_install(self):
        self.woa_files()
        self.change(mode="fastboot", unlocked="yes")
        r = self.folio(say="y\nyes\n")
        self.assertEqual(r.returncode, 0, r.stdout[-3000:] + r.stderr)
        self.assertFalse([line for line in self.log() if "flashing" in line])

    def test_no_chosen_on_the_phone_is_asked_again(self):
        self.woa_files()
        self.change(refuses=1)
        r = self.folio(say="y\nn\ny\nERASE\nERASE\nno\n")
        self.assertEqual(sum("flashing unlock" in line for line in self.log()), 2)
        self.assertEqual(r.stdout.count("still locked"), 1)

    def test_a_locked_phone_in_fastboot_goes_to_android_first(self):
        self.change(mode="fastboot")
        r = self.folio(say="y\n")
        self.assertIn("can copy your photos", r.stdout)
        self.assertFalse([x for x in self.log() if "flashing" in x])

    def test_stopped_while_unlocking_it_tells_of_the_buttons(self):
        self.change(asks_for=10000)
        r = self.folio(say="y\nn\ny\nERASE\n", more={"FOLIO_WAIT": "10"})
        self.assertIn("no choice was made", r.stderr)
        st = self.read_state()
        st.update(mode="off", comes_back=0, asks=0)
        self.change(**st)
        r = self.folio(say="y\n", more={"FOLIO_WAIT": "1"})
        self.assertIn("only Volume Down", r.stdout)
        self.assertNotIn("Build number", r.stdout)

    # --- it stops --------------------------------------------------------------------

    def test_nothing_is_erased_without_the_word(self):
        for answer in ("erase it\n", "yes\n", "\n", ""):
            r = self.folio(say="y\ny\n" + answer)
            self.assertNotEqual(r.returncode, 0)
            self.assertFalse([x for x in self.log() if "flashing" in x or "bootloader" in x])
            self.assertEqual(self.read_state()["mode"], "android")

    def test_no_at_the_start(self):
        r = self.folio(say="n\n")
        self.assertNotEqual(r.returncode, 0)
        self.assertEqual(self.log(), [])
        self.assertFalse(os.path.exists(self.dir))

    def test_files_that_did_not_copy_stop_it(self):
        for folder in ("DCIM", "My letters"):
            with self.subTest(folder):
                shutil.rmtree(self.dir, ignore_errors=True)
                self.state["android"]["pull_fails"] = folder
                self.write_state()
                r = self.folio(say="y\ny\nn\nERASE\n")
                self.assertNotEqual(r.returncode, 0)
                self.assertIn("not everything was copied", r.stdout + r.stderr)
                self.assertFalse([x for x in self.log() if "flashing" in x or "bootloader" in x])

    def test_the_copy_is_private_and_nothing_beside_the_download_is_run(self):
        os.makedirs(self.dir)
        with open(os.path.join(self.dir, "local.env"), "w") as f:
            f.write("touch %s/ran\n" % self.t)
        r = self.folio(say="y\ny\n\n")
        self.assertIn("everything is copied", r.stdout, r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.t, "ran")))
        self.assertEqual(os.stat(os.path.join(self.dir, "my-files")).st_mode & 0o777, 0o700)

    def test_a_low_battery_stops_it(self):
        self.state["android"]["battery"] = 59
        self.write_state()
        r = self.folio(say="y\ny\nERASE\n")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("59 %", r.stdout + r.stderr)
        self.untouched()

    def test_the_first_duo_is_refused(self):
        self.change(says=" usb:1-2 product:duo model:Surface_Duo device:duo transport_id:7")
        r = self.folio(say="y\ny\nERASE\n")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("first Surface Duo", r.stdout + r.stderr)
        self.untouched()

    def test_no_permission_says_replug(self):
        self.change(noperm=["android"])
        r = self.folio(say="y\n", more={"FOLIO_WAIT": "5"})
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("plug it in again", r.stdout)

    # --- the download -------------------------------------------------------------------

    def test_no_download_yet(self):
        with open(self.page, "w") as f:
            f.write("[]")
        r = self.folio(say="y\n")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("no ready-made download", r.stdout + r.stderr)
        self.untouched()

    def test_a_damaged_download_is_thrown_away(self):
        self.publish("sha256:" + "0" * 64)
        r = self.folio(say="y\n")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("damaged", r.stdout + r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.dir, "folio")))
        self.untouched()

    def test_the_second_run_does_not_download_again(self):
        self.folio(say="y\n", more={"FOLIO_WAIT": "1"})
        os.rename(self.zip, self.zip + ".gone")
        r = self.folio(say="y\nn\ny\n\n")
        self.assertIn("already here", r.stdout)
        self.assertIn("ERASE", r.stdout)

    def test_from_the_unpacked_download(self):
        shutil.rmtree(os.path.join(self.t, "cache"), ignore_errors=True)
        os.remove(self.page)
        r = self.folio(say="y\nn\ny\n\n", script=os.path.join(self.images, "install-folio.sh"))
        self.assertIn("ERASE", r.stdout, r.stderr)

    # --- the computer --------------------------------------------------------------------

    def test_missing_tools_are_installed_after_a_yes(self):
        few = os.path.join(self.t, "few")
        os.makedirs(few)
        for d in ("/usr/bin", "/bin"):
            for n in os.listdir(d):
                if n in ("adb", "fastboot", "curl", "sudo", "apt-get", "dnf", "pacman", "zypper"):
                    continue
                if not os.path.lexists(os.path.join(few, n)):
                    os.symlink(os.path.join(d, n), os.path.join(few, n))
        with open(os.path.join(few, "apt-get"), "w") as f:
            f.write("#!/bin/sh\nexit 1\n")
        with open(os.path.join(few, "sudo"), "w") as f:
            f.write(
                '#!/bin/sh\necho "$*" >>%s/sudo.log\nln -s %s/adb %s/fastboot /usr/bin/curl %s/\n'
                % (self.t, self.bin, self.bin, few)
            )
        for n in ("apt-get", "sudo"):
            os.chmod(os.path.join(few, n), 0o755)
        r = self.folio("--check", more={"PATH": few})
        self.assertEqual(r.returncode, 1)
        self.assertIn("adb", r.stdout)
        self.assertIn("not looked for", r.stdout)
        self.assertFalse(os.path.exists(os.path.join(self.t, "sudo.log")))
        r = self.folio(say="y\ny\nn\ny\n\n", more={"PATH": few})
        with open(os.path.join(self.t, "sudo.log")) as f:
            self.assertIn("adb fastboot", f.read())
        self.assertIn("ERASE", r.stdout, r.stderr)

    def test_piped_into_bash_it_asks_to_be_downloaded(self):
        with open(SCRIPT) as f:
            r = subprocess.run(["bash"], stdin=f, capture_output=True, text=True, timeout=60)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("bash install-folio.sh", r.stderr)


if __name__ == "__main__":
    import unittest

    unittest.main()
