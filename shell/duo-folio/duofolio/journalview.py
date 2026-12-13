"""The Journal: a dotted page to write on, with its header and nothing else in the way.

It opens on today's page and goes back to it (the owner, 2026-12-13: "always the current date"):
when the day turns, once the pen has been still a minute; and from an older page after ten
minutes without it, or at once with the "Today" chip. A page of a day is a file once something
is on it (JournalStore.today_number).

The pen's type, colour, width, eraser and lasso are in duo-wc's pen menu (the pen's side button,
crate::penmenu), which this follows (`set_pen`, `undo`): no pens are shown here. What else a page
has (undo, redo, clearing, the earlier and later pages, the notebook) is behind the "..." button,
in a row that comes over the page's foot and goes when one writes.

A plain widget (no layer-shell code), so a container can render it. It owns
the page in view and its undo history, saves about a second after the last
change and when asked to (`flush`), turns lassoed ink into tasks or pins
(copies, kept by the clip stores) and moves between pages.

On the home (the canvas's 1 + 2) it also has "Next" and "To do" cards under the page's
heading (`glance`), and the hinge (`hinge`): what was clipped on Today waits under a paperclip
on the edge that faces Today, with a dot per thing, opening a tray where each is placed on the
page: ink as new strokes, an agenda item as a small card (Page.cards). With nothing clipped it
is not there. Placing is one step undo takes back; the eraser rubs a card out.

Clearing a page asks first (a bar under the header), and the cleared ink is kept on disk
(JournalStore.keep_cleared) until the page is cleared again: "Bring back" puts it back, after a
restart too, whenever some of it is missing from the page (owner 2026-11-21: one stray tap had
lost a page for good).
"""

import datetime
import sys
import time
from collections.abc import Callable

from gi.repository import GLib, Gtk

from . import (
    tokens,
)
from .canvas import InkCanvas
from .clips import Clip, ClipStore
from .hinge import HingeStore, card_spot, place_ink
from .history import History
from .icons import svg_image
from .journalstore import JournalStore, missing_strokes
from .pentool import PenTool
from .settings import FINGER_WRITES, SettingsStore, finger_writes
from .strokes import MAX_CARDS, MAX_STROKES, Card, Page, new_id
from .todaymodel import page_heading
from .todayview import clear, ink_of

SAVE_RETRY_MS = 3000  # after a failed save
NEW_DAY_S = 60  # without the pen, when the day turned: then today's page
BACK_S = 600  # ... and on an older page
HINGE_DOTS = 8  # dots on the hinge at most (its tray lists everything)

MOCK = tokens.px


def _today() -> str:
    return datetime.date.today().isoformat()


def _now() -> float:
    """Seconds that also pass while the phone sleeps."""
    return time.clock_gettime(time.CLOCK_BOOTTIME)


def _value(text: str, *classes: str) -> Gtk.Label:
    label = Gtk.Label(label=text, xalign=0, hexpand=True)
    label.set_ellipsize(3)  # Pango.EllipsizeMode.END
    label.add_css_class("folio-glance-value")
    for c in classes:
        label.add_css_class(c)
    return label


def _icon_button(icon_name: str, label: str, callback: Callable[[], None]) -> Gtk.Button:
    return _tool(Gtk.Image.new_from_icon_name(icon_name), label, callback)


def _tool(image: Gtk.Image, label: str, callback: Callable[[], None]) -> Gtk.Button:
    button = Gtk.Button()
    button.add_css_class("folio-tool")
    button.set_child(image)
    button.update_property([Gtk.AccessibleProperty.LABEL], [label])
    button.set_focus_on_click(False)
    button.connect("clicked", lambda _b: callback())
    return button


class JournalView(Gtk.Box):
    def __init__(
        self,
        store: JournalStore,
        settings: SettingsStore,
        tasks: ClipStore,
        pins: ClipStore,
        on_clips_changed: Callable[[], None],
        autosave_ms: int = 1000,
        today: Callable[[], str] = _today,
        top_inset: int = 0,
        extra: tuple = (),
        more: tuple = (),
        on_pen_menu: Callable[[], None] | None = None,
        hinge: HingeStore | None = None,
        glance: bool = False,
    ):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.add_css_class("folio-journal")
        # Told the number of every page shown (the notebook turns its other page with it).
        self.on_page_shown: Callable[[int], None] = lambda _number: None
        # Told every page saved (Today's Days show its ink) and every change to the hinge.
        self.on_saved: Callable[[Page], None] = lambda _page: None
        self.on_hinge_changed: Callable[[], None] = lambda: None
        # Told this view when one writes on its page (the notebook: whose undo it is).
        self.on_written: Callable[[JournalView], None] = lambda _view: None
        self.hinge = hinge
        self._glance = glance
        self._next_page: int | None = None
        self._todo_page: int | None = None
        self.hinge_edge = "right"
        self.store, self.settings, self.tasks, self.pins = store, settings, tasks, pins
        self.on_clips_changed = on_clips_changed
        self.autosave_ms = autosave_ms
        self.today = today
        self._timer = 0
        self._dirty = False
        self.top_inset = top_inset
        self._kept = None  # what the page's last clear took (JournalStore.cleared)

        empty = Page(1, self.today(), [])
        self.page = empty
        self.history = History(empty)
        self.canvas = InkCanvas(
            empty, self.history, on_changed=self._changed, on_selection=self._selection_changed
        )
        self.canvas.finger_writes = finger_writes(settings)

        self._extra, self._more, self._on_pen_menu = extra, more, on_pen_menu
        self._used = _now()  # when the page was last turned or written on
        self._day = ""  # the day whose page it showed last
        self._on_today = True
        self._build()
        self.canvas.on_begin = self._begun
        store.prune_trailing_empty()
        self.show_today()

    # -- layout -------------------------------------------------------------------

    def _build(self) -> None:
        pad = MOCK(20)
        if self.top_inset:  # the bar's band: the page is under it
            self.append(Gtk.Box(height_request=self.top_inset))
        # The page and its tools; the hinge and its tray lie over them, at an edge.
        self.frame = Gtk.Overlay(vexpand=True)
        body = self.body = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.frame.set_child(body)
        self.append(self.frame)

        head = self.head = Gtk.Box(spacing=4)
        head.set_margin_start(pad)
        head.set_margin_end(pad - 8)
        head.set_margin_top(MOCK(12))
        titles = self.titles = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, hexpand=True)
        self.title = Gtk.Label(xalign=0)
        self.title.add_css_class("folio-page-title")
        self.date = Gtk.Label(xalign=0)
        self.date.add_css_class("folio-date")
        titles.append(self.title)
        titles.append(self.date)
        head.append(titles)
        self.today_button = Gtk.Button(label="Today", valign=Gtk.Align.CENTER)
        self.today_button.add_css_class("folio-chip")
        self.today_button.add_css_class("folio-chip-quiet")
        self.today_button.set_focus_on_click(False)
        self.today_button.connect("clicked", lambda _b: self.show_today())
        self.more_button = _tool(self._svg("more"), "Page tools", self.toggle_tools)
        # Extra buttons the caller adds ((icon, name, callback): the notebook's "close").
        self.extra_buttons = [
            _icon_button(icon, name, callback) for icon, name, callback in self._extra
        ]
        head.append(self.today_button)
        for b in (self.more_button, *self.extra_buttons):
            b.set_valign(Gtk.Align.CENTER)
            head.append(b)
        body.append(head)

        # "Next" and "To do" (the home's): the next event or task, and the task after it.
        self.glance = Gtk.Box(spacing=MOCK(8), homogeneous=True)
        self.glance.set_margin_start(MOCK(16))
        self.glance.set_margin_end(MOCK(16))
        self.glance.set_margin_top(MOCK(8))
        self._glance_shows: tuple | None = None
        self.next_card, self.next_value = self._glance_card("Next", "next", self._open_next)
        self.todo_card, self.todo_value = self._glance_card("To do", "todo", self._open_todo)
        self.glance.append(self.next_card)
        self.glance.append(self.todo_card)
        self.glance.set_visible(self._glance)
        body.append(self.glance)

        # "Clear page N?" under the header, with Keep and Clear.
        confirm = Gtk.Box(spacing=8)
        confirm.set_margin_start(pad)
        confirm.set_margin_end(pad)
        confirm.set_margin_top(6)
        self.confirm_label = Gtk.Label(xalign=0, hexpand=True, wrap=True)
        self.confirm_label.add_css_class("folio-confirm")
        confirm.append(self.confirm_label)
        for text, handler, quiet in (
            ("Keep", self.cancel_clear, True),
            ("Clear", self.confirm_clear, False),
        ):
            chip = Gtk.Button(label=text, valign=Gtk.Align.CENTER)
            chip.add_css_class("folio-chip")
            if quiet:
                chip.add_css_class("folio-chip-quiet")
            chip.set_focus_on_click(False)
            chip.connect("clicked", lambda _b, h=handler: h())
            confirm.append(chip)
        self.confirm = Gtk.Revealer(
            child=confirm, transition_type=Gtk.RevealerTransitionType.SLIDE_DOWN
        )
        body.append(self.confirm)

        self.canvas.set_margin_start(MOCK(16))
        self.canvas.set_margin_end(MOCK(16))
        self.canvas.set_margin_top(MOCK(10))
        self.canvas.set_margin_bottom(MOCK(12))
        body.append(self.canvas)

        chips = Gtk.Box(spacing=8, halign=Gtk.Align.CENTER)
        for text, handler, quiet in (
            ("Make task", self.make_task, False),
            ("Pin to Today", self.pin_to_today, False),
            ("Delete", self.delete_selection, True),
        ):
            chip = Gtk.Button(label=text)
            chip.add_css_class("folio-chip")
            if quiet:
                chip.add_css_class("folio-chip-quiet")
            chip.set_focus_on_click(False)
            chip.connect("clicked", lambda _b, h=handler: h())
            chips.append(chip)
        chips.set_margin_top(8)
        self.chips = Gtk.Revealer(child=chips, transition_type=Gtk.RevealerTransitionType.SLIDE_UP)
        body.append(self.chips)

        self._build_tools()
        if self.hinge is not None:
            self._build_hinge()

    @staticmethod
    def _svg(name: str) -> Gtk.Image:
        return svg_image(name, MOCK(18), tokens.INK)

    def _build_tools(self) -> None:
        """What a page has beside the pen, behind "...": a row over the page's foot (the page
        keeps its size, so its ink stays where it is)."""
        row = self.tools = Gtk.Box(spacing=4)
        row.add_css_class("folio-tools")
        # The pen's menu by hand, for who has no pen at hand (the home's: duo-wc opens it for
        # the shell only).
        self.pen_button = _tool(self._svg("pen"), "Pen", self._pen_menu)
        self.pen_button.set_visible(self._on_pen_menu is not None)
        self.undo_button = _icon_button("edit-undo-symbolic", "Undo", self.canvas.undo)
        self.redo_button = _icon_button("edit-redo-symbolic", "Redo", self.canvas.redo)
        # Clear the page (asks first; undo or "Bring back" puts the ink back).
        self.clear_button = _icon_button("edit-clear-all-symbolic", "Clear page", self.ask_clear)
        self.restore_button = _icon_button(
            "document-revert-symbolic", "Bring back cleared ink", self.restore_cleared
        )
        self.prev_button = _icon_button("go-previous-symbolic", "Earlier page", self._previous)
        self.next_button = _icon_button("go-next-symbolic", "Later page", self._next)
        self.more_buttons = [
            _icon_button(icon, name, callback) for icon, name, callback in self._more
        ]
        for b in (
            self.pen_button,
            self.undo_button,
            self.redo_button,
            self.clear_button,
            self.restore_button,
            *self.more_buttons,
            self.prev_button,
            self.next_button,
        ):
            row.append(b)
        self.tools_row = Gtk.Revealer(
            child=row, transition_type=Gtk.RevealerTransitionType.CROSSFADE
        )
        self.tools_row.set_transition_duration(120)
        self.tools_row.set_halign(Gtk.Align.CENTER)
        self.tools_row.set_valign(Gtk.Align.END)
        self.tools_row.set_margin_bottom(MOCK(20))
        self.frame.add_overlay(self.tools_row)
        self.hide_tools()

    def toggle_tools(self) -> None:
        if self.tools_shown():
            self.hide_tools()
        else:
            self.tools_row.set_can_target(True)
            self.tools_row.set_reveal_child(True)

    def hide_tools(self) -> None:
        self.tools_row.set_reveal_child(False)
        self.tools_row.set_can_target(False)  # the page under it is written on while it fades

    def tools_shown(self) -> bool:
        return self.tools_row.get_reveal_child()

    def _pen_menu(self) -> None:
        self.hide_tools()
        if self._on_pen_menu is not None:
            self._on_pen_menu()

    def set_pen(self, pen: PenTool) -> None:
        """The pen picked in duo-wc's pen menu."""
        self.canvas.set_pen(pen)

    def undo(self) -> None:
        """The pen menu's undo."""
        self.canvas.undo()

    def _begun(self) -> None:
        """Something begins on the page: nothing stays in its way."""
        self._used = _now()
        self.hide_tools()
        self.on_written(self)

    def _glance_card(self, title: str, kind: str, callback: Callable[[], None]):
        card = Gtk.Button()
        card.add_css_class("folio-glance")
        card.set_focus_on_click(False)
        card.set_size_request(-1, MOCK(50))
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2)
        label = Gtk.Label(label=title, xalign=0)
        label.add_css_class("folio-glance-label")
        label.add_css_class(kind)
        box.append(label)
        value = Gtk.Box()
        box.append(value)
        card.set_child(box)
        card.connect("clicked", lambda _b: callback())
        return card, value

    # -- the hinge (the home's) ---------------------------------------------------------

    def _build_hinge(self) -> None:
        self.hinge_button = Gtk.Button()
        self.hinge_button.add_css_class("folio-hinge")
        self.hinge_button.set_focus_on_click(False)
        self.hinge_button.connect("clicked", lambda _b: self.toggle_tray())
        self.hinge_inner = Gtk.Box(spacing=MOCK(4), halign=Gtk.Align.CENTER)
        self.hinge_inner.set_valign(Gtk.Align.CENTER)
        self.hinge_clip = svg_image("clip", MOCK(13), tokens.INK)
        self.hinge_inner.append(self.hinge_clip)
        self.hinge_dots = Gtk.Box(spacing=MOCK(4))
        self.hinge_inner.append(self.hinge_dots)
        self.hinge_button.set_child(self.hinge_inner)
        self.frame.add_overlay(self.hinge_button)

        tray = self.tray_box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=MOCK(6))
        tray.add_css_class("folio-tray")
        tray.set_size_request(MOCK(230), -1)
        head = Gtk.Box()
        label = Gtk.Label(label="Clipped on Today", xalign=0, hexpand=True)
        label.add_css_class("folio-tray-label")
        head.append(label)
        close = _icon_button("window-close-symbolic", "Close", self.close_tray)
        close.add_css_class("folio-tray-close")
        head.append(close)
        tray.append(head)
        self.tray_list = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=MOCK(6))
        tray.append(self.tray_list)
        self.tray = Gtk.Revealer(child=tray)
        self.tray.set_transition_duration(160)
        self.frame.add_overlay(self.tray)
        self.set_hinge_edge(self.hinge_edge)
        self.refresh_hinge()

    def set_hinge_edge(self, edge: str) -> None:
        """Put the hinge on the edge that faces Today (hinge.facing_edge): "top", "bottom",
        "left" or "right"."""
        self.hinge_edge = edge
        if self.hinge is None:
            return
        across = edge in ("top", "bottom")  # the hinge lies along a top or bottom edge
        thick, long = MOCK(18), MOCK(76)
        b, t = self.hinge_button, self.tray
        for e in ("top", "bottom", "left", "right"):
            b.remove_css_class("edge-" + e)
            self.tray_box.remove_css_class("edge-" + e)
        b.add_css_class("edge-" + edge)
        self.tray_box.add_css_class("edge-" + edge)
        orient = Gtk.Orientation.HORIZONTAL if across else Gtk.Orientation.VERTICAL
        self.hinge_inner.set_orientation(orient)
        self.hinge_dots.set_orientation(orient)
        start, end, center = Gtk.Align.START, Gtk.Align.END, Gtk.Align.CENTER
        slide = Gtk.RevealerTransitionType
        if across:
            b.set_size_request(long, thick)
            b.set_halign(center)
            b.set_valign(start if edge == "top" else end)
            t.set_halign(center)
            t.set_valign(start if edge == "top" else end)
            t.set_transition_type(slide.SLIDE_DOWN if edge == "top" else slide.SLIDE_UP)
        else:
            b.set_size_request(thick, long)
            b.set_halign(start if edge == "left" else end)
            b.set_valign(center)
            t.set_halign(start if edge == "left" else end)
            t.set_valign(center)  # beside the hinge
            t.set_transition_type(slide.SLIDE_RIGHT if edge == "left" else slide.SLIDE_LEFT)
        t.set_margin_top(thick if edge == "top" else 0)
        t.set_margin_bottom(thick if edge == "bottom" else 0)
        t.set_margin_start(thick if edge == "left" else 0)
        t.set_margin_end(thick if edge == "right" else 0)
        self._keep_clear_of_hinge()

    def _keep_clear_of_hinge(self) -> None:
        """What lies along the hinge's edge keeps clear of it while it is there."""
        thick = MOCK(18) if self.hinge_button.get_visible() else 0
        edge = self.hinge_edge
        self.head.set_margin_top(MOCK(12) + (thick if edge == "top" else 0))
        side = max(MOCK(16), thick + 4)
        self.canvas.set_margin_start(side if edge == "left" else MOCK(16))
        self.canvas.set_margin_end(side if edge == "right" else MOCK(16))
        self.canvas.set_margin_bottom(MOCK(12) + (thick if edge == "bottom" else 0))

    def refresh_hinge(self) -> None:
        """The hinge's dots (one per thing in it) and its tray's rows, from the store; with
        nothing in it, it is not there (the owner: "what's that little notch for?")."""
        if self.hinge is None:
            return
        items = self.hinge.items()
        if not items:
            self.close_tray()
        self.hinge_button.set_visible(bool(items))
        self._keep_clear_of_hinge()
        clear(self.hinge_dots)
        for _ in items[:HINGE_DOTS]:
            dot = Gtk.Box(halign=Gtk.Align.CENTER, valign=Gtk.Align.CENTER)
            dot.add_css_class("folio-hinge-dot")
            self.hinge_dots.append(dot)
        self.hinge_button.update_property(
            [Gtk.AccessibleProperty.LABEL], ["%d clipped on Today" % len(items)]
        )
        clear(self.tray_list)
        for item in items:
            row = Gtk.Box(spacing=MOCK(8))
            row.add_css_class("folio-tray-row")
            if item.kind == "ink":
                what = ink_of(item.strokes, MOCK(96), MOCK(26))
            else:
                what = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
                when = Gtk.Label(label=item.label, xalign=0)
                when.add_css_class("folio-tray-when")
                text = Gtk.Label(label=item.text, xalign=0)
                text.set_ellipsize(3)  # Pango.EllipsizeMode.END
                text.add_css_class("folio-tray-text")
                what.append(when)
                what.append(text)
            what.set_hexpand(True)
            what.set_halign(Gtk.Align.START)
            row.append(what)
            place = Gtk.Button(label="Place", valign=Gtk.Align.CENTER)
            place.add_css_class("folio-place")
            place.set_focus_on_click(False)
            place.connect("clicked", lambda _b, i=item.id: self.place_item(i))
            row.append(place)
            drop = _icon_button(
                "window-close-symbolic",
                "Put it back",
                lambda i=item.id: self.drop_item(i),
            )
            drop.add_css_class("folio-tray-drop")
            drop.set_valign(Gtk.Align.CENTER)
            row.append(drop)
            self.tray_list.append(row)

    def toggle_tray(self) -> None:
        if self.hinge is not None:
            self.tray.set_reveal_child(not self.tray.get_reveal_child())

    def close_tray(self) -> None:
        if self.hinge is not None:
            self.tray.set_reveal_child(False)

    def tray_open(self) -> bool:
        return self.hinge is not None and self.tray.get_reveal_child()

    def _visible(self) -> float:
        """How far down the page the canvas shows, in page units."""
        w, h = self.canvas.get_width(), self.canvas.get_height()
        return h / w if w > 0 and h > 0 else 1.2

    def place_item(self, item_id: str) -> bool:
        """Put a thing from the hinge on the page (ink as new strokes, an agenda item as a
        card) where there is room; it leaves the hinge once the page is saved with it."""
        if self.hinge is None:
            return False
        item = next((i for i in self.hinge.items() if i.id == item_id), None)
        if item is None:
            return False
        if item.kind == "ink":
            strokes = place_ink(item.strokes, self.page, self._visible())
            if not strokes or len(self.page.strokes) + len(strokes) > MAX_STROKES:
                return False
            self.history.put_back(strokes)
            self.canvas.invalidate()
            self._changed()
        else:
            if len(self.page.cards) >= MAX_CARDS:
                return False
            x, y = card_spot(self.page, self._visible())
            self.canvas.add_card(Card(new_id(), item.label, item.text, x, y))
        self.flush()
        if self._dirty:  # not saved yet: it stays in the hinge as well, so nothing is lost
            return False
        self.hinge.take(item.id)
        self.refresh_hinge()
        self.on_hinge_changed()
        return True

    def drop_item(self, item_id: str) -> None:
        """Take a thing out of the hinge without placing it (what it was clipped from still
        has it: the event, the task, the pin)."""
        if self.hinge is not None and self.hinge.take(item_id) is not None:
            self.refresh_hinge()
            self.on_hinge_changed()

    # -- Next and To do (the home's) -------------------------------------------------------

    def set_glance(self, event: str | None, next_task: Clip | None, todo: Clip | None) -> None:
        """Next: the next event's line, else a task's ink; To do: the task after it
        (todaymodel.next_and_todo). A task's card opens its page."""
        self._glance_shows = (event, next_task, todo)
        clear(self.next_value)
        clear(self.todo_value)
        self._next_page = next_task.page if next_task is not None else None
        self._todo_page = todo.page if todo is not None else None
        if event:
            self.next_value.append(_value(event))
        elif next_task is not None:
            self.next_value.append(ink_of(next_task.strokes, MOCK(110), MOCK(20)))
        else:
            self.next_value.append(_value("Nothing next", "folio-glance-empty"))
        if todo is not None:
            self.todo_value.append(ink_of(todo.strokes, MOCK(110), MOCK(20)))
        else:
            self.todo_value.append(_value("Nothing to do", "folio-glance-empty"))

    def _open_next(self) -> None:
        if self._next_page is not None:
            self.show_page(self._next_page)

    def _open_todo(self) -> None:
        if self._todo_page is not None:
            self.show_page(self._todo_page)

    def set_wide(self, wide: bool) -> None:
        """On its side (the panel wider than tall): Next and To do beside the heading, so the
        page keeps more of the short height; upright: under it."""
        if wide == self.has_css_class("wide"):
            return
        if wide:
            self.add_css_class("wide")
        else:
            self.remove_css_class("wide")
        self.glance.get_parent().remove(self.glance)
        # beside the heading the cards take the row's room, the heading only what it needs
        self.titles.set_hexpand(not wide)
        self.glance.set_hexpand(wide)
        if wide:
            self.head.insert_child_after(self.glance, self.titles)
            self.glance.set_margin_start(MOCK(12))
            self.glance.set_margin_end(MOCK(8))
            self.glance.set_margin_top(0)
        else:
            self.body.insert_child_after(self.glance, self.head)
            self.glance.set_margin_start(MOCK(16))
            self.glance.set_margin_end(MOCK(16))
            self.glance.set_margin_top(MOCK(8))

    def look_changed(self) -> None:
        """Another theme, or dark or light: what is not the stylesheet's is drawn again."""
        self.more_button.set_child(self._svg("more"))
        self.pen_button.set_child(self._svg("pen"))
        self.canvas.invalidate()
        if self.hinge is not None:
            clip = svg_image("clip", MOCK(13), tokens.INK)
            self.hinge_inner.insert_child_after(clip, self.hinge_clip)
            self.hinge_inner.remove(self.hinge_clip)
            self.hinge_clip = clip
        self.refresh_hinge()
        if self._glance_shows is not None:
            self.set_glance(*self._glance_shows)

    # -- pages --------------------------------------------------------------------

    def show_page(self, number: int) -> None:
        self.flush()
        if self._dirty:  # the page could not be saved: do not replace it, the ink is only here
            return
        self.confirm.set_reveal_child(False)
        self.page = self.store.load(number)
        self._kept = self.store.cleared(number)
        self.history = History(self.page)
        self.canvas.set_page(self.page, self.history)
        title, line = page_heading(self.page.number, self.page.created, self.today())
        self.title.set_text(title)
        self.date.set_text(line)
        self._used = _now()
        self._on_today = self.page.number == self.store.today_number()
        if self._on_today:
            self._day = self.today()
        self.today_button.set_visible(not self._on_today)
        self._refresh_buttons()
        self.on_page_shown(self.page.number)

    def show_today(self) -> None:
        """Today's page."""
        self.flush()
        self.show_page(self.store.today_number())

    def follow_today(self, now: float | None = None) -> bool:
        """Called now and then: back to today's page when the day turned, or when an older one
        was left open. True when it went there."""
        new_day = self._on_today and self.today() != self._day
        if not new_day and self._on_today:
            return False
        still = (_now() if now is None else now) - self._used
        if self.canvas.busy() or still < (NEW_DAY_S if new_day else BACK_S):
            return False
        self.show_today()
        return self._on_today

    def _previous(self) -> None:
        n = self.store.previous_number(self.page.number)
        if n is not None:
            self.show_page(n)

    def _next(self) -> None:
        self.flush()
        n = self.store.next_number(self.page.number)
        if n is not None:
            self.show_page(n)

    def _refresh_buttons(self) -> None:
        self.prev_button.set_sensitive(self.store.previous_number(self.page.number) is not None)
        self.next_button.set_sensitive(self.store.next_number(self.page.number) is not None)
        self.undo_button.set_sensitive(self.history.can_undo)
        self.redo_button.set_sensitive(self.history.can_redo)
        self.clear_button.set_sensitive(bool(self.page.strokes))
        self.restore_button.set_visible(bool(missing_strokes(self._kept, self.page)))

    # -- clearing -----------------------------------------------------------------

    def ask_clear(self) -> None:
        if self.page.strokes:
            self.confirm_label.set_text(
                "Clear page %d? You can bring its ink back." % self.page.number
            )
            self.confirm.set_reveal_child(True)

    def cancel_clear(self) -> None:
        self.confirm.set_reveal_child(False)

    def confirm_clear(self) -> None:
        """Keep the ink on disk, then clear the page (not at all when it cannot be kept)."""
        self.confirm.set_reveal_child(False)
        if not self.page.strokes:
            return
        kept = Page(self.page.number, self.page.created, list(self.page.strokes))
        try:
            self.store.keep_cleared(kept)
        except OSError as e:
            print(
                "duo-folio: page %d not cleared, its ink could not be kept: %s"
                % (self.page.number, e),
                file=sys.stderr,
                flush=True,
            )
            return
        self._kept = kept
        self.canvas.clear_page()

    def restore_cleared(self) -> None:
        """The cleared ink that is not on the page back on it, as one step (undo takes it off)."""
        strokes = missing_strokes(self._kept, self.page)
        if strokes:
            self.history.put_back(strokes)
            self.canvas.invalidate()
            self._changed()

    # -- saving -------------------------------------------------------------------

    def _changed(self) -> None:
        self._dirty = True
        self._used = _now()
        if self._timer:
            GLib.source_remove(self._timer)
        self._timer = GLib.timeout_add(self.autosave_ms, self._autosave)
        self.undo_button.set_sensitive(self.history.can_undo)
        self.redo_button.set_sensitive(self.history.can_redo)
        self.clear_button.set_sensitive(bool(self.page.strokes))
        self.restore_button.set_visible(bool(missing_strokes(self._kept, self.page)))

    def _autosave(self) -> bool:
        self._timer = 0
        self.flush()
        return False

    def flush(self) -> None:
        """Save the page now if it changed."""
        if self._timer:
            GLib.source_remove(self._timer)
            self._timer = 0
        if self._dirty:
            try:
                self.store.save(self.page)
            except OSError as e:  # a full or failing disk: keep the ink, try again soon
                print(
                    "duo-folio: could not save page %d: %s" % (self.page.number, e),
                    file=sys.stderr,
                    flush=True,
                )
                self._timer = GLib.timeout_add(SAVE_RETRY_MS, self._autosave)
                return
            self._dirty = False
            self._refresh_buttons()
            self.on_saved(self.page)

    # -- lasso actions ------------------------------------------------------------

    def _selection_changed(self, ids: list[str]) -> None:
        self.chips.set_reveal_child(bool(ids))

    def _selected_strokes(self):
        chosen = set(self.canvas.selection)
        return [s for s in self.page.strokes if s.id in chosen]

    def make_task(self) -> None:
        strokes = self._selected_strokes()
        if strokes:
            self.tasks.add(self.page.number, strokes, self.today())
            self.canvas.clear_selection()
            self.on_clips_changed()

    def pin_to_today(self) -> None:
        strokes = self._selected_strokes()
        if strokes:
            self.pins.add(self.page.number, strokes, self.today())
            self.canvas.clear_selection()
            self.on_clips_changed()

    def delete_selection(self) -> None:
        ids = list(self.canvas.selection)
        if ids and self.history.remove(ids):
            self.canvas.clear_selection()
            self.canvas.invalidate()
            self._changed()

    def set_finger_writes(self, on: bool) -> None:
        self.canvas.finger_writes = bool(on)
        self.settings.set(FINGER_WRITES, bool(on))

    def chips_visible(self) -> bool:
        return self.chips.get_reveal_child()
