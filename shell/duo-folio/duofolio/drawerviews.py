"""The drawers' contents: the app menu (pulled up from the bottom edge) and the shade (pulled
down from the top edge). duo-wc moves the drawers with the finger (crate::drawer); these are
plain widgets the shell fills and listens to (app.py), Night, Folio's type.
"""

from collections.abc import Callable
from dataclasses import dataclass

from gi.repository import Gio, Gtk, Pango

from . import tokens
from .appmenu import AppEntry
from .shademodel import Tile

PAD = tokens.px(20)


@dataclass(frozen=True)
class Note:
    id: int
    app: str
    summary: str
    body: str


def _image(icon: str | None, size: int) -> Gtk.Image:
    image = Gtk.Image()
    if icon:
        try:
            image.set_from_gicon(Gio.Icon.new_for_string(icon))
        except Exception:  # an icon string Gio cannot read: the generic one
            image.set_from_icon_name("application-x-executable")
    else:
        image.set_from_icon_name("application-x-executable")
    image.set_pixel_size(size)
    return image


def _handle() -> Gtk.Widget:
    bar = Gtk.Box(halign=Gtk.Align.CENTER)
    bar.add_css_class("folio-handle")
    bar.set_size_request(tokens.px(56), tokens.px(5))
    return bar


class AppMenuView(Gtk.Box):
    """Every app in a grid; a tap reports the app (on_launch)."""

    def __init__(self):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(12))
        self.add_css_class("folio-drawer")
        self.set_margin_top(tokens.BAR_HEIGHT)
        self.on_launch: Callable[[str], None] = lambda _app_id: None
        self.buttons: dict[str, Gtk.Button] = {}
        self._key: tuple = ()
        self.append(_handle())
        title = Gtk.Label(label="Apps", xalign=0)
        title.add_css_class("folio-drawer-title")
        title.set_margin_start(PAD)
        self.append(title)
        self.grid = Gtk.FlowBox(homogeneous=True, selection_mode=Gtk.SelectionMode.NONE)
        self.grid.set_min_children_per_line(3)
        self.grid.set_max_children_per_line(4)
        self.grid.set_row_spacing(tokens.px(8))
        self.grid.set_margin_start(PAD - 8)
        self.grid.set_margin_end(PAD - 8)
        scroll = Gtk.ScrolledWindow(vexpand=True)
        scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        scroll.set_child(self.grid)
        self.append(scroll)

    def set_entries(self, entries: list[AppEntry]) -> None:
        key = tuple(entries)
        if key == self._key:
            return  # the same apps: keep the grid (no rebuild while it is pulled)
        self._key = key
        while (child := self.grid.get_first_child()) is not None:
            self.grid.remove(child)
        self.buttons = {}
        for entry in entries:
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(6))
            box.append(_image(entry.icon, tokens.px(44)))
            label = Gtk.Label(label=entry.name, justify=Gtk.Justification.CENTER)
            label.set_wrap(True)
            label.set_lines(2)
            label.set_ellipsize(Pango.EllipsizeMode.END)
            label.set_max_width_chars(10)
            label.add_css_class("folio-app-label")
            box.append(label)
            button = Gtk.Button(child=box)
            button.add_css_class("folio-app")
            button.set_has_frame(False)
            button.connect("clicked", lambda _b, app_id=entry.id: self.on_launch(app_id))
            self.buttons[entry.id] = button
            self.grid.append(button)


class ShadeView(Gtk.Box):
    """The time and date (on one panel), the quick tiles and the notifications."""

    def __init__(self):
        super().__init__(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(14))
        self.add_css_class("folio-drawer")
        self.set_margin_top(tokens.px(28))
        self.on_tile: Callable[[str], None] = lambda _key: None
        self.on_note_open: Callable[[int], None] = lambda _nid: None
        self.on_note_dismiss: Callable[[int], None] = lambda _nid: None
        self.on_clear: Callable[[], None] = lambda: None
        self.on_close: Callable[[], None] = lambda: None
        self.tile_buttons: dict[str, Gtk.Button] = {}
        self.note_rows: dict[int, tuple[Gtk.Button, Gtk.Button]] = {}

        self.clock = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.clock.set_margin_start(PAD)
        self.time = Gtk.Label(xalign=0)
        self.time.add_css_class("folio-shade-time")
        self.date = Gtk.Label(xalign=0)
        self.date.add_css_class("folio-shade-date")
        self.clock.append(self.time)
        self.clock.append(self.date)
        self.append(self.clock)

        self.tiles = Gtk.FlowBox(homogeneous=True, selection_mode=Gtk.SelectionMode.NONE)
        self.tiles.set_min_children_per_line(2)
        self.tiles.set_max_children_per_line(4)
        self.tiles.set_margin_start(PAD - 6)
        self.tiles.set_margin_end(PAD - 6)
        self.append(self.tiles)

        head = Gtk.Box()
        head.set_margin_start(PAD)
        head.set_margin_end(PAD)
        heading = Gtk.Label(label="Notifications", xalign=0, hexpand=True)
        heading.add_css_class("folio-drawer-heading")
        head.append(heading)
        self.clear_button = Gtk.Button(label="Clear all")
        self.clear_button.add_css_class("folio-text-button")
        self.clear_button.connect("clicked", lambda _b: self.on_clear())
        head.append(self.clear_button)
        self.append(head)

        self.notes = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(8))
        self.notes.set_margin_start(PAD)
        self.notes.set_margin_end(PAD)
        scroll = Gtk.ScrolledWindow()
        scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        scroll.set_propagate_natural_height(True)
        scroll.set_max_content_height(tokens.px(420))
        scroll.set_child(self.notes)
        self.append(scroll)

        # Below everything: empty space that closes the shade when tapped, then the handle.
        rest = Gtk.Box(vexpand=True)
        click = Gtk.GestureClick()
        click.connect("released", lambda *_a: self.on_close())
        rest.add_controller(click)
        self.append(rest)
        handle = _handle()
        handle.set_margin_bottom(tokens.px(14))
        self.append(handle)
        self.set_notes([])

    def set_clock(self, time_text: str, date_text: str, shown: bool) -> None:
        self.time.set_text(time_text)
        self.date.set_text(date_text)
        self.clock.set_visible(shown)

    def set_tiles(self, tiles: list[Tile]) -> None:
        while (child := self.tiles.get_first_child()) is not None:
            self.tiles.remove(child)
        self.tile_buttons = {}
        for tile in tiles:
            box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=tokens.px(6))
            icon = Gtk.Image.new_from_icon_name(tile.icon)
            icon.set_pixel_size(tokens.px(22))
            box.append(icon)
            label = Gtk.Label(label=tile.label)
            label.set_ellipsize(Pango.EllipsizeMode.END)
            box.append(label)
            button = Gtk.Button(child=box)
            button.add_css_class("folio-tile")
            if tile.on:
                button.add_css_class("on")
            button.set_sensitive(tile.available)
            button.connect("clicked", lambda _b, key=tile.key: self.on_tile(key))
            self.tile_buttons[tile.key] = button
            self.tiles.append(button)

    def set_notes(self, notes: list[Note]) -> None:
        while (child := self.notes.get_first_child()) is not None:
            self.notes.remove(child)
        self.note_rows = {}
        self.clear_button.set_visible(bool(notes))
        if not notes:
            empty = Gtk.Label(label="No notifications", xalign=0)
            empty.add_css_class("folio-dim")
            self.notes.append(empty)
            return
        for note in notes:
            text = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True)
            for value, css in ((note.app, "folio-note-app"), (note.summary, "folio-note-summary")):
                label = Gtk.Label(label=value, xalign=0)
                label.set_ellipsize(Pango.EllipsizeMode.END)
                label.add_css_class(css)
                text.append(label)
            if note.body:
                body = Gtk.Label(label=note.body, xalign=0)
                body.set_ellipsize(Pango.EllipsizeMode.END)
                body.add_css_class("folio-dim")
                text.append(body)
            open_button = Gtk.Button(child=text, hexpand=True)
            open_button.set_has_frame(False)
            open_button.connect("clicked", lambda _b, nid=note.id: self.on_note_open(nid))
            dismiss = Gtk.Button.new_from_icon_name("window-close-symbolic")
            dismiss.set_has_frame(False)
            dismiss.set_valign(Gtk.Align.CENTER)
            dismiss.set_size_request(tokens.px(44), tokens.px(44))
            dismiss.update_property([Gtk.AccessibleProperty.LABEL], ["Dismiss"])
            dismiss.connect("clicked", lambda _b, nid=note.id: self.on_note_dismiss(nid))
            row = Gtk.Box(spacing=tokens.px(4))
            row.add_css_class("folio-note")
            row.append(open_button)
            row.append(dismiss)
            self.note_rows[note.id] = (open_button, dismiss)
            self.notes.append(row)
