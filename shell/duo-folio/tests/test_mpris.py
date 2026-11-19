"""Tests of the media player reader's pure parts."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.mpris import PlayerInfo, choose_player, parse_player

NAME = "org.mpris.MediaPlayer2.fake"


def props(**kw):
    base = {
        "PlaybackStatus": "Playing",
        "Metadata": {
            "xesam:title": "Night Drive",
            "xesam:artist": ["A", "B"],
            "mpris:length": 276_000_000,
        },
        "Position": 161_000_000,
    }
    return base | kw


def info(name, playing=False, title="T"):
    return PlayerInfo(name, title, "", playing, 0.0, 0.0)


class Parse(unittest.TestCase):
    def test_parse_title_artist_length(self):
        p = parse_player(NAME, props())
        self.assertEqual(
            (p.bus_name, p.title, p.artist, p.playing, p.position_s, p.length_s),
            (NAME, "Night Drive", "A, B", True, 161.0, 276.0),
        )

    def test_artist_may_be_a_plain_string(self):
        meta = {"xesam:title": "T", "xesam:artist": "Solo"}
        self.assertEqual(parse_player(NAME, props(Metadata=meta)).artist, "Solo")

    def test_parse_stopped_without_title_is_none(self):
        self.assertIsNone(parse_player(NAME, {"PlaybackStatus": "Stopped", "Metadata": {}}))

    def test_parse_tolerates_missing_position_and_length(self):
        p = parse_player(NAME, {"PlaybackStatus": "Paused", "Metadata": {"xesam:title": "T"}})
        self.assertEqual((p.playing, p.position_s, p.length_s), (False, 0.0, 0.0))
        p = parse_player(NAME, props(Position=None))
        self.assertEqual(p.position_s, 0.0)

    def test_parse_tolerates_junk(self):
        self.assertIsNone(parse_player(NAME, {}))
        p = parse_player(NAME, props(Metadata={"xesam:title": "T", "mpris:length": "x"}))
        self.assertEqual(p.length_s, 0.0)


class Choose(unittest.TestCase):
    def test_choose_prefers_playing(self):
        a, b = info("a", playing=False), info("b", playing=True)
        self.assertEqual(choose_player([a, b]), b)

    def test_choose_two_paused_is_stable_by_name(self):
        a, b = info("a"), info("b")
        self.assertEqual(choose_player([b, a]), a)
        self.assertEqual(choose_player([a, b]), a)

    def test_choose_none_when_empty_or_without_titles(self):
        self.assertIsNone(choose_player([]))
        self.assertIsNone(choose_player([info("a", title="")]))


if __name__ == "__main__":
    unittest.main()
