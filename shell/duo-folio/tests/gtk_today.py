"""Today under GTK 4 (tests/run-gtk.sh): the clock, the day, the tabs (Days, Agenda,
Clippings), pictures, and the callbacks. Exit code 0 when everything holds."""

import datetime
import math
import os
import sys

import cairo

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, Gtk  # noqa: E402
from gtkutil import colours, has_colour, render, spin  # noqa: E402

from duofolio import style, tokens  # noqa: E402
from duofolio.clips import Clip  # noqa: E402
from duofolio.strokes import Point, Stroke  # noqa: E402
from duofolio.todaymodel import day_rows  # noqa: E402
from duofolio.todayview import TodayView  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


def labels(widget):
    """Every label text under the widget."""
    found = []
    stack = [widget]
    while stack:
        w = stack.pop()
        if isinstance(w, Gtk.Label):
            found.append(w.get_text())
        child = w.get_first_child()
        while child is not None:
            stack.append(child)
            child = child.get_next_sibling()
    return found


def squiggle(name, x0, y0, page=1, created="2026-12-12"):
    pts = [Point(x0 + i * 0.012, y0 + 0.02 * math.sin(i / 2.0)) for i in range(30)]
    return Clip(name, page, created, [Stroke("s" + name, tokens.PEN_INK, 0.006, pts)])


PORTRAIT = (tokens.px(432), tokens.px(608))  # a panel upright


def show(view, w=PORTRAIT[0], h=PORTRAIT[1]):
    window = Gtk.Window()
    window.set_default_size(w, h)
    window.set_child(view)
    window.present()
    for _ in range(40):
        spin(50)
        if view.get_width() > 0:
            break
    return window


def colour_in(path, widget, root, hex_colour, tolerance=16):
    """Whether the picture of `root` has `hex_colour` just inside `widget`'s top left corner
    (its background, clear of what it holds)."""
    ok, b = widget.compute_bounds(root)
    surface = cairo.ImageSurface.create_from_png(path)
    data, stride = surface.get_data(), surface.get_stride()
    x, y = int(b.get_x()) + 5, int(b.get_y()) + 5
    i = y * stride + 4 * x
    got = (data[i + 2], data[i + 1], data[i])
    want = tuple(int(hex_colour.lstrip("#")[k : k + 2], 16) for k in (0, 2, 4))
    return ok and all(abs(a - c) <= tolerance for a, c in zip(got, want, strict=True))


def picture_of(widget, path):
    """The widget as a picture, once its last change is laid out: under broadway a snapshot
    taken while a relayout is pending comes out as the background alone, so try again."""
    for _ in range(4):
        spin(400)
        render(widget, path, background=tokens.NIGHT)
        if len(colours(path)) > 1:
            return


provider = Gtk.CssProvider()
provider.load_from_data(style.css().encode())
Gtk.StyleContext.add_provider_for_display(
    Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
)

# Full of data, as the board's left screen: Saturday 12 December.
view = TodayView()
first, second = squiggle("one", 0.1, 0.2), squiggle("two", 0.2, 0.3, page=2)
pin = squiggle("pin", 0.1, 0.1, page=3, created="2026-12-11")
view.set_clock("10:24")
view.set_day(datetime.date(2026, 12, 12), "21° clear")
view.set_event("Design review at 14:00")
pages = [(1, "2026-12-10"), (2, "2026-12-11"), (3, "2026-12-12")]
view.set_days(
    day_rows(pages, "2026-12-12"),
    {3: first.strokes, 2: second.strokes, 1: []},
    3,
)
view.set_agenda(
    [
        ("event:1:Holiday", "All day", "Company holiday", False),
        ("event:2:Stand-up", "09:30", "Stand-up", True),
        ("event:3:Design review", "14:00", "Design review", False),
    ],
    [(first, False), (second, True)],
)
view.set_clippings([pin, first])
opened, toggled, tasks, clipped = [], [], [], []
view.on_day_open = opened.append
view.on_task_toggle = lambda cid, done: toggled.append((cid, done))
view.on_task_open = tasks.append
view.on_clip_event = lambda s, w, t: clipped.append((s, w, t))
view.on_clip_ink = lambda s, label, c: clipped.append((s, label, c.id))
window = show(view)
texts = labels(view)
check("10:24" in texts, "the clock: %r" % texts)
check("Saturday 12 December · 21° clear" in texts, "the day line")
check("Design review at 14:00" in texts, "the next calendar event")
check(view.event_row.get_visible(), "the event row shows")
check(view.tab() == "days", "Days is the first tab")
check({"Today", "Yesterday", "Page 1", "Sat", "12"} <= set(texts), "the days: %r" % texts)
check(list(view.day_rows) == [3, 2, 1], "the days newest first: %r" % list(view.day_rows))
check(view.day_rows[3].has_css_class("selected"), "the page shown is the selected day")
view.day_rows[2].emit("clicked")
check(opened == [2], "a tap on a day opens its page: %r" % (opened,))
view.select_day(2)
check(
    view.day_rows[2].has_css_class("selected") and not view.day_rows[3].has_css_class("selected"),
    "the selection follows the page shown",
)
view.select_day(3)
picture = os.path.join(OUT, "today.png")
picture_of(view, picture)
check(len(colours(picture)) > 8, "the picture has colours")
check(has_colour(picture, tokens.PAPER), "paper chips under the days' ink")
check(has_colour(picture, tokens.TEXT), "the selected tab")
check(has_colour(picture, tokens.TIDE), "the accent dot before the event")

# Agenda: today's events, then the tasks; each clips into the hinge.
view.set_tab("agenda")
spin(300)
check(view.tab() == "agenda" and view.tabs["agenda"].get_active(), "the Agenda tab")
texts = labels(view)
for want in ("All day", "09:30", "Stand-up", "14:00", "Design review", "Tasks"):
    check(want in texts, "agenda: %s in %r" % (want, texts))
check(len(view.task_rows) == 2, "two task rows: %d" % len(view.task_rows))
view.task_rows[0][1].emit("clicked")
view.task_rows[1][1].emit("clicked")
check(toggled == [("one", True), ("two", False)], "tick toggles: %r" % (toggled,))
view.clips["event:3:Design review"].emit("clicked")
view.clips["task:one"].emit("clicked")
check(
    clipped == [("event:3:Design review", "14:00", "Design review"), ("task:one", "Task", "one")],
    "clips: %r" % (clipped,),
)
view.set_in_hinge({"event:3:Design review"})
check(view.clips["event:3:Design review"].has_css_class("clipped"), "a clipped event shows it")
check(not view.clips["task:one"].has_css_class("clipped"), "an unclipped task does not")
agenda_picture = os.path.join(OUT, "today-agenda.png")
for _ in range(6):  # broadway's frames come when they come: the new class may take another one
    picture_of(view, agenda_picture)
    if colour_in(agenda_picture, view.clips["event:3:Design review"], view, tokens.TIDE):
        break
check(has_colour(agenda_picture, tokens.TIDE_LIGHT), "the agenda's times in the accent")
check(
    colour_in(agenda_picture, view.clips["event:3:Design review"], view, tokens.TIDE),
    "the clipped event's clip in the accent",
)
check(
    colour_in(agenda_picture, view.clips["event:1:Holiday"], view, tokens.OFF),
    "an unclipped one's on the plain ground",
)
# a new agenda keeps what the hinge holds
view.set_agenda([("event:3:Design review", "14:00", "Design review", False)], [])
check(view.clips["event:3:Design review"].has_css_class("clipped"), "still clipped after a refresh")

# Clippings: the pins as cards.
view.set_tab("clippings")
spin(300)
texts = labels(view)
check("Page 3 · Fri 11 Dec" in texts, "a clipping's title: %r" % texts)
check(texts.count("Clip to the hinge") == 2, "each clipping can be clipped")
view.clips["pin:pin"].emit("clicked")
check(clipped[-1] == ("pin:pin", "Clipping", "pin"), "a clipping into the hinge")
clippings_picture = os.path.join(OUT, "today-clippings.png")
picture_of(view, clippings_picture)
check(has_colour(clippings_picture, tokens.PAPER), "paper under the clippings' ink")
window.close()

# Empty.
empty = TodayView()
empty.set_day(datetime.date(2026, 12, 12), None)
empty.set_clock("9:05 AM")
window2 = show(empty)
texts = labels(empty)
for want in (
    "Write in the Journal: its pages show here",
    "Saturday 12 December",
    "9:05 AM",
):
    check(want in texts, "empty state: %s" % want)
empty.set_tab("agenda")
texts = labels(empty)
for want in ("Nothing on the calendar today", "Lasso ink in the Journal to add a task"):
    check(want in texts, "empty agenda: %s" % want)
empty.set_tab("clippings")
check("Lasso ink in the Journal, then Pin to Today" in labels(empty), "empty clippings")
empty.set_tab("days")
empty_picture = os.path.join(OUT, "today-empty.png")
picture_of(empty, empty_picture)
check(len(colours(empty_picture)) > 4, "the empty picture has colours")
check(not empty.event_row.get_visible(), "no event row without an event")
check(not empty.alarm_row.get_visible(), "no alarm row without an alarm")
empty.set_alarm("Work tomorrow at 7:00 AM · 2 more")
asked = []
empty.on_alarms = lambda: asked.append("alarms")
empty.on_clock_format = asked.append
empty.alarm_row.emit("clicked")
check(asked == ["alarms"], "a tap on the alarm opens them: %r" % (asked,))
check("Work tomorrow at 7:00 AM · 2 more" in labels(empty), "the next alarm's line")
empty.show_clock_menu()
ticked = [word for word, tick in empty.clock_ticks.items() if tick.get_opacity() == 1]
check(ticked == ["12h"], "the clock's menu ticks the format in use: %r" % (ticked,))
item = empty.clock_menu.get_child().get_first_child()
while item is not None:
    item.emit("clicked")
    item = item.get_next_sibling()
check(asked[1:] == ["24h", "12h", "alarms"], "the clock's menu: %r" % (asked,))
alarm_picture = os.path.join(OUT, "today-alarm.png")
picture_of(empty, alarm_picture)
window2.close()

# On its side (the panel stacked, 757 x 538): the clock in a column beside the tabs, and
# nothing wider than the panel.
wide = TodayView()
wide.set_clock("12:55 PM")
wide.set_day(datetime.date(2026, 12, 12), None)
wide.set_alarm("Alarm tomorrow at 6:30 AM")
wide.set_event("A rather long event title for the side column at 14:00")
wide.set_days(day_rows(pages, "2026-12-12"), {3: first.strokes}, 3)
wide.set_wide(True)
check(wide.has_css_class("wide"), "the wide look is on")
check(wide.row.get_orientation() == Gtk.Orientation.HORIZONTAL, "the clock beside the tabs")
fit = show(wide, 757, 538)
spin(300)
check(wide.get_width() <= 757, "Today is no wider than the panel: %d" % wide.get_width())
for row in wide.day_rows.values():
    ok, bounds = row.compute_bounds(wide)
    right = bounds.get_x() + bounds.get_width()
    check(ok and right <= 757.5, "a day fits on its side: right %.0f of 757" % right)
wide_picture = os.path.join(OUT, "today-wide.png")
picture_of(wide, wide_picture)
fit.close()
wide.set_wide(False)
check(wide.row.get_orientation() == Gtk.Orientation.VERTICAL, "upright: the clock over the tabs")
print("pictures:", picture, agenda_picture, clippings_picture, empty_picture, wide_picture)
sys.exit(1 if failures else 0)
