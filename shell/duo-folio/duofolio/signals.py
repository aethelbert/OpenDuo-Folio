"""Unix signal handlers on whatever GLib the system has.

GLib 2.78+ moved them to GLibUnix.signal_add (GLib.unix_signal_add is deprecated there), but a
GLibUnix typelib may exist without it (Debian trixie, the phone): then the old name is used.
"""

from collections.abc import Callable


def signal_adder(load_unix: Callable[[], object], glib) -> Callable:
    """The function to call as f(priority, signum, callback)."""
    try:
        unix = load_unix()
        add = getattr(unix, "signal_add", None)
        if callable(add):
            return add
    except (ImportError, ValueError):
        pass
    return glib.unix_signal_add


def load_glibunix():
    import gi

    gi.require_version("GLibUnix", "2.0")
    from gi.repository import GLibUnix

    return GLibUnix
