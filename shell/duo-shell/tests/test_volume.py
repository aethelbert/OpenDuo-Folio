import json
import math
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from duoshell import volume  # noqa: E402

HEADPHONES = "bluez_output.headphones.1"


def sinks(name, value, muted=False):
    """What `pactl -f json list sinks` says of an output, beside another one."""
    other = {"name": "other", "mute": True, "volume": {"mono": {"value": 1}}}
    sides = {side: {"value": value} for side in ("front-left", "front-right")}
    return json.dumps([other, {"name": name, "mute": muted, "volume": sides}])


class Read(unittest.TestCase):
    def test_headphones_show_what_is_set(self):
        self.assertEqual(volume.read_level(HEADPHONES, sinks(HEADPHONES, 32768)), (0.5, False))
        self.assertEqual(volume.read_level(HEADPHONES, sinks(HEADPHONES, 65536, True)), (1.0, True))

    def test_the_speakers_have_their_own_curve(self):
        # half way up is 6 dB under full, not 18
        self.assertEqual(
            volume.read_level(volume.SPEAKERS, sinks(volume.SPEAKERS, 52016)), (0.5, False)
        )
        self.assertAlmostEqual(60 * math.log10(volume.kept(0.5, volume.SPEAKERS)), -6.02, 2)
        for sink in (volume.SPEAKERS, HEADPHONES):
            self.assertEqual((volume.kept(0.0, sink), volume.kept(1.0, sink)), (0.0, 1.0))

    def test_what_is_set_is_read_back(self):
        for sink in (volume.SPEAKERS, HEADPHONES):
            for units in range(21):
                level = round(units * volume.STEP, 2)
                value = round(volume.kept(level, sink) * 65536)
                self.assertEqual(volume.read_level(sink, sinks(sink, value)), (level, False))

    def test_nothing_to_read(self):
        self.assertIsNone(volume.read_level("gone", sinks(HEADPHONES, 1)))
        self.assertIsNone(volume.read_level(HEADPHONES, "Connection refused"))
        self.assertIsNone(volume.read_level("a", '[{"name": "a", "mute": false, "volume": {}}]'))


class Step(unittest.TestCase):
    def test_up_and_down_on_the_grid(self):
        self.assertEqual(volume.step(0.30, False, "up"), (0.35, False))
        self.assertEqual(volume.step(0.30, False, "down"), (0.25, False))
        self.assertEqual(volume.step(0.27, False, "up"), (0.30, False))
        self.assertEqual(volume.step(0.27, False, "down"), (0.25, False))

    def test_never_above_full(self):
        self.assertEqual(volume.step(0.98, False, "up"), (1.0, False))
        self.assertEqual(volume.step(1.0, False, "up"), (1.0, False))
        self.assertEqual(volume.step(1.4, False, "up"), (1.0, False))

    def test_the_bottom_mutes_and_up_unmutes(self):
        self.assertEqual(volume.step(0.05, False, "down"), (0.0, True))
        self.assertEqual(volume.step(0.0, True, "down"), (0.0, True))
        self.assertEqual(volume.step(0.0, True, "up"), (0.05, False))
        self.assertEqual(volume.step(0.40, True, "up"), (0.45, False))

    def test_mute_toggles(self):
        self.assertEqual(volume.step(0.40, False, "mute"), (0.40, True))
        self.assertEqual(volume.step(0.40, True, "mute"), (0.40, False))
        self.assertEqual(volume.step(0.0, True, "mute"), (0.05, False))

    def test_a_held_key_walks_the_whole_range(self):
        v, m = 0.30, False
        for _ in range(volume.REPEAT_MAX):
            v, m = volume.step(v, m, "down")
        self.assertEqual((v, m), (0.0, True))
        for _ in range(volume.REPEAT_MAX):
            v, m = volume.step(v, m, "up")
        self.assertEqual((v, m), (1.0, False))


class Commands(unittest.TestCase):
    def test_only_what_changed(self):
        self.assertEqual(volume.commands((0.30, False), (0.30, False), HEADPHONES), [])
        self.assertEqual(
            volume.commands((0.30, False), (0.35, False), HEADPHONES),
            [["pactl", "set-sink-volume", HEADPHONES, "35.00%"]],
        )
        self.assertEqual(
            volume.commands((0.30, False), (0.35, False), volume.SPEAKERS),
            [["pactl", "set-sink-volume", volume.SPEAKERS, "70.47%"]],
        )
        self.assertEqual(
            volume.commands((0.05, False), (0.0, True), HEADPHONES),
            [
                ["pactl", "set-sink-volume", HEADPHONES, "0.00%"],
                ["pactl", "set-sink-mute", HEADPHONES, "1"],
            ],
        )

    def test_icons(self):
        self.assertEqual(volume.icon_name(0.4, True), "audio-volume-muted-symbolic")
        self.assertEqual(volume.icon_name(0.0, False), "audio-volume-muted-symbolic")
        self.assertEqual(volume.icon_name(0.2, False), "audio-volume-low-symbolic")
        self.assertEqual(volume.icon_name(0.5, False), "audio-volume-medium-symbolic")
        self.assertEqual(volume.icon_name(0.9, False), "audio-volume-high-symbolic")
        self.assertEqual(volume.percent(0.35), 35)


if __name__ == "__main__":
    unittest.main()
