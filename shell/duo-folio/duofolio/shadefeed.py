"""What Folio's notification shade lists (pure): the notification service's notifications as
duo-wc's `set_notifications` takes them (compositor/duo-wc/src/shademodel.rs, parse_notes).
duo-wc draws the shade and sends back what was tapped (`shade_action`)."""

MAX_NOTES = 50
MAX_ACTIONS = 3


def icon_name(icon, desktop_icon) -> str | None:
    """A notification's icon (notifystore's `Notification.icon()`) as an icon name or a file
    path; `desktop_icon(desktop_id)` gives a desktop entry's icon."""
    if not icon:
        return None
    kind, value = icon
    if kind in ("name", "file"):
        return value or None
    if kind == "desktop":
        return desktop_icon(value)
    return None


def shade_list(notes, now: float, time_of, icon_of) -> list[dict]:
    """`notes` newest first; `time_of(at)` the clock time of one older than a minute;
    `icon_of(note)` its icon name or path (or None)."""
    out = []
    for n in notes[:MAX_NOTES]:
        app = n.app_name or n.key()
        lines = (n.body or "").splitlines()
        out.append(
            {
                "id": n.id,
                "app": app,
                "summary": n.summary or app,
                "body": lines[0] if lines else "",
                "time": "now" if now - n.at < 60 else time_of(n.at),
                "icon": icon_of(n) or "",
                "actions": [[k, label] for k, label in n.actions if k != "default"][:MAX_ACTIONS],
            }
        )
    return out
