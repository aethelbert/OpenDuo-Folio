"""Today's content rules (pure): the day's words, the Journal's pages as days, the "Next"
list, the calendar's events (the next one, and today's as an agenda), the alarms."""

import datetime
from collections.abc import Callable
from dataclasses import dataclass

from .clips import Clip

Clock = Callable[[datetime.datetime], str]  # writes a time on 12 or 24 hours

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


def day_line(d: datetime.date, weather: str | None) -> str:
    """The line under the clock: "Saturday 12 December", and the weather when it is known."""
    return "%s %s" % (weekday(d), date_line(d, weather))


def _date(iso: str) -> datetime.date | None:
    try:
        return datetime.date.fromisoformat(iso)
    except (TypeError, ValueError):
        return None


def short_date(d: datetime.date) -> str:
    """ "Thu 19 Nov"."""
    return "%s %d %s" % (WEEKDAYS[d.weekday()][:3], d.day, MONTHS[d.month - 1][:3])


def _relative(d: datetime.date | None, today: datetime.date | None) -> str | None:
    if d is None or today is None:
        return None
    return {0: "Today", 1: "Yesterday"}.get((today - d).days)


@dataclass(frozen=True)
class DayRow:
    """A Journal page as a day, for Today's "Days": its weekday ("SAT"), day of the month, and
    a title (pages have none of their own: "Today", "Yesterday", else "Page 4")."""

    number: int
    dow: str
    num: str
    title: str


def day_rows(pages: list[tuple[int, str]], today_iso: str) -> list[DayRow]:
    """`pages` as (number, created) pairs; the rows newest first. Two pages begun on the same
    recent day are told apart by their numbers."""
    today = _date(today_iso)
    created = [c for _, c in pages]
    rows = []
    for number, iso in sorted(pages, reverse=True):
        d = _date(iso)
        title = _relative(d, today)
        if title is None:
            title = "Page %d" % number
        elif created.count(iso) > 1:
            title = "%s · page %d" % (title, number)
        dow = WEEKDAYS[d.weekday()][:3] if d else ""
        rows.append(DayRow(number, dow, str(d.day) if d else "", title))
    return rows


def page_heading(number: int, created: str, today_iso: str) -> tuple[str, str]:
    """The Journal page's heading (title, line under it): ("Today", "Sat 12 Dec · page 3");
    an older page is titled by its weekday."""
    d = _date(created)
    if d is None:
        return ("Page %d" % number, "page %d" % number)
    title = _relative(d, _date(today_iso)) or weekday(d)
    return (title, "%s · page %d" % (short_date(d), number))


def weather_line(lines: tuple[str, str] | None, place_set: bool) -> str | None:
    """duo-shell's weather `lines` (temperature, "sky, place") as "21 \u00b0C clear sky"; `None`
    when no place is set or nothing is known yet."""
    if not place_set or not lines or not lines[0] or lines[0] == "--":
        return None
    sky = (lines[1] or "").split(",")[0].strip().lower()
    return ("%s %s" % (lines[0], sky)).strip()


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


def _midnight(d: datetime.date, tz) -> datetime.datetime:
    return datetime.datetime.combine(d, datetime.time()).replace(tzinfo=tz)


def calendar_span(now: datetime.datetime) -> tuple[int, int]:
    """From today's local midnight (the Agenda lists the morning's events too) to the
    midnight after tomorrow, in epoch milliseconds (a naive `now` is local time)."""
    begin = _midnight(now.date(), now.tzinfo)
    end = _midnight(now.date() + datetime.timedelta(days=2), now.tzinfo)
    return int(begin.timestamp() * 1000), int(end.timestamp() * 1000)


def _at(t: datetime.datetime, now: datetime.datetime, clock: Clock) -> str:
    """ "at 14:00", "tomorrow at 09:00" or "Monday at 09:00"."""
    days = (t.date() - now.date()).days
    day = "" if days <= 0 else "tomorrow " if days == 1 else weekday(t.date()) + " "
    return "%sat %s" % (day, clock(t))


def _when(ms: int, now: datetime.datetime, clock: Clock) -> str:
    return _at(datetime.datetime.fromtimestamp(ms / 1000, tz=now.tzinfo), now, clock)


def _short(title: str) -> str:
    return title if len(title) <= TITLE_MAX else title[: TITLE_MAX - 1] + "…"


def alarm_line(
    rings: list[tuple[datetime.datetime, str]], now: datetime.datetime, clock: Clock
) -> str | None:
    """Today's line for the alarms that will ring (duo-shell's alarmsmodel.will_ring, the
    soonest first): "Alarm at 07:00", "Work tomorrow at 07:00 · 2 more"; None without any."""
    if not rings:
        return None
    when, name = rings[0]
    line = "%s %s" % (_short(name or "Alarm"), _at(when, now, clock))
    return line if len(rings) == 1 else "%s · %d more" % (line, len(rings) - 1)


def event_line(ev: CalendarEvent, now: datetime.datetime, clock: Clock) -> str:
    """Today's line for the event: "Design review at 14:00", "... until 15:00" while it is
    on, "... tomorrow at 09:00". `clock` writes a time (duo-shell's timefmt.clock)."""
    title = _short(ev.title)
    if ev.begin_ms <= now.timestamp() * 1000:
        when = _when(ev.end_ms, now, clock)
        return "%s until %s" % (title, when[3:] if when.startswith("at ") else when)
    return "%s %s" % (title, _when(ev.begin_ms, now, clock))


# -- today's agenda (the canvas's 1 + 2) ---------------------------------------------


def _utc_date(ms: int) -> datetime.date:
    return datetime.datetime.fromtimestamp(ms / 1000, tz=datetime.UTC).date()


def _all_day_on(ev: CalendarEvent, d: datetime.date) -> bool:
    """Android keeps an all-day event as whole UTC days (its own convention), whatever the
    phone's zone: the day is the UTC date, not the local time of `begin`."""
    first, after = _utc_date(ev.begin_ms), _utc_date(ev.end_ms)
    return first <= d < max(after, first + datetime.timedelta(days=1))


def today_events(
    events: list[CalendarEvent], now: datetime.datetime
) -> list[tuple[CalendarEvent, bool]]:
    """Today's events for the Agenda: all-day ones first, then by when they begin; each with
    whether it has ended."""
    day = now.date()
    start = _midnight(day, now.tzinfo).timestamp() * 1000
    end = _midnight(day + datetime.timedelta(days=1), now.tzinfo).timestamp() * 1000
    now_ms = now.timestamp() * 1000
    whole = [e for e in events if e.all_day and _all_day_on(e, day)]
    timed = [e for e in events if not e.all_day and e.begin_ms < end and e.end_ms > start]
    whole.sort(key=lambda e: e.title)
    timed.sort(key=lambda e: (e.begin_ms, e.end_ms))
    return [(e, False) for e in whole] + [(e, e.end_ms <= now_ms) for e in timed]


def agenda_time(ev: CalendarEvent, now: datetime.datetime, clock: Clock) -> str:
    """The Agenda's time column: "14:00", "All day", or "until 11:00" for one that began
    before today. `clock` writes a time (duo-shell's timefmt.clock)."""
    start = _midnight(now.date(), now.tzinfo).timestamp() * 1000
    end = start + 24 * 3600 * 1000
    if ev.all_day or (ev.begin_ms < start and ev.end_ms >= end):
        return "All day"
    if ev.begin_ms < start:
        until = datetime.datetime.fromtimestamp(ev.end_ms / 1000, tz=now.tzinfo)
        return "until " + clock(until)
    return clock(datetime.datetime.fromtimestamp(ev.begin_ms / 1000, tz=now.tzinfo))


def next_and_todo(
    event: str | None, tasks: list[Clip]
) -> tuple[str | None, Clip | None, Clip | None]:
    """The Journal's "Next" and "To do" cards from the next event's line and the open tasks
    (newest first): Next is the event, else the first task; To do is the first task that is
    not Next. Returns (event line, Next's task, To do's task)."""
    if event:
        return (event, None, tasks[0] if tasks else None)
    return (None, tasks[0] if tasks else None, tasks[1] if len(tasks) > 1 else None)
