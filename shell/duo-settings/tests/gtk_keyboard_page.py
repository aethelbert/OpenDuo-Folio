"""Settings > Keyboard's group for Folio's on-screen keyboard under GTK 4 + libadwaita
(tests/run-gtk.sh tests/gtk_keyboard_page.py): its rows show what the file says, and a
change goes into the file duo-wc reads (the rest of it kept). A picture to $OUT."""

import json
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, HERE)

CONFIG = tempfile.mkdtemp()
os.environ["XDG_CONFIG_HOME"] = CONFIG
os.makedirs(os.path.join(CONFIG, "duo-folio"))
PATH = os.path.join(CONFIG, "duo-folio", "keyboard.json")
with open(PATH, "w") as f:
    json.dump({"v": 2, "contexts": {"stacked": {"mode": "split"}}, "theme": {"preset": "paper"}}, f)

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
gi.require_version("Adw", "1")
gi.require_version("Gsk", "4.0")
gi.require_version("Graphene", "1.0")
from gi.repository import Adw, Gdk, Gio, Gtk  # noqa: E402
from gtk_battery_page import render, spin, texts  # noqa: E402

OUT = os.environ.get("OUT", "/tmp")


def main():
    from duosettings import main as dmain

    app = Adw.Application(
        application_id="org.duo2os.SettingsKeyboardTest", flags=Gio.ApplicationFlags.NON_UNIQUE
    )
    failures = []
    st = {}

    def activate(a):
        css = Gtk.CssProvider()
        css.load_from_string(dmain.CSS)
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )
        Adw.StyleManager.get_default().set_color_scheme(Adw.ColorScheme.FORCE_DARK)
        win = dmain.Window(a)
        win.set_default_size(538, 1400)
        win.present()
        st["win"] = win

    app.connect("activate", activate)
    app.register(None)
    app.activate()
    spin(800)
    win = st["win"]
    if not win.open_tag("keyboard"):
        failures.append("duo-settings keyboard does not open the page")
    page = win.current
    spin(800)
    t = texts(win)
    for want in ("On-screen keyboard", "Linux row", "Theme", "Blur behind the keyboard"):
        if not any(want == (s or "") for s in t):
            failures.append("missing: " + want)
    if page.osk_preset.get_selected() != 1:
        failures.append(
            "the theme shown is not the file's (Paper): %d" % page.osk_preset.get_selected()
        )
    page.osk_ctrl.set_active(False)
    page.osk_blur.set_active(True)
    page.osk_accent.set_selected(2)  # Amber
    spin(200)
    with open(PATH) as f:
        data = json.load(f)
    if data.get("ctrl_row") is not False:
        failures.append("the Linux row switch did not reach the file: %r" % data)
    theme = data.get("theme", {})
    if (theme.get("preset"), theme.get("blur"), theme.get("accent")) != ("paper", True, "#E0A33A"):
        failures.append("the theme in the file: %r" % theme)
    if data.get("contexts") != {"stacked": {"mode": "split"}}:
        failures.append("duo-wc's part of the file was not kept: %r" % data.get("contexts"))
    render(win, os.path.join(OUT, "keyboard-page.png"))
    for f in failures:
        print("FAIL:", f)
    return 1 if failures else 0


sys.exit(main())
