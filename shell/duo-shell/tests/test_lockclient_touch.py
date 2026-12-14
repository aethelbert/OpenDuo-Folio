"""duo-lock's touches on Folio's one-display lock screen (duoshell/lockclient.py): the panel
with the clock only takes no key, and a swipe up there still unlocks.

lockclient needs pywayland and the generated protocols, which the host has not: they are
stubbed, and the client is made without connecting (its touch handlers need no display)."""

import os
import sys
import types
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

for _name in (
    "protocols",
    "protocols.ext_session_lock_v1",
    "protocols.viewporter",
    "protocols.wayland",
    "pywayland",
    "pywayland.client",
):
    sys.modules.setdefault(_name, types.ModuleType(_name))
sys.modules["protocols.ext_session_lock_v1"].ExtSessionLockManagerV1 = object
sys.modules["protocols.viewporter"].WpViewporter = object
for _cls in ("WlCompositor", "WlOutput", "WlSeat", "WlShm"):
    setattr(sys.modules["protocols.wayland"], _cls, object)
sys.modules["pywayland.client"].Display = object

try:
    import cairo  # noqa: F401

    from duoshell import emergencymodel, lockclient, lockpad, lockstyle  # noqa: E402
except ImportError:  # no pycairo on this host
    lockclient = None


class Panel:
    def __init__(self, name, w, h):
        self.name, self.size, self.surface = name, (w, h), object()
        self.keys, self.call_buttons = [], []


@unittest.skipIf(lockclient is None, "pycairo is not installed")
class OneDisplayTouches(unittest.TestCase):
    def client(self, swipe):
        c = object.__new__(lockclient.LockClient)
        c.look = lockstyle.get("folio")
        c.swipe, c.call, c.card_hidden, c.emergency = swipe, None, False, None
        c.offer = dict(emergencymodel.DEFAULT_OFFER)
        c.call_sock = object()
        c.entry = lockpad.Entry(None)
        c.pressed = {}
        c.upper, c.lower = Panel("DSI-2", 757, 538), Panel("DSI-1", 757, 538)
        c.panels = [c.upper, c.lower]
        roles = {"DSI-2": {"clock"}, "DSI-1": {"unlock", "notes"}}  # stacked
        c._roles_cache = (float("inf"), roles)
        c.unlocked = False
        c.unlock = lambda: setattr(c, "unlocked", True)
        c.draw = lambda *a, **k: None
        c.redraw = lambda *a, **k: None
        return c

    def test_a_tap_on_the_clock_panel_takes_no_key(self):
        c = self.client(swipe=False)
        c.upper.keys = lockpad.keypad(757, 538, top=538 * 0.36)  # left from before a turn
        cx, cy = c.upper.keys[0][1], c.upper.keys[0][2]
        c._down(None, 0, 0, c.upper.surface, 1, cx, cy)
        self.assertIsNone(c.pressed[1][1])

    def test_a_swipe_up_on_the_clock_panel_unlocks(self):
        c = self.client(swipe=True)
        c._down(None, 0, 0, c.upper.surface, 1, 378, 480)
        c._motion(None, 0, 1, 378, 200)
        c._up(None, 0, 0, 1)
        self.assertTrue(c.unlocked)


@unittest.skipIf(lockclient is None, "pycairo is not installed")
class OnTheCompositorsScene(OneDisplayTouches):
    """duo-wc draws the clock, the date, the notifications and the hint: duo-lock's surface is
    clear but for what it asks with, and hides them when a call or the emergency keypad has the
    panel."""

    STATE = {
        "lock": {
            "scene": True,
            "clock": ["DSI-2"],
            "unlock": ["DSI-1"],
            "look": {"theme": "affluent", "background": "#202020", "text": "#FFFFFF"},
        }
    }

    def client(self, swipe):
        c = super().client(swipe)
        c.scene_roles = None
        c.speaker = False
        c.emergency_calling = None
        c.notes = [{"app": "Messages", "summary": "Marta"}]
        self.assertTrue(c.take_scene(self.STATE))
        return c

    def alphas(self, c, panel, held=None):
        """What is painted on a panel: {alpha} of a grid of its pixels."""
        w, h = panel.size
        panel.keys = [] if c.swipe else lockpad.keypad(w, h, top=h * 0.36)
        image = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h)
        c.paint(cairo.Context(image), w, h, panel, held)
        image.flush()
        data, stride = image.get_data(), image.get_stride()
        return {data[y * stride + x * 4 + 3] for y in range(0, h, 3) for x in range(0, w, 3)}

    def test_the_clocks_panel_is_clear(self):
        for swipe in (True, False):
            c = self.client(swipe)
            self.assertEqual(self.alphas(c, c.upper), {0})

    def test_the_other_has_what_it_asks_with(self):
        for swipe in (True, False):
            c = self.client(swipe)
            seen = self.alphas(c, c.lower)
            self.assertIn(0, seen)
            self.assertIn(255, seen)  # the emergency button, the PIN's keys

    def test_a_call_and_the_emergency_keypad_have_the_panel(self):
        for swipe in (True, False):
            c = self.client(swipe)
            c.call = {
                "path": "/1",
                "kind": "incoming",
                "caller": "Marta",
                "state": "",
                "since": None,
            }
            self.assertEqual(self.alphas(c, c.lower), {255})
            self.assertEqual(self.alphas(c, c.upper), {0})
            c.call = None
            c.emergency = emergencymodel.Entry(c.offer["numbers"])
            self.assertEqual(self.alphas(c, c.lower), {255})
            self.assertEqual(self.alphas(c, c.upper), {0})

    def test_the_emergency_keypad_is_not_on_the_clocks_panel(self):
        c = self.client(swipe=False)
        c.emergency = emergencymodel.Entry(c.offer["numbers"])
        lay = emergencymodel.layout(757, 538, len(c.offer["suggestions"]))
        c._down(None, 0, 0, c.upper.surface, 1, *lay["cancel"][:2])
        self.assertIsNone(c.pressed[1][1])
        c._down(None, 0, 0, c.lower.surface, 2, *lay["cancel"][:2])
        self.assertEqual(c.pressed[2][1], ("em", "cancel"))

    def test_the_way_in_moves_with_the_panels(self):
        # one panel goes dark: duo-wc says so, and the keys are on the one that is left at once
        c = self.client(swipe=False)
        self.assertFalse(c.unlocks_on(c.upper))
        lock = {**self.STATE["lock"], "unlock": ["DSI-1", "DSI-2"]}
        self.assertTrue(c.take_scene({"lock": lock}))
        self.assertTrue(c.unlocks_on(c.upper))
        self.assertFalse(c.take_scene({"lock": lock}), "nothing new: nothing to paint again")


if __name__ == "__main__":
    unittest.main()
