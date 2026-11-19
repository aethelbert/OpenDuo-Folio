"""Where a spanned window's two halves meet the hinge (pure)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from duoshell import hinge  # noqa: E402

SIDE = [
    {"name": "DSI-1", "x": 0, "y": 0, "w": 538, "h": 757},
    {"name": "DSI-2", "x": 564, "y": 0, "w": 538, "h": 757},
]
STACKED = [
    {"name": "DSI-2", "x": 0, "y": 0, "w": 757, "h": 538},
    {"name": "DSI-1", "x": 0, "y": 564, "w": 757, "h": 538},
]


class Split(unittest.TestCase):
    def test_a_spanned_window_side_by_side_splits_at_the_hinge(self):
        s = hinge.split(1102, 709, SIDE)
        self.assertTrue(s.spanned)
        self.assertFalse(s.stacked)
        self.assertEqual((s.first, s.gap), (538, 26))  # the left panel's width, then the gap

    def test_stacked_panels_keep_the_apps_own_split(self):
        # The owner: in landscape, on one panel, or spread over stacked panels, the split stays
        # the app's own; only side by side (the book) does it move to the hinge.
        self.assertEqual(hinge.split(757, 1060, STACKED), hinge.NONE)

    def test_a_window_on_one_panel_is_not_split(self):
        self.assertFalse(hinge.split(538, 709, SIDE).spanned)
        self.assertFalse(hinge.split(757, 490, STACKED).spanned)

    def test_no_outputs_known_is_not_split(self):
        self.assertFalse(hinge.split(1102, 709, []).spanned)

    def test_from_get_outputs_reply(self):
        reply = {"outputs": SIDE}
        self.assertEqual(hinge.panels_from(reply), SIDE)
        self.assertEqual(hinge.panels_from({"outputs": None}), [])
        self.assertEqual(hinge.panels_from(None), [])


if __name__ == "__main__":
    unittest.main()
