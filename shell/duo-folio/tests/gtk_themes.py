"""Folio's screens change with the theme while they are open: the Journal and Today in each of
Settings' themes, light and dark. One picture per theme in $OUT (light left, dark right)."""

import datetime
import math
import os
import pathlib
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, os.path.join(HERE, "..", "..", "duo-settings"))

import cairo  # noqa: E402
from gtkutil import colours, has_colour, render, spin  # noqa: E402

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, Gtk  # noqa: E402

from duofolio import style, tokens  # noqa: E402
from duofolio.clips import Clip, ClipStore  # noqa: E402
from duofolio.hinge import HingeStore  # noqa: E402
from duofolio.journalstore import JournalStore  # noqa: E402
from duofolio.journalview import JournalView  # noqa: E402
from duofolio.settings import SettingsStore  # noqa: E402
from duofolio.strokes import Point, Stroke  # noqa: E402
from duofolio.todaymodel import day_rows  # noqa: E402
from duofolio.todayview import TodayView  # noqa: E402
from duosettings import colourprefs as cp  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
W, H = tokens.px(432), tokens.px(608)
DAY = "2026-12-12"
failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


def wave(name, x0, y0, colour=tokens.PEN_INK, n=40):
    pts = [Point(x0 + i * 0.013, y0 + 0.02 * math.sin(i / 2.0)) for i in range(n)]
    return Stroke(name, colour, 0.006, pts)


def window(view):
    w = Gtk.Window()
    w.set_default_size(W, H)
    w.set_child(view)
    w.present()
    for _ in range(40):
        spin(50)
        if view.get_width() > 0:
            break
    return w


root = pathlib.Path(tempfile.mkdtemp(prefix="folio-themes-"))
path = str(root / "colours.json")
provider = Gtk.CssProvider()
provider.load_from_data(style.css().encode())
Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), provider, style.PRIORITY)
pocket = HingeStore(root / "hinge.json")
pocket.add_event("event:1:Design review", "14:00", "Design review")
journal = JournalView(
    JournalStore(root / "journal", today=lambda: DAY),
    SettingsStore(root / "settings.json"),
    ClipStore(root / "tasks.json"),
    ClipStore(root / "pins.json"),
    lambda: None,
    autosave_ms=50,
    today=lambda: DAY,
    hinge=pocket,
    glance=True,
)
ink = [
    wave("a", 0.1, 0.12),
    wave("b", 0.1, 0.2, n=52),
    wave("c", 0.1, 0.32, tokens.INK_TIDE, 30),
    wave("d", 0.1, 0.4, tokens.INK_AMBER, 44),
]
journal.page.strokes.extend(ink)
task = Clip("t", 1, DAY, [wave("t", 0.1, 0.1)])
journal.set_glance("Design review at 14:00", None, task)
today = TodayView()
windows = [window(journal), window(today)]


def fill_today():
    today.set_clock("10:24")
    today.set_day(datetime.date(2026, 12, 12), "21° clear")
    today.set_event("Design review at 14:00")
    pages = [(1, "2026-12-10"), (2, "2026-12-11"), (3, DAY)]
    today.set_days(day_rows(pages, DAY), {3: ink, 2: ink[:1], 1: []}, 3)


for name in cp.THEMES:
    both = cairo.ImageSurface(cairo.FORMAT_ARGB32, 4 * W, H)
    cr = cairo.Context(both)
    for i, scheme in enumerate(cp.SCHEMES):
        cp.save(cp.Look(name, scheme), path)
        tokens.apply_colours(path)
        provider.load_from_data(style.css().encode())
        journal.look_changed()
        fill_today()
        spin(300)
        for k, view in enumerate((journal, today)):
            shot = os.path.join(OUT, "theme.png")
            # a snapshot taken while a relayout is pending is the background alone (gtk_today.py)
            for _ in range(5):
                render(view, shot, background=tokens.NIGHT)
                if len(colours(shot)) > 1:
                    break
                spin(400)
            where = "%s %s, %s" % (name, scheme, ("the Journal", "Today")[k])
            check(has_colour(shot, (tokens.WRITING, tokens.NIGHT)[k]), where + ": its ground")
            check(has_colour(shot, tokens.TIDE), where + ": the accent")
            if k == 0:  # the page's ink is drawn again, light on dark paper
                for colour in (tokens.PEN_INK, tokens.INK_AMBER):
                    shown = tokens.ink_shown(colour)
                    check(has_colour(shot, shown), "%s: ink %s" % (where, colour))
            cr.set_source_surface(cairo.ImageSurface.create_from_png(shot), (2 * i + k) * W, 0)
            cr.paint()
    both.write_to_png(os.path.join(OUT, "theme-%s.png" % name))
os.unlink(os.path.join(OUT, "theme.png"))
print("pictures: %s/theme-*.png" % OUT)
sys.exit(1 if failures else 0)
