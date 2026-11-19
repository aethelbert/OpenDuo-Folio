"""The proof-run seeder writes what the stores read back."""

import os
import pathlib
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)
from seed_journal import seed

from duofolio.clips import ClipStore
from duofolio.journalstore import JournalStore


class SeedTest(unittest.TestCase):
    def test_seeded_profile_loads_through_the_stores(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            seed(root)
            page = JournalStore(root / "journal").load(1)
            self.assertGreater(len(page.strokes), 5)
            self.assertEqual(len(ClipStore(root / "tasks.json").items()), 2)
            self.assertEqual(len(ClipStore(root / "pins.json").items()), 1)

    def test_seed_overwrites_nothing_it_did_not_write(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            seed(root)
            with self.assertRaises(FileExistsError):
                seed(root)


if __name__ == "__main__":
    unittest.main()
