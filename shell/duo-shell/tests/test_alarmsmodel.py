import datetime
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from duoshell import alarmsmodel as m  # noqa: E402

CLOCKS = {"id": 3, "app_id": "org.gnome.clocks", "placement": {"output": "DSI-1"}}
OTHER = {"id": 4, "app_id": "org.gnome.TextEditor", "placement": {"output": "DSI-2"}}


def alarm(name, ring_time=None, **more):
    """One as gnome-clocks 48 writes it (alarm-item.vala, serialize)."""
    out = {"name": name, "id": "x", "hour": 7, "minute": 0, "days": [1, 2], **more}
    return out if ring_time is None else {**out, "ring_time": ring_time}


class WillRing(unittest.TestCase):
    TZ = datetime.timezone(datetime.timedelta(hours=11))
    NOW = datetime.datetime(2026, 12, 13, 18, 30, tzinfo=TZ)

    def rings(self, alarms):
        out = m.will_ring(alarms, self.NOW, self.TZ)
        return [(when.strftime("%d %H:%M"), name) for when, name in out]

    def test_those_switched_on_the_soonest_first(self):
        alarms = [
            alarm("Work", "2026-12-14T07:00:00+11"),
            alarm("Off"),
            alarm("", "2026-12-13T21:15:00+11"),
        ]
        self.assertEqual(self.rings(alarms), [("13 21:15", ""), ("14 07:00", "Work")])

    def test_another_zone_and_utc_are_the_phones_time(self):
        self.assertEqual(
            self.rings([alarm("a", "2026-12-13T20:00:00Z"), alarm("b", "2026-12-13T21:30:00+01")]),
            [("14 07:00", "a"), ("14 07:30", "b")],
        )

    def test_past_ones_and_nonsense_are_left_out(self):
        self.assertEqual(self.rings([alarm("Nap", "2026-12-13T18:00:00+11")]), [])
        for bad in (None, {}, [None, "x", {"ring_time": 5}, {"ring_time": "soon"}]):
            self.assertEqual(self.rings(bad), [])


class Plan(unittest.TestCase):
    def test_no_window_launches(self):
        self.assertEqual(m.plan([], False), "launch")
        self.assertEqual(m.plan(None, False), "launch")
        self.assertEqual(m.plan([OTHER], True), "launch")

    def test_an_open_window_is_closed_first(self):
        self.assertEqual(m.plan([OTHER, CLOCKS], False), "close")

    def test_a_ringing_alarm_is_never_closed(self):
        self.assertEqual(m.plan([CLOCKS], True), "front")

    def test_clocks_windows(self):
        self.assertEqual(m.clocks_windows([OTHER, CLOCKS]), [CLOCKS])


if __name__ == "__main__":
    unittest.main()
