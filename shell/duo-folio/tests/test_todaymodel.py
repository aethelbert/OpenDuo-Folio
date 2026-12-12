"""Tests of Today's content rules (pure)."""

import datetime
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import tokens
from duofolio.clips import Clip
from duofolio.strokes import Point, Stroke
from duofolio.todaymodel import (
    CalendarEvent,
    NextList,
    calendar_span,
    date_line,
    event_line,
    is_message,
    messages_slab,
    next_event,
    parse_events,
    weather_line,
    weekday,
)


class Note:
    def __init__(self, hints, summary="", body=""):
        self.hints, self.summary, self.body = hints, summary, body


def clip(name, done=False):
    return Clip(name, 1, "2026-11-19", [Stroke("s", tokens.INK, 0.004, [Point(0.1, 0.1)])], done)


class Text(unittest.TestCase):
    def test_weekday_and_date_line(self):
        d = datetime.date(2026, 11, 19)
        self.assertEqual(weekday(d), "Thursday")
        self.assertEqual(date_line(d, "21° clear"), "19 November · 21° clear")
        self.assertEqual(date_line(d, None), "19 November")


class Weather(unittest.TestCase):
    def test_weather_line(self):
        self.assertEqual(
            weather_line(("21 \u00b0C", "Clear sky, Lisbon"), True), "21 \u00b0C clear sky"
        )
        self.assertEqual(weather_line(("21 \u00b0C", ""), True), "21 \u00b0C")
        self.assertIsNone(weather_line(("21 \u00b0C", "Clear"), False))
        self.assertIsNone(weather_line(("--", ""), True))
        self.assertIsNone(weather_line(None, True))


class Messages(unittest.TestCase):
    def test_is_message(self):
        for category, want in [
            ("im.received", True),
            ("im", True),
            ("sms", True),
            ("sms.received", True),
            ("email", False),
            ("email.arrived", False),
            ("imaginary", False),
        ]:
            self.assertEqual(is_message({"category": category}), want, category)
        self.assertFalse(is_message({}))
        self.assertFalse(is_message({"category": 5}))

    def test_messages_slab_counts_and_names_the_newest(self):
        notes = [
            Note({"category": "email"}, "Newsletter", "hello"),
            Note({"category": "im.received"}, "Mira", "leaving work at 5, ok?"),
            Note({"category": "sms"}, "Theo", "photos"),
        ]
        slab = messages_slab(notes)
        self.assertEqual(
            (slab.count, slab.sender, slab.text), (2, "Mira", "leaving work at 5, ok?")
        )
        self.assertIsNone(messages_slab([notes[0]]))
        self.assertIsNone(messages_slab([]))


class Next(unittest.TestCase):
    def test_next_list_grace(self):
        older, newer = clip("older"), clip("newer")
        clips = [newer, older]  # newest first, as ClipStore.items()
        n = NextList(limit=2)
        newer.done = True
        n.tick("newer", 0.0)
        self.assertEqual(
            [(c.id, s) for c, s in n.visible(clips, 4.9)], [("newer", True), ("older", False)]
        )
        self.assertEqual([(c.id, s) for c, s in n.visible(clips, 5.1)], [("older", False)])
        n.untick("newer")
        newer.done = False
        self.assertEqual(
            [(c.id, s) for c, s in n.visible(clips, 6.0)], [("newer", False), ("older", False)]
        )

    def test_limit(self):
        clips = [clip("c%d" % i) for i in range(4)]
        self.assertEqual(len(NextList(limit=2).visible(clips, 0.0)), 2)

    def test_done_clips_never_ticked_here_stay_hidden(self):
        done = clip("old", done=True)
        self.assertEqual(NextList().visible([done], 0.0), [])


UTC = datetime.UTC
HOUR = 3600 * 1000


def at(*args):
    """A moment in UTC (the tests' own zone), and its epoch milliseconds."""
    t = datetime.datetime(*args, tzinfo=UTC)
    return t, int(t.timestamp() * 1000)


def event(begin, end, title="Design review", all_day=False):
    return CalendarEvent(begin, end, all_day, title)


class Calendar(unittest.TestCase):
    """The next event from Android's calendar (Outlook's synced ones), under Today's date
    (duo2-android-task `events`; the owner, 2026-12-12)."""

    def test_parse_events(self):
        text = (
            "1765540800000\t1765544400000\t0\tDesign review\n"
            "1765584000000\t1765670400000\t1\tHoliday\n"
            "\n"
            "nonsense\n"
            "12a\t2\t0\tbad begin\n"
            "1\t2\t7\tbad all-day\n"
            "1\t2\t0\t\n"
            "3\t4\t0\t  Lunch,   then\ta walk  \n"
        )
        self.assertEqual(
            parse_events(text),
            [
                CalendarEvent(1765540800000, 1765544400000, False, "Design review"),
                CalendarEvent(1765584000000, 1765670400000, True, "Holiday"),
                CalendarEvent(1, 2, False, "Event"),
                CalendarEvent(3, 4, False, "Lunch, then a walk"),
            ],
        )
        self.assertEqual(parse_events(""), [])

    def test_next_event_skips_all_day_and_ended_ones(self):
        _, now = at(2026, 12, 12, 10, 0)
        ended = event(now - 2 * HOUR, now - HOUR, "Stand-up")
        all_day = event(now - 10 * HOUR, now + 14 * HOUR, "Holiday", all_day=True)
        later = event(now + 4 * HOUR, now + 5 * HOUR, "Later")
        soon = event(now + HOUR, now + 2 * HOUR, "Soon")
        self.assertEqual(next_event([ended, all_day, later, soon], now), soon)
        self.assertIsNone(next_event([ended, all_day], now))
        self.assertIsNone(next_event([], now))

    def test_an_event_in_progress_until_another_begins(self):
        _, now = at(2026, 12, 12, 10, 0)
        meeting = event(now - HOUR, now + HOUR, "Meeting")
        after = event(now + HOUR, now + 2 * HOUR, "After")
        self.assertEqual(next_event([after, meeting], now), meeting)
        # a long block (a working day) does not hide a meeting that begins during it
        day = event(now - 2 * HOUR, now + 7 * HOUR, "Focus time")
        review = event(now + 4 * HOUR, now + 5 * HOUR, "Review")
        self.assertEqual(next_event([day, review], now), review)

    def test_calendar_span_runs_to_the_midnight_after_tomorrow(self):
        now, now_ms = at(2026, 12, 12, 22, 30)
        _, end_ms = at(2026, 12, 14, 0, 0)
        self.assertEqual(calendar_span(now), (now_ms, end_ms))

    def test_event_line(self):
        now, now_ms = at(2026, 12, 12, 10, 0)
        hm = "%H:%M"
        today = event(now_ms + 4 * HOUR, now_ms + 5 * HOUR)
        self.assertEqual(event_line(today, now, hm), "Design review at 14:00")
        running = event(now_ms - HOUR, now_ms + 5 * HOUR)
        self.assertEqual(event_line(running, now, hm), "Design review until 15:00")
        tomorrow = event(now_ms + 23 * HOUR, now_ms + 24 * HOUR)
        self.assertEqual(event_line(tomorrow, now, hm), "Design review tomorrow at 09:00")
        overnight = event(now_ms - HOUR, now_ms + 23 * HOUR)
        self.assertEqual(event_line(overnight, now, hm), "Design review until tomorrow at 09:00")
        self.assertEqual(event_line(today, now, "%-I:%M %p"), "Design review at 2:00 PM")

    def test_a_long_title_is_cut(self):
        now, now_ms = at(2026, 12, 12, 10, 0)
        line = event_line(event(now_ms + HOUR, now_ms + 2 * HOUR, "a" * 60), now, "%H:%M")
        self.assertEqual(line, "a" * 39 + "\u2026 at 11:00")


if __name__ == "__main__":
    unittest.main()
