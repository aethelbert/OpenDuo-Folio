"""The power key pressed twice: what the shell does for duo-wc's `power_double` event.

duo-wc decides which (crate::ambient::double_action): the phone closed lights or puts out the
flashlight, the phone open in any posture opens the camera. The first press has already done
what a single press does (the screen on or off) by then; duo-wc lit the glance for the torch and
woke the panels for the camera, which opens behind the lock screen (no camera over it: the
owner unlocks first).

Pure; tests/test_powerdouble.py.
"""

from . import torchmodel

ACTIONS = ("torch", "camera")
# GNOME's camera first, then the older one.
CAMERA_APPS = ("org.gnome.Snapshot.desktop", "org.gnome.Cheese.desktop")


def action(message):
    """The event's action ("torch" or "camera"), or None."""
    value = message.get("action")
    return value if value in ACTIONS else None


def torch_value(state):
    """The brightness that switches the torch over (torchmodel.read's state), or None when
    there is no LED or no access to it."""
    if state is None or not state["writable"]:
        return None
    return torchmodel.level(state, not torchmodel.is_on(state))


def camera_app(installed):
    """The desktop ID of the first camera app `installed(id)` says is there, or None."""
    for desktop_id in CAMERA_APPS:
        if installed(desktop_id):
            return desktop_id
    return None
