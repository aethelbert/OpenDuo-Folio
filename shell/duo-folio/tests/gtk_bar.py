"""The status bar under GTK 4 (tests/run-gtk.sh): both roles, the pill menu, the glyphs, the
callbacks and pictures. Exit code 0 when everything holds."""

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
from duofolio.barmodel import Waiting, WindowInfo, bar_content  # noqa: E402
from duofolio.barview import BarView  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
LEFT, RIGHT = "DSI-1", "DSI-2"
failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


def show(view):
    window = Gtk.Window()
    window.set_default_size(tokens.px(432), tokens.BAR_HEIGHT)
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

# The left panel's bar: clock and status, nothing else.
left = BarView(left=True)
left.set_status("9:41", 78, False, "network-wireless-signal-good-symbolic")
left.set_content(bar_content(LEFT, LEFT, RIGHT, None, [Waiting("a", "A", "x")], True))
w1 = show(left)
check(left.clock.get_visible() and left.clock.get_text() == "9:41", "the clock shows on the left")
check(not left.pill.get_visible(), "no pill on the left")
check(left.glyph_buttons == [], "no glyphs on the left")
check(left.battery_label.get_text() == "78%", "battery percentage")
render(left, os.path.join(OUT, "bar-left.png"), background=tokens.PAPER)
check(len(colours(os.path.join(OUT, "bar-left.png"))) > 3, "the left picture has colours")
check(not left.mobile_button.get_visible(), "no SIM: no mobile icon")
taps = []
left.on_mobile_tap = lambda: taps.append(1)
left.set_status(
    "9:41", 78, False, None,
    {"icon": "network-cellular-signal-good-symbolic", "text": "Opco", "locked": False},
)  # fmt: skip
check(left.mobile_button.get_visible(), "a SIM shows the mobile icon")
check(left.operator.get_text() == "Opco", "the operator shows")
left.mobile_button.emit("clicked")
check(taps == [1], "a tap on the mobile icon is reported")
left.set_status(
    "9:41", 78, False, None,
    {"icon": "auth-sim-locked-symbolic", "text": "", "locked": True},
)  # fmt: skip
check(
    left.mobile_button.get_visible() and left.operator.get_text() == "", "a locked SIM: icon only"
)
# An app open under the bar: the bar takes its colour (and readable text), and goes back after.
# (Checked through the style GTK resolves: a fresh snapshot after a restyle is empty here.)
left.set_tint((200, 40, 40))
spin(200)
fg = left.get_color()
check(
    (round(fg.red, 2), round(fg.green, 2)) == (1.0, 1.0),
    "light text on the app's dark colour: %s" % fg.to_string(),
)
check(left.tint_foreground() == "#FFFFFF", "light text on a dark tint")
check(
    "rgb(200,40,40)" in left._tint_provider.to_string().replace(" ", ""),
    "the bar's background is the app's",
)
left.set_tint((245, 245, 240))
check(left.tint_foreground() == tokens.INK, "dark text on a light tint")
left.set_tint(None)
spin(200)
fg = left.get_color()
check(fg.red < 0.5, "home again: the panel's own text colour: %s" % fg.to_string())
check(left._tint_provider.to_string().strip() == "", "home again: no tint")
w1.close()

# The right panel's bar: the pill for a window, five waiting apps (3 glyphs and +2).
right = BarView(left=False)
window = WindowInfo(7, "org.kde.konsole", "Konsole", LEFT, False, True, False)
waiting = [Waiting("k%d" % i, "App %d" % i, "mail-unread-symbolic") for i in range(5)]
right.set_content(bar_content(RIGHT, LEFT, RIGHT, window, waiting, True))
chosen, tapped = [], []
right.on_pill_action = chosen.append
right.on_glyph_tap = tapped.append
w2 = show(right)
check(not right.status_box.get_visible(), "no clock on the right")
check(right.pill_label.get_text() == "Konsole", "the pill names the window")
check(
    right.menu_labels() == ["Move to other panel", "Span both panels", "Close"],
    "menu: %r" % right.menu_labels(),
)
check(len(right.glyph_buttons) == 3 and right.more.get_text() == "+2", "3 glyphs and +2")
check(
    right.pill.get_height() >= 44,
    "the pill's tap target is at least 44 px (%d)" % right.pill.get_height(),
)
right.pill_items[1][1].emit("clicked")
right.glyph_buttons[0][1].emit("clicked")
check(chosen == ["span"], "choosing an item: %r" % (chosen,))
check(tapped == ["k0"], "tapping a glyph: %r" % (tapped,))
picture = os.path.join(OUT, "bar-right.png")
render(right, picture, background=tokens.NIGHT)
check(len(colours(picture)) > 3, "the right picture has colours")
check(has_colour(picture, tokens.AMBER_TEXT, minimum=10), "amber glyphs on the right")
check(has_colour(picture, tokens.SLAB), "the pill's slab")

# Home: no window.
right.set_content(bar_content(RIGHT, LEFT, RIGHT, None, [], True))
check(right.pill_label.get_text() == "Today", "home names Today")
check(right.menu_labels() == ["Settings", "Finger writes ✓"], "home menu: %r" % right.menu_labels())
check(
    right.glyph_buttons == [] and right.more.get_parent() is None,
    "glyphs cleared",
)
w2.close()
print("pictures:", picture)
sys.exit(1 if failures else 0)
