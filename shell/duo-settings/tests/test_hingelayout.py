"""Settings spread over both panels side by side: the sidebar fills the left panel up to the
hinge, the page starts after the gap (pure)."""

import os
import sys
import unittest

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(here))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(here)), "duo-shell"))

from duoshell.hinge import NONE, Split  # noqa: E402

from duosettings.hingelayout import sidebar_for  # noqa: E402


class Sidebar(unittest.TestCase):
    def test_spanned_the_sidebar_ends_at_the_hinge_and_the_gap_is_its_margin(self):
        # (min width, max width, margin at its end): the page then starts after the gap
        self.assertEqual(sidebar_for(Split(True, False, 538, 26)), (564, 564, 26))

    def test_otherwise_its_own_widths(self):
        self.assertEqual(sidebar_for(NONE), (240, 300, 0))


if __name__ == "__main__":
    unittest.main()
