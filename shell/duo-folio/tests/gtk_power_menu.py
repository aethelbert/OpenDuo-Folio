"""The power menu under GTK 4 (tests/run-gtk.sh): its actions, a way out, a picture.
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
from gtkutil import render, spin  # noqa: E402

from duofolio import style, tokens  # noqa: E402
from duofolio.powermenu import PowerMenuView  # noqa: E402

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

# The shade (mockup board 9): the notes face (icons, notifications, media) and the settings face.
# The power menu: three actions and a way out.
menu_view = PowerMenuView()
chosen = []
menu_view.on_action = chosen.append
w4 = show(menu_view)
check(set(menu_view.buttons) == {"poweroff", "reboot", "lock"}, "power off, restart, lock")
text = labels(menu_view)
check("Power off" in text and "Restart" in text and "Lock" in text, "the actions are named")
menu_view.buttons["reboot"].emit("clicked")
menu_view.cancel()
check(chosen == ["reboot", "cancel"], "the choice and the way out: %r" % chosen)
render(menu_view, os.path.join(OUT, "power.png"), background=tokens.NIGHT)
w4.close()

print("picture:", OUT + "/power.png")
sys.exit(1 if failures else 0)
