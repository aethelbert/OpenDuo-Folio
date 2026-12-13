"""The Appearance page under GTK 4 + libadwaita (tests/run-gtk.sh
tests/gtk_appearance_page.py): laid out at one panel's size, its text
checked, the choices sent to duo-appearance (a stand-in: nothing is applied),
the two times shown only for Automatic; the themes and the colours of
one's own written to colours.json. Pictures to $OUT."""

import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
gi.require_version("Gsk", "4.0")
gi.require_version("Graphene", "1.0")
from gi.repository import Adw, Gdk, Gio, GLib, Gtk  # noqa: E402
from gtk_battery_page import render, spin, texts  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")


def read_json(path):
    import json

    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def hex_of(button):
    c = button.get_rgba()
    return "#" + "".join("%02X" % round(v * 255) for v in (c.red, c.green, c.blue))


def chosen(page):
    return [name for name, tile in page.tiles.items() if tile.has_css_class("selected")]


def look_light(light):
    """The page itself as the phone shows it (duo-appearance is a stand-in here)."""
    scheme = Adw.ColorScheme.FORCE_LIGHT if light else Adw.ColorScheme.FORCE_DARK
    Adw.StyleManager.get_default().set_color_scheme(scheme)
    spin(300)


def to_colours(page):
    """Scroll the page to its last group, the colours of one's own."""
    todo = [page.prefs]
    while todo:
        w = todo.pop(0)
        if isinstance(w, Gtk.ScrolledWindow):
            adj = w.get_vadjustment()
            adj.set_value(adj.get_upper() - adj.get_page_size())
            break
        child = w.get_first_child()
        while child is not None:
            todo.append(child)
            child = child.get_next_sibling()
    spin(300)


def main():
    os.environ["HOME"] = tempfile.mkdtemp()
    from duosettings import appearance as ap
    from duosettings import appearancepage
    from duosettings import colourprefs as cp
    from duosettings import main as dmain

    calls = []

    def tool(argv, done=None):
        """duo-appearance: it saves what it was told, a moment later."""

        def run():
            prefs = ap.load()
            prefs["mode"] = argv[2]
            prefs["light_from"], prefs["dark_from"] = (ap.parse_hhmm(argv[i]) for i in (4, 6))
            ap.save(prefs)
            done(True, "")
            return False

        calls.append(argv)
        GLib.timeout_add(60, run)

    appearancepage.run_async = tool
    appearancepage.now_minutes = lambda: 12 * 60  # midday: Automatic is light
    app = Adw.Application(
        application_id="org.duo2os.SettingsTest", flags=Gio.ApplicationFlags.NON_UNIQUE
    )
    failures, st = [], {}

    def activate(a):
        css = Gtk.CssProvider()
        css.load_from_string(dmain.CSS)
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )
        Adw.StyleManager.get_default().set_color_scheme(Adw.ColorScheme.FORCE_DARK)
        win = dmain.Window(a)
        win.set_default_size(538, 757)
        win.present()
        st["win"] = win

    app.connect("activate", activate)
    app.register(None)
    app.activate()
    spin(800)
    win = st["win"]
    if not win.open_tag("appearance"):
        failures.append("duo-settings appearance does not open the page")
    page = win.current
    spin(600)
    t = texts(win)
    for want in ("Appearance", "Theme", "Style", "Dark", "Android apps", "Colours of your own"):
        if not any(want in (s or "") for s in t):
            failures.append("missing: " + want)
    for theme in cp.THEMES.values():
        if theme.title not in t or theme.about not in t:
            failures.append("the picker lacks " + theme.title)
    # no file: Affluent, light
    if chosen(page) != ["affluent"] or page.style.get_selected() != 1:
        failures.append("at first: %s, style %d" % (chosen(page), page.style.get_selected()))
    if hex_of(page.colour_buttons["accent"]) != "#005FB8":
        failures.append("Affluent's accent is %s" % hex_of(page.colour_buttons["accent"]))
    if page.light.get_visible() or page.dark.get_visible():
        failures.append("the times show for Light")
    if page.reset.get_sensitive():
        failures.append("nothing of one's own, and the reset can be tapped")
    look_light(True)
    render(win, os.path.join(OUT, "appearance-light.png"))

    # a theme: written at once, light as it was; nothing else changes
    page.tiles["classic"].emit("clicked")
    spin(200)
    data = read_json(cp.PATH)
    if (data.get("theme"), data.get("scheme"), data.get("font")) != (
        "classic",
        "light",
        "DejaVu Sans Condensed",
    ):
        failures.append("Classic wrote %r" % data)
    if chosen(page) != ["classic"] or hex_of(page.colour_buttons["accent"]) != "#000080":
        failures.append("Classic: %s" % chosen(page))
    if calls:
        failures.append("a theme changed the style: %r" % calls)

    # Dark: the theme's dark colours at once, the apps through duo-appearance
    page.style.set_selected(0)
    spin(200)
    data = read_json(cp.PATH)
    if (data.get("theme"), data.get("scheme")) != ("classic", "dark"):
        failures.append("Dark wrote %r" % data)
    if not calls or calls[-1][:3] != ["duo-appearance", "set", "dark"]:
        failures.append("Dark sent %r" % calls[-1:])
    look_light(False)
    render(win, os.path.join(OUT, "appearance-dark.png"))
    page.tiles["affluent"].emit("clicked")
    spin(200)
    if hex_of(page.colour_buttons["accent"]) != "#60CDFF":
        failures.append("Affluent dark's accent %s" % hex_of(page.colour_buttons["accent"]))

    page.style.set_selected(2)
    spin(300)
    if not (page.light.get_visible() and page.dark.get_visible()):
        failures.append("the times do not show for Automatic")
    want = ["duo-appearance", "set", "auto", "--light-from", "07:00", "--dark-from", "19:00"]
    if calls[-1] != want:
        failures.append("Automatic sent %r" % (calls[-1:],))
    if read_json(cp.PATH).get("scheme") != "light":
        failures.append("Automatic at midday is not light")
    page.dark.set_selected(4)  # 20:00
    spin(200)
    if calls[-1][-1] != "20:00":
        failures.append("Dark from sent %r" % calls[-1])
    page.style.set_selected(1)
    spin(200)
    if calls[-1][2] != "light" or page.light.get_visible():
        failures.append("Light: %r, times visible %s" % (calls[-1], page.light.get_visible()))

    # a colour of one's own: kept with its theme, through Dark and Light and other themes
    rgba = Gdk.RGBA()
    rgba.parse("#8A2BE2")
    page.colour_buttons["accent"].set_rgba(rgba)
    spin(200)
    data = read_json(cp.PATH)
    if data.get("accent") != "#8A2BE2" or data.get("surface") != "#F9F9F9":
        failures.append("a colour by hand wrote %r" % data)
    if not page.reset.get_sensitive():
        failures.append("a colour of one's own cannot be taken back")
    page.tiles["metronome"].emit("clicked")
    spin(200)
    if read_json(cp.PATH).get("accent") != "#0050EF" or page.reset.get_sensitive():
        failures.append("Metronome took Affluent's own accent")
    page.style.set_selected(0)
    spin(200)
    page.tiles["affluent"].emit("clicked")
    spin(200)
    dark = read_json(cp.PATH)
    if dark.get("background") != "#202020" or dark.get("accent") in ("#60CDFF", "#0050EF"):
        failures.append("Affluent dark with one's own accent: %r" % dark)
    look_light(False)
    to_colours(page)
    render(win, os.path.join(OUT, "appearance-colours.png"))
    page.reset.emit("activated")
    spin(200)
    data = read_json(cp.PATH)
    if data.get("accent") != "#60CDFF" or "own" in data:
        failures.append("the theme's own colours again: %r" % data)
    if hex_of(page.colour_buttons["accent"]) != "#60CDFF" or page.reset.get_sensitive():
        failures.append("the rows after the reset")

    # the apps' look is written again (duo-folio-theme): this window takes it at once
    sheet = os.path.join(os.environ["HOME"], ".config", "gtk-4.0", "gtk.css")
    os.makedirs(os.path.dirname(sheet))
    watch = dmain.follow_look()
    with open(sheet + ".tmp", "w") as f:
        f.write(":root { --accent-bg-color: #010203; } .heading { color: var(--accent-bg-color); }")
    os.replace(sheet + ".tmp", sheet)
    spin(1500)
    heading = page.tiles["affluent"].get_child().get_first_child().get_next_sibling()
    c = heading.get_color()
    if [round(v * 255) for v in (c.red, c.green, c.blue)] != [1, 2, 3]:
        failures.append("the window did not take the new look: %s" % c.to_string())
    del watch

    # the sheet's Dark button switches it while the page is open: it says so
    prefs = ap.load()
    for mode in ("light", "dark"):
        prefs["mode"] = mode
        ap.save(prefs)
        cp.follow(mode)
        spin(1500)
        if page.style.get_selected() != ("dark", "light").index(mode):
            failures.append("the button made it %s, the page did not follow" % mode)
        if hex_of(page.colour_buttons["background"]) != cp.load().colours()["background"]:
            failures.append("the colours did not follow the button to %s" % mode)

    # or while another page is: it shows it when it is opened
    cp.save(cp.Look("ink", "light"))
    page.shown()
    spin(100)
    if chosen(page) != ["ink"]:
        failures.append("shown again: %s" % chosen(page))
    for f in failures:
        print("FAIL", f)
    print("appearance page: %s" % ("ok" if not failures else "%d failures" % len(failures)))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
