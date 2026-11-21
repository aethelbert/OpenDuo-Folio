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


if __name__ == "__main__":
    unittest.main()
