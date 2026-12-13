"""duo2-boot obsolete: which kernel packages the updater may purge, on a made-up ESP."""

import contextlib
import importlib.machinery
import importlib.util
import io
import os
import sys
import tempfile
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, ".."))


def load(esp):
    loader = importlib.machinery.SourceFileLoader(
        "duo2_boot", os.path.join(HERE, "..", "duo2-boot")
    )
    spec = importlib.util.spec_from_loader(loader.name, loader)
    module = importlib.util.module_from_spec(spec)
    with mock.patch.dict(
        os.environ, {"DUO2_ESP": esp, "DUO2_BOOT_STATE": os.path.join(esp, "state")}
    ):
        loader.exec_module(module)
    return module


OLD, MID, NEW, NEWEST = (
    "7.3.4-duo2-gaaaaaaaaa",
    "7.3.4-duo2-gbbbbbbbbb",
    "7.3.4-duo2-gccccccccc",
    "7.3.4-duo2-gddddddddd",
)


class Obsolete(unittest.TestCase):
    def setUp(self):
        esp = tempfile.TemporaryDirectory()
        self.addCleanup(esp.cleanup)
        self.esp = esp.name
        os.makedirs(os.path.join(self.esp, "loader", "entries"))
        os.makedirs(os.path.join(self.esp, "duo2"))
        self.boot = load(self.esp)
        for n, rel in enumerate((MID, NEW, NEWEST), 1):
            self.write("loader/entries/openduo-%s.conf" % rel, "version 10.%d\n" % n)
        self.boot.save_json(
            self.boot.SEQS, {"openduo-" + r: n for n, r in enumerate((MID, NEW, NEWEST), 1)}
        )

    def write(self, path, data):
        with open(os.path.join(self.esp, path), "wb") as f:
            f.write(data if isinstance(data, bytes) else data.encode())

    def known_good(self, rel, linux="/duo2/Image"):
        self.write("loader/entries/duo2.conf", "title x\nversion 1\nlinux   %s\n" % linux)
        # as in an arm64 Image: the banner somewhere in the binary
        banner = b"Linux version %s (builder@host) (gcc) #1 SMP\n\0" % rel.encode()
        self.write("duo2/Image", b"MZ\0\xff" * 400000 + banner + b"\0\xfe" * 1000)

    def obsolete(self):
        pkg = self.boot.KERNEL_PKG
        out = io.StringIO()
        with (
            mock.patch.object(
                self.boot,
                "installed_kernel_packages",
                lambda: [pkg + r for r in (OLD, MID, NEW, NEWEST)],
            ),
            mock.patch.object(self.boot, "wanted_kernel", lambda: None),
            mock.patch.object(self.boot, "running_id", lambda: "openduo-" + NEWEST),
            contextlib.redirect_stdout(out),
        ):
            self.boot.cmd_obsolete([])
        return [line[len(pkg) :] for line in out.getvalue().split()]

    def test_the_older_ones_go(self):
        self.assertEqual(self.obsolete(), [OLD, MID])

    def test_never_the_one_duo2_conf_boots(self):
        # its modules are the package's: without them the last way back has no WiFi and no touch
        self.known_good(OLD)
        self.assertEqual(self.obsolete(), [MID])

    def test_an_image_that_says_nothing_keeps_them_all(self):
        # not known which one the last way back needs: better one package too many
        self.known_good(OLD)
        self.write("duo2/Image", b"\0" * 1000)
        self.assertEqual(self.obsolete(), [])
        os.remove(os.path.join(self.esp, "duo2/Image"))
        self.assertEqual(self.obsolete(), [])

    def test_the_banner_across_two_reads(self):
        self.known_good(OLD)
        path = os.path.join(self.esp, "duo2/Image")
        banner = b"Linux version %s (b" % OLD.encode()
        for before in range((1 << 20) - len(banner) - 1, (1 << 20) + 2):
            with open(path, "wb") as f:
                f.write(b"\0" * before + banner)
            self.assertEqual(self.boot.image_release(path), OLD, before)


if __name__ == "__main__":
    unittest.main()
