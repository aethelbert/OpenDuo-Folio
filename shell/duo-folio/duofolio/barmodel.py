"""What the Folio status bar shows on each panel (pure).

The bar is one bar over both panels: the clock and the status icons appear
once, on the left panel; the right panel carries a pill naming what is in
front (a dropdown of window actions, or of home's items) and, at its far
right, one glyph per app with something waiting.
"""

import math
from collections.abc import Iterable
from dataclasses import dataclass

GLYPH_LIMIT = 3
LABEL_MAX = 24


@dataclass(frozen=True)
class WindowInfo:
    id: int
    app_id: str
    title: str
    output: str | None  # the panel it is maximized on; None when it spans both
    spanned: bool
    focused: bool
    minimized: bool


def windows_from_state(state: dict) -> list[WindowInfo]:
    """The app windows of duo-wc's `get_state` (the compositor's own accessory
    windows, such as the keyboard, are left out). Tolerant of missing fields."""
    out = []
    for w in state.get("windows") or []:
        if not isinstance(w, dict) or w.get("accessory"):
            continue
        wid = w.get("id")
        if isinstance(wid, bool) or not isinstance(wid, int):
            continue
        placement = w.get("placement")
        spanned = placement == "span"
        output = None
        if isinstance(placement, dict) and isinstance(placement.get("output"), str):
            output = placement["output"]
        out.append(
            WindowInfo(
                id=wid,
                app_id=str(w.get("app_id") or ""),
                title=str(w.get("title") or ""),
                output=output,
                spanned=spanned,
                focused=bool(w.get("keyboard")),
                minimized=bool(w.get("minimized")),
            )
        )
    return out


def front_window(windows: list[WindowInfo], active_output: str | None) -> WindowInfo | None:
    """The window with the keyboard focus; else the topmost visible one on the active panel
    (the state lists windows bottom to top: the last is the front one)."""
    for w in windows:
        if w.focused and not w.minimized:
            return w
    for w in reversed(windows):
        if not w.minimized and (w.spanned or w.output == active_output):
            return w
    return None


@dataclass(frozen=True)
class Waiting:
    key: str
    name: str
    icon: str


def _icon_text(icon) -> str:
    """notifystore's `icon()` gives ('file', path), ('name', icon-name), ('desktop', id) or None;
    as text: the path, the name, or `desktop:<id>`."""
    value = icon() if callable(icon) else icon
    if isinstance(value, tuple) and len(value) == 2:
        kind, target = value
        return "desktop:%s" % target if kind == "desktop" else str(target)
    return value if isinstance(value, str) else ""


def distinct_apps(notifications: Iterable) -> list[Waiting]:
    """One entry per app, in the order given (newest first). Notifications with
    no app key group once, under their app name or "Unknown"."""
    seen, out = set(), []
    for n in notifications:
        # Notification.key() falls back to the notification id, so "no app" is decided here.
        anonymous = not (
            n.app_name or getattr(n, "app_icon", "") or getattr(n, "desktop_entry", None)
        )
        key = "" if anonymous else (n.key() or "")
        if key in seen:
            continue
        seen.add(key)
        out.append(Waiting(key, n.app_name or key or "Unknown", _icon_text(n.icon)))
    return out


@dataclass(frozen=True)
class PillItem:
    action: str  # move, span, fit, close, settings, finger_writes
    label: str


@dataclass(frozen=True)
class Glyph:
    key: str
    icon: str
    name: str


@dataclass(frozen=True)
class BarContent:
    clock: bool
    status: bool
    pill_label: str | None
    pill_items: tuple[PillItem, ...]
    glyphs: tuple[Glyph, ...]
    more: int  # apps beyond the glyph limit


def _label(window: WindowInfo) -> str:
    name = window.app_id.rsplit(".", 1)[-1].replace("-", " ").capitalize() if window.app_id else ""
    name = name or window.title or "App"
    return name if len(name) <= LABEL_MAX else name[: LABEL_MAX - 1] + "…"


def _items(window: WindowInfo | None, finger_writes: bool) -> tuple[PillItem, ...]:
    if window is None:
        return (
            PillItem("settings", "Settings"),
            PillItem("finger_writes", "Finger writes" + (" ✓" if finger_writes else "")),
        )
    if window.spanned:
        return (PillItem("fit", "Fit to one panel"), PillItem("close", "Close"))
    return (
        PillItem("move", "Move to other panel"),
        PillItem("span", "Span both panels"),
        PillItem("close", "Close"),
    )


def bar_content(
    output: str,
    left: str,
    right: str,
    window: WindowInfo | None,
    waiting: list[Waiting],
    finger_writes: bool,
) -> BarContent:
    if output == left:
        return BarContent(True, True, None, (), (), 0)
    if output != right:
        return BarContent(False, False, None, (), (), 0)
    glyphs = tuple(Glyph(w.key, w.icon, w.name) for w in waiting[:GLYPH_LIMIT])
    return BarContent(
        False,
        False,
        "Today" if window is None else _label(window),
        _items(window, finger_writes),
        glyphs,
        max(0, len(waiting) - GLYPH_LIMIT),
    )


@dataclass(frozen=True)
class Roles:
    """Which panel is which, from where the panels are laid out."""

    first: str | None  # the Journal's (left, or the top one when stacked)
    second: str | None  # Today's (right, or the bottom one)
    stacked: bool  # one above the other (the phone on its side)
    # duo-wc's taskbar carries the status on the phone's panels (design E, 2026-12-12)
    taskbar: bool = False

    def bar(self, output: str) -> str:
        """What the panel's bar carries: "status" (the clock and status), "menu" (the pill and
        the glyphs), "all" (both: the top panel when stacked, or a single panel) or "none" (also
        on the phone's panels while duo-wc's taskbar is there: the window actions are the
        overview's, writing with a finger the shade's and the Journal's)."""
        if self.taskbar and output.startswith("DSI"):
            return "none"
        if output not in (self.first, self.second):
            return "none"
        if self.first == self.second or self.stacked:
            return "all" if output == self.first else "none"
        return "status" if output == self.first else "menu"


def content_roles(connectors: list[str]) -> tuple[str | None, str | None]:
    """(the Journal's panel, Today's panel): fixed by the screen, so a rotation never moves the
    content from one screen to the other (the bar moves, layout_roles). The phone's panels
    (DSI-*) in connector order; without them the connectors in order."""
    panels = sorted(c for c in connectors if c.startswith("DSI")) or sorted(connectors)
    if not panels:
        return (None, None)
    return (panels[0], panels[1] if len(panels) > 1 else None)


def layout_roles(outputs: list[tuple[str, int, int]], taskbar: bool = False) -> Roles:
    """(connector, x, y) outputs -> Roles. The phone's panels (DSI-*) when there are any. Stacked
    when they share a column: the bar then goes to the absolute top, the upper panel."""
    panels = [o for o in outputs if o[0].startswith("DSI")] or list(outputs)
    if not panels:
        return Roles(None, None, False, taskbar)
    ordered = sorted(panels, key=lambda o: (o[1], o[2]))
    first, second = ordered[0], ordered[-1]
    stacked = first is not second and abs(first[1] - second[1]) < abs(first[2] - second[2])
    if stacked:
        first, second = sorted((first, second), key=lambda o: o[2])
    return Roles(first[0], second[0], stacked, taskbar)


def home_margins(taskbar, output: str) -> dict[str, int]:
    """The margins (logical px) that keep a home screen on `output` clear of duo-wc's taskbar,
    from its state's `taskbar` ({panel: {"edge": ..., "room": px}}): the room on its edge, 0
    elsewhere and for anything unexpected."""
    out = {"top": 0, "bottom": 0, "left": 0, "right": 0}
    room = taskbar.get(output) if isinstance(taskbar, dict) else None
    if not isinstance(room, dict):
        return out
    edge, px = room.get("edge"), room.get("room")
    if edge in out and type(px) is int and 0 <= px <= 200:
        out[edge] = px
    return out


def role_content(
    role: str, window: WindowInfo | None, waiting: list[Waiting], finger_writes: bool
) -> BarContent:
    """The bar's content for a panel of `role` (Roles.bar)."""
    status = role in ("status", "all")
    if role not in ("menu", "all"):
        return BarContent(status, status, None, (), (), 0)
    glyphs = tuple(Glyph(w.key, w.icon, w.name) for w in waiting[:GLYPH_LIMIT])
    return BarContent(
        status,
        status,
        "Today" if window is None else _label(window),
        _items(window, finger_writes),
        glyphs,
        max(0, len(waiting) - GLYPH_LIMIT),
    )


def panel_roles(outputs: list[tuple[str, int]]) -> tuple[str | None, str | None]:
    """The left and right panel of (connector, x) outputs. The phone's own panels (DSI-*) are
    the pair when there are any; an external display never takes either role. Without phone
    panels (a desktop) the outermost two outputs are used."""
    panels = sorted((o for o in outputs if o[0].startswith("DSI")), key=lambda o: o[1])
    chosen = panels or sorted(outputs, key=lambda o: o[1])
    if not chosen:
        return (None, None)
    return (chosen[0][0], chosen[-1][0])


def seconds_until_next_minute(second: float) -> int:
    """Whole seconds from `second` (0 <= second < 60, within the minute) to the next minute,
    at least 1 so a timer set at :00 does not spin."""
    return max(1, math.ceil(60 - second))


def battery_icon_name(percent: int | None, charging: bool) -> str:
    """The Adwaita symbolic battery icon for a level (rounded to tens)."""
    if percent is None:
        return "battery-missing-symbolic"
    level = max(0, min(100, round(percent / 10) * 10))
    if charging:
        return (
            "battery-level-100-charged-symbolic"
            if level == 100
            else "battery-level-%d-charging-symbolic" % level
        )
    return "battery-level-%d-symbolic" % level
