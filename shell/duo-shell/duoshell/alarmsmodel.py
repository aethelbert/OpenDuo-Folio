"""GNOME Clocks' alarms: which will ring (`will_ring`), and tapping a clock
(the status bar's, the home screen's), which opens Clocks on its Alarms page
(pure, tests/test_alarmsmodel.py; Shell.open_alarms does it).

The alarms are in GSettings (org.gnome.clocks `alarms`, aa{sv}). One that is
switched on has a `ring_time`, when it rings next (ISO 8601; a snooze moves
it), one that is off has none: gnome-clocks 48's alarm-item.vala.

Clocks 48 has no command line option, D-Bus method or exported action for a
page: its window's page switch ("set-page", Alt+2) is a widget action that
is not on the bus. What it has is its state: a window takes its page from
GSettings (org.gnome.clocks.state.window `panel-id`) when the window is
made, and writes the page it shows back there when it closes. So:

- Clocks not running, or running in the background without a window (the
  session starts it that way when alarms are set): `panel-id` = alarm, then
  Clocks is launched like any app (its desktop file: D-Bus activation, the
  activation token, the panel tapped); its new window opens on Alarms;
- a Clocks window is up: it is asked to close (duo-wc's close_window, as
  its X in the overview; Clocks stays running), and once it is gone, the
  same as above: the window comes back on Alarms, on the panel tapped;
- an alarm is ringing (Clocks' urgent notification is there): its window
  only comes to the front, so the ringing alarm is never closed.
"""

import datetime

SCHEMA = "org.gnome.clocks"
ALARMS_KEY = "alarms"
APP_ID = "org.gnome.clocks"
DESKTOP_ID = "org.gnome.clocks.desktop"
STATE_SCHEMA = "org.gnome.clocks.state.window"
PAGE_KEY = "panel-id"
PAGE = "alarm"
CLOSE_WAIT_S = 3.0  # how long a window may take to close
SETTLE_S = 0.3  # then Clocks' own write of its page lands first


def will_ring(alarms, now, tz=None):
    """[(when, name)] of the alarms still to ring after `now` (an aware datetime), the
    soonest first, each `when` in `tz` (None: the phone's, with that day's summer time).
    `alarms`: the setting, unpacked."""
    out = []
    for alarm in alarms if isinstance(alarms, list) else []:
        text = alarm.get("ring_time") if isinstance(alarm, dict) else None
        try:
            when = datetime.datetime.fromisoformat(text)
        except (TypeError, ValueError):
            continue
        when = when.astimezone(tz)  # one without a zone is local time
        if when > now:
            out.append((when, " ".join(str(alarm.get("name") or "").split())))
    return sorted(out)


def clocks_windows(windows):
    return [w for w in windows or [] if w.get("app_id") == APP_ID]


def plan(windows, alarm_ringing):
    """'launch' (set the page, start), 'close' (close the window first, then
    launch) or 'front' (bring the ringing alarm's window forward)."""
    if not clocks_windows(windows):
        return "launch"
    return "front" if alarm_ringing else "close"
