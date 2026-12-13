"""The Journal as a notebook: two facing pages (n and n + 1, the same pages as the home's
Journal), opened from the home's Journal and spread over both panels by Folio (duo-wc's
move_window span), or by its own icon on today's page. Spread over side-by-side panels the pages meet exactly at the hinge, the gap
between them (duoshell/hinge.py); on one panel, or stacked, it is one page. An app of its own
(org.duo2os.Journal), so the pen draws in it as in the home's Journal (duo-wc's pen_apps) and
the pen's menu works in it (duo-wc's pen_tool and pen_undo events, pentool.follow).
"""

import os
import pathlib
import sys
from collections.abc import Callable

from gi.repository import Gdk, Gio, GLib, Gtk

from . import pentool, style, tokens
from .clips import ClipStore
from .compositor import WcLink
from .journalstore import JournalStore
from .journalview import JournalView
from .settings import SettingsStore

APP_ID = "org.duo2os.Journal"


def _panels_from_wc() -> list:
    from duoshell import hinge, wc

    try:
        return hinge.panels_from(wc.request("get_outputs"))
    except (OSError, RuntimeError, ValueError):
        return []


class NotebookWindow(Gtk.ApplicationWindow):
    def __init__(
        self,
        app,
        data: pathlib.Path,
        config: pathlib.Path,
        start: int | None,
        panels: Callable[[], list] = _panels_from_wc,
    ):
        super().__init__(application=app, title="Journal")
        self.add_css_class("folio-notebook")
        self._panels = panels
        self._size = None
        self._turning = False
        store = JournalStore(data / "journal")
        settings = SettingsStore(config / "settings.json")
        tasks = ClipStore(data / "tasks.json")
        pins = ClipStore(data / "pins.json")
        self.left = JournalView(
            store,
            settings,
            tasks,
            pins,
            lambda: None,
            extra=(("window-close-symbolic", "Close notebook", self.close),),
        )
        self.close_button = self.left.extra_buttons[0]
        self.right = JournalView(store, settings, tasks, pins, lambda: None)
        self.gap = Gtk.Box()
        self.gap.add_css_class("folio-notebook-gap")
        row = Gtk.Box()
        for part in (self.left, self.gap, self.right):
            row.append(part)
        # One page until it is known to be spread over side-by-side panels (two pages' widths
        # would make the window wider than a panel).
        self.right.set_visible(False)
        self.gap.set_visible(False)
        self.left.set_hexpand(True)
        self.right.set_hexpand(True)
        self.set_child(row)
        self.left.on_page_shown = self._left_turned
        self.right.on_page_shown = self._right_turned
        self._wrote = self.left  # the page written on last: the pen menu's undo is its
        for view in (self.left, self.right):
            view.on_written = self._written
        if start is not None:
            self.left.show_page(max(1, start))
        self.right.show_page(self.left.page.number + 1)
        self.connect("close-request", self._closing)
        self.connect("realize", self._watch_size)

    # -- the pen (duo-wc's pen menu) -------------------------------------------------

    def _written(self, view: JournalView) -> None:
        self._wrote = view

    def on_event(self, message: dict) -> None:
        pentool.follow(message, APP_ID, self._set_pen, lambda: self._wrote.undo())

    def _set_pen(self, pen: pentool.PenTool) -> None:
        self.left.set_pen(pen)
        self.right.set_pen(pen)

    # -- the spread turns together ------------------------------------------------

    def _left_turned(self, number: int) -> None:
        if not self._turning and self.right.page.number != number + 1:
            self._turning = True
            try:
                self.right.show_page(number + 1)
            finally:
                self._turning = False

    def _right_turned(self, number: int) -> None:
        if not self._turning and number > 1 and self.left.page.number != number - 1:
            self._turning = True
            try:
                self.left.show_page(number - 1)
            finally:
                self._turning = False

    # -- the hinge ------------------------------------------------------------------

    def _watch_size(self, _window) -> None:
        # The surface's size is what the compositor gave (a span, a panel): GTK calls no Python
        # size_allocate on a window or a box (their layout managers place the children).
        surface = self.get_surface()
        surface.connect("notify::width", lambda *_a: self._resized())
        surface.connect("notify::height", lambda *_a: self._resized())
        self._resized()

    def _resized(self) -> None:
        # The window's own size (not the surface's: that has GTK's shadow around it), once it
        # has been laid out for the new size.
        GLib.idle_add(self._refit)

    def _refit(self) -> bool:
        size = (self.get_width(), self.get_height())
        if size != self._size and size[0] > 0:
            self._size = size
            self.fit(*size)
        return False

    def fit(self, width: int, height: int) -> None:
        """Two pages meeting at the hinge when spread over side-by-side panels, else one."""
        from duoshell import hinge

        split = hinge.split(width, height, self._panels())
        self.right.set_visible(split.spanned)
        self.gap.set_visible(split.spanned and split.gap > 0)
        self.gap.set_size_request(split.gap, -1)

    def _closing(self, _window) -> bool:
        self.left.flush()
        self.right.flush()
        return False


def main(argv=None) -> int:
    app = Gtk.Application(application_id=APP_ID, flags=Gio.ApplicationFlags.NON_UNIQUE)
    start = None  # today's page
    args = list(argv if argv is not None else sys.argv[1:])
    if args[:1] == ["--page"] and len(args) > 1 and args[1].isdigit():
        start = int(args[1])

    def activate(application):
        tokens.apply_colours()  # the owner's theme
        provider = Gtk.CssProvider()
        provider.load_from_data(style.css().encode())
        Gtk.StyleContext.add_provider_for_display(
            Gdk.Display.get_default(), provider, style.PRIORITY
        )
        data = pathlib.Path(GLib.get_user_data_dir()) / "duo-folio"
        config = pathlib.Path(GLib.get_user_config_dir()) / "duo-folio"
        window = NotebookWindow(application, data, config, start)
        window.link = WcLink(lambda _state: None, window.on_event)
        window.link.start()

        def changed(*_args):
            if tokens.apply_colours():
                provider.load_from_data(style.css().encode())
                window.left.look_changed()
                window.right.look_changed()

        # another theme, or dark or light, while it is open
        window.colours = Gio.File.new_for_path(tokens.colours_path()).monitor_file(
            Gio.FileMonitorFlags.NONE, None
        )
        window.colours.connect("changed", changed)
        window.present()

    app.connect("activate", activate)
    return app.run([sys.argv[0]])


if __name__ == "__main__":
    os.environ.setdefault("GDK_BACKEND", "wayland")
    sys.exit(main())
