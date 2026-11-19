"""The app menu's list (pure): every app the system shows, by name."""

from collections.abc import Callable, Iterable
from dataclasses import dataclass


@dataclass(frozen=True)
class AppEntry:
    id: str  # the desktop file id
    name: str
    icon: str | None  # an icon name or a file path, or None


def menu_entries(infos: Iterable, icon: Callable[[object], str | None]) -> list[AppEntry]:
    """Gio.AppInfo-like objects -> the menu: shown apps only, one per id, sorted by name
    (case-insensitive). An app whose desktop file is broken is left out, not the menu."""
    seen, out = set(), []
    for info in infos:
        try:
            if not info.should_show():
                continue
            app_id, name = info.get_id(), info.get_display_name()
            if not app_id or not name or app_id in seen:
                continue
            seen.add(app_id)
            out.append(AppEntry(app_id, name, icon(info)))
        except Exception:  # one bad desktop file must not empty the menu
            continue
    return sorted(out, key=lambda e: e.name.casefold())
