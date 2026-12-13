"""Settings > Buttons, and Date & time's clock, under GTK 4 + libadwaita (tests/run-gtk.sh
tests/gtk_buttons_page.py): the rows show what duo-wc has, a choice goes to the helper, "An app"
waits for the app; the clock's choice goes into GNOME's setting. Pictures to $OUT."""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)
os.environ["GSETTINGS_BACKEND"] = "memory"

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
gi.require_version("Gsk", "4.0")
gi.require_version("Graphene", "1.0")
from gi.repository import Adw, Gdk, Gio, Gtk  # noqa: E402
from gtk_battery_page import render, spin, texts  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")
APPS = [("org.gnome.Calculator.desktop", "Calculator"), ("org.gnome.clocks.desktop", "Clocks")]


def main():
    from duosettings import buttons, buttonspage, clockformat, system
    from duosettings import main as dmain

    live = {"open": "camera", "shut": "torch"}
    calls = []
    answer = {"ok": True}

    def run_async(argv, done=None):
        calls.append(argv[-2:])
        if answer["ok"]:
            live[{v: k for k, v in buttons.KEYS.items()}[argv[-2]]] = argv[-1]
        if done:
            done(answer["ok"], "")

    buttonspage.installed_apps = lambda: APPS
    buttonspage.run_async = run_async
    state = system.wc_state
    system.wc_state = lambda: {**state(), "power_twice": dict(live)}

    app = Adw.Application(
        application_id="org.duo2os.SettingsButtonsTest", flags=Gio.ApplicationFlags.NON_UNIQUE
    )
    failures, st = [], {}

    def check(condition, message):
        if not condition:
            failures.append(message)

    def activate(a):
        css = Gtk.CssProvider()
        css.load_from_string(dmain.CSS)
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )
        win = dmain.Window(a)
        win.set_default_size(538, 700)
        win.present()
        st["win"] = win

    app.connect("activate", activate)
    app.register(None)
    app.activate()
    spin(800)
    win = st["win"]
    check(win.open_tag("buttons"), "duo-settings buttons does not open the page")
    page = win.current
    spin(600)
    words = [w for w, _t in buttons.OPEN]
    check(page.open_row.get_selected() == words.index("camera"), "open: the camera")
    check(page.shut_row.get_selected() == 0, "shut: the flashlight")
    check(not page.app_row.get_visible(), "no app to choose")
    check("No camera app is installed yet" in texts(win), "it says there is no camera app")
    render(win, os.path.join(OUT, "buttons-page.png"))

    page.shut_row.set_selected(1)
    check(calls == [["power_twice_shut", "dnd"]], "shut goes to the helper: %r" % calls)
    page.open_row.set_selected(words.index(buttons.APP))
    check(len(calls) == 1 and page.app_row.get_visible(), "an app: nothing until it is chosen")
    page.app_row.set_selected(2)
    check(
        calls[-1] == ["power_twice_open", "app:org.gnome.clocks.desktop"], "the app: %r" % calls
    )
    page.refresh()
    check(page.app_row.get_visible() and page.app_row.get_selected() == 2, "it stays chosen")
    spin(300)
    render(win, os.path.join(OUT, "buttons-page-app.png"))
    answer["ok"] = False
    page.open_row.set_selected(words.index("off"))
    check(page.open_row.get_selected() == words.index(buttons.APP), "refused: back as it was")

    check(win.open_tag("datetime"), "duo-settings datetime does not open the page")
    page = win.current
    spin(400)
    check(page.hours.get_visible() and page.hours.get_selected() == 0, "the clock: the region's")
    page.hours.set_selected(2)
    check(clockformat.chosen(page.clock) == "12h", "AM and PM is kept")
    check(page.now.get_subtitle().endswith("M"), "and shown: %r" % page.now.get_subtitle())
    spin(300)
    render(win, os.path.join(OUT, "datetime-page.png"))
    page.hours.set_selected(1)
    check(len(page.now.get_subtitle()) == 5, "24 hours: %r" % page.now.get_subtitle())
    page.hours.set_selected(0)
    check(page.clock.get_user_value(clockformat.KEY) is None, "the region's: not set")
    for f in failures:
        print("FAIL:", f)
    return 1 if failures else 0


sys.exit(main())
