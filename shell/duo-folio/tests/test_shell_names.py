"""Folio's shell is a subclass of duo-shell's (duoshell.main.Shell): an attribute it keeps under
a name the base also sets is overwritten. On the phone (2026-12-12) Folio's calendar cache was
`self.events`, which the base sets to duo-wc's event subscription, and Folio failed to start."""

import pathlib
import re
import unittest

HERE = pathlib.Path(__file__).resolve().parent
APP = HERE.parent / "duofolio" / "app.py"
BASE = HERE.parents[1] / "duo-shell" / "duoshell" / "main.py"


def assigned(text: str) -> set[str]:
    return set(re.findall(r"\bself\.([A-Za-z_]\w*)\s*=(?!=)", text))


class ShellNames(unittest.TestCase):
    def test_the_calendar_cache_is_not_a_name_the_base_shell_sets(self):
        app = APP.read_text()
        m = re.search(r"\bself\.([A-Za-z_]\w*)\s*=\s*parse_events\(", app)
        self.assertIsNotNone(m, "the calendar cache's assignment is not where this test looks")
        self.assertNotIn(m.group(1), assigned(BASE.read_text()))


if __name__ == "__main__":
    unittest.main()
