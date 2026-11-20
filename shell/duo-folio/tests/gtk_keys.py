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

# The toolbar, as SwiftKey's: the put-away button and the menu button; the menu's chips.
reset = []
view.on_reset = lambda: reset.append(1)
buttons = view.bar_buttons(538)
check(set(buttons) == {"hide", "menu"}, "the toolbar: put away and the menu: %r" % sorted(buttons))
hx, hy, hw, hh = buttons["hide"]
view.touch_begin("h", hx + 5, hy + 5)
view.touch_end("h", hy + 5)
check(hidden == [1], "the put-away button")


def tap_bar(name):
    bx, by, bw, bh = view.bar_buttons(538)[name]
    view.touch_begin(name, bx + bw / 2, by + bh / 2)
    view.touch_end(name, by + bh / 2)


tap_bar("menu")
check(
    set(view.bar_buttons(538)) == {"resize", "close"},
    "one panel: Resize, no Split: %r" % sorted(view.bar_buttons(538)),
)
tap_bar("resize")
check(view.resizing, "Resize: the keyboard is in its resize mode")
before = len(typed)
view.touch_begin("k", q.x + 5, q.y + 5)  # on a key: it drags, it does not type
view.touch_move("k", q.x + 5, q.y - 55)
view.touch_end("k", q.y - 95)
check(len(typed) == before, "resizing, the keys type nothing")
check(resized == [(-60, False), (-100, True)], "a drag in the resize mode: %r" % resized)
ox, oy, ow, oh = view.resize_buttons(538, 300)["reset"]
view.touch_begin("r", ox + 5, oy + 5)
view.touch_end("r", oy + 5)
check(reset == [1], "Reset")
ox, oy, ow, oh = view.resize_buttons(538, 300)["ok"]
view.touch_begin("o", ox + 5, oy + 5)
view.touch_end("o", oy + 5)
check(not view.resizing and set(view.bar_buttons(538)) == {"hide", "menu"}, "OK: typing again")

# The suggestion strip between the toolbar's buttons, as SwiftKey's; a tap picks a word.
picked = []
view.on_suggest = picked.append
view.show_suggestions(["help", "held", "hello"])
names = set(view.bar_buttons(538))
check({"s0", "s1", "s2"} <= names, "three suggestions in the toolbar: %r" % sorted(names))
sx, sy, sw, sh = view.bar_buttons(538)["s1"]
hx2 = view.bar_buttons(538)["hide"]
check(sx >= hx2[0] + hx2[2], "the suggestions after the put-away button")
view.touch_begin("s", sx + 5, sy + 5)
view.touch_end("s", sy + 5)
check(picked == ["held"], "a suggestion picked: %r" % picked)
view.show_suggestions([])
check(not {"s0", "s1", "s2"} & set(view.bar_buttons(538)), "no words: no chips")

# A touch cancelled lets its key go.
view.touch_begin("c", q.x + 5, q.y + 5)
view.touch_cancel()
check(typed[-1] == (16, False) and view.pressed() == [], "a cancelled touch lets the key go")

# Side by side, whole: the menu offers Split too.
(piece2,) = km.pieces(
    [km.Panel("DSI-1", 0, 0, 538, 757), km.Panel("DSI-2", 564, 0, 538, 757)], "DSI-1", km.WHOLE, 0.4
)
view.show_keys(piece2, rows, labels, True, False, False)
spin(100)
tap_bar("menu")
check("arrange" in view.bar_buttons(538), "side by side: Split in the menu")
tap_bar("arrange")
check(arranged == [1], "Split")

# Stacked, the whole lower panel: nothing to adjust, so no menu button.
(piece3,) = km.pieces(
    [km.Panel("DSI-1", 0, 538, 757, 538), km.Panel("DSI-2", 0, 0, 757, 538)], "DSI-2", km.WHOLE, 0.4
)
view.menu_open = False
view.show_keys(piece3, rows, labels, False, False, False)
check(
    set(view.bar_buttons(757)) == {"hide"},
    "stacked: only put away: %r" % sorted(view.bar_buttons(757)),
)
view.show_keys(piece2, rows, labels, False, False, False)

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
