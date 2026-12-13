"""The pen as duo-wc tells it (duofolio/pentool.py), and that both draw it alike."""

import pathlib
import re
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from duofolio import tokens  # noqa: E402
from duofolio.pentool import PenTool, follow, from_message  # noqa: E402
from duofolio.strokes import KINDS, MAX_WIDTH  # noqa: E402

RUST = ROOT.parents[1] / "compositor" / "duo-wc" / "src" / "pentool.rs"
GREEN = {
    "event": "pen_tool",
    "tool": "draw",
    "kind": "marker",
    "ink": "green",
    "colour": "#2E8B3D",
    "width": 1,
    "line": 0.02,
}


class MessageTests(unittest.TestCase):
    def test_a_pen_is_read(self):
        self.assertEqual(from_message(GREEN), PenTool("pen", "marker", "#2E8B3D", 0.02))
        self.assertEqual(from_message({**GREEN, "tool": "lasso"}).tool, "lasso")

    def test_what_is_not_a_pen_is_none(self):
        for bad in (
            None,
            [],
            {},
            {**GREEN, "tool": "brush"},
            {**GREEN, "kind": "crayon"},
            {**GREEN, "kind": ["pen"]},
            {**GREEN, "colour": "green"},
            {**GREEN, "line": "broad"},
            {**GREEN, "line": True},
        ):
            self.assertIsNone(from_message(bad), bad)

    def test_a_line_is_one_a_page_takes(self):
        self.assertEqual(from_message({**GREEN, "line": 3}).width, MAX_WIDTH)

    def test_follow(self):
        pens, undone = [], []

        def got(message):
            return follow(message, "duo-folio-home", pens.append, lambda: undone.append(1))

        self.assertTrue(got(GREEN))
        self.assertEqual(pens[-1].kind, "marker")
        # the subscribe reply brings it too, and is not only its own
        self.assertFalse(got({"ok": {"subscribed": True, "pen_tool": {**GREEN, "kind": "pencil"}}}))
        self.assertEqual(pens[-1].kind, "pencil")
        self.assertFalse(got({"ok": {"subscribed": True}}))  # an older duo-wc
        self.assertTrue(got({"event": "pen_undo", "app": "duo-folio-home", "output": "DSI-1"}))
        self.assertTrue(got({"event": "pen_undo", "app": "org.duo2os.Journal"}))
        self.assertEqual(undone, [1], "another app's undo is not ours")
        self.assertFalse(got({"event": "state"}))


class SameAsDuoWc(unittest.TestCase):
    """A page looks the same whoever draws its ink, and the pens' colours are the theme's."""

    def setUp(self):
        self.rust = RUST.read_text(encoding="utf-8")

    def arms(self, fn):
        body = self.rust.split("pub fn %s(" % fn)[1].split("\n    }\n")[0]
        found = re.findall(r"Kind::(\w+) => ([\d.]+)(?: \+ ([\d.]+) \* p)?", body)
        return {k.lower(): (float(a), float(b or 0)) for k, a, b in found}

    def test_the_kinds(self):
        covers, swells, tap = self.arms("covers"), self.arms("swells"), self.arms("tap")
        self.assertEqual(set(covers), set(KINDS))
        for kind, (c, least, more, dot) in KINDS.items():
            self.assertEqual((c, least, more, dot), (covers[kind][0], *swells[kind], tap[kind][0]))

    def test_the_journals_own_inks(self):
        inks = dict(re.findall(r'name: "(\w+)", label: "\w+", hex: 0x(\w{6})', self.rust))
        self.assertEqual("#" + inks["ink"], tokens.PEN_INK)
        self.assertEqual("#" + inks["amber"], tokens.INK_AMBER)
        self.assertEqual("#" + inks["tide"], tokens.INK_TIDE)

    def test_the_broadest_line_is_one_a_page_takes(self):
        widths = [float(w) for w in re.findall(r'\("\w+", (0\.\d+)\)', self.rust)]
        self.assertEqual(len(widths), 4)
        self.assertLessEqual(max(widths) * self.arms("broad")["marker"][0], MAX_WIDTH)


if __name__ == "__main__":
    unittest.main()
