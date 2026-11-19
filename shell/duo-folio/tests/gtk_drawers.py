"""The app menu and the shade under GTK 4 (tests/run-gtk.sh): content, callbacks, pictures.
Exit code 0 when everything holds."""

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
from duofolio.appmenu import AppEntry  # noqa: E402
from duofolio.drawerviews import AppMenuView, Note, ShadeView  # noqa: E402
from duofolio.shademodel import tiles  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
failures = []


def check(condition, message):
    if not condition:
        failures.append(message)
        print("FAIL:", message, flush=True)


def labels(widget):
    found, stack = [], [widget]
    while stack:
        w = stack.pop()
        if isinstance(w, Gtk.Label):
            found.append(w.get_text())
        child = w.get_first_child()
        while child is not None:
            stack.append(child)
            child = child.get_next_sibling()
    return found


def show(view):
    window = Gtk.Window()
    window.set_default_size(tokens.px(432), tokens.px(608))
    window.set_child(view)
    window.present()
    spin(300)
    return window


provider = Gtk.CssProvider()
provider.load_from_data(style.css().encode())
Gtk.StyleContext.add_provider_for_display(
    Gdk.Display.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
)

# The app menu: every entry once, a tap reports its id, set again with the same list does nothing.
menu = AppMenuView()
launched = []
menu.on_launch = launched.append
entries = [AppEntry("a%d.desktop" % i, "App %d" % i, "application-x-executable") for i in range(14)]
menu.set_entries(entries)
w1 = show(menu)
names = [t for t in labels(menu) if t.startswith("App ")]
check(len(names) == 14, "14 apps in the menu: %d" % len(names))
check("Apps" in labels(menu), "the menu has its title")
menu.buttons["a3.desktop"].emit("clicked")
check(launched == ["a3.desktop"], "a tap launches that app: %r" % launched)
before = menu.buttons["a0.desktop"]
menu.set_entries(list(entries))
check(menu.buttons["a0.desktop"] is before, "the same list does not rebuild the grid")
render(menu, os.path.join(OUT, "apps.png"), background=tokens.NIGHT)
check(len(colours(os.path.join(OUT, "apps.png"))) > 3, "the app menu picture has colours")
w1.close()

# The shade: tiles, the clock on one panel only, notifications with open and dismiss.
shade = ShadeView()
tapped, opened, dismissed, cleared, closed = [], [], [], [], []
shade.on_tile = tapped.append
shade.on_note_open = opened.append
shade.on_note_dismiss = dismissed.append
shade.on_clear = lambda: cleared.append(1)
shade.on_close = lambda: closed.append(1)
shade.set_clock("20:41", "Thursday, 19 November", True)
shade.set_tiles(tiles({"bluetooth": True}, wifi_on=True))
shade.set_notes(
    [Note(7, "Messages", "Mira", "leaving at 5"), Note(8, "Mail", "Report", "attached")]
)
w2 = show(shade)
text = labels(shade)
check("20:41" in text and "Thursday, 19 November" in text, "the shade shows the time and date")
check("Mira" in text and "Report" in text, "the notifications show")
shade.tile_buttons["wifi"].emit("clicked")
check(tapped == ["wifi"], "a tile tap is reported: %r" % tapped)
check(shade.tile_buttons["wifi"].has_css_class("on"), "an on tile looks on")
check(not shade.tile_buttons["dnd"].has_css_class("on"), "an off tile looks off")
shade.note_rows[7][0].emit("clicked")
shade.note_rows[8][1].emit("clicked")
check(opened == [7] and dismissed == [8], "open and dismiss: %r %r" % (opened, dismissed))
shade.clear_button.emit("clicked")
check(cleared == [1], "clear all")
render(shade, os.path.join(OUT, "shade.png"), background=tokens.NIGHT)
check(has_colour(os.path.join(OUT, "shade.png"), tokens.NIGHT), "the shade is Night")
shade.set_clock("20:41", "Thursday, 19 November", False)
check(not shade.clock.get_visible(), "no clock on the other panel")
shade.set_notes([])
check("No notifications" in labels(shade), "an empty shade says so")
w2.close()

print("pictures:", os.path.join(OUT, "apps.png"), os.path.join(OUT, "shade.png"))
sys.exit(1 if failures else 0)
