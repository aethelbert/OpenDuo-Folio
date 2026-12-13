"""Tests of the page store: files, atomic saves and recovery from bad files."""

import json
import os
import pathlib
import sys
import tempfile
import time
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.journalstore import JournalStore, today_iso
from duofolio.strokes import Card, Page, Point, new_stroke, page_to_dict

TODAY = "2026-11-19"


def inked(number):
    return Page(
        number, TODAY, [new_stroke(tokens.PEN_INK, 0.004, [Point(0.1, 0.1), Point(0.5, 0.5)])]
    )


class StoreTests(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = pathlib.Path(self._tmp.name) / "journal"
        self.store = JournalStore(self.root, today=lambda: TODAY)

    def write(self, number, text):
        self.root.mkdir(parents=True, exist_ok=True)
        (self.root / ("page-%04d.json" % number)).write_text(text)

    def test_missing_page_is_empty_and_dated_today(self):
        page = self.store.load(1)
        self.assertEqual((page.number, page.created, page.strokes), (1, TODAY, []))

    def test_the_newest_pages_first(self):
        self.assertEqual(self.store.pages_newest(5), [])
        for n in (1, 2, 3):
            self.store.save(inked(n))
        self.assertEqual([p.number for p in self.store.pages_newest(2)], [3, 2])
        self.assertEqual([p.number for p in self.store.pages_newest(9)], [3, 2, 1])

    def test_save_then_load_round_trip(self):
        page = inked(2)
        self.store.save(page)
        self.assertEqual(self.store.load(2), page)
        self.assertEqual(self.store.numbers(), [2])

    def test_failed_save_keeps_the_old_file(self):
        first = inked(1)
        self.store.save(first)
        second = inked(1)
        second.strokes.append(new_stroke(tokens.AMBER, 0.004, [Point(0.9, 0.9)]))
        with mock.patch("duofolio.journalstore.os.replace", side_effect=OSError("disk")):
            with self.assertRaises(OSError):
                self.store.save(second)
        self.assertEqual(self.store.load(1), first)
        self.assertEqual(list(self.root.glob("*.tmp")), [])

    def test_a_stale_temporary_file_is_ignored(self):
        self.store.save(inked(1))
        (self.root / "page-0002.json.tmp").write_text('{"v":1,')
        self.assertEqual(self.store.numbers(), [1])
        self.assertEqual(len(self.store.load(1).strokes), 1)

    def test_truncated_json_is_set_aside(self):
        self.write(3, '{"v":1,"strokes":[')
        page = self.store.load(3)
        self.assertEqual((page.number, page.strokes), (3, []))
        self.assertEqual((self.root / "page-0003.json.bad").read_text(), '{"v":1,"strokes":[')
        self.assertFalse((self.root / "page-0003.json").exists())
        self.write(3, "{{{")
        self.store.load(3)
        self.assertTrue((self.root / "page-0003.json.bad.1").exists())

    def test_wrong_types_are_set_aside(self):
        d = page_to_dict(inked(4))
        d["strokes"][0]["points"] = "scribble"
        self.write(4, json.dumps(d))
        self.assertEqual(self.store.load(4).strokes, [])
        self.assertTrue((self.root / "page-0004.json.bad").exists())

    def test_a_number_too_big_for_a_float_is_set_aside(self):
        # float(10**400) raises OverflowError, which used to escape and stop the shell's start-up
        d = page_to_dict(inked(8))
        text = json.dumps(d).replace('"width": 0.004', '"width": 1' + "0" * 400)
        self.assertIn("0" * 400, text)
        self.write(8, text)
        self.assertEqual(self.store.load(8).strokes, [])
        self.assertTrue((self.root / "page-0008.json.bad").exists())

    def test_newer_version_is_set_aside(self):
        d = page_to_dict(inked(5))
        d["v"] = 2
        self.write(5, json.dumps(d))
        self.assertEqual(self.store.load(5).strokes, [])
        self.assertTrue((self.root / "page-0005.json.bad").exists())

    def test_a_page_whose_number_disagrees_is_set_aside(self):
        self.write(6, json.dumps(page_to_dict(inked(7))))
        self.assertEqual(self.store.load(6).strokes, [])
        self.assertTrue((self.root / "page-0006.json.bad").exists())

    def test_next_and_previous_rules(self):
        self.store.save(inked(1))
        self.store.save(Page(2, TODAY, []))
        self.assertEqual(self.store.next_number(1), 2)  # a middle page
        self.assertIsNone(self.store.next_number(2))  # the last page, empty
        self.store.save(inked(2))
        self.assertEqual(self.store.next_number(2), 3)  # the last page, with ink
        self.assertIsNone(self.store.previous_number(1))
        self.assertEqual(self.store.previous_number(3), 2)

    def test_prune_trailing_empty_keeps_page_one(self):
        self.store.save(Page(1, TODAY, []))
        self.store.save(inked(2))
        self.store.save(Page(3, TODAY, []))
        self.store.save(Page(4, TODAY, []))
        self.store.prune_trailing_empty()
        self.assertEqual(self.store.numbers(), [1, 2])
        self.store.save(Page(2, TODAY, []))
        self.store.prune_trailing_empty()
        self.assertEqual(self.store.numbers(), [1])

    def test_a_card_placed_from_the_hinge_counts_as_what_the_page_holds(self):
        carded = Page(2, TODAY, [], [Card("c", "14:00", "Design review", 0.05, 0.05)])
        self.store.save(inked(1))
        self.store.save(carded)
        self.assertEqual(self.store.next_number(2), 3)
        self.store.prune_trailing_empty()
        self.assertEqual(self.store.numbers(), [1, 2])
        self.assertEqual(self.store.load(2).cards, carded.cards)

    def test_today_follows_the_time_zone(self):
        """Set while Folio runs: the two zones are 26 hours apart, never on the same day."""
        before = os.environ.get("TZ")
        try:
            os.environ["TZ"] = "Etc/GMT+12"
            west = today_iso()
            os.environ["TZ"] = "Etc/GMT-14"
            self.assertNotEqual(west, today_iso())
        finally:
            if before is None:
                del os.environ["TZ"]
            else:
                os.environ["TZ"] = before
            time.tzset()

    def test_todays_page(self):
        self.assertEqual(self.store.today_number(), 1)
        self.store.save(inked(1))
        self.store.save(inked(2))
        self.assertEqual(self.store.today_number(), 2, "the last page, begun today")
        tomorrow = JournalStore(self.root, today=lambda: "2999-01-01")
        self.assertEqual(tomorrow.today_number(), 3, "a new day: the page after it")
        self.assertEqual(tomorrow.load(3).created, "2999-01-01")
        self.assertEqual(tomorrow.numbers(), [1, 2], "no file before something is on it")
        self.assertEqual(tomorrow.load(2).created, TODAY, "a page keeps its day")

    def test_a_page_nobody_wrote_on_is_todays(self):
        self.store.save(Page(1, "2026-01-02", []))
        self.assertEqual(self.store.today_number(), 1)
        self.assertEqual(self.store.load(1).created, TODAY)
        # not one whose cleared ink may come back, nor one in the middle
        self.store.keep_cleared(inked(1))
        self.assertEqual(self.store.load(1).created, "2026-01-02")
        self.assertEqual(self.store.today_number(), 2)
        self.store.save(Page(2, "2026-01-03", []))
        self.store.save(inked(3))
        self.assertEqual(self.store.load(2).created, "2026-01-03")

    def test_a_clock_set_back_begins_no_page(self):
        self.store.save(inked(1))
        yesterday = JournalStore(self.root, today=lambda: "2000-01-01")
        self.assertEqual(yesterday.today_number(), 1)


class ClearedTests(unittest.TestCase):
    """A cleared page is kept (page-NNNN.cleared.json) until the next clear of that page: its
    ink can be brought back, after a restart too (owner 2026-11-21)."""

    setUp = StoreTests.setUp

    def test_kept_survives_a_new_store(self):
        page = inked(1)
        self.store.keep_cleared(page)
        again = JournalStore(self.root, today=lambda: TODAY)
        kept = again.cleared(1)
        self.assertEqual([s.id for s in kept.strokes], [s.id for s in page.strokes])
        self.assertIsNone(again.cleared(2))

    def test_the_kept_copy_is_not_a_page(self):
        self.store.save(inked(1))
        self.store.keep_cleared(inked(1))
        self.assertEqual(self.store.numbers(), [1])

    def test_a_later_clear_replaces_it(self):
        first, second = inked(1), inked(1)
        self.store.keep_cleared(first)
        self.store.keep_cleared(second)
        self.assertEqual(self.store.cleared(1).strokes[0].id, second.strokes[0].id)

    def test_an_empty_last_page_with_kept_ink_is_not_pruned(self):
        self.store.save(inked(1))
        self.store.keep_cleared(inked(2))
        self.store.save(Page(2, TODAY, []))
        self.store.prune_trailing_empty()
        self.assertEqual(self.store.numbers(), [1, 2])

    def test_missing_strokes(self):
        from duofolio.journalstore import missing_strokes

        kept = inked(1)
        kept.strokes.append(inked(1).strokes[0])
        page = Page(1, TODAY, [kept.strokes[0]])  # one of the two is back already (undo)
        self.assertEqual(missing_strokes(kept, page), [kept.strokes[1]])
        self.assertEqual(missing_strokes(None, page), [])

    def test_a_damaged_kept_copy_is_set_aside(self):
        self.root.mkdir(parents=True, exist_ok=True)
        (self.root / "page-0001.cleared.json").write_text("{not json")
        self.assertIsNone(self.store.cleared(1))
        self.assertTrue((self.root / "page-0001.cleared.json.bad").exists())


if __name__ == "__main__":
    unittest.main()
