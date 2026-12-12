"""Today: the right panel's glance. The weekday, the date, "Next" (tasks as your own ink) and
four slabs: Messages, Now playing, Battery and a Pinned note.

A plain widget (no layer-shell code). The owner feeds it with `set_*` calls and
assigns the `on_*` callbacks. Where data is missing a slab shows an empty state.
"""

import datetime
from collections.abc import Callable

from gi.repository import Gdk, Gtk, Pango

from . import (
    tokens,
)
from .clips import Clip
from .inkdraw import thumbnail
from .mpris import PlayerInfo
from .todaymodel import MessagesSlab, date_line, weekday

MOCK = tokens.px


def _label(text: str, *classes: str, xalign: float = 0.0) -> Gtk.Label:
    label = Gtk.Label(label=text, xalign=xalign)
    # Shortened with an ellipsis rather than widening Today past its panel (on its side).
    label.set_ellipsize(Pango.EllipsizeMode.END)
    for c in classes:
        label.add_css_class(c)
    return label


def ink_picture(clip: Clip, width_px: int, height_px: int) -> Gtk.Box:
    """A clip's ink on a paper chip (the ink is navy: it needs paper under it)."""
    surface = thumbnail(clip.strokes, width_px, height_px)
    texture = Gdk.MemoryTexture.new(
        width_px,
        height_px,
        Gdk.MemoryFormat.B8G8R8A8_PREMULTIPLIED,
        _bytes(surface.get_data()),
        surface.get_stride(),
    )
    picture = Gtk.Picture.new_for_paintable(texture)
    picture.set_size_request(width_px, height_px)
    picture.set_can_shrink(False)
    chip = Gtk.Box()
    chip.add_css_class("folio-ink-chip")
    chip.append(picture)
    return chip


def _bytes(data) -> "object":
    from gi.repository import GLib

    return GLib.Bytes.new(bytes(data))


class TodayView(Gtk.Box):
    def __init__(self, top_inset: int = 0):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.add_css_class("folio-today")
        self.on_task_toggle: Callable[[str, bool], None] = lambda _id, _done: None
        self.on_task_open: Callable[[str], None] = lambda _id: None
        self.on_messages_tap: Callable[[], None] = lambda: None
        self.on_player_toggle: Callable[[], None] = lambda: None
        self.task_rows: list[tuple[str, Gtk.Button]] = []

        pad = MOCK(24)
        if top_inset:
            self.append(Gtk.Box(height_request=top_inset))
        # The day and Next on the left; on its side (set_wide) the tiles get a column of
        # their own on the right, so the panel's short height is not overrun.
        row = self.row = Gtk.Box(spacing=pad)
        self.append(row)
        body = self.body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True)
        body.set_margin_start(pad)
        body.set_margin_end(pad)
        body.set_margin_top(MOCK(18))
        row.append(body)
        self.side = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True)
        self.side.set_margin_end(pad)
        self.side.set_margin_top(MOCK(18))
        self.side.set_visible(False)
        row.append(self.side)
        self.weekday = _label("", "folio-weekday")
        self.dateline = _label("", "folio-dateline")
        body.append(self.weekday)
        body.append(self.dateline)
        # The next calendar event (Outlook's, through Android's calendar): a small accent
        # dot and one line, under the date; hidden when there is none.
        self.event_row = Gtk.Box(spacing=8)
        self.event_row.set_margin_top(MOCK(8))
        dot = Gtk.Box(valign=Gtk.Align.CENTER, halign=Gtk.Align.START)
        dot.add_css_class("folio-event-dot")
        self.event_row.append(dot)
        self.event_label = _label("", "folio-event")
        self.event_label.set_hexpand(True)
        self.event_row.append(self.event_label)
        body.append(self.event_row)

        section = _label("NEXT", "folio-section")
        section.set_margin_top(MOCK(22))
        section.set_margin_bottom(8)
        body.append(section)
        self.next_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        body.append(self.next_box)

        grid = self.grid = Gtk.Grid(column_spacing=8, row_spacing=8, column_homogeneous=True)
        grid.set_margin_top(MOCK(22))
        grid.set_vexpand(False)  # the slabs keep their height: the space below is the handle's
        body.append(grid)
        self.messages_slab = self._slab_button(lambda: self.on_messages_tap())
        self.player_slab = self._slab_button(lambda: self.on_player_toggle())
        self.battery_slab = self._slab_box()
        self.pin_slab = self._slab_box()
        grid.attach(self.messages_slab, 0, 0, 1, 1)
        grid.attach(self.player_slab, 1, 0, 1, 1)
        grid.attach(self.battery_slab, 0, 1, 1, 1)
        grid.attach(self.pin_slab, 1, 1, 1, 1)
        self.set_day(datetime.date.today(), None)
        self.set_event(None)
        self.set_next([])
        self.set_messages(None)
        self.set_player(None)
        self.set_battery(None, False)
        self.set_pin(None)

    def _open(self, clip_id: str) -> None:
        self.on_task_open(clip_id)

    # -- slab scaffolding ---------------------------------------------------------

    def _slab_box(self) -> Gtk.Box:
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
        box.add_css_class("folio-slab")
        box.set_size_request(-1, MOCK(104))
        box.set_vexpand(False)
        return box

    def _slab_button(self, callback: Callable[[], None]) -> Gtk.Button:
        button = Gtk.Button()
        button.add_css_class("folio-slab")
        button.set_size_request(-1, MOCK(104))
        button.set_vexpand(False)
        button.set_focus_on_click(False)
        button.connect("clicked", lambda _b: callback())
        return button

    @staticmethod
    def _fill(slab: Gtk.Widget, content: Gtk.Widget) -> None:
        if isinstance(slab, Gtk.Button):
            slab.set_child(content)
        else:
            child = slab.get_first_child()
            while child is not None:
                nxt = child.get_next_sibling()
                slab.remove(child)
                child = nxt
            slab.append(content)

    def _slab_content(self, title: str, *rows: Gtk.Widget) -> Gtk.Box:
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4, vexpand=True)
        box.append(_label(title, "folio-slab-label"))
        spacer = Gtk.Box(vexpand=True)
        box.append(spacer)
        for row in rows:
            box.append(row)
        return box

    # -- the day ------------------------------------------------------------------

    def set_wide(self, wide: bool) -> None:
        """The panel on its side (wider than tall): the tiles in a column of their own beside
        the day and Next, and a smaller weekday; upright: the tiles under Next."""
        if wide == self.has_css_class("wide"):
            return
        if wide:
            self.add_css_class("wide")
        else:
            self.remove_css_class("wide")
        self.grid.get_parent().remove(self.grid)
        (self.side if wide else self.body).append(self.grid)
        self.side.set_visible(wide)
        self.row.set_homogeneous(wide)  # two equal columns: the tiles never push past the edge

    def set_day(self, d: datetime.date, weather: str | None) -> None:
        self.weekday.set_text(weekday(d))
        self.dateline.set_text(date_line(d, weather))

    def set_event(self, line: str | None) -> None:
        """The next calendar event's line (todaymodel.event_line); `None` hides the row."""
        self.event_label.set_text(line or "")
        self.event_row.set_visible(bool(line))

    def set_next(self, items: list[tuple[Clip, bool]]) -> None:
        self.task_rows = []
        child = self.next_box.get_first_child()
        while child is not None:
            nxt = child.get_next_sibling()
            self.next_box.remove(child)
            child = nxt
        if not items:
            self.next_box.append(_label("Lasso ink in the Journal to add a task", "folio-empty"))
            return
        for clip, struck in items:
            row = Gtk.Box(spacing=10)
            row.add_css_class("folio-struck") if struck else None
            bar = Gtk.Box()
            bar.add_css_class("folio-bar-amber")
            row.append(bar)
            ink = ink_picture(clip, MOCK(220), MOCK(34))
            click = Gtk.GestureClick()
            click.connect("released", lambda *_a, cid=clip.id: self._open(cid))
            ink.add_controller(click)
            ink.set_hexpand(True)
            ink.set_halign(Gtk.Align.START)
            row.append(ink)
            tick = Gtk.Button()
            tick.add_css_class("folio-tick")
            tick.set_child(
                Gtk.Image.new_from_icon_name(
                    "object-select-symbolic" if struck else "radio-symbolic"
                )
            )
            tick.update_property(
                [Gtk.AccessibleProperty.LABEL], ["Done" if not struck else "Undo done"]
            )
            tick.set_focus_on_click(False)
            tick.connect(
                "clicked", lambda _b, cid=clip.id, s=struck: self.on_task_toggle(cid, not s)
            )
            row.append(tick)
            self.next_box.append(row)
            self.task_rows.append((clip.id, tick))

    # -- the slabs ----------------------------------------------------------------

    def set_messages(self, slab: MessagesSlab | None) -> None:
        if slab is None:
            self._fill(
                self.messages_slab,
                self._slab_content("Messages", _label("No messages", "folio-empty")),
            )
            return
        head = Gtk.Box()
        title = _label("Messages", "folio-slab-label")
        title.set_hexpand(True)
        badge = _label(str(slab.count), "folio-badge", xalign=0.5)
        badge.set_valign(Gtk.Align.START)
        head.append(title)
        head.append(badge)
        sender = _label(slab.sender, "folio-slab-main")
        sender.set_ellipsize(3)  # Pango.EllipsizeMode.END
        text = _label(slab.text, "folio-slab-sub")
        text.set_ellipsize(3)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, vexpand=True)
        box.append(head)
        box.append(Gtk.Box(vexpand=True))
        box.append(sender)
        box.append(text)
        self._fill(self.messages_slab, box)

    def set_player(self, info: PlayerInfo | None) -> None:
        if info is None:
            self._fill(
                self.player_slab,
                self._slab_content("Now playing", _label("Nothing playing", "folio-empty")),
            )
            return
        title = _label(info.title, "folio-slab-main")
        title.set_ellipsize(3)
        bar = Gtk.ProgressBar()
        bar.set_fraction(min(1.0, info.position_s / info.length_s) if info.length_s > 0 else 0.0)
        bar.set_valign(Gtk.Align.CENTER)
        label = "Now playing" if info.playing else "Paused"
        self._fill(self.player_slab, self._slab_content(label, title, bar))

    def set_battery(self, percent: int | None, charging: bool) -> None:
        if percent is None:
            self._fill(self.battery_slab, self._slab_content("Battery", _label("–", "folio-empty")))
            return
        row = Gtk.Box(spacing=6)
        row.append(_label(str(percent), "folio-big"))
        unit = _label("% · charging" if charging else "%", "folio-slab-sub")
        unit.set_valign(Gtk.Align.END)
        unit.set_margin_bottom(6)
        row.append(unit)
        self._fill(self.battery_slab, self._slab_content("Battery", row))

    def set_pin(self, clip: Clip | None) -> None:
        if clip is None:
            self._fill(
                self.pin_slab,
                self._slab_content(
                    "Pinned note", _label("Pin ink from the Journal", "folio-empty")
                ),
            )
            return
        self._fill(
            self.pin_slab, self._slab_content("Pinned note", ink_picture(clip, MOCK(150), MOCK(46)))
        )
