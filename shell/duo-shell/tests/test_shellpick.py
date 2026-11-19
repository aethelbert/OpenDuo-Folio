"""Which shell the session's `duo-shell` becomes: Folio only on request, never when it keeps
failing (pure)."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from duoshell import shellpick  # noqa: E402


class Decide(unittest.TestCase):
    def test_classic_unless_asked_for(self):
        self.assertEqual(shellpick.decide(False, True, [], 1000.0), (False, []))
        self.assertEqual(shellpick.decide(True, False, [], 1000.0), (False, []))

    def test_folio_when_asked_for_and_installed_records_the_start(self):
        use, records = shellpick.decide(True, True, [], 1000.0)
        self.assertTrue(use)
        self.assertEqual(records, ["1000.0"])

    def test_three_starts_in_three_minutes_fall_back_for_good(self):
        records = ["900.0", "950.0", "1000.0"]
        use, records = shellpick.decide(True, True, records, 1010.0)
        self.assertFalse(use)
        self.assertIn(shellpick.FALLBACK, records)
        # sticky: even much later, until the records are gone (a reboot clears /run)
        use, _ = shellpick.decide(True, True, records, 99999.0)
        self.assertFalse(use)

    def test_old_starts_do_not_count(self):
        use, records = shellpick.decide(True, True, ["1.0", "2.0", "3.0"], 5000.0)
        self.assertTrue(use)
        self.assertEqual(records, ["5000.0"])  # the old ones are forgotten

    def test_garbage_in_the_records_is_ignored(self):
        use, records = shellpick.decide(True, True, ["x", "", "1e999999"], 1000.0)
        self.assertTrue(use)
        self.assertEqual(records, ["1000.0"])


class Files(unittest.TestCase):
    def test_records_survive_a_round_trip_and_a_missing_file_is_empty(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "folio-starts")
            self.assertEqual(shellpick.read_records(path), [])
            shellpick.write_records(path, ["1.0", shellpick.FALLBACK])
            self.assertEqual(shellpick.read_records(path), ["1.0", shellpick.FALLBACK])

    def test_choose_never_raises(self):
        # an unwritable record file must not stop the shell from starting
        self.assertEqual(
            shellpick.choose(flag="/nonexistent/flag", folio="/nonexistent/folio"), None
        )


if __name__ == "__main__":
    unittest.main()
