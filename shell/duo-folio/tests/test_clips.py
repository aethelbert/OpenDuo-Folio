"""Tests of the tasks and pins store."""

import os
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.clips import ClipStore
from duofolio.strokes import Point, Stroke


def stroke(name):
    return Stroke(name, tokens.PEN_INK, 0.004, [Point(0.1, 0.1), Point(0.2, 0.2)])


class ClipTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.path = pathlib.Path(self._tmp.name) / "tasks.json"
        self.store = ClipStore(self.path)

    def test_add_copies_the_ink(self):
        source = stroke("s1")
        clip = self.store.add(3, [source], "2026-11-19")
        source.points.clear()
        self.assertIsNot(clip.strokes[0], source)
        self.assertEqual(len(clip.strokes[0].points), 2)
        self.assertEqual((clip.page, clip.created, clip.done), (3, "2026-11-19", False))

    def test_pending_excludes_done_and_limits(self):
        c1 = self.store.add(1, [stroke("a")], "2026-11-19")
        c2 = self.store.add(1, [stroke("b")], "2026-11-19")
        c3 = self.store.add(1, [stroke("c")], "2026-11-19")
        self.store.set_done(c3.id, True)
        self.assertEqual([c.id for c in self.store.pending(1)], [c2.id])
        self.assertEqual([c.id for c in self.store.pending(5)], [c2.id, c1.id])
        self.assertEqual([c.id for c in self.store.items()], [c3.id, c2.id, c1.id])

    def test_persists_across_instances(self):
        clip = self.store.add(2, [stroke("a")], "2026-11-19")
        self.store.set_done(clip.id, True)
        again = ClipStore(self.path)
        got = again.get(clip.id)
        self.assertTrue(got.done)
        self.assertEqual(got.strokes[0].id, "a")
        self.assertEqual(got.page, 2)

    def test_corrupt_file_is_set_aside(self):
        self.path.write_text("{not json")
        store = ClipStore(self.path)
        self.assertEqual(store.items(), [])
        self.assertTrue((self.path.parent / "tasks.json.bad").exists())

    def test_wrong_shape_is_set_aside(self):
        self.path.write_text('{"v":1,"clips":[{"id":"x","page":"one","created":"d","strokes":[]}]}')
        self.assertEqual(ClipStore(self.path).items(), [])
        self.assertTrue((self.path.parent / "tasks.json.bad").exists())

    def test_newest_and_unknown_ids(self):
        self.assertIsNone(self.store.newest())
        self.assertIsNone(self.store.get("nope"))
        self.store.set_done("nope", True)  # a no-op, no exception
        a = self.store.add(1, [stroke("a")], "2026-11-19")
        b = self.store.add(1, [stroke("b")], "2026-11-19")
        self.assertEqual(self.store.newest().id, b.id)
        self.assertNotEqual(a.id, b.id)


if __name__ == "__main__":
    unittest.main()
