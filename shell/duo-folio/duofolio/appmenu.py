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


def matches(entry: AppEntry, query: str) -> bool:
    """Whether the menu's search keeps `entry`: nothing typed keeps all; else the start of any
    word of its name, or of a dotted part of its app id, any case."""
    q = query.strip().casefold()
    if not q:
        return True
    words = entry.name.casefold().replace("-", " ").split()
    if any(w.startswith(q) for w in words) or entry.name.casefold().startswith(q):
        return True
    parts = entry.id.casefold().removesuffix(".desktop").replace("-", "").split(".")
    return any(p.startswith(q) for p in parts)


def part_of(entries: list, index: int, parts: int) -> list:
    """The `index`th of `parts` runs of the menu, in order: over stacked panels the list is
    spread over both, the first (larger) half above and the rest below; one panel: all of it."""
    if parts <= 1:
        return list(entries)
    size = -(-len(entries) // parts)
    return list(entries[index * size : (index + 1) * size])
