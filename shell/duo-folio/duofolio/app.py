"""The Folio shell's application: windows per panel.

Task 1 draws only a placeholder background per output (Paper on the left
panel, Night elsewhere); the Journal, Today and the bars replace it.
"""

import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gtk4LayerShell", "1.0")
from gi.repository import Gdk, Gio, GLib, Gtk  # noqa: E402
from gi.repository import Gtk4LayerShell as LayerShell  # noqa: E402

from . import tokens  # noqa: E402

APP_ID = "org.duo2os.Folio"
LEFT_OUTPUT = "DSI-1"


def log(*args):
    print("duo-folio:", *args, flush=True)


def _css():
    return (
        ".folio-left { background: %s; }\n.folio-right { background: %s; }\n"
        % (tokens.PAPER, tokens.NIGHT)
    ).encode()


class Placeholder(Gtk.Window):
    """One background layer-shell window on a panel."""

    def __init__(self, app, monitor):
        super().__init__(application=app)
        self.connector = monitor.get_connector()
        self.set_decorated(False)
        LayerShell.init_for_window(self)
        LayerShell.set_namespace(self, "duo-folio-home")
        LayerShell.set_layer(self, LayerShell.Layer.BACKGROUND)
        LayerShell.set_monitor(self, monitor)
        for edge in (
            LayerShell.Edge.TOP,
            LayerShell.Edge.BOTTOM,
            LayerShell.Edge.LEFT,
            LayerShell.Edge.RIGHT,
        ):
            LayerShell.set_anchor(self, edge, True)
        LayerShell.set_exclusive_zone(self, -1)
        LayerShell.set_keyboard_mode(self, LayerShell.KeyboardMode.NONE)
        self.add_css_class("folio-left" if self.connector == LEFT_OUTPUT else "folio-right")
        self.present()
        log("home on", self.connector)


class Shell:
    def __init__(self, app):
        self.app = app
        display = Gdk.Display.get_default()
        provider = Gtk.CssProvider()
        provider.load_from_data(_css())
        Gtk.StyleContext.add_provider_for_display(
            display, provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION
        )
        self.windows = {}
        self.monitors = display.get_monitors()
        for i in range(self.monitors.get_n_items()):
            monitor = self.monitors.get_item(i)
            self.windows[monitor.get_connector()] = Placeholder(app, monitor)


def main(argv=None) -> int:
    if not LayerShell.is_supported():
        log("the compositor has no wlr-layer-shell (or libgtk4-layer-shell was loaded too late)")
        return 1
    app = Gtk.Application(application_id=APP_ID, flags=Gio.ApplicationFlags.NON_UNIQUE)
    holder = {}

    def activate(application):
        if "shell" not in holder:
            application.hold()
            holder["shell"] = Shell(application)

    app.connect("activate", activate)
    GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, 15, app.quit)  # SIGTERM
    return app.run(argv if argv is not None else sys.argv[:1])
