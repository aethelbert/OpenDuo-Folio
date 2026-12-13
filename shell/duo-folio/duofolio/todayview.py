"""Today: the glance beside the Journal (the canvas's 1 + 2, "the journal home, with a hinge").

A big clock (a tap opens the alarms, a hold its menu: 24 hours, or AM and PM), the day, the
next alarm and the next calendar event, then three tabs:

- Days: the Journal's pages as days, newest first ("Today" on top); a tap opens one.
- Agenda: today's calendar events in order and the open tasks (your own ink), each with a
  clip that puts it in the hinge (the Journal's pocket, to place it on any page).
- Clippings: the ink pinned to Today, as cards, each with "Clip to the hinge".

The old cards went where their content already is: messages in duo-wc's notification shade,
what plays in the shade's media card, the battery on duo-wc's taskbar, the pinned note in
Clippings.

A plain widget (no layer-shell code). The owner feeds it with `set_*` calls and assigns the
`on_*` callbacks.
"""

import datetime
import sys
from collections.abc import Callable

from gi.repository import Gdk, GLib, Gtk, Pango

from . import (
    tokens,
)
from .clips import Clip
from .inkdraw import thumbnail
from .strokes import Stroke
from .todaymodel import DayRow, day_line, short_date

MOCK = tokens.px
TABS = (("days", "Days"), ("agenda", "Agenda"), ("clippings", "Clippings"))
HINT = "Clip an item to keep it in the hinge, then place it on any day's page."

# cairo's ARGB32 is native-endian: B, G, R, A in memory on little-endian machines.
_FORMAT = (
    Gdk.MemoryFormat.B8G8R8A8_PREMULTIPLIED
    if sys.byteorder == "little"
    else Gdk.MemoryFormat.A8R8G8B8_PREMULTIPLIED
)


def _label(text: str, *classes: str, xalign: float = 0.0) -> Gtk.Label:
    label = Gtk.Label(label=text, xalign=xalign)
    # Shortened with an ellipsis rather than widening Today past its panel (on its side).
    label.set_ellipsize(Pango.EllipsizeMode.END)
    for c in classes:
        label.add_css_class(c)
    return label


def ink_texture(strokes: list[Stroke], width_px: int, height_px: int) -> Gdk.Texture:
    surface = thumbnail(strokes, width_px, height_px)
    surface.flush()
    return Gdk.MemoryTexture.new(
        width_px,
        height_px,
        _FORMAT,
        GLib.Bytes.new(bytes(surface.get_data())),
        surface.get_stride(),
    )


def ink_of(strokes: list[Stroke], width_px: int, height_px: int) -> Gtk.Box:
    """Ink on a chip of the Journal's paper (its colours are drawn for that)."""
    picture = Gtk.Picture.new_for_paintable(ink_texture(strokes, width_px, height_px))
    picture.set_size_request(width_px, height_px)
    picture.set_can_shrink(False)
    chip = Gtk.Box()
    chip.add_css_class("folio-ink-chip")
    chip.append(picture)
    return chip


def ink_picture(clip: Clip, width_px: int, height_px: int) -> Gtk.Box:
    """A clip's ink on a paper chip."""
    return ink_of(clip.strokes, width_px, height_px)


def clear(box: Gtk.Widget) -> None:
    child = box.get_first_child()
    while child is not None:
        nxt = child.get_next_sibling()
        box.remove(child)
        child = nxt


def clip_button(label: str, callback: Callable[[], None], wide: bool = False) -> Gtk.Button:
    """The paperclip: into the hinge, and out of it again while it is there (mark_clipped)."""
    button = Gtk.Button()
    button.add_css_class("folio-clip-wide" if wide else "folio-clip")
    icon = Gtk.Image.new_from_icon_name("mail-attachment-symbolic")
    if wide:
        row = Gtk.Box(spacing=6, halign=Gtk.Align.CENTER)
        row.append(icon)
        row.append(Gtk.Label(label="Clip to the hinge"))
        button.set_child(row)
    else:
        button.set_child(icon)
        button.set_valign(Gtk.Align.CENTER)
    button.update_property([Gtk.AccessibleProperty.LABEL], [label])
    button.set_focus_on_click(False)
    button.connect("clicked", lambda _b: callback())
    return button


def mark_clipped(button: Gtk.Button, clipped: bool) -> None:
    """In the hinge: the clip in the accent (a tap takes it out again)."""
    if clipped:
        button.add_css_class("clipped")
    else:
        button.remove_css_class("clipped")


class TodayView(Gtk.Box):
    def __init__(self, top_inset: int = 0):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.add_css_class("folio-today")
        self.on_day_open: Callable[[int], None] = lambda _number: None
        self.on_task_toggle: Callable[[str, bool], None] = lambda _id, _done: None
        self.on_task_open: Callable[[str], None] = lambda _id: None
        self.on_clip_event: Callable[[str, str, str], None] = lambda _s, _l, _t: None
        self.on_clip_ink: Callable[[str, str, Clip], None] = lambda _s, _l, _c: None
        self.on_alarms: Callable[[], None] = lambda: None
        self.on_clock_format: Callable[[str], None] = lambda _format: None  # "24h" or "12h"
        self.task_rows: list[tuple[str, Gtk.Button]] = []
        self.day_rows: dict[int, Gtk.Button] = {}
        self.clips: dict[str, Gtk.Button] = {}  # a clip button by what it clips (its source)
        self._in_hinge: set[str] = set()
        self._ink_keys: dict[int, tuple] = {}

        pad = MOCK(18)
        if top_inset:
            self.append(Gtk.Box(height_request=top_inset))
        # Upright: the clock over the tabs. On its side (set_wide): the clock in a column of
        # its own on the left, so the lists keep the panel's whole short height.
        row = self.row = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, vexpand=True)
        row.set_margin_start(pad)
        row.set_margin_end(pad)
        row.set_margin_top(MOCK(14))
        self.append(row)

        head = self.head = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.clock = _label("", "folio-clock")
        self.dayline = _label("", "folio-dateline")
        # at most this wide: on its side the clock's column stays narrow, the lists get the rest
        self.dayline.set_max_width_chars(26)
        head.append(self.clock)
        head.append(self.dayline)
        self.clock_menu = self._clock_menu()
        for label in (self.clock, self.dayline):
            tap = Gtk.GestureClick()
            tap.connect("released", lambda _g, _n, _x, _y: self.on_alarms())
            label.add_controller(tap)
        hold = Gtk.GestureLongPress()
        hold.connect("pressed", self._clock_held)
        self.clock.add_controller(hold)
        # The next alarm of GNOME Clocks; a tap opens them all, hidden when none is set.
        self.alarm_row = Gtk.Button()
        self.alarm_row.add_css_class("folio-alarm")
        self.alarm_row.set_focus_on_click(False)
        self.alarm_row.set_margin_top(MOCK(4))
        alarm = Gtk.Box(spacing=8)
        alarm.append(Gtk.Image.new_from_icon_name("alarm-symbolic"))
        self.alarm_label = _label("", "folio-event")
        self.alarm_label.set_max_width_chars(26)
        self.alarm_label.set_hexpand(True)
        alarm.append(self.alarm_label)
        self.alarm_row.set_child(alarm)
        self.alarm_row.connect("clicked", lambda _b: self.on_alarms())
        head.append(self.alarm_row)
        # The next calendar event (Outlook's, through Android's calendar): a small accent dot
        # and one line, under the date; hidden when there is none.
        self.event_row = Gtk.Box(spacing=8)
        self.event_row.set_margin_top(MOCK(6))
        dot = self.event_dot = Gtk.Box(valign=Gtk.Align.CENTER, halign=Gtk.Align.START)
        dot.add_css_class("folio-event-dot")
        self.event_row.append(dot)
        self.event_label = _label("", "folio-event")
        self.event_label.set_max_width_chars(26)
        self.event_label.set_hexpand(True)
        self.event_row.append(self.event_label)
        head.append(self.event_row)
        row.append(head)

        main = self.main = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, vexpand=True)
        main.set_hexpand(True)
        main.set_margin_top(MOCK(16))
        tabs = Gtk.Box(spacing=MOCK(6))
        self.stack = Gtk.Stack(vexpand=True)
        self.stack.set_transition_type(Gtk.StackTransitionType.NONE)  # a tab shows at once
        self.tabs: dict[str, Gtk.ToggleButton] = {}
        first = None
        for name, title in TABS:
            tab = Gtk.ToggleButton(label=title)
            tab.add_css_class("folio-tab")
            tab.set_focus_on_click(False)
            if first is None:
                first = tab
            else:
                tab.set_group(first)
            tab.connect("toggled", self._tab_toggled, name)
            self.tabs[name] = tab
            tabs.append(tab)
        main.append(tabs)

        self.days_box = self._page("days")
        self.agenda_box = self._page("agenda")
        self.clippings_box = self._page("clippings")
        self.stack.set_margin_top(MOCK(12))
        main.append(self.stack)
        row.append(main)

        self.set_day(datetime.date.today(), None)
        self.set_clock("")
        self.set_alarm(None)
        self.set_event(None)
        self.set_days([], {}, None)
        self.set_agenda([], [])
        self.set_clippings([])
        self.set_tab("days")

    def _page(self, name: str) -> Gtk.Box:
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=MOCK(8))
        box.set_margin_bottom(MOCK(16))
        scroll = Gtk.ScrolledWindow(vexpand=True)
        scroll.set_policy(Gtk.PolicyType.NEVER, Gtk.PolicyType.AUTOMATIC)
        scroll.set_child(box)
        self.stack.add_named(scroll, name)
        return box

    def _tab_toggled(self, tab: Gtk.ToggleButton, name: str) -> None:
        if tab.get_active():
            self.stack.set_visible_child_name(name)

    def set_tab(self, name: str) -> None:
        self.tabs[name].set_active(True)
        self.stack.set_visible_child_name(name)

    def tab(self) -> str:
        return self.stack.get_visible_child_name()

    # -- the day ------------------------------------------------------------------

    def set_wide(self, wide: bool) -> None:
        """The panel on its side (wider than tall): the clock in a column beside the tabs;
        upright: over them."""
        if wide == self.has_css_class("wide"):
            return
        if wide:
            self.add_css_class("wide")
        else:
            self.remove_css_class("wide")
        self.row.set_orientation(Gtk.Orientation.HORIZONTAL if wide else Gtk.Orientation.VERTICAL)
        self.row.set_spacing(MOCK(24) if wide else 0)
        self.head.set_size_request(MOCK(190) if wide else -1, -1)
        self.main.set_margin_top(0 if wide else MOCK(16))

    def _clock_menu(self) -> Gtk.Popover:
        """The clock held: how it is written (the one in use ticked), and the alarms."""
        menu = Gtk.Popover(has_arrow=False, halign=Gtk.Align.START)
        menu.add_css_class("folio-menu")
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.clock_ticks: dict[str, Gtk.Image] = {}
        for word, label, chosen in (
            ("24h", "24-hour clock", lambda: self.on_clock_format("24h")),
            ("12h", "AM and PM", lambda: self.on_clock_format("12h")),
            ("", "Alarms", lambda: self.on_alarms()),
        ):
            row = Gtk.Box(spacing=MOCK(12))
            row.append(Gtk.Label(label=label, xalign=0, hexpand=True))
            if word:
                tick = self.clock_ticks[word] = Gtk.Image(icon_name="object-select-symbolic")
                row.append(tick)
            button = Gtk.Button(child=row)
            button.add_css_class("folio-menu-item")
            button.set_focus_on_click(False)
            button.connect("clicked", lambda _b, f=chosen: (menu.popdown(), f()))
            box.append(button)
        menu.set_child(box)
        menu.set_parent(self.clock)
        menu.set_position(Gtk.PositionType.BOTTOM)
        self.connect("destroy", lambda _w: menu.unparent())
        return menu

    def _clock_held(self, gesture: Gtk.GestureLongPress, _x: float, _y: float) -> None:
        # claimed: the finger lifting is no tap on the clock
        gesture.set_state(Gtk.EventSequenceState.CLAIMED)
        self.show_clock_menu()

    def show_clock_menu(self) -> None:
        # under the clock's digits: its label is as wide as the panel
        at = Gdk.Rectangle()
        at.x, at.y, at.width, at.height = 0, 0, 1, self.clock.get_height()
        self.clock_menu.set_pointing_to(at)
        written = "12h" if " " in getattr(self, "_clock_text", "") else "24h"
        for word, tick in self.clock_ticks.items():
            tick.set_opacity(1 if word == written else 0)
        self.clock_menu.popup()

    def set_clock(self, text: str) -> None:
        """The time, as duo-shell writes it (timefmt.clock: the owner's 12 or 24 hours); AM or PM
        small after it."""
        if text == getattr(self, "_clock_text", None):
            return
        self._clock_text = text
        hm, _space, half = text.partition(" ")
        small = '<span size="42%%"> %s</span>' % GLib.markup_escape_text(half) if half else ""
        self.clock.set_markup(GLib.markup_escape_text(hm) + small)

    def set_alarm(self, line: str | None) -> None:
        """The next alarm's line (todaymodel.alarm_line); `None` hides the row."""
        if line != self.alarm_label.get_text():
            self.alarm_label.set_text(line or "")
        self.alarm_row.set_visible(bool(line))
        # the event's dot under the middle of the alarm's icon, so the two lines begin together
        self.event_dot.set_margin_start(4 if line else 0)
        self.event_dot.set_margin_end(5 if line else 0)

    def set_day(self, d: datetime.date, weather: str | None) -> None:
        self.dayline.set_text(day_line(d, weather))

    def set_event(self, line: str | None) -> None:
        """The next calendar event's line (todaymodel.event_line); `None` hides the row."""
        self.event_label.set_text(line or "")
        self.event_row.set_visible(bool(line))

    # -- Days -----------------------------------------------------------------------

    def set_days(
        self, rows: list[DayRow], strokes: dict[int, list[Stroke]], selected: int | None
    ) -> None:
        """The pages as days (todaymodel.day_rows), with each page's ink; `selected` is the
        page the Journal shows."""
        clear(self.days_box)
        self.day_rows = {}
        self._ink_keys = {}
        if not rows:
            self.days_box.append(_label("Write in the Journal: its pages show here", "folio-empty"))
            return
        for row in rows:
            button = Gtk.Button()
            button.add_css_class("folio-day")
            button.set_focus_on_click(False)
            box = Gtk.Box(spacing=MOCK(12))
            date = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
            date.set_size_request(MOCK(34), -1)
            date.append(_label(row.dow, "folio-day-dow", xalign=0.5))
            date.append(_label(row.num or "·", "folio-day-num", xalign=0.5))
            box.append(date)
            title = _label(row.title, "folio-day-title")
            title.set_hexpand(True)
            title.set_valign(Gtk.Align.CENTER)
            box.append(title)
            holder = Gtk.Box(valign=Gtk.Align.CENTER)
            box.append(holder)
            button.set_child(box)
            button.connect("clicked", lambda _b, n=row.number: self.on_day_open(n))
            button.update_property([Gtk.AccessibleProperty.LABEL], ["Open %s" % row.title])
            button.holder = holder
            self.day_rows[row.number] = button
            self.days_box.append(button)
            self.set_day_ink(row.number, strokes.get(row.number, []))
        self.select_day(selected)

    def set_day_ink(self, number: int, strokes: list[Stroke]) -> None:
        """A day's row shows the page's ink as it is now (drawn again only when it changed)."""
        button = self.day_rows.get(number)
        if button is None:
            return
        key = (len(strokes), strokes[-1].id if strokes else None)
        if self._ink_keys.get(number) == key:
            return
        self._ink_keys[number] = key
        clear(button.holder)
        if strokes:
            button.holder.append(ink_of(strokes, MOCK(84), MOCK(30)))

    def select_day(self, number: int | None) -> None:
        for n, button in self.day_rows.items():
            if n == number:
                button.add_css_class("selected")
            else:
                button.remove_css_class("selected")

    # -- Agenda ---------------------------------------------------------------------

    def set_agenda(
        self,
        events: list[tuple[str, str, str, bool]],
        tasks: list[tuple[Clip, bool]],
    ) -> None:
        """Today's events as (source, time, title, ended) and the open tasks as (clip, struck
        through: ticked a moment ago)."""
        clear(self.agenda_box)
        self.task_rows = []
        self.clips = {k: v for k, v in self.clips.items() if not k.startswith(("event:", "task:"))}
        if not events:
            self.agenda_box.append(_label("Nothing on the calendar today", "folio-empty"))
        for source, when, title, ended in events:
            row = Gtk.Box(spacing=MOCK(10))
            row.add_css_class("folio-agenda-row")
            if ended:
                row.add_css_class("folio-past")
            time_label = _label(when, "folio-agenda-time")
            time_label.set_size_request(MOCK(52), -1)
            row.append(time_label)
            text = _label(title, "folio-agenda-text")
            text.set_hexpand(True)
            row.append(text)
            clip = clip_button(
                "Clip %s to the hinge" % title,
                lambda s=source, w=when, t=title: self.on_clip_event(s, w, t),
            )
            row.append(clip)
            self.clips[source] = clip
            self.agenda_box.append(row)

        section = _label("Tasks", "folio-section")
        section.set_margin_top(MOCK(8))
        self.agenda_box.append(section)
        if not tasks:
            self.agenda_box.append(_label("Lasso ink in the Journal to add a task", "folio-empty"))
        for clip, struck in tasks:
            row = Gtk.Box(spacing=MOCK(10))
            row.add_css_class("folio-agenda-row")
            if struck:
                row.add_css_class("folio-struck")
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
            ink = ink_picture(clip, MOCK(170), MOCK(30))
            click = Gtk.GestureClick()
            click.connect("released", lambda *_a, cid=clip.id: self.on_task_open(cid))
            ink.add_controller(click)
            ink.set_hexpand(True)
            ink.set_halign(Gtk.Align.START)
            row.append(ink)
            source = "task:" + clip.id
            button = clip_button(
                "Clip the task to the hinge",
                lambda s=source, c=clip: self.on_clip_ink(s, "Task", c),
            )
            row.append(button)
            self.clips[source] = button
            self.agenda_box.append(row)
            self.task_rows.append((clip.id, tick))

        hint = Gtk.Label(label=HINT, xalign=0, wrap=True)
        hint.add_css_class("folio-hint-today")
        hint.set_margin_top(MOCK(6))
        self.agenda_box.append(hint)
        self.set_in_hinge(self._in_hinge)

    # -- Clippings ------------------------------------------------------------------

    def set_clippings(self, pins: list[Clip]) -> None:
        """The ink pinned to Today (newest first), as cards."""
        clear(self.clippings_box)
        self.clips = {k: v for k, v in self.clips.items() if not k.startswith("pin:")}
        if not pins:
            self.clippings_box.append(
                _label("Lasso ink in the Journal, then Pin to Today", "folio-empty")
            )
            return
        grid = Gtk.Grid(column_spacing=MOCK(8), row_spacing=MOCK(8), column_homogeneous=True)
        for i, clip in enumerate(pins):
            card = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=MOCK(6))
            card.add_css_class("folio-clipping")
            ink = Gtk.Picture.new_for_paintable(ink_texture(clip.strokes, MOCK(150), MOCK(60)))
            ink.set_size_request(-1, MOCK(60))
            ink.set_can_shrink(True)
            ink.add_css_class("folio-clipping-ink")
            card.append(ink)
            title = "Page %d · %s" % (clip.page, _short(clip.created))
            card.append(_label(title, "folio-clipping-title"))
            source = "pin:" + clip.id
            button = clip_button(
                "Clip to the hinge",
                lambda s=source, c=clip: self.on_clip_ink(s, "Clipping", c),
                wide=True,
            )
            card.append(button)
            self.clips[source] = button
            grid.attach(card, i % 2, i // 2, 1, 1)
        self.clippings_box.append(grid)
        self.set_in_hinge(self._in_hinge)

    # -- the hinge --------------------------------------------------------------------

    def set_in_hinge(self, sources: set[str]) -> None:
        """What the hinge holds (by source): their clip buttons show it."""
        self._in_hinge = set(sources)
        for source, button in self.clips.items():
            mark_clipped(button, source in self._in_hinge)


def _short(iso: str) -> str:
    try:
        return short_date(datetime.date.fromisoformat(iso))
    except ValueError:
        return iso
