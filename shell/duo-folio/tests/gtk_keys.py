"""Folio's keyboard view under GTK 4 (tests/run-gtk.sh): its keys under a finger, the bar's
buttons, the drag that resizes it, a picture. Exit code 0 when everything holds."""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gtk  # noqa: E402
from gtkutil import colours, spin  # noqa: E402

from duofolio import keysmodel as km  # noqa: E402
from duofolio.keysview import KeyboardView  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


US = dict(zip(range(16, 26), "qwertyuiop"))
US.update(zip(range(30, 39), "asdfghjkl"))
US.update(zip(range(44, 51), "zxcvbnm"))
US.update({51: ",", 52: "."})


def lookup(code, shifted):
    c = US.get(code, "")
    return c.upper() if shifted else c


rows = km.rows(km.LETTERS)
labels = {k.id: km.label(k, lookup, False) for row in rows for k in row}
view = KeyboardView()
window = Gtk.Window()
window.set_default_size(538, 300)
window.set_child(view)
window.present()
(piece,) = km.pieces([km.Panel("DSI-1", 0, 0, 538, 757)], "DSI-1", km.WHOLE, 0.4)
view.show_keys(piece, rows, labels, False, False, False)
spin(300)
check(view.get_width() == 538, "the view fills the window: %d" % view.get_width())

typed, hidden, arranged, resized = [], [], [], []
view.on_key = lambda key, pressed: typed.append((key.code, pressed))
view.on_hide = lambda: hidden.append(1)
view.on_arrange = lambda: arranged.append(1)
view.on_resize = lambda dy, done: resized.append((round(dy), done))

# Two fingers: q down, then w down before q is up (fast typing); both type.
view.queue_draw()
spin(100)
q = next(k for k in view.laid if k.key.code == 16)
w = next(k for k in view.laid if k.key.code == 17)
view.touch_begin("one", q.x + 5, q.y + 5)
view.touch_begin("two", w.x + 5, w.y + 5)
check(sorted(view.pressed()) == sorted([q.key.id, w.key.id]), "both keys down: %r" % view.pressed())
view.touch_end("one", q.y + 5)
view.touch_end("two", w.y + 5)
check(typed == [(16, True), (17, True), (16, False), (17, False)], "q and w typed: %r" % typed)

# The bar: the put-away button; one panel: no split button; a drag resizes.
buttons = view.bar_buttons(538)
check("hide" in buttons and "arrange" not in buttons, "one panel: put away, no split: %r" % buttons)
hx, hy, hw, hh = buttons["hide"]
view.touch_begin("h", hx + 5, hy + 5)
view.touch_end("h", hy + 5)
check(hidden == [1], "the put-away button")
view.touch_begin("d", 270, 20)
view.touch_move("d", 270, -40)
view.touch_end("d", -80)
check(resized == [(-60, False), (-100, True)], "the bar dragged up: %r" % resized)
check(typed[-1] == (17, False), "the bar types nothing")

# A touch cancelled lets its key go.
view.touch_begin("c", q.x + 5, q.y + 5)
view.touch_cancel()
check(typed[-1] == (16, False) and view.pressed() == [], "a cancelled touch lets the key go")

# Side by side, whole: the split button too.
(piece2,) = km.pieces(
    [km.Panel("DSI-1", 0, 0, 538, 757), km.Panel("DSI-2", 564, 0, 538, 757)], "DSI-1", km.WHOLE, 0.4
)
view.show_keys(piece2, rows, labels, True, False, False)
spin(100)
ax, ay, aw, ah = view.bar_buttons(538)["arrange"]
view.touch_begin("a", ax + 5, ay + 5)
view.touch_end("a", ay + 5)
check(arranged == [1], "the split button")

# The picture: the view drawn straight into an image (a widget snapshot under broadway can
# come out empty), with Shift on and q held.
import cairo  # noqa: E402

view.touch_begin("p", q.x + 5, q.y + 5)
image = cairo.ImageSurface(cairo.FORMAT_ARGB32, 538, 300)
view._size = (0, 0)
view._draw(view, cairo.Context(image), 538, 300)
path = os.path.join(OUT, "keys.png")
image.write_to_png(path)
view.touch_end("p", q.y + 5)
check(len(colours(path)) > 20, "the keyboard picture has its keys and labels")
window.close()
print("picture:", path)
sys.exit(1 if failures else 0)
