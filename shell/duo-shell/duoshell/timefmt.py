"""The clock and the dates as the owner has them.

The clock (`clock`): on 24 hours or with AM and PM, as Duo Settings > Date & time
says (GNOME's `org.gnome.desktop.interface clock-format`, so GNOME's own apps
follow it too); not set there, as the session's locale writes it (LC_TIME, Duo
Settings > Language & region): 24-hour in en_GB, hu_HU, de_DE ..., AM and PM in
en_US. AM and PM are written so in every language: some have no words for them,
and duo-wc's taskbar, which shows the same clock, has none.

Dates follow the locale; their formats are strftime / GLib.DateTime.format
strings."""

import locale
import os

try:  # processes that never initialised GTK (the lock screen)
    locale.setlocale(locale.LC_TIME, "")
except locale.Error:
    pass


def uses_24h(t_fmt):
    """True when a nl_langinfo(T_FMT) string shows the hour on 24 hours. Pure."""
    return not any(c in t_fmt for c in ("%I", "%l", "%p", "%P", "%r"))


def month_first(d_fmt):
    """True when a locale writes the month before the day (en_US %m/%d/%y). Pure."""
    d_fmt = d_fmt.replace("%-", "%")
    i, j = d_fmt.find("%d"), d_fmt.find("%m")
    if i < 0 or j < 0:
        i, j = d_fmt.find("%e"), j
    y = d_fmt.find("%Y")
    if 0 <= y < min(i, j) if i >= 0 and j >= 0 else False:  # year first (ISO): day order
        return False
    return 0 <= j < i if i >= 0 and j >= 0 else False


SCHEMA, KEY = "org.gnome.desktop.interface", "clock-format"
FORMATS = ("24h", "12h")
# What the lock screen gets from the shell instead of a D-Bus connection of its own: one of
# FORMATS, or "auto".
ENV = "DUO_CLOCK_FORMAT"
_settings = None  # False: looked, and there is none


def settings():
    """The GSettings object with the clock's format (its "changed::clock-format" says when it
    is another), or None where there is no such schema."""
    global _settings
    if _settings is None:
        _settings = False
        try:
            from gi.repository import Gio

            source = Gio.SettingsSchemaSource.get_default()
            if source is not None and source.lookup(SCHEMA, True) is not None:
                _settings = Gio.Settings.new(SCHEMA)
        except ImportError:
            pass
    return _settings or None


def chosen():
    """ "24h" or "12h" when the owner chose one, None when the locale decides."""
    given = os.environ.get(ENV)
    if given is None:
        s = settings()
        value = s.get_user_value(KEY) if s is not None else None
        given = value.get_string() if value is not None else None
    return given if given in FORMATS else None


def is_24h():
    """Whether the clock is on 24 hours now."""
    choice = chosen()
    return uses_24h(locale.nl_langinfo(locale.T_FMT)) if choice is None else choice == "24h"


def clock(t, h24=None):
    """The time as the clock shows it, "14:05" or "2:05 PM": of a datetime, a GLib.DateTime or
    a time.struct_time. `h24`: on 24 hours or not, instead of what is set."""
    if hasattr(t, "tm_hour"):
        hour, minute = t.tm_hour, t.tm_min
    elif hasattr(t, "get_hour"):
        hour, minute = t.get_hour(), t.get_minute()
    else:
        hour, minute = t.hour, t.minute
    if is_24h() if h24 is None else h24:
        return "%02d:%02d" % (hour, minute)
    return "%d:%02d %s" % (hour % 12 or 12, minute, "AM" if hour < 12 else "PM")


def halves(text):
    """`clock`'s text in two: ("2:05", "PM"), or ("14:05", "")."""
    hm, _space, half = text.partition(" ")
    return hm, half


def date_long(day="%-d"):
    """Weekday, day and month name, in the locale's order."""
    if month_first(locale.nl_langinfo(locale.D_FMT)):
        return "%A, %B " + day
    return "%A, " + day + " %B"


# The full date with the weekday, the way each language of the generated
# locales writes it: (with the year,
# without it). GLib.DateTime.format / strftime strings; %B is the month's
# genitive where the language has one (Polish: "8 listopada").
_FULL_DATES = {
    "en_US": ("%A, %B %-d, %Y", "%A, %B %-d"),
    "en": ("%A %-d %B %Y", "%A %-d %B"),
    "hu": ("%Y. %B %-d., %A", "%B %-d., %A"),
    "de": ("%A, %-d. %B %Y", "%A, %-d. %B"),
    "fr": ("%A %-d %B %Y", "%A %-d %B"),
    "es": ("%A, %-d de %B de %Y", "%A, %-d de %B"),
    "it": ("%A %-d %B %Y", "%A %-d %B"),
    "pt": ("%A, %-d de %B de %Y", "%A, %-d de %B"),
    "nl": ("%A %-d %B %Y", "%A %-d %B"),
    "pl": ("%A, %-d %B %Y", "%A, %-d %B"),
    "sv": ("%A %-d %B %Y", "%A %-d %B"),
    "tr": ("%-d %B %Y %A", "%-d %B %A"),
}


def full_date_formats():
    """full_dates() for the session's LC_TIME."""
    try:
        d_fmt = locale.nl_langinfo(locale.D_FMT)
    except (AttributeError, ValueError):
        d_fmt = ""
    return full_dates(lc_time_name(), d_fmt)


def lc_time_name():
    """The session's LC_TIME locale name (en_GB.UTF-8, hu_HU.UTF-8@mon ...)."""
    try:
        return locale.setlocale(locale.LC_TIME) or ""
    except locale.Error:
        return ""


def full_dates(name, d_fmt=None):
    """The full date with the weekday for locale `name`, longest first: the
    weekday and the date with the year, without the year, then with the
    weekday and the month abbreviated (for a strip that has no room). Pure;
    `d_fmt` (nl_langinfo(D_FMT)) orders the day and month of a language
    not in the table."""
    base = (name or "").split(".")[0].split("@")[0]
    lang = base.split("_")[0]
    pair = _FULL_DATES.get(base) or _FULL_DATES.get(lang)
    if pair is None:
        if month_first(d_fmt or ""):
            pair = ("%A, %B %-d, %Y", "%A, %B %-d")
        else:
            pair = ("%A %-d %B %Y", "%A %-d %B")
    with_year, without = pair
    short = without.replace("%A", "%a").replace("%B", "%b")
    return [with_year, without, short]
