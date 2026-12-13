"""Tests of the compositor link's pure parts and its failure handling."""

import os
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "duo-shell"))
from duofolio.barmodel import WindowInfo
from duofolio.compositor import WcLink, drawer_request, window_request

OUTPUTS = ["DSI-1", "DSI-2"]


def win(output="DSI-1", spanned=False):
    return WindowInfo(7, "kate", "Kate", output, spanned, True, False)


class Requests(unittest.TestCase):
    def test_window_request_mapping(self):
        self.assertEqual(
            window_request("move", win("DSI-1"), OUTPUTS),
            ("move_window", {"window": 7, "target": "DSI-2"}),
        )
        self.assertEqual(
            window_request("move", win("DSI-2"), OUTPUTS),
            ("move_window", {"window": 7, "target": "DSI-1"}),
        )
        self.assertEqual(window_request("span", win(), OUTPUTS), ("toggle_span", {"window": 7}))
        self.assertEqual(
            window_request("fit", win(None, True), OUTPUTS), ("toggle_span", {"window": 7})
        )
        self.assertEqual(window_request("close", win(), OUTPUTS), ("close_window", {"window": 7}))

    def test_unknown_or_impossible_actions_are_none(self):
        self.assertIsNone(window_request("settings", win(), OUTPUTS))
        self.assertIsNone(window_request("move", win(None, True), OUTPUTS))
        self.assertIsNone(window_request("move", win("DSI-1"), ["DSI-1"]))


class Link(unittest.TestCase):
    def test_request_swallows_a_dead_compositor(self):
        with tempfile.TemporaryDirectory() as tmp:
            old = os.environ.get("DUO_WC_SOCKET")
            os.environ["DUO_WC_SOCKET"] = os.path.join(tmp, "nothing.sock")
            try:
                link = WcLink(lambda state: None)
                self.assertIsNone(link.request("get_state"))
                self.assertIsNone(link.request("close_window", window=1))  # logged once only
            finally:
                if old is None:
                    del os.environ["DUO_WC_SOCKET"]
                else:
                    os.environ["DUO_WC_SOCKET"] = old

    def test_messages_update_the_state_and_events_go_on(self):
        states, events = [], []
        link = WcLink(states.append, events.append)
        link._message({"id": 1, "ok": {"state": {"windows": [], "active_output": "DSI-1"}}})
        link._message({"event": "state", "state": {"windows": [{"id": 1}]}, "changed": ["windows"]})
        link._message({"event": "edge_swipe", "edge": "bottom", "kind": "long", "output": "DSI-2"})
        link._message({"id": 2, "ok": {"something": "else"}})
        self.assertEqual(len(states), 2)
        self.assertEqual(link.state["windows"], [{"id": 1}])
        self.assertIn("state", events[0]["ok"], "the reply too: it brings the pen")
        self.assertEqual(events[1]["kind"], "long")
        self.assertEqual(len(events), 2)


class DrawerRequest(unittest.TestCase):
    def test_set_drawer_never_passes_name_twice(self):
        # wc.request(name, **args) takes the request's name itself: the drawer is "drawer"
        request, args = drawer_request("DSI-1", "apps", open=False)
        self.assertEqual(request, "set_drawer")
        self.assertEqual(args, {"output": "DSI-1", "drawer": "apps", "open": False})
        self.assertNotIn("name", args)
        _, args = drawer_request("DSI-2", "shade", closable=True)
        self.assertEqual(args, {"output": "DSI-2", "drawer": "shade", "closable": True})


if __name__ == "__main__":
    unittest.main()
