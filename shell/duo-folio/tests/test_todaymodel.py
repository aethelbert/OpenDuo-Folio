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
    NextList,
    date_line,
    is_message,
    messages_slab,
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


if __name__ == "__main__":
    unittest.main()
