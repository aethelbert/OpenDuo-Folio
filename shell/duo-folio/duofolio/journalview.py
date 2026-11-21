"""The Journal: a dotted page to write on, with its header and tools.

A plain widget (no layer-shell code), so a container can render it. It owns
the page in view and its undo history, saves about a second after the last
change and when asked to (`flush`), turns lassoed ink into tasks or pins
(copies, kept by the clip stores) and moves between pages.

Clearing a page asks first (a bar under the header), and the cleared ink is kept on disk
(JournalStore.keep_cleared) until the page is cleared again: "Bring back" puts it back, after a
restart too, whenever some of it is missing from the page (owner 2026-11-21: one stray tap had
lost a page for good).
"""

import datetime
import sys
from collections.abc import Callable

from gi.repository import GLib, Gtk

from . import (
    tokens,
)
from .canvas import InkCanvas
from .clips import ClipStore
from .history import History
from .icons import svg_image
from .journalstore import JournalStore, missing_strokes
from .settings import FINGER_WRITES, SettingsStore, finger_writes
from .strokes import PEN_COLORS, Page
from .todaymodel import MONTHS, WEEKDAYS

SAVE_RETRY_MS = 3000  # after a failed save

MOCK = tokens.px


def _today() -> str:
    return datetime.date.today().isoformat()


def short_date(iso: str) -> str:
    """`2026-11-19` -> `Thu 19 Nov` (English, locale independent); the text itself if odd."""
    try:
        d = datetime.date.fromisoformat(iso)
    except ValueError:
        return iso
    return "%s %d %s" % (WEEKDAYS[d.weekday()][:3], d.day, MONTHS[d.month - 1][:3])


def _icon_button(icon_name: str, label: str, callback: Callable[[], None]) -> Gtk.Button:
    button = Gtk.Button()
    button.add_css_class("folio-tool")
    button.set_child(Gtk.Image.new_from_icon_name(icon_name))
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
    ):
        super().__init__(orientation=Gtk.Orientation.VERTICAL)
        self.add_css_class("folio-journal")
        # Told the number of every page shown (the notebook turns its other page with it).
        self.on_page_shown: Callable[[int], None] = lambda _number: None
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

        self._extra = extra
        self._build()
        store.prune_trailing_empty()
        self.show_page(store.start_number())

    # -- layout -------------------------------------------------------------------

    def _build(self) -> None:
        pad = MOCK(24)
        if self.top_inset:  # the bar's band: the page is under it
            self.append(Gtk.Box(height_request=self.top_inset))
        head = Gtk.Box(spacing=8)
        head.set_margin_start(pad)
        head.set_margin_end(pad - 8)
        head.set_margin_top(MOCK(10))
        titles = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=2, hexpand=True)
        label = Gtk.Label(label="JOURNAL", xalign=0)
        label.add_css_class("folio-label")
        self.title = Gtk.Label(xalign=0)
        self.title.add_css_class("folio-title")
        titles.append(label)
        titles.append(self.title)
        head.append(titles)
        self.date = Gtk.Label(valign=Gtk.Align.CENTER)
        self.date.add_css_class("folio-date")
        head.append(self.date)
        self.prev_button = _icon_button("go-previous-symbolic", "Previous page", self._previous)
        self.next_button = _icon_button("go-next-symbolic", "Next page", self._next)
        self.undo_button = _icon_button("edit-undo-symbolic", "Undo", self.canvas.undo)
        self.redo_button = _icon_button("edit-redo-symbolic", "Redo", self.canvas.redo)
        # Clear the page (asks first; undo or "Bring back" puts the ink back).
        self.clear_button = _icon_button("edit-clear-all-symbolic", "Clear page", self.ask_clear)
        self.restore_button = _icon_button(
            "document-revert-symbolic", "Bring back cleared ink", self.restore_cleared
        )
        # Extra buttons the caller adds ((icon, name, callback): the home's "open as notebook",
        # the notebook's "close").
        self.extra_buttons = [
            _icon_button(icon, name, callback) for icon, name, callback in self._extra
        ]
        for b in (
            self.prev_button,
            self.next_button,
            self.undo_button,
            self.redo_button,
            self.clear_button,
            self.restore_button,
            *self.extra_buttons,
        ):
            head.append(b)
        self.append(head)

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
        self.append(self.confirm)

        self.canvas.set_margin_start(MOCK(16))
        self.canvas.set_margin_end(MOCK(16))
        self.canvas.set_margin_top(MOCK(8))
        self.append(self.canvas)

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
        self.append(self.chips)

        tools = Gtk.Box(spacing=6)
        tools.set_margin_start(MOCK(16))
        tools.set_margin_end(MOCK(16))
        tools.set_size_request(-1, MOCK(62))
        self.tool_buttons: dict[str, Gtk.ToggleButton] = {}
        for key in PEN_COLORS:
            dot = Gtk.ToggleButton()
            dot.add_css_class("folio-dot")
            dot.add_css_class("folio-dot-%s" % key)
            dot.set_valign(Gtk.Align.CENTER)
            dot.set_focus_on_click(False)
            dot.update_property([Gtk.AccessibleProperty.LABEL], ["%s pen" % key.capitalize()])
            dot.connect("clicked", lambda _b, k=key: self._set_tool("pen", k))
            self.tool_buttons["pen-" + key] = dot
            tools.append(dot)
        for name, label in (("eraser", "Eraser"), ("lasso", "Lasso")):
            button = Gtk.ToggleButton()
            button.add_css_class("folio-tool")
            button.set_child(svg_image(name, MOCK(18), tokens.INK))
            button.update_property([Gtk.AccessibleProperty.LABEL], [label])
            button.set_focus_on_click(False)
            button.connect("clicked", lambda _b, n=name: self._set_tool(n, None))
            self.tool_buttons[name] = button
            tools.append(button)
        hint = Gtk.Label(label="Pen ready · page saves itself", hexpand=True, xalign=1)
        hint.add_css_class("folio-hint")
        tools.append(hint)
        self.append(tools)
        self._set_tool("pen", "ink")

    def _set_tool(self, tool: str, colour_key: str | None) -> None:
        self.canvas.tool = tool
        if colour_key:
            self.canvas.color = PEN_COLORS[colour_key]
        selected = "pen-" + (colour_key or self._colour_key()) if tool == "pen" else tool
        for name, button in self.tool_buttons.items():
            button.set_active(name == selected)

    def _colour_key(self) -> str:
        return next((k for k, v in PEN_COLORS.items() if v == self.canvas.color), "ink")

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
        self.title.set_text("Page %d" % self.page.number)
        self.date.set_text(short_date(self.page.created))
        self._refresh_buttons()
        self.on_page_shown(self.page.number)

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
