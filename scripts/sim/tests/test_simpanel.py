"""Tests of simpanel, the control panel's requests (no GTK, no compositor).

cd scripts/sim && python3 -m unittest discover -s tests
"""

import json
import os
import socket
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import simpanel as sp


class Requests(unittest.TestCase):
    def test_every_posture_duo_posed_sends(self):
        for name in sp.POSTURES:
            self.assertEqual(sp.posture(name), {"request": "set_posture", "posture": name})
        self.assertIn("tent_right", sp.POSTURES)
        with self.assertRaises(ValueError):
            sp.posture("upside_down")

    def test_rotation(self):
        self.assertEqual(
            sp.rotation("DSI-1", 90), {"request": "set_rotation", "output": "DSI-1", "rotation": 90}
        )
        with self.assertRaises(ValueError):
            sp.rotation("DSI-3", 90)
        with self.assertRaises(ValueError):
            sp.rotation("DSI-1", 45)

    def test_hinge_gap_and_power(self):
        self.assertEqual(sp.hinge_gap(False), {"request": "set_hinge_gap", "gap": "off"})
        self.assertEqual(sp.power("long"), {"request": "sim_power_key", "press": "long"})
        with self.assertRaises(ValueError):
            sp.power("twice")


class PostureSteps(unittest.TestCase):
    """What duo-posed sends after the posture: the pose, or the panels off."""

    def test_tent_lights_the_panel_in_use(self):
        state = {"pose": "dual", "active_output": "DSI-2", "blanked": False}
        steps = sp.posture_requests("tent_right", state, was_closed=False)
        self.assertEqual(steps[0], sp.posture("tent_right"))
        self.assertEqual(steps[1], {"request": "set_pose", "pose": "single", "output": "DSI-2"})

    def test_closed_switches_both_off(self):
        steps = sp.posture_requests("closed", {"pose": "dual", "blanked": False}, was_closed=False)
        self.assertEqual(steps[1:], [{"request": "set_power", "output": "all", "power": "off"}])

    def test_opening_a_closed_phone_lights_it(self):
        state = {"pose": "dual", "blanked": True}
        steps = sp.posture_requests("read", state, was_closed=True)
        self.assertEqual(steps[1:], [{"request": "set_power", "output": "all", "power": "on"}])

    def test_peek_keeps_the_pose(self):
        steps = sp.posture_requests(
            "peek_right", {"pose": "dual", "blanked": True}, was_closed=True
        )
        self.assertEqual(steps, [sp.posture("peek_right")])


class Send(unittest.TestCase):
    def test_one_line_out_one_reply_in(self):
        ours, theirs = socket.socketpair()
        with ours, theirs:
            theirs.sendall(b'{"id": 1, "ok": {"posture": "read"}}\n')
            reply = sp.send(ours, sp.posture("read"))
            line = theirs.recv(4096)
        self.assertEqual(reply, {"id": 1, "ok": {"posture": "read"}})
        self.assertTrue(line.endswith(b"\n") and line.count(b"\n") == 1)
        self.assertEqual(json.loads(line)["request"], "set_posture")


if __name__ == "__main__":
    unittest.main()
