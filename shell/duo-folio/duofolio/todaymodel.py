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


# -- the next calendar event (Android's calendar: Outlook's synced events) -------------

TITLE_MAX = 40


@dataclass(frozen=True)
class CalendarEvent:
    begin_ms: int
    end_ms: int
    all_day: bool
    title: str


def _ms(text: str) -> int | None:
    digits = text[1:] if text.startswith("-") else text
    return int(text) if digits.isdigit() and digits.isascii() else None


def parse_events(text: str) -> list[CalendarEvent]:
    """duo2-android-task `events` output ("BEGIN<tab>END<tab>ALLDAY<tab>TITLE" lines); lines
    that are not that are skipped. Android's text: untrusted, so only plain fields pass."""
    out = []
    for line in text.splitlines():
        parts = line.split("\t", 3)
        if len(parts) != 4 or parts[2] not in ("0", "1"):
            continue
        begin, end = _ms(parts[0]), _ms(parts[1])
        if begin is None or end is None:
            continue
        title = " ".join(parts[3].split()) or "Event"
        out.append(CalendarEvent(begin, end, parts[2] == "1", title))
    return out


def next_event(events: list[CalendarEvent], now_ms: int) -> CalendarEvent | None:
    """The event to show: the one in progress (the soonest to end), unless another begins
    before it ends, then that one; otherwise the soonest to begin. All-day events and ended
    ones are not shown."""
    live = [e for e in events if not e.all_day and e.end_ms > now_ms]
    running = sorted((e for e in live if e.begin_ms <= now_ms), key=lambda e: e.end_ms)
    upcoming = sorted((e for e in live if e.begin_ms > now_ms), key=lambda e: e.begin_ms)
    if running and not (upcoming and upcoming[0].begin_ms < running[0].end_ms):
        return running[0]
    return upcoming[0] if upcoming else None


def calendar_span(now: datetime.datetime) -> tuple[int, int]:
    """From `now` to the local midnight after tomorrow, in epoch milliseconds (a naive `now`
    is local time)."""
    end = datetime.datetime.combine(now.date() + datetime.timedelta(days=2), datetime.time())
    end = end.replace(tzinfo=now.tzinfo)
    return int(now.timestamp() * 1000), int(end.timestamp() * 1000)


def _when(ms: int, now: datetime.datetime, hm: str) -> str:
    """ "at 14:00", "tomorrow at 09:00" or "Monday at 09:00"."""
    t = datetime.datetime.fromtimestamp(ms / 1000, tz=now.tzinfo)
    days = (t.date() - now.date()).days
    day = "" if days <= 0 else "tomorrow " if days == 1 else weekday(t.date()) + " "
    return "%sat %s" % (day, t.strftime(hm))


def event_line(ev: CalendarEvent, now: datetime.datetime, hm: str) -> str:
    """Today's line for the event: "Design review at 14:00", "... until 15:00" while it is
    on, "... tomorrow at 09:00". `hm` is duo-shell's clock format (timefmt.hm)."""
    title = ev.title if len(ev.title) <= TITLE_MAX else ev.title[: TITLE_MAX - 1] + "…"
    if ev.begin_ms <= now.timestamp() * 1000:
        when = _when(ev.end_ms, now, hm)
        return "%s until %s" % (title, when[3:] if when.startswith("at ") else when)
    return "%s %s" % (title, _when(ev.begin_ms, now, hm))
