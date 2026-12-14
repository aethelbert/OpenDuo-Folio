"""The volume keys' rules (pure; tests/test_volume.py).

duo-wc never delivers the volume keys to a client: it announces them on its
event stream (`volume_key`: `up` / `down` / `mute`, `pressed` / `released`,
the panel for the display or none while the screen is dark). The shell
changes the default sink's volume with pactl (PipeWire's software volume;
the hardware gains are fixed by the UCM profile) and shows it.

- A step is 5 % on the 5 % grid: from 27 % up goes to 30 %, down to 25 %.
- The per cent are pactl's (its cubic scale), as they are for headphones and
  any other output. Only the phone's own speakers have a curve of their own:
  they are quiet, and pactl's takes 18 dB off half way up; here it is 6
  (the amplitude itself).
  Settings has the same curve (duosettings/system.py).
- Never above 100 %: more would only clip in software.
- Down at the bottom mutes (volume 0 and muted); up unmutes, one step up.
- Mute (a plugged keyboard's key) toggles; unmuting at 0 % gives 5 %.
- Held: one step at once, the next after 400 ms, then every 100 ms, at most
  60 steps per press (a release the shell never got cannot run away).
"""

import json
import math

STEP = 0.05
MAX = 1.0
REPEAT_DELAY_MS = 400
REPEAT_EVERY_MS = 100
REPEAT_MAX = 60
# The UCM's name for the phone's speakers (not a call's: those are other sinks).
SPEAKERS = "alsa_output.platform-sound.HiFi__Speaker__sink"
FULL = 65536  # pactl's 100 %


def kept(level, sink):
    """pactl's volume (0 to 1) for what is shown as `level`."""
    return level ** (1 / 3) if sink == SPEAKERS else level


def read_level(sink, text):
    """The (volume, muted) to show for `sink`, from `pactl -f json list sinks`;
    None without it."""
    try:
        found = next(s for s in json.loads(text) if s["name"] == sink)
        volume = max(side["value"] for side in found["volume"].values()) / FULL
        muted = bool(found["mute"])
    except (ValueError, KeyError, TypeError, StopIteration):
        return None
    return round(volume**3 if sink == SPEAKERS else volume, 3), muted


def _grid(units):
    return round(min(MAX, max(0.0, units * STEP)), 2)


def step(volume, muted, key):
    """The (volume, muted) after one press of `key` (up, down, mute)."""
    units = volume / STEP
    if key == "up":
        return _grid(math.floor(units + 1e-6) + 1), False
    if key == "down":
        if muted:
            return _grid(math.ceil(units - 1e-6)), True
        new = _grid(math.ceil(units - 1e-6) - 1)
        return new, new <= 0.0
    if key == "mute":
        if muted:
            return (volume if volume > 0 else STEP), False
        return volume, True
    return volume, muted


def commands(before, after, sink):
    """The pactl calls that take `sink` from `before` to `after`
    ((volume, muted) each)."""
    out = []
    if after[0] != before[0]:
        out.append(["pactl", "set-sink-volume", sink, "%.2f%%" % (kept(after[0], sink) * 100)])
    if after[1] != before[1]:
        out.append(["pactl", "set-sink-mute", sink, "1" if after[1] else "0"])
    return out


def icon_name(volume, muted):
    """The symbolic icon for a level."""
    if muted or volume <= 0:
        return "audio-volume-muted-symbolic"
    if volume < 0.34:
        return "audio-volume-low-symbolic"
    if volume < 0.67:
        return "audio-volume-medium-symbolic"
    return "audio-volume-high-symbolic"


def percent(volume):
    return int(round(volume * 100))
