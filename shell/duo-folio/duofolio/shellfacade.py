"""What duo-shell's notification daemon expects of "the shell", provided by Folio.

`duoshell.notifications.NotificationCenter(app, shell, on_change)` reads four things from its
`shell`: `lit`, `focus_output()` (the panel to put a banner on), `monitor_named(name)` and
`wake_for_alarm(reason)`. Folio has no sleeping screen yet, so it is always lit.
"""

import sys
from collections.abc import Callable


def log(*args):
    print("duo-folio:", *args, file=sys.stderr, flush=True)


def desktop_app_info(desktop_id: str):
    """`Gio.DesktopAppInfo` for a desktop file id, or None when it is not installed.

    PyGObject raises TypeError ("constructor returned NULL") for a missing file instead of
    returning None, so every lookup goes through here.
    """
    from gi.repository import Gio

    try:
        return Gio.DesktopAppInfo.new(desktop_id)
    except TypeError:
        return None


class ShellFacade:
    lit = True

    def __init__(self, wc_state: Callable[[], dict | None], monitors: Callable[[], list]):
        self._wc_state = wc_state
        self._monitors = monitors

    def focus_output(self) -> str | None:
        """The panel where the keyboard focus is, else the active one, else the first."""
        state = self._wc_state() or {}
        for key in ("keyboard_output", "active_output"):
            if isinstance(state.get(key), str) and state[key]:
                return state[key]
        monitors = self._monitors()
        return monitors[0].get_connector() if monitors else None

    def monitor_named(self, name: str | None):
        if name is None:
            return None
        return next((m for m in self._monitors() if m.get_connector() == name), None)

    def wake_for_alarm(self, reason: str) -> None:
        log("an alarm would wake the screen (%s): Folio's screen is always on" % reason)
