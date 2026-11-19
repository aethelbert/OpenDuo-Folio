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
from duofolio.journalview import JournalView  # noqa: E402
from duofolio.settings import SettingsStore  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
TODAY = "2026-11-19"
failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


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
check(view.title.get_text() == "Page 1", "title is Page 1: %r" % view.title.get_text())
check(view.date.get_text() == "Thu 19 Nov", "date is Thu 19 Nov: %r" % view.date.get_text())
check(not view.next_button.get_sensitive(), "no next page from an empty last page")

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
check(view.title.get_text() == "Page 2" and view.page.strokes == [], "Page 2 is new and empty")
check(view.prev_button.get_sensitive() and not view.next_button.get_sensitive(), "page 2 buttons")
view._previous()
check(view.title.get_text() == "Page 1" and len(view.page.strokes) == 2, "back on page 1")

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
check(has_colour(picture, tokens.INK), "the picture has Ink")
check(has_colour(picture, tokens.AMBER), "the picture has Amber ink")
print("pictures:", picture)
sys.exit(1 if failures else 0)
