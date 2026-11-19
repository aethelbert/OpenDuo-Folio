"""Looking up installed apps."""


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
