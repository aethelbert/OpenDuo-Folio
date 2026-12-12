"""Today under GTK 4 (tests/run-gtk.sh): every state, pictures, and the callbacks. Exit code 0
when everything holds."""

import datetime
import math
import os
import sys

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
from duofolio.mpris import PlayerInfo  # noqa: E402
from duofolio.strokes import Point, Stroke  # noqa: E402
from duofolio.todaymodel import MessagesSlab  # noqa: E402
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


def squiggle(name, x0, y0):
    pts = [Point(x0 + i * 0.012, y0 + 0.02 * math.sin(i / 2.0)) for i in range(30)]
    return Clip(name, 1, "2026-11-19", [Stroke("s" + name, tokens.INK, 0.006, pts)])


def show(view):
    window = Gtk.Window()
    window.set_default_size(tokens.px(432), tokens.px(608))
    window.set_child(view)
    window.present()
    for _ in range(40):
        spin(50)
        if view.get_width() > 0:
            break
    return window


provider = Gtk.CssProvider()
provider.load_from_data(style.css().encode())
Gtk.StyleContext.add_provider_for_display(
    Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
)

# Full of data.
view = TodayView()
first, second = squiggle("one", 0.1, 0.2), squiggle("two", 0.2, 0.3)
view.set_day(datetime.date(2026, 11, 19), "21\u00b0 clear")
view.set_event("Design review at 14:00")
view.set_next([(first, False), (second, True)])
view.set_messages(MessagesSlab(3, "Mira", "leaving work at 5, ok?"))
view.set_player(PlayerInfo("x", "Night Drive", "Test", True, 161.0, 278.0))
view.set_battery(78, False)
view.set_pin(first)
toggled, opened = [], []
view.on_task_toggle = lambda cid, done: toggled.append((cid, done))
view.on_task_open = opened.append
window = show(view)
texts = labels(view)
check("Thursday" in texts, "weekday: %r" % texts)
check("19 November \u00b7 21\u00b0 clear" in texts, "date line")
check("Design review at 14:00" in texts, "the next calendar event: %r" % texts)
check(view.event_row.get_visible(), "the event row shows")
check("Mira" in texts and "3" in texts, "the Messages slab")
check("Night Drive" in texts and "Now playing" in texts, "the Now playing slab")
check("78" in texts, "the Battery slab")
check(len(view.task_rows) == 2, "two task rows: %d" % len(view.task_rows))
view.task_rows[0][1].emit("clicked")
view.task_rows[1][1].emit("clicked")
check(toggled == [("one", True), ("two", False)], "tick toggles: %r" % (toggled,))
view._open("one")
check(opened == ["one"], "opening a task: %r" % (opened,))
picture = os.path.join(OUT, "today.png")
render(view, picture, background=tokens.NIGHT)
check(len(colours(picture)) > 8, "the picture has colours")
check(has_colour(picture, tokens.AMBER_TEXT), "amber (the badge and the task bar)")
check(has_colour(picture, tokens.TIDE_LIGHT), "tide (the progress line)")
check(has_colour(picture, tokens.PAPER), "paper chips under the ink")
check(has_colour(picture, tokens.SLAB), "slabs")
check(has_colour(picture, tokens.TIDE), "the accent dot before the event")
window.close()

# Paused and charging variants.
view.set_player(PlayerInfo("x", "Night Drive", "Test", False, 0.0, 0.0))
view.set_battery(12, True)
texts = labels(view)
check("Paused" in texts, "a paused player says Paused")
check("% \u00b7 charging" in texts, "charging says so")

# Empty.
empty = TodayView(top_inset=tokens.BAR_HEIGHT)
empty.set_day(datetime.date(2026, 11, 19), None)
window2 = show(empty)
texts = labels(empty)
for want in (
    "No messages",
    "Nothing playing",
    "Pin ink from the Journal",
    "Lasso ink in the Journal to add a task",
    "19 November",
):
    check(want in texts, "empty state: %s" % want)
empty_picture = os.path.join(OUT, "today-empty.png")
render(empty, empty_picture, background=tokens.NIGHT)
check(len(colours(empty_picture)) > 4, "the empty picture has colours")
check(not empty.event_row.get_visible(), "no event row without an event")
check(not has_colour(empty_picture, tokens.TIDE), "no accent dot without an event")
check(not has_colour(empty_picture, tokens.AMBER_TEXT), "no amber when there is nothing waiting")
print("pictures:", picture, empty_picture)
# On its side (wider than tall): the tiles move to a column of their own beside the day and Next
# (two by two), so nothing is cut off; upright they go back under Next.
wide = TodayView()
wide.set_wide(True)
check(wide.has_css_class("wide"), "the wide look is on")
check(wide.grid.get_parent() is wide.side, "on its side the tiles are in the side column")
spots = [
    wide.grid.query_child(c)[:2]
    for c in (wide.messages_slab, wide.player_slab, wide.battery_slab, wide.pin_slab)
]
check(spots == [(0, 0), (1, 0), (0, 1), (1, 1)], "two by two: %r" % spots)
# ... and they fit the phone's panel on its side (757 x 538), long texts and all.
wide.set_battery(99, True)
wide.set_messages(None)
wide.set_pin(None)
fit = Gtk.Window()
fit.set_default_size(757, 538)
fit.set_child(wide)
fit.present()
spin(400)
check(wide.get_width() <= 757, "Today is no wider than the panel: %d" % wide.get_width())
for slab in (wide.messages_slab, wide.player_slab, wide.battery_slab, wide.pin_slab):
    ok, bounds = slab.compute_bounds(wide)
    right = bounds.get_x() + bounds.get_width()
    check(ok and right <= 757.5, "a tile fits on its side: right %.0f of 757" % right)
fit.set_child(None)
fit.close()
wide.set_wide(False)
check(wide.grid.get_parent() is wide.body, "upright the tiles are back under Next")
sys.exit(1 if failures else 0)
