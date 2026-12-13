"""The Journal view under GTK 4 (tests/run-gtk.sh): writing, erasing, undo, lasso, tasks and
pins, pages, saving and a restart, and a picture of it all. Exit code 0 when everything holds."""

import os
import pathlib
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, Gtk  # noqa: E402
from gtkutil import colours, has_colour, render, spin  # noqa: E402

from duofolio import style, tokens  # noqa: E402
from duofolio.clips import ClipStore  # noqa: E402
from duofolio.journalstore import JournalStore  # noqa: E402
from duofolio.journalview import BACK_S, NEW_DAY_S, JournalView  # noqa: E402
from duofolio.pentool import PenTool  # noqa: E402
from duofolio.settings import SettingsStore  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
TODAY = "2026-11-19"
failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


# Broadway's frame clock does not run a slide to its end here: the hinge's tray and the confirm
# bar show at once (on the phone they slide).
Gtk.Settings.get_default().set_property("gtk-enable-animations", False)
provider = Gtk.CssProvider()
provider.load_from_data(style.css().encode())
Gtk.StyleContext.add_provider_for_display(
    Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
)

root = pathlib.Path(tempfile.mkdtemp(prefix="folio-journal-"))
changed = []


def build():
    view = JournalView(
        JournalStore(root / "journal", today=lambda: TODAY),
        SettingsStore(root / "settings.json"),
        ClipStore(root / "tasks.json"),
        ClipStore(root / "pins.json"),
        lambda: changed.append(1),
        autosave_ms=50,
        today=lambda: TODAY,
    )
    window = Gtk.Window()
    window.set_default_size(tokens.px(432), tokens.px(608))
    window.set_child(view)
    window.present()
    for _ in range(40):
        spin(50)
        if view.canvas.get_width() > 0:
            break
    return view, window


view, window = build()
canvas = view.canvas
check(canvas.get_width() > 100, "the canvas has a width (%d)" % canvas.get_width())
check(view.title.get_text() == "Today", "a page begun today: %r" % view.title.get_text())
check(view.date.get_text() == "Thu 19 Nov · page 1", "the date line: %r" % view.date.get_text())
check(not view.glance.get_visible(), "no Next and To do without the home's glance")
check(not view.next_button.get_sensitive(), "no next page from an empty last page")
check(not view.today_button.get_visible(), "on today's page there is no way back to it")

# No pens and no tools to be seen: the pens are in duo-wc's pen menu, the page's own behind "...".
check(not view.tools_shown(), "the page's tools are hidden")
check(not view.pen_button.get_visible(), "no pen button where duo-wc would not answer it")
size = canvas.get_height()
view.more_button.emit("clicked")
spin(200)
check(view.tools_shown() and view.undo_button.get_mapped(), '"..." shows them')
check(canvas.get_height() == size, "over the page: it keeps its size")
canvas._dispatch("begin", 10, 10)
check(not view.tools_shown(), "writing puts them away")
canvas.stroke_end()
canvas.undo()

# The pen picked in duo-wc's menu.
view.set_pen(PenTool("pen", "marker", "#D13438", 0.02))
canvas.stroke_begin(40, 40)
canvas.stroke_move(140, 40)
view.set_pen(PenTool())  # changed meanwhile: the stroke stays as it began
canvas.stroke_end()
band = view.page.strokes[-1]
check((band.kind, band.color, band.width) == ("marker", "#D13438", 0.02), "a marker: %r" % band)
marked = canvas.render_to_surface(canvas.get_width(), canvas.get_height())
at = 40 * marked.get_stride() + 90 * 4
blue, green, red = marked.get_data()[at : at + 3]
check(red > 225 and 130 < green < 200, "see-through: %r" % ((red, green, blue),))
view.undo()
check(view.page.strokes == [], "the menu's undo")

# A stroke and a tap.
canvas.stroke_begin(100, 100)
for i in range(1, 11):
    canvas.stroke_move(100 + i * 10, 100 + i * 5, 0.6)
canvas.stroke_end()
canvas.stroke_begin(300, 300)
canvas.stroke_end()
page = view.page
check(len(page.strokes) == 2, "two strokes: %d" % len(page.strokes))
check(page.strokes[1].is_dot, "the tap is a dot")
check(len(page.strokes[0].points) >= 2, "the stroke has points")


# The pen's samples GTK merged between frames (the stylus backlog) are kept, pressure too.
class _Coord:
    def __init__(self, x, y, p=None):
        self.axes = [0.0] * 12
        self.axes[int(Gdk.AxisUse.X)], self.axes[int(Gdk.AxisUse.Y)] = x, y
        if p is not None:
            self.axes[int(Gdk.AxisUse.PRESSURE)] = p
        self.flags = (
            Gdk.AxisFlags.X | Gdk.AxisFlags.Y | (Gdk.AxisFlags.PRESSURE if p is not None else 0)
        )


canvas._pen_move(Gtk.GestureStylus(), 10, 10)  # no backlog (nothing writing): no harm
got = canvas.samples([_Coord(10, 20, 0.7), _Coord(12, 21)])
check(got == [(10, 20, 0.7), (12, 21, 0.5)], "the backlog's samples: %r" % got)

# Drawn as GTK will: the page a texture made once, the live stroke on its own.
snap = Gtk.Snapshot()
canvas.stroke_begin(50, 50)
canvas.stroke_move(90, 70, 0.5)
canvas.do_snapshot(snap)
texture = canvas._texture
canvas.stroke_move(120, 90, 0.5)
canvas.do_snapshot(Gtk.Snapshot())
check(
    texture is not None and canvas._texture is texture, "writing does not remake the page's picture"
)
check(snap.to_node() is not None, "a frame has something to show")
before = len(view.page.strokes)
canvas.stroke_end()
check(
    canvas._texture is None and len(view.page.strokes) == before + 1,
    "a finished stroke: a new picture",
)
picture = canvas.render_to_surface(canvas.get_width(), canvas.get_height())
check(picture.get_width() > 0, "the page renders")
canvas.undo()

# Clear the page: it asks first; every stroke goes in one step, and one undo brings them all
# back; or "Bring back" does, after a restart too (the ink is kept on disk).
check(view.clear_button.get_sensitive(), "a page with ink can be cleared")
check(not view.restore_button.get_visible(), "nothing cleared yet: no Bring back")
inked = len(page.strokes)
view.clear_button.emit("clicked")
spin(300)
check(view.confirm.get_reveal_child(), "a tap on Clear asks first")
check(len(view.page.strokes) == inked, "asking clears nothing")
view.cancel_clear()
check(not view.confirm.get_reveal_child() and len(view.page.strokes) == inked, "Keep keeps it")
view.clear_button.emit("clicked")
view.confirm_clear()
check(len(view.page.strokes) == 0, "the page is clear")
check(not view.clear_button.get_sensitive(), "an empty page has nothing to clear")
check(view.restore_button.get_visible(), "a cleared page offers Bring back")
check((root / "journal" / "page-0001.cleared.json").exists(), "the cleared ink is kept on disk")
canvas.undo()
check(len(view.page.strokes) == inked, "one undo brings the ink back: %d" % len(view.page.strokes))
check(not view.restore_button.get_visible(), "all of it back: no Bring back")
view.clear_button.emit("clicked")
view.confirm_clear()
view.flush()
restarted, restarted_window = build()
check(len(restarted.page.strokes) == 0, "the clear was saved")
check(restarted.restore_button.get_visible(), "after a restart the cleared ink can come back")
restarted.restore_cleared()
check(len(restarted.page.strokes) == inked, "Bring back: %d" % len(restarted.page.strokes))
restarted.flush()
restarted_window.destroy()
view.show_page(1)  # the restored page, as saved
canvas = view.canvas
page = view.page
check(len(page.strokes) == inked, "the first view sees it back too: %d" % len(page.strokes))

# Erase the tap; undo brings it back.
canvas.tool = "eraser"
canvas.erase_at(300, 300)
check(len(page.strokes) == 1, "the eraser removed the tap: %d" % len(page.strokes))
canvas.undo()
check(len(page.strokes) == 2, "undo brought the tap back: %d" % len(page.strokes))
canvas.redo()
check(len(page.strokes) == 1, "redo erased it again")
canvas.undo()

# Lasso the stroke, make a task, pin it.
canvas.tool = "lasso"
canvas.lasso_begin(80, 80)
for x, y in ((230, 80), (230, 180), (80, 180)):
    canvas.lasso_move(x, y)
ids = canvas.lasso_end()
check(ids == [page.strokes[0].id], "the lasso selected the stroke: %r" % (ids,))
check(view.chips_visible(), "the chips show with a selection")
view.make_task()
check(len(view.tasks.items()) == 1 and view.tasks.items()[0].page == 1, "a task was made")
check(not view.chips_visible(), "the chips hide after Make task")
canvas.lasso_begin(80, 80)
for x, y in ((230, 80), (230, 180), (80, 180)):
    canvas.lasso_move(x, y)
canvas.lasso_end()
view.pin_to_today()
check(len(view.pins.items()) == 1, "a pin was made")
check(len(changed) == 2, "Today was told twice: %d" % len(changed))
check(len(page.strokes) == 2, "the ink stays on the page after Make task and Pin")

# A degenerate lasso (a line) selects nothing and shows no chips.
canvas.lasso_begin(10, 10)
canvas.lasso_move(300, 10)
check(canvas.lasso_end() == [] and not view.chips_visible(), "a line selects nothing")

# Delete through the chips.
canvas.lasso_begin(80, 80)
for x, y in ((230, 80), (230, 180), (80, 180)):
    canvas.lasso_move(x, y)
canvas.lasso_end()
view.delete_selection()
check(len(page.strokes) == 1, "Delete removed the lassoed stroke: %d" % len(page.strokes))
canvas.undo()
check(len(page.strokes) == 2, "undo restored the deleted stroke")

# Pages: ink on the last page allows a next page; it starts empty.
view.flush()
check(view.next_button.get_sensitive(), "a page with ink has a next page")
view._next()
check(
    view.date.get_text().endswith("page 2") and view.page.strokes == [], "Page 2 is new and empty"
)
check(view.prev_button.get_sensitive() and not view.next_button.get_sensitive(), "page 2 buttons")
view._previous()
check(view.date.get_text().endswith("page 1") and len(view.page.strokes) == 2, "back on page 1")

# Saving and a restart: a second view on the same files shows the ink.
canvas.tool = "pen"
canvas.color = tokens.AMBER
canvas.stroke_begin(150, 400)
canvas.stroke_move(250, 420)
canvas.stroke_end()
spin(300)  # the autosave fires
window.close()
view2, window2 = build()
check(view2.page.number == 1 and len(view2.page.strokes) == 3, "restart: 3 strokes survive")
check(view2.tasks.items() and view2.pins.items(), "restart: the task and the pin survive")

# A picture, and a look at it.
spin(300)
picture = os.path.join(OUT, "journal.png")
render(window2.get_child(), picture, background=tokens.PAPER)
found = colours(picture)
check(len(found) > 3, "the picture has more than 3 colours (%d)" % len(found))
check(has_colour(picture, tokens.PEN_INK), "the picture has Ink")
check(has_colour(picture, tokens.AMBER), "the picture has Amber ink")
print("pictures:", picture)

# What the canvas writes must be readable again: one very long scribble is split into strokes
# the page reader accepts, and a page at the stroke limit takes no more ink.
from duofolio.strokes import MAX_POINTS, MAX_STROKES, page_from_dict, page_to_dict  # noqa: E402

canvas2 = view2.canvas
before = len(view2.page.strokes)
canvas2.tool = "pen"
canvas2.stroke_begin(10, 10)
for i in range(MAX_POINTS + 3000):
    canvas2.stroke_move(10 + (i % 300), 10 + i * 0.05, 0.5)
canvas2.stroke_end()
added = len(view2.page.strokes) - before
check(added >= 2, "a very long stroke is split (%d pieces)" % added)
back = page_from_dict(page_to_dict(view2.page))
check(len(back.strokes) == len(view2.page.strokes), "the page with the long stroke reads back")
view2.page.strokes.extend(view2.page.strokes[-1:] * (MAX_STROKES - len(view2.page.strokes)))
canvas2.stroke_begin(20, 20)
canvas2.stroke_move(60, 60)
canvas2.stroke_end()
check(len(view2.page.strokes) == MAX_STROKES, "a full page takes no more strokes")
# The pen's eraser end erases whatever tool is selected, and the pen end writes again after.
canvas2.tool = "pen"
canvas2.clear_selection()
view2.page.strokes[:] = view2.page.strokes[:before]
canvas2.invalidate()
canvas2.stroke_begin(400, 40)
canvas2.stroke_move(440, 60)
canvas2.stroke_end()
with_stroke = len(view2.page.strokes)
canvas2.set_eraser_end(True)
canvas2._dispatch("begin", 420, 50)
canvas2._dispatch("move", 425, 52)
canvas2._dispatch("end", 425, 52)
check(len(view2.page.strokes) == with_stroke - 1, "the eraser end erased the stroke")
canvas2.set_eraser_end(False)
canvas2._dispatch("begin", 300, 300)
canvas2._dispatch("move", 340, 340)
canvas2._dispatch("end", 340, 340)
check(len(view2.page.strokes) == with_stroke, "the pen end writes again")

# A failing disk: the save is retried, the ink stays in memory, nothing escapes.
view2.page.strokes[:] = view2.page.strokes[:before]
canvas2.invalidate()
real_save, calls = view2.store.save, []


def failing_save(page_to_save):
    calls.append(1)
    if len(calls) <= 2:  # the flush and the flush inside show_page both fail
        raise OSError("disk full")
    real_save(page_to_save)


view2.store.save = failing_save
canvas2.stroke_begin(5, 5)
canvas2.stroke_move(80, 90)
canvas2.stroke_end()
kept = len(view2.page.strokes)
try:
    view2.flush()
    escaped = False
except OSError:
    escaped = True
check(not escaped, "a failed save does not escape flush")
check(view2._dirty, "the page is still dirty after a failed save")
same_page = view2.page
view2.show_page(view2.page.number)  # as when a task is opened: must not drop the unsaved ink
check(view2.page is same_page and len(view2.page.strokes) == kept, "unsaved ink survives show_page")
view2.flush()
check(not view2._dirty and len(calls) >= 3, "the next flush saves it (%d tries)" % len(calls))
check(len(view2.store.load(view2.page.number).strokes) == kept, "the retry reached the disk")
window2.close()

# -- The home's Journal (the canvas's 1 + 2): Next and To do, and the hinge ----------------
import json  # noqa: E402
import math  # noqa: E402

from duofolio.clips import Clip  # noqa: E402
from duofolio.hinge import CARD_H, CARD_W, HingeStore  # noqa: E402
from duofolio.strokes import Point, Stroke, new_stroke, stroke_to_dict  # noqa: E402


def picture_of(widget, path):
    """As render, once the last change is laid out (a snapshot taken while a relayout is
    pending comes out as the background alone under broadway)."""
    for _ in range(4):
        spin(400)
        render(widget, path, background=tokens.PAPER)
        if len(colours(path)) > 1:
            return


def wave(x0, y0, colour=tokens.PEN_INK, n=30):
    pts = [Point(x0 + i * 0.012, y0 + 0.02 * math.sin(i / 2.0)) for i in range(n)]
    return Stroke("w%.2f%.2f" % (x0, y0), colour, 0.005, pts)


home_root = pathlib.Path(tempfile.mkdtemp(prefix="folio-home-"))
# A page written before cards existed (no "cards" key) opens as it was.
(home_root / "journal").mkdir(parents=True)
old_page = {
    "v": 1,
    "number": 1,
    "created": "2026-11-18",
    "strokes": [
        stroke_to_dict(new_stroke(tokens.PEN_INK, 0.005, [Point(0.1, 0.1), Point(0.6, 0.2)]))
    ],
}
(home_root / "journal" / "page-0001.json").write_text(json.dumps(old_page))
pocket = HingeStore(home_root / "hinge.json")
pocket.add_event("event:1:Design review", "14:00", "Design review")
pocket.add_ink("task:t1", "Task", [wave(0.5, 0.6), wave(0.55, 0.66, tokens.INK_TIDE, 12)])
task = Clip("t1", 1, TODAY, [wave(0.1, 0.1)])


def build_home(w, h):
    home = JournalView(
        JournalStore(home_root / "journal", today=lambda: TODAY),
        SettingsStore(home_root / "settings.json"),
        ClipStore(home_root / "tasks.json"),
        ClipStore(home_root / "pins.json"),
        lambda: None,
        autosave_ms=50,
        today=lambda: TODAY,
        extra=(("view-dual-symbolic", "Open as notebook", lambda: None),),
        hinge=HingeStore(home_root / "hinge.json"),
        glance=True,
    )
    win = Gtk.Window()
    win.set_default_size(w, h)
    win.set_child(home)
    win.present()
    for _ in range(40):
        spin(50)
        if home.canvas.get_width() > 0:
            break
    return home, win


home, home_window = build_home(tokens.px(432), tokens.px(608))
# Yesterday's page was written on: it opens on today's, a new one.
check((home.page.number, home.title.get_text()) == (2, "Today"), "opens on today's page")
check(JournalStore(home_root / "journal").numbers() == [1], "which is no file yet")
home.show_page(1)
check(len(home.page.strokes) == 1 and home.page.cards == [], "an old page loads as it was")
check(home.title.get_text() == "Yesterday", "an old page's heading: %r" % home.title.get_text())
check(home.today_button.get_visible(), "from an older page there is a way to today's")
check(home.glance.get_visible(), "the home shows Next and To do")
home.set_glance("Design review at 14:00", None, task)
check(
    home.next_value.get_first_child().get_text() == "Design review at 14:00",
    "Next is the next event",
)
check(home.todo_value.get_first_child().has_css_class("folio-ink-chip"), "To do is a task's ink")
home.todo_card.emit("clicked")
check(home.page.number == 1, "To do opens its task's page")
check(home.hinge_edge == "right" and home.hinge_button.get_halign() == Gtk.Align.END, "the hinge")
dots = 0
child = home.hinge_dots.get_first_child()
while child is not None:
    dots, child = dots + 1, child.get_next_sibling()
check(dots == 2, "a dot per thing in the hinge: %d" % dots)
check(not home.tray_open(), "the tray starts closed")
check(home.hinge_button.get_visible(), "something is clipped: its paperclip is there")
home.hinge_button.emit("clicked")
check(home.tray_open(), "a tap on the hinge opens its tray")
tray_picture = os.path.join(OUT, "journal-home.png")
picture_of(home, tray_picture)
check(has_colour(tray_picture, tokens.TIDE), "the hinge's dots and Place in the accent")

# Placing: the agenda item as a card, the ink as strokes; each leaves the hinge once saved.
event_item, ink_item = home.hinge.items()
check(home.place_item(event_item.id), "the event is placed")
check(len(home.page.cards) == 1 and home.page.cards[0].text == "Design review", "a card")
check(home.store.load(1).cards == home.page.cards, "the card is saved with the page")
check([i.id for i in home.hinge.items()] == [ink_item.id], "the event left the hinge")
home.canvas.undo()
check(home.page.cards == [], "undo takes the card off")
home.canvas.redo()
check(len(home.page.cards) == 1, "redo puts it back")
card = home.page.cards[0]
before = len(home.page.strokes)
check(home.place_item(ink_item.id), "the ink is placed")
check(len(home.page.strokes) == before + 2, "two strokes placed: %d" % len(home.page.strokes))
placed = home.page.strokes[-2:]
check(min(p.y for s in placed for p in s.points) > card.y + CARD_H, "the ink goes under the card")
check(home.hinge.items() == [] and HingeStore(home_root / "hinge.json").items() == [], "empty")
check(home.store.load(1).strokes[-1].id == placed[-1].id, "the placed ink is saved")
check(not home.place_item("gone"), "placing what is not in the hinge does nothing")
check(
    not home.hinge_button.get_visible() and not home.tray_open(),
    "nothing clipped: no notch at the page's edge",
)
placed_picture = os.path.join(OUT, "journal-home-placed.png")
picture_of(home, placed_picture)
check(has_colour(placed_picture, tokens.INK_TIDE), "the placed ink keeps its colour")
# The eraser rubs a card out (one undo brings it back).
w = home.canvas.get_width()
home.canvas.erase_at((card.x + CARD_W * 0.8) * w, (card.y + CARD_H * 0.5) * w)
check(home.page.cards == [], "the eraser rubbed the card out")
home.canvas.undo()
check(home.page.cards == [card], "undo brings the card back")
# Out of the hinge without placing it.
again = home.hinge.add_event("event:2:Lunch", "12:30", "Lunch")
home.refresh_hinge()
home.drop_item(again.id)
check(home.hinge.items() == [], "taken out of the hinge")
home.flush()

# Back to today's page: not while one reads the older one, but once it was left.
used = home._used
check(not home.follow_today(used + BACK_S - 1) and home.page.number == 1, "an older page stays")
check(home.follow_today(used + BACK_S) and home.page.number == 2, "left alone: today's page")
check(not home.follow_today(home._used + BACK_S), "there already")
# The day turns: today's page, once the pen was still a minute.
home.canvas.stroke_begin(50, 50)
home.canvas.stroke_move(90, 60)
home.today = home.store.today = lambda: "2026-11-20"
check(not home.follow_today(home._used + 9999), "not in the middle of a stroke")
home.canvas.stroke_end()
check(not home.follow_today(home._used + NEW_DAY_S - 1), "nor just after it")
check(home.follow_today(home._used + NEW_DAY_S), "then it turns")
check((home.page.number, home.date.get_text()) == (3, "Fri 20 Nov · page 3"), "to a new page")
check(home.store.load(2).created == TODAY, "yesterday's is kept with its day")
home.store.today = home.today = lambda: "2026-11-21"
check(home.follow_today(home._used + NEW_DAY_S) and home.page.number == 3, "unwritten: the same")
check(home.date.get_text() == "Sat 21 Nov · page 3", "with the new day")
(home_root / "journal" / "page-0002.json").unlink()
home_window.close()

# Stacked (the Journal under Today, 757 x 538): the hinge on the top edge, Next and To do
# beside the heading.
pocket = HingeStore(home_root / "hinge.json")
pocket.add_event("event:3:Review", "16:00", "Quarterly review with a long title")
wide, wide_window = build_home(757, 538)
wide.set_wide(True)
wide.set_hinge_edge("top")
wide.set_glance(None, task, None)
check(wide.glance.get_parent() is wide.head, "on its side Next and To do sit by the heading")
check(
    wide.hinge_button.get_valign() == Gtk.Align.START
    and wide.hinge_button.get_halign() == Gtk.Align.CENTER,
    "the hinge on the top edge",
)
wide.toggle_tray()
wide_picture = os.path.join(OUT, "journal-home-wide.png")
picture_of(wide, wide_picture)
ok, bounds = wide.canvas.compute_bounds(wide)
check(ok and bounds.get_height() > 250, "the page keeps its height: %.0f" % bounds.get_height())
wide.set_wide(False)
check(wide.glance.get_parent() is wide.body, "upright they go back under it")
wide_window.close()
print("pictures:", tray_picture, placed_picture, wide_picture)
sys.exit(1 if failures else 0)
