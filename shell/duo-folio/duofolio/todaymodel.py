"""Today's content rules (pure): the day's words, what counts as a message, the "Next" list."""

import datetime
from dataclasses import dataclass

from .clips import Clip

WEEKDAYS = ("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday")
MONTHS = (
    "January", "February", "March", "April", "May", "June",
    "July", "August", "September", "October", "November", "December",
)  # fmt: skip


def weekday(d: datetime.date) -> str:
    """English and locale independent: translation is not part of slice 1."""
    return WEEKDAYS[d.weekday()]


def date_line(d: datetime.date, weather: str | None) -> str:
    line = "%d %s" % (d.day, MONTHS[d.month - 1])
    return "%s · %s" % (line, weather) if weather else line


def weather_line(lines: tuple[str, str] | None, place_set: bool) -> str | None:
    """duo-shell's weather `lines` (temperature, "sky, place") as "21 \u00b0C clear sky"; `None`
    when no place is set or nothing is known yet."""
    if not place_set or not lines or not lines[0] or lines[0] == "--":
        return None
    sky = (lines[1] or "").split(",")[0].strip().lower()
    return ("%s %s" % (lines[0], sky)).strip()


def _plain(value):
    """A D-Bus hint arrives as a GLib.Variant; unwrap it."""
    return value.unpack() if hasattr(value, "unpack") else value


def is_message(hints: dict) -> bool:
    """A notification whose `category` hint is `im...` (such as `im.received`) or `sms...`."""
    category = _plain(hints.get("category")) if hints else None
    if not isinstance(category, str):
        return False
    c = category.lower()
    return c in ("im", "sms") or c.startswith(("im.", "sms."))


@dataclass(frozen=True)
class MessagesSlab:
    count: int
    sender: str
    text: str


def messages_slab(notifications) -> MessagesSlab | None:
    """The Messages slab from notifications given newest first; `None` when there is none."""
    messages = [n for n in notifications if is_message(n.hints)]
    if not messages:
        return None
    newest = messages[0]
    return MessagesSlab(len(messages), newest.summary, newest.body)


class NextList:
    """Today's "Next": pending tasks, plus ones ticked within a few seconds (struck through,
    so a mistaken tick can be undone before they leave)."""

    GRACE_S = 5.0

    def __init__(self, limit: int = 2):
        self.limit = limit
        self._done_at: dict[str, float] = {}

    def tick(self, clip_id: str, now: float) -> None:
        self._done_at[clip_id] = now

    def untick(self, clip_id: str) -> None:
        self._done_at.pop(clip_id, None)

    def visible(self, clips: list[Clip], now: float) -> list[tuple[Clip, bool]]:
        """`clips` newest first; each result is (clip, struck through)."""
        out = []
        for c in clips:
            if not c.done:
                out.append((c, False))
            elif now - self._done_at.get(c.id, -self.GRACE_S) < self.GRACE_S:
                out.append((c, True))
            if len(out) == self.limit:
                break
        return out
