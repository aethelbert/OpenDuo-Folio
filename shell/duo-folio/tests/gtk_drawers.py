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
from duofolio.mpris import PlayerInfo  # noqa: E402
from duofolio.shademodel import Readings, quick_icons, setting_tiles  # noqa: E402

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


# Search: typing narrows the grid by a word's start; clearing shows every app again.
def shown_apps():
    return [b for b in menu.buttons.values() if b.get_parent().get_child_visible()]


menu.search.set_text("App 1")
spin(400)
check(len(shown_apps()) == 5, "search 'App 1': App 1, 10-13: %d" % len(shown_apps()))
menu.search.set_text("zzz")
spin(400)
check(shown_apps() == [], "nothing matches: none shown")
menu.clear_search()
spin(400)
check(len(shown_apps()) == 14, "cleared: every app again")

# Stacked panels: one menu over both panels. The lower one shows what comes after the upper
# one's view and they scroll as one list; the one search, above, narrows both.
many = [
    AppEntry("m%02d.desktop" % i, "Many %02d" % i, "application-x-executable") for i in range(60)
]
upper = AppMenuView()
upper.set_entries(many)
w_up = show(upper)
lower = AppMenuView()
lower.set_entries(many)
w_low = show(lower)
lower.set_spread(upper)
spin(300)
check(
    not lower.search.get_visible() and not lower.title.get_visible(),
    "the lower part: no title, no search",
)
up_adj, low_adj = upper.scroll.get_vadjustment(), lower.scroll.get_vadjustment()


def follows():
    want = min(
        up_adj.get_value() + up_adj.get_page_size(), low_adj.get_upper() - low_adj.get_page_size()
    )
    return abs(low_adj.get_value() - want) < 1.5


check(
    up_adj.get_page_size() > 0 and follows(), "at rest the lower part starts where the upper ends"
)
up_adj.set_value(120)
spin(100)
check(
    follows(),
    "scrolled above: the lower part moves with it (%.0f, %.0f)"
    % (up_adj.get_value(), low_adj.get_value()),
)
low_adj.set_value(low_adj.get_value() + 80)
spin(100)
check(
    follows() and abs(up_adj.get_value() - 200) < 1.5,
    "scrolled below: the upper part moves with it",
)
low_adj.set_value(low_adj.get_upper())
spin(100)
check(follows(), "at the end neither part runs past the other")
check(
    not lower.handle.get_visible() and upper.handle.get_visible(), "one handle, on the upper part"
)
# Opened again: the menu starts at the top of the list, the lower part right after the upper.
upper.to_start()
lower.to_start()
spin(100)
check(up_adj.get_value() == 0 and follows(), "opened again: at the start, the parts in line")
upper.search.set_text("Many 1")
spin(400)
low_shown = [b for b in lower.buttons.values() if b.get_parent().get_child_visible()]
check(len(low_shown) == 10, "the search above narrows the lower part too: %d" % len(low_shown))
lower.set_spread(None)
spin(400)
check(lower.search.get_visible(), "one panel again: its own search")
low_shown = [b for b in lower.buttons.values() if b.get_parent().get_child_visible()]
check(len(low_shown) == 60, "and its own (empty) search keeps every app: %d" % len(low_shown))
w_up.close()
w_low.close()
render(menu, os.path.join(OUT, "apps.png"), background=tokens.NIGHT)
check(len(colours(os.path.join(OUT, "apps.png"))) > 3, "the app menu picture has colours")
w1.close()

# The shade (mockup board 9): the notes face (icons, notifications, media) and the settings face.
shade = ShadeView()
tapped, opened, dismissed, acted, cleared, closed, gear, bright = [], [], [], [], [], [], [], []
shade.on_tile = tapped.append
shade.on_note_open = opened.append
shade.on_note_dismiss = dismissed.append
shade.on_note_action = lambda nid, key: acted.append((nid, key))
shade.on_clear = lambda: cleared.append(1)
shade.on_close = lambda: closed.append(1)
shade.on_settings = lambda: gear.append(1)
shade.on_brightness = bright.append
readings = Readings(wifi=True, wifi_name="Home", bluetooth=True, rotate_auto=True, torch=False)
shade.set_header("9:41", "Thu 19 Nov · 78%", True)
shade.set_quick(quick_icons(readings))
shade.set_settings(setting_tiles(readings))
shade.set_brightness(60, False)
shade.set_notes(
    [
        Note(7, "Messages · Mira", "leaving work at 5, ok?", "", "now", (("reply", "Reply"),)),
        Note(8, "Mail · 2 new", "Lease office", "Theo — Photos", "09:12", ()),
    ]
)
shade.set_player(PlayerInfo("org.mpris.MediaPlayer2.x", "Night Drive", "Artist", True, 60.0, 180.0))
shade.set_single(True)
w2 = show(shade)
text = labels(shade)
check(shade.face == "notes", "the first pull shows the notes face")
check("9:41" in text and "Thu 19 Nov · 78%" in text, "the header has the time and the date line")
check("leaving work at 5, ok?" in text and "Lease office" in text, "the notifications show")
check("Night Drive" in text, "the media card shows what plays")
check(shade.footer.get_visible(), "one screen: 'pull again for every setting' shows")
check(shade.quick.get_visible(), "one screen: the icon row shows")
check(len(shade.quick_buttons) == 6, "six round icons: %d" % len(shade.quick_buttons))
check(shade.quick_buttons["wifi"].has_css_class("on"), "an on icon looks on")
check(not shade.quick_buttons["dnd"].has_css_class("on"), "an off icon looks off")
shade.quick_buttons["wifi"].emit("clicked")
check(tapped == ["wifi"], "an icon tap is reported: %r" % tapped)
shade.note_rows[7][0].emit("clicked")
shade.note_rows[8][1].emit("clicked")
shade.note_rows[7][2]["reply"].emit("clicked")
check(opened == [7] and dismissed == [8], "open and dismiss: %r %r" % (opened, dismissed))
check(acted == [(7, "reply")], "a notification's action: %r" % acted)
shade.clear_button.emit("clicked")
check(cleared == [1], "clear all")
render(shade, os.path.join(OUT, "shade.png"), background=tokens.NIGHT)
check(has_colour(os.path.join(OUT, "shade.png"), tokens.NIGHT), "the shade is Night")
shade.set_face("settings")
spin(300)
text = labels(shade)
check(shade.face == "settings", "the second pull shows every setting")
check("Mobile data" in text and "Home" in text and "Automatic" in text, "settings with subtitles")
shade.setting_buttons["bluetooth"].emit("clicked")
check(tapped[-1] == "bluetooth", "a setting tap is reported")
shade.gear.emit("clicked")
check(gear == [1], "the gear opens Settings")


def tile_places():
    return [tuple(shade.settings.query_child(b)[:2]) for b in shade.setting_buttons.values()]


check(max(c for c, _r in tile_places()) == 1, "upright: the settings two across")
shade.set_columns(4)
spin(100)
places = tile_places()
check(
    max(c for c, _r in places) == 3 and max(r for _c, r in places) == 1,
    "a wide panel: four across, two rows: %r" % places,
)
check(len(set(places)) == len(places), "no two tiles in one place")
shade.set_columns(2)
shade.set_single(False)
check(not shade.footer.get_visible(), "two screens: no 'pull again' footer")
check(not shade.quick.get_visible(), "two screens: no icon row (the settings panel has them)")
shade.set_header("9:41", "Thu 19 Nov · 78%", False)
check(not shade.time.get_visible(), "the time hidden where another panel shows it")
shade.set_face("notes")
shade.set_notes([])
check("No notifications" in labels(shade), "an empty shade says so")
w2.close()

# The settings face on its own (a fresh view: broadway's snapshot of a relaid-out stack is empty).
second = ShadeView()
second.set_header("9:41", "", True)
second.set_settings(setting_tiles(readings))
second.set_brightness(60, False)
second.set_face("settings")
w3 = show(second)
render(second, os.path.join(OUT, "shade-settings.png"), background=tokens.NIGHT)
check(len(colours(os.path.join(OUT, "shade-settings.png"))) > 3, "the settings picture has colours")
w3.close()

# The power menu: three actions and a way out.
from duofolio.drawerviews import PowerMenuView  # noqa: E402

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

print("pictures:", OUT + "/apps.png", OUT + "/shade.png", OUT + "/shade-settings.png")
sys.exit(1 if failures else 0)
