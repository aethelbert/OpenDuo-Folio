"""How the clock is written: on 24 hours, with AM and PM, or as the region has it (Settings > Date
& time; pure but for `settings`, tests/test_clockformat.py).

It is GNOME's setting (org.gnome.desktop.interface `clock-format`), so GNOME's apps follow it;
Folio's screens, the lock screen and duo-wc's taskbar do through the shell (duo-shell's
duoshell/timefmt.py, which reads it the same way). Not set, the region decides (LC_TIME)."""

import locale

SCHEMA, KEY = "org.gnome.desktop.interface", "clock-format"
CHOICES = (
    ("auto", "As the region has it"),
    ("24h", "24 hours"),
    ("12h", "AM and PM"),
)


def settings():
    """The GSettings object, or None where there is no such schema."""
    from gi.repository import Gio

    source = Gio.SettingsSchemaSource.get_default()
    if source is None or source.lookup(SCHEMA, True) is None:
        return None
    return Gio.Settings.new(SCHEMA)


def chosen(s):
    """The choice now: "auto", "24h" or "12h"."""
    value = s.get_user_value(KEY) if s is not None else None
    word = value.get_string() if value is not None else "auto"
    return word if word in ("24h", "12h") else "auto"


def choose(s, word):
    if word == "auto":
        s.reset(KEY)
    else:
        s.set_string(KEY, word)


def region_24h(t_fmt=None):
    """Whether the region's times (nl_langinfo(T_FMT)) are on 24 hours."""
    t_fmt = locale.nl_langinfo(locale.T_FMT) if t_fmt is None else t_fmt
    return not any(c in t_fmt for c in ("%I", "%l", "%p", "%P", "%r"))


def text(hour, minute, word, t_fmt=None):
    """The time as it will be shown: "17:55" or "5:55 PM"."""
    if word == "24h" or (word == "auto" and region_24h(t_fmt)):
        return "%02d:%02d" % (hour, minute)
    return "%d:%02d %s" % (hour % 12 or 12, minute, "AM" if hour < 12 else "PM")
