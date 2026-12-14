"""Settings > App drawer under GTK 4 + libadwaita (tests/run-gtk.sh tests/gtk_dock_page.py):
its rows show what the file says, and a change goes into the file duo-wc reads (the pinned
apps, the drawer's own part, kept). A picture to $OUT."""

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
PATH = os.path.join(CONFIG, "duo-folio", "dock.json")
with open(PATH, "w") as f:
    json.dump(
        {
            "v": 1,
            "pinned": ["a.desktop"],
            "icon_size": "large",
            "grid": {"side": {"columns": 3, "rows": 5}},
        },
        f,
    )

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
        application_id="org.duo2os.SettingsDockTest", flags=Gio.ApplicationFlags.NON_UNIQUE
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
    if not win.open_tag("dock"):
        failures.append("duo-settings dock does not open the page")
    page = win.current
    spin(800)
    t = texts(win)
    for want in (
        "Dock",
        "App drawer, stacked",
        "App drawer, side by side",
        "Icons",
        "Apps in the drawer",
    ):
        if not any(want == (s or "") for s in t):
            failures.append("missing: " + want)
    if not any("favourites" in (s or "") for s in t):
        failures.append("the favourites are not explained")
    if not page.thin.get_active():
        failures.append("the dock is not shown as the thin line it is by default")
    if page.size.get_selected() != 2:
        failures.append("the size shown is not the file's (Large): %d" % page.size.get_selected())
    columns, rows = page.grid_rows["side"]
    if (int(columns.get_value()), int(rows.get_value())) != (3, 5):
        failures.append(
            "the side-by-side grid shown is not the file's: %r"
            % ((columns.get_value(), rows.get_value()),)
        )
    columns.set_value(4)
    page.shape.set_selected(2)  # circle
    page.labels.set_active(False)
    page.thin.set_active(False)
    spin(200)
    with open(PATH) as f:
        data = json.load(f)
    if data.get("grid", {}).get("side") != {"columns": 4, "rows": 5}:
        failures.append("the grid did not reach the file: %r" % data.get("grid"))
    if (data.get("shape"), data.get("labels")) != ("circle", False):
        failures.append("the icons in the file: %r" % data)
    if data.get("thin_beside_apps") is not False:
        failures.append("the dock beside an app in the file: %r" % data.get("thin_beside_apps"))
    if data.get("pinned") != ["a.desktop"]:
        failures.append("the favourites were not kept: %r" % data.get("pinned"))
    render(win, os.path.join(OUT, "dock-page.png"))
    for f in failures:
        print("FAIL:", f)
    return 1 if failures else 0


sys.exit(main())
