"""The Journal notebook (duofolio/notebook.py) under GTK 4: a spread of two pages that turn
together, split at the hinge when spread over side-by-side panels. Exit code 0 when all holds."""

import os
import pathlib
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "duo-shell"))

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk  # noqa: E402
from gtkutil import spin  # noqa: E402

from duofolio.notebook import NotebookWindow  # noqa: E402

failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


root = pathlib.Path(tempfile.mkdtemp(prefix="folio-notebook-"))
SIDE = [
    {"name": "DSI-1", "x": 0, "y": 0, "w": 538, "h": 757},
    {"name": "DSI-2", "x": 564, "y": 0, "w": 538, "h": 757},
]
app = Gtk.Application(application_id="org.duo2os.JournalTest")
app.register(None)
win = NotebookWindow(app, root / "data", root / "config", start=3, panels=lambda: SIDE)
win.present()
spin(300)
check((win.left.page.number, win.right.page.number) == (3, 4), "a spread: pages 3 and 4")
win.right.next_button.emit("clicked")  # the right page turns on: the spread follows
spin(100)
check(win.left.page.number + 1 == win.right.page.number, "the pages turn together")
win.fit(1102, 709)
check(win.right.get_visible() and win.gap.get_visible(), "spread over both panels: two pages")
check(
    win.gap.get_size_request()[0] == 26,
    "the gap between them is the hinge's: %r" % (win.gap.get_size_request(),),
)
win.fit(538, 709)
check(not win.right.get_visible() and not win.gap.get_visible(), "on one panel: one page")
check(win.close_button is not None, "the notebook can be closed")
win.close()

# Without calling fit(): a notebook one panel wide fits itself to one page as it is laid out.
one = NotebookWindow(app, root / "data", root / "config", start=1, panels=lambda: SIDE)
one.set_default_size(538, 709)
one.present()
spin(600)
check(not one.right.get_visible(), "one panel wide: one page, by itself (%d px)" % one.get_width())
one.close()

# ... and spread wide (as when Folio spans it), it shows the second page by itself.
wide = NotebookWindow(app, root / "data", root / "config", start=1, panels=lambda: SIDE)
wide.set_default_size(1102, 709)
wide.present()
spin(800)
check(wide.right.get_visible(), "spread wide: two pages, by itself (%d px)" % wide.get_width())
wide.close()
sys.exit(1 if failures else 0)
