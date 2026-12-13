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
    agenda_time,
    alarm_line,
    calendar_span,
    date_line,
    day_line,
    day_rows,
    event_line,
    next_and_todo,
    next_event,
    page_heading,
    parse_events,
    today_events,
    weather_line,
    weekday,
)


def hours_24(t):
    return t.strftime("%H:%M")


def hours_12(t):
    return t.strftime("%-I:%M %p")


def clip(name, done=False):
    return Clip(
        name, 1, "2026-11-19", [Stroke("s", tokens.PEN_INK, 0.004, [Point(0.1, 0.1)])], done
    )


class Text(unittest.TestCase):
    def test_weekday_and_date_line(self):
        d = datetime.date(2026, 11, 19)
        self.assertEqual(weekday(d), "Thursday")
        self.assertEqual(date_line(d, "21° clear"), "19 November · 21° clear")
        self.assertEqual(date_line(d, None), "19 November")
        self.assertEqual(day_line(d, None), "Thursday 19 November")
        self.assertEqual(day_line(d, "21° clear"), "Thursday 19 November · 21° clear")


class Days(unittest.TestCase):
    """The Journal's pages as days (the canvas's 1 + 2: Today's "Days" tab)."""

    def test_newest_first_with_today_named(self):
        rows = day_rows([(1, "2026-12-10"), (2, "2026-12-11"), (3, "2026-12-12")], "2026-12-12")
        self.assertEqual([r.number for r in rows], [3, 2, 1])
        self.assertEqual((rows[0].dow, rows[0].num, rows[0].title), ("Sat", "12", "Today"))
        self.assertEqual(rows[1].title, "Yesterday")
        self.assertEqual((rows[2].dow, rows[2].title), ("Thu", "Page 1"))

    def test_two_pages_today_are_told_apart_and_an_odd_date_is_shown_bare(self):
        rows = day_rows([(4, "2026-12-12"), (5, "2026-12-12"), (6, "someday")], "2026-12-12")
        self.assertEqual([r.title for r in rows], ["Page 6", "Today · page 5", "Today · page 4"])
        self.assertEqual((rows[0].dow, rows[0].num), ("", ""))

    def test_the_page_heading(self):
        today = "2026-12-12"
        self.assertEqual(page_heading(3, today, today), ("Today", "Sat 12 Dec · page 3"))
        self.assertEqual(page_heading(2, "2026-12-11", today), ("Yesterday", "Fri 11 Dec · page 2"))
        self.assertEqual(page_heading(1, "2026-11-19", today), ("Thursday", "Thu 19 Nov · page 1"))
        self.assertEqual(page_heading(7, "?", today), ("Page 7", "page 7"))


class Weather(unittest.TestCase):
    def test_weather_line(self):
        self.assertEqual(
            weather_line(("21 \u00b0C", "Clear sky, Lisbon"), True), "21 \u00b0C clear sky"
        )
        self.assertEqual(weather_line(("21 \u00b0C", ""), True), "21 \u00b0C")
        # the station says nothing of the sky: not "unknown", and not the place's name
        self.assertEqual(weather_line(("21 \u00b0C", ", Lisbon"), True), "21 \u00b0C")
        self.assertIsNone(weather_line(("21 \u00b0C", "Clear"), False))
        self.assertIsNone(weather_line(("--", ""), True))
        self.assertIsNone(weather_line(None, True))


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

    def test_calendar_span_runs_from_this_midnight_to_the_one_after_tomorrow(self):
        now, _ = at(2026, 12, 12, 22, 30)
        _, begin_ms = at(2026, 12, 12, 0, 0)
        _, end_ms = at(2026, 12, 14, 0, 0)
        self.assertEqual(calendar_span(now), (begin_ms, end_ms))

    def test_event_line(self):
        now, now_ms = at(2026, 12, 12, 10, 0)
        hm = hours_24
        today = event(now_ms + 4 * HOUR, now_ms + 5 * HOUR)
        self.assertEqual(event_line(today, now, hm), "Design review at 14:00")
        running = event(now_ms - HOUR, now_ms + 5 * HOUR)
        self.assertEqual(event_line(running, now, hm), "Design review until 15:00")
        tomorrow = event(now_ms + 23 * HOUR, now_ms + 24 * HOUR)
        self.assertEqual(event_line(tomorrow, now, hm), "Design review tomorrow at 09:00")
        overnight = event(now_ms - HOUR, now_ms + 23 * HOUR)
        self.assertEqual(event_line(overnight, now, hm), "Design review until tomorrow at 09:00")
        self.assertEqual(event_line(today, now, hours_12), "Design review at 2:00 PM")

    def test_alarm_line(self):
        now, _ = at(2026, 12, 12, 22, 30)
        tonight = now.replace(hour=23, minute=15)
        morning = now.replace(day=13, hour=7, minute=0)
        monday = now.replace(day=14, hour=6, minute=30)
        self.assertIsNone(alarm_line([], now, hours_24))
        self.assertEqual(alarm_line([(tonight, "")], now, hours_24), "Alarm at 23:15")
        line = alarm_line([(morning, "Work"), (monday, ""), (monday, "Gym")], now, hours_12)
        self.assertEqual(line, "Work tomorrow at 7:00 AM · 2 more")
        self.assertEqual(alarm_line([(monday, "")], now, hours_24), "Alarm Monday at 06:30")

    def test_a_long_title_is_cut(self):
        now, now_ms = at(2026, 12, 12, 10, 0)
        line = event_line(event(now_ms + HOUR, now_ms + 2 * HOUR, "a" * 60), now, hours_24)
        self.assertEqual(line, "a" * 39 + "\u2026 at 11:00")


def ms(*args):
    return at(*args)[1]


class Agenda(unittest.TestCase):
    """Today's events in order (the "Agenda" tab), and the Journal's Next and To do cards
    (the canvas's 1 + 2)."""

    def setUp(self):
        self.now = at(2026, 12, 12, 10, 24)[0]

    def test_today_in_order_all_day_first_ended_marked_tomorrow_left_out(self):
        events = [
            event(ms(2026, 12, 12, 14, 0), ms(2026, 12, 12, 15, 0), "Design review"),
            event(ms(2026, 12, 12, 9, 30), ms(2026, 12, 12, 9, 45), "Stand-up"),
            event(ms(2026, 12, 13, 9, 0), ms(2026, 12, 13, 10, 0), "Tomorrow"),
            event(ms(2026, 12, 12, 0, 0), ms(2026, 12, 13, 0, 0), "Holiday", all_day=True),
            event(ms(2026, 12, 11, 22, 0), ms(2026, 12, 12, 11, 0), "Overnight"),
        ]
        got = [(e.title, past) for e, past in today_events(events, self.now)]
        self.assertEqual(
            got,
            [
                ("Holiday", False),
                ("Overnight", False),
                ("Stand-up", True),
                ("Design review", False),
            ],
        )
        self.assertEqual(today_events([], self.now), [])

    def test_the_time_column(self):
        hm = hours_24
        two = event(ms(2026, 12, 12, 14, 0), ms(2026, 12, 12, 15, 0))
        self.assertEqual(agenda_time(two, self.now, hm), "14:00")
        whole = event(ms(2026, 12, 12, 0, 0), ms(2026, 12, 13, 0, 0), all_day=True)
        self.assertEqual(agenda_time(whole, self.now, hm), "All day")
        overnight = event(ms(2026, 12, 11, 22, 0), ms(2026, 12, 12, 11, 0))
        self.assertEqual(agenda_time(overnight, self.now, hm), "until 11:00")

    def test_next_is_the_event_else_a_task_and_to_do_the_task_after(self):
        a, b = clip("a"), clip("b")
        line = "Design review at 14:00"
        self.assertEqual(next_and_todo(line, [a, b]), (line, None, a))
        self.assertEqual(next_and_todo(None, [a, b]), (None, a, b))
        self.assertEqual(next_and_todo(None, [a]), (None, a, None))
        self.assertEqual(next_and_todo(None, []), (None, None, None))


if __name__ == "__main__":
    unittest.main()
