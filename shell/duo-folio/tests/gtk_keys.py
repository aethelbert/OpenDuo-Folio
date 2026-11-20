"""Folio's keyboard view under GTK 4 (tests/run-gtk.sh): its keys under the fingers, the
toolbar and its menu (the modes, Resize), the resize handles, a floating keyboard's grab bar,
the suggestions, pictures. Exit code 0 when everything holds."""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
import cairo  # noqa: E402
from gi.repository import Gtk  # noqa: E402
from gtkutil import colours, spin  # noqa: E402

from duofolio import keysmodel as km  # noqa: E402
from duofolio import keysplace as kp  # noqa: E402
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
full = kp.Surface("DSI-1", 0, 457, 538, 300, "all", False, True, True)
view.show_keys(full, rows, labels, False, False, kp.FULL, [kp.FULL, kp.FLOAT])
spin(300)
check(view.get_width() == 538, "the view fills the window: %d" % view.get_width())

typed, hidden, modes, handled, reset, picked = [], [], [], [], [], []
view.on_key = lambda key, pressed: typed.append((key.code, pressed))
view.on_hide = lambda: hidden.append(1)
view.on_mode = modes.append
view.on_handle = lambda name, dx, dy, done: handled.append((name, round(dx), round(dy), done))
view.on_reset = lambda: reset.append(1)
view.on_suggest = picked.append
canvas_asked = []
view.on_canvas = canvas_asked.append

# Two fingers: q down, then w down before q is up (fast typing); both type.
view.queue_draw()
spin(100)
q = next(k for k in view.laid if k.key.code == 16)
w = next(k for k in view.laid if k.key.code == 17)
view.touch_begin("one", q.x + 5, q.y + 5)
view.touch_begin("two", w.x + 5, w.y + 5)
check(sorted(view.pressed()) == sorted([q.key.id, w.key.id]), "both keys down: %r" % view.pressed())
view.touch_end("one", q.x + 5, q.y + 5)
view.touch_end("two", w.x + 5, w.y + 5)
check(typed == [(16, True), (17, True), (16, False), (17, False)], "q and w typed: %r" % typed)


def tap(rect):
    x, y, bw, bh = rect
    view.touch_begin("t", x + bw / 2, y + bh / 2)
    view.touch_end("t", x + bw / 2, y + bh / 2)


# The toolbar: put away, the menu; the menu: the modes offered, Resize.
check(set(view.bar_buttons(538)) == {"hide", "menu"}, "the toolbar: %r" % sorted(view.bar_buttons(538)))
tap(view.bar_buttons(538)["hide"])
check(hidden == [1], "the put-away button")
tap(view.bar_buttons(538)["menu"])
menu = view.bar_buttons(538)
check({"mode-full", "mode-float", "resize", "close"} == set(menu), "a tall screen's menu: %r" % sorted(menu))
check(all(r[0] + r[2] <= 538 for r in menu.values()), "the chips fit")
tap(menu["mode-float"])
check(modes == [kp.FLOAT] and not view.menu_open, "a mode picked")

# Resize: a handle on each side, measured on the screen; Reset and OK.
tap(view.bar_buttons(538)["menu"])
tap(view.bar_buttons(538)["resize"])
check(view.resizing, "Resize: the resize mode")
check(canvas_asked == [True], "Resize asks for the canvas: %r" % canvas_asked)
names = set(view.handles(538, 300))
check(names == {"top", "bottom", "left", "right"}, "Full's handles: %r" % sorted(names))
tx, ty, tw, th = view.handles(538, 300)["top"]
before = len(typed)
view.touch_begin("h", tx + tw / 2, ty + th / 2)
# the keyboard grew 40 px meanwhile: its surface is 40 px higher, the finger there too
view.surface = kp.Surface("DSI-1", 0, 417, 538, 340, "all", False, True, True)
view.touch_move("h", tx + tw / 2, ty + th / 2)
view.touch_end("h", tx + tw / 2, ty + th / 2)
check(handled[-2:] == [("top", 0, -40, False), ("top", 0, -40, True)], "the top edge on the screen: %r" % handled[-2:])
check(len(typed) == before, "resizing, nothing typed")
view.surface = full
lx, ly, lw, lh = view.handles(538, 300)["left"]
view.touch_begin("l", lx + 5, ly + 5)
view.touch_end("l", lx + 25, ly + 5)
check(handled[-1] == ("left", 20, 0, True), "the left edge: %r" % (handled[-1],))
tap(view.resize_buttons(538, 300)["reset"])
check(reset == [1], "Reset")
tap(view.resize_buttons(538, 300)["ok"])
check(not view.resizing, "OK: typing again")
check(canvas_asked == [True, False], "OK gives the canvas back: %r" % canvas_asked)

# On the canvas (resizing, moving: a see-through surface over the whole screen, the part drawn
# at its place in it) a finger's place is the screen's, whatever the part does meanwhile.
canvas_events = []
view.on_canvas = canvas_events.append
view.show_keys(full, rows, labels, False, False, kp.FULL, [kp.FULL, kp.FLOAT])
view.canvas_size = (view.get_width(), view.get_height())  # the window is the "screen" here
spin(100)
check(view.on_canvas_now(), "the canvas in use when the window has the screen's size")
view.surface = kp.Surface("DSI-1", 0, 100, 538, 200, "all", False, True, True)
view.queue_draw()
spin(50)
view.resizing = True
tx, ty, tw, th = view.handles(538, 200)["top"]
view.touch_begin("c1", tx + tw / 2, 100 + ty + th / 2)  # the screen's coordinates
view.surface = kp.Surface("DSI-1", 0, 60, 538, 240, "all", False, True, True)  # it grew meanwhile
view.touch_move("c1", tx + tw / 2, 100 + ty + th / 2 - 40)
view.touch_end("c1", tx + tw / 2, 100 + ty + th / 2 - 40)
check(handled[-1] == ("top", 0, -40, True), "on the canvas the drag is the finger's: %r" % (handled[-1],))
view.resizing = False
view.canvas_size = None
view.surface = full
check(not view.on_canvas_now(), "the canvas off")

# A split half: its outer and inner edges.
left_half = kp.Surface("DSI-1", 0, 300, 230, 238, "left", False, True, False)
view.show_keys(left_half, rows, labels, False, False, kp.SPLIT, [kp.FULL, kp.SPLIT, kp.FLOAT])
view.resizing = True
check(set(view.handles(230, 238)) == {"top", "bottom", "left", "inner-left"}, "a left half's handles")
right_half = kp.Surface("DSI-1", 527, 300, 230, 238, "right", False, False, True)
view.show_keys(right_half, rows, labels, False, False, kp.SPLIT, [kp.FULL, kp.SPLIT, kp.FLOAT])
check(set(view.handles(230, 238)) == {"top", "bottom", "inner-right", "right"}, "a right half's handles")
view.resizing = False
view.menu_open = True
chips = view.bar_buttons(230)
check({"mode-full", "mode-split", "mode-float"} <= set(chips), "Split offered on a wide screen")
check(all(r[0] + r[2] <= 230 for r in chips.values()), "the chips fit a half")
check(min(r[2] for n, r in chips.items() if n != "close") >= 120, "a half's menu: chips one per row, readable")
check(len({r[1] for n, r in chips.items() if n != "close"}) == 4, "one per row")
# while the menu is open the keys under it type nothing; a tap beside the chips closes it
before = len(typed)
my = chips["mode-split"][1] + 5
view.touch_begin("x", 225, 230)
view.touch_end("x", 225, 230)
check(len(typed) == before and not view.menu_open, "a tap beside the menu closes it, types nothing")
view.menu_open = False

# Floating: the grab bar moves it, the corner sizes it.
floating = kp.Surface("DSI-1", 40, 300, 360, 260, "all", True, True, True)
view.show_keys(floating, rows, labels, False, False, kp.FLOAT, [kp.FULL, kp.FLOAT])
gx, gy, gw, gh = view.grab_bar(360, 260)
view.touch_begin("g", gx + 100, gy + 5)
view.touch_end("g", gx + 130, gy - 15)
check(handled[-1] == ("move", 30, -20, True), "the grab bar moves it: %r" % (handled[-1],))
view.resizing = True
check(set(view.handles(360, 260)) == {"corner"}, "a floating keyboard's handle")
view.resizing = False

# The suggestion strip, as SwiftKey's; a tap picks a word.
view.show_keys(full, rows, labels, False, False, kp.FULL, [kp.FULL, kp.FLOAT])
view.show_suggestions(["help", "held", "hello"])
names = set(view.bar_buttons(538))
check({"s0", "s1", "s2"} <= names, "three suggestions in the toolbar: %r" % sorted(names))
tap(view.bar_buttons(538)["s1"])
check(picked == ["held"], "a suggestion picked: %r" % picked)
view.show_suggestions([])

# A touch cancelled lets its key go.
view.touch_begin("c", q.x + 5, q.y + 5)
view.touch_cancel()
check(typed[-1] == (16, False) and view.pressed() == [], "a cancelled touch lets the key go")


# Pictures: drawn straight into images (a widget snapshot under broadway can come out empty).
def picture(surface, mode, w, h, name, resizing=False, menu=False):
    view.show_keys(surface, rows, labels, False, False, mode, [kp.FULL, kp.SPLIT, kp.FLOAT])
    view.resizing, view.menu_open = resizing, menu
    image = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h)
    view._size = (0, 0)
    view._draw(view, cairo.Context(image), w, h)
    path = os.path.join(OUT, name)
    image.write_to_png(path)
    view.resizing = view.menu_open = False
    return path


paths = [
    picture(full, kp.FULL, 538, 300, "keys.png"),
    picture(full, kp.FULL, 538, 300, "keys-menu.png", menu=True),
    picture(full, kp.FULL, 538, 300, "keys-resize.png", resizing=True),
    picture(left_half, kp.SPLIT, 230, 238, "keys-split-left.png"),
    picture(floating, kp.FLOAT, 360, 260, "keys-float.png"),
]
check(all(len(colours(p)) > 20 for p in paths), "the pictures have their keys and labels")
window.close()
print("pictures:", " ".join(paths))
sys.exit(1 if failures else 0)
