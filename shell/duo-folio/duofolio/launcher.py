"""A stopgap app list (slice 2 replaces it with Folio's app menu).

An overlay on one panel: a search entry and the installed apps. Choosing one asks the
compositor to open its window on this panel, launches it and closes the list. Built because
slice 1 needs some way to start an app; it is not Folio's design.
"""

from collections.abc import Callable

from gi.repository import Gdk, Gio, Gtk
from gi.repository import Gtk4LayerShell as LayerShell

from . import (
    tokens,
)


def installed_apps() -> list[Gio.AppInfo]:
    apps = [a for a in Gio.AppInfo.get_all() if a.should_show()]
    return sorted(apps, key=lambda a: (a.get_display_name() or "").lower())


class AppList(Gtk.Window):
    def __init__(self, app, monitor, launch: Callable[[Gio.AppInfo], None], on_closed):
        super().__init__(application=app)
        self.monitor = monitor
        self._launch = launch
        self._on_closed = on_closed
        self.set_decorated(False)
        self.add_css_class("folio-applist")
        LayerShell.init_for_window(self)
        LayerShell.set_namespace(self, "duo-folio-apps")
        LayerShell.set_layer(self, LayerShell.Layer.OVERLAY)
        LayerShell.set_monitor(self, monitor)
        for edge in (
            LayerShell.Edge.TOP,
            LayerShell.Edge.BOTTOM,
            LayerShell.Edge.LEFT,
            LayerShell.Edge.RIGHT,
        ):
            LayerShell.set_anchor(self, edge, True)
        LayerShell.set_margin(self, LayerShell.Edge.TOP, tokens.BAR_HEIGHT)
        LayerShell.set_exclusive_zone(self, -1)
        LayerShell.set_keyboard_mode(self, LayerShell.KeyboardMode.ON_DEMAND)

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        pad = tokens.px(24)
        box.set_margin_start(pad)
        box.set_margin_end(pad)
        box.set_margin_top(tokens.px(18))
        box.set_margin_bottom(pad)
        head = Gtk.Box(spacing=8)
        title = Gtk.Label(label="Apps", xalign=0, hexpand=True)
        title.add_css_class("folio-applist-title")
        head.append(title)
        close = Gtk.Button(label="Close")
        close.add_css_class("folio-chip")
        close.set_focus_on_click(False)
        close.connect("clicked", lambda _b: self.close_list())
        head.append(close)
        box.append(head)
        note = Gtk.Label(label="A stopgap list until Folio's app menu arrives", xalign=0)
        note.add_css_class("folio-applist-note")
        box.append(note)
        self.entry = Gtk.SearchEntry()
        self.entry.set_placeholder_text("Search apps")
        self.entry.connect("search-changed", lambda _e: self.rows.invalidate_filter())
        box.append(self.entry)
        self.rows = Gtk.ListBox()
        self.rows.set_selection_mode(Gtk.SelectionMode.NONE)
        self.rows.set_filter_func(self._visible)
        self.rows.connect("row-activated", self._activated)
        self.infos = installed_apps()
        for info in self.infos:
            row = Gtk.ListBoxRow()
            line = Gtk.Box(spacing=12)
            icon = info.get_icon()
            image = Gtk.Image.new_from_gicon(icon) if icon is not None else Gtk.Image()
            image.set_pixel_size(32)
            line.append(image)
            line.append(Gtk.Label(label=info.get_display_name() or "", xalign=0))
            row.set_child(line)
            row.info = info
            self.rows.append(row)
        scroller = Gtk.ScrolledWindow(vexpand=True)
        scroller.set_child(self.rows)
        box.append(scroller)
        self.set_child(box)
        keys = Gtk.EventControllerKey()
        keys.connect("key-pressed", self._key)
        self.add_controller(keys)
        self.present()
        self.entry.grab_focus()

    def _visible(self, row) -> bool:
        text = self.entry.get_text().strip().lower()
        return not text or text in (row.info.get_display_name() or "").lower()

    def _activated(self, _rows, row) -> None:
        self._launch(row.info)
        self.close_list()

    def _key(self, _controller, keyval, _code, _state) -> bool:
        if keyval == Gdk.KEY_Escape:
            self.close_list()
            return True
        return False

    def close_list(self) -> None:
        self._on_closed(self)
        self.destroy()
