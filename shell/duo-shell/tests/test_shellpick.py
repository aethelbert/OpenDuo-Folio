"""Which shell the session's `duo-shell` becomes: Folio whenever it is installed, the shell's
services alone for a while when Folio keeps failing (pure)."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from duoshell import shellpick  # noqa: E402


class Decide(unittest.TestCase):
    def test_folio_whenever_installed_records_the_start(self):
        use, records = shellpick.decide(True, [], 1000.0)
        self.assertTrue(use)
        self.assertEqual(records, ["1000.0"])

    def test_not_installed_the_services_alone(self):
        self.assertEqual(shellpick.decide(False, [], 1000.0), (False, []))

    def test_three_starts_in_three_minutes_rest_then_folio_again(self):
        records = ["900.0", "950.0", "1000.0"]
        use, records = shellpick.decide(True, records, 1010.0)
        self.assertFalse(use)
        self.assertEqual(records, ["900.0", "950.0", "1000.0"])
        # the services-only shell steps aside after RETRY_S: Folio gets its turn again
        use, _ = shellpick.decide(True, records, 1000.0 + shellpick.RETRY_S)
        self.assertTrue(use)

    def test_old_starts_do_not_count(self):
        use, records = shellpick.decide(True, ["1.0", "2.0", "3.0"], 5000.0)
        self.assertTrue(use)
        self.assertEqual(records, ["5000.0"])  # the old ones are forgotten

    def test_garbage_in_the_records_is_ignored(self):
        use, records = shellpick.decide(True, ["x", "", "1e999999", "fallback"], 1000.0)
        self.assertTrue(use)
        self.assertEqual(records, ["1000.0"])


class Files(unittest.TestCase):
    def test_records_survive_a_round_trip_and_a_missing_file_is_empty(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = os.path.join(tmp, "folio-starts")
            self.assertEqual(shellpick.read_records(path), [])
            shellpick.write_records(path, ["1.0", "2.0"])
            self.assertEqual(shellpick.read_records(path), ["1.0", "2.0"])

    def test_choose_never_raises(self):
        # an unwritable record file must not stop the shell from starting
        self.assertEqual(shellpick.choose(folio="/nonexistent/folio"), None)


class Retry(unittest.TestCase):
    def test_the_launcher_says_how_long_the_services_run_alone(self):
        # main.py reads it with GTK loaded: tested where GTK is (the stdlib part here)
        try:
            from duoshell.main import retry_folio_s
        except (ImportError, ValueError):
            self.skipTest("GTK 4 not here")
        self.assertEqual(retry_folio_s("600"), 600)
        self.assertIsNone(retry_folio_s(None))
        self.assertIsNone(retry_folio_s("0"))
        self.assertIsNone(retry_folio_s("soon"))


if __name__ == "__main__":
    unittest.main()
