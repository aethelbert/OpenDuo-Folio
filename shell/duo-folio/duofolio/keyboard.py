"""Folio's on-screen keyboard, put together: when it shows, where, and what its keys type.

- duo-wc says when a text field wants a keyboard (its state's `text_input`: the panel of the
  window typed in) and types the keys into the seat (`type_key`); Folio claims the keyboard
  (`claim_keyboard`, renewed) so the stock one stays hidden, and gives it back by going away.
- Where (keysmodel.pieces): stacked, the whole lower panel (its windows go up meanwhile, and
  back after); side by side, split over both panels or whole on the panel typed on; one panel,
  the full width. A window per panel (KeyboardView), on the overlay layer, never focused; side
  by side and on one panel it reserves its room (an exclusive zone), so the app shrinks above.
- The put-away button hides it until the text field goes; the split button and the bar's drag
  change it and are kept (~/.config/duo-folio/keyboard.json).
"""

import os
import pathlib

from gi.repository import Gdk, GLib, Gtk
from gi.repository import Gtk4LayerShell as LayerShell

from . import keysmodel as km
from .keysmodel import load_settings, save_settings, us_lookup
from .keysview import KeyboardView

NAMESPACE = "duo-folio-keys"
CLAIM_EVERY_S = 20
CLAIM_TTL_MS = 60000


class KeyboardWindow(Gtk.Window):
    """One panel's part of the keyboard: a layer surface along the bottom, never focused."""

    def __init__(self, app, monitor):
        super().__init__(application=app)
        self.set_decorated(False)
        LayerShell.init_for_window(self)
        LayerShell.set_namespace(self, NAMESPACE)
        LayerShell.set_layer(self, LayerShell.Layer.OVERLAY)
        LayerShell.set_monitor(self, monitor)
        for edge in (LayerShell.Edge.BOTTOM, LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT):
            LayerShell.set_anchor(self, edge, True)
        LayerShell.set_anchor(self, LayerShell.Edge.TOP, False)
        LayerShell.set_keyboard_mode(self, LayerShell.KeyboardMode.NONE)
        self.view = KeyboardView()
        self.set_child(self.view)
        self.height = 0

    def place(self, height: int, reserve: bool) -> None:
        if height != self.height:
            self.height = height
            self.set_default_size(-1, height)
            self.view.set_size_request(-1, height)
        LayerShell.set_exclusive_zone(self, height if reserve else 0)


class FolioKeyboard:
    def __init__(self, shell, home: pathlib.Path | None = None):
        self.shell = shell
        self.home = home or pathlib.Path(os.path.expanduser("~"))
        self.settings = load_settings(self.home)
        self.typist = km.Typist()
        self.words = km.Words()
        self.tracker = km.WordTracker()
        self.suggestions: list = []
        self.windows: dict = {}  # output -> KeyboardWindow
        self.pieces: list = []
        self.text_input = None
        self.hidden = False
        self.moved: list = []  # (window id, back to) while stacked
        self._drag_base = None
        self._claim()
        GLib.timeout_add_seconds(CLAIM_EVERY_S, self._claim)

    # -- duo-wc ------------------------------------------------------------------------------

    def _claim(self) -> bool:
        self.shell.link.request("claim_keyboard", own=True, ttl_ms=CLAIM_TTL_MS)
        return True

    def _type(self, events) -> None:
        for code, pressed in events:
            self.shell.link.request("type_key", code=code, pressed=pressed)

    def state_changed(self, state: dict | None) -> None:
        text_input = (state or {}).get("text_input")
        if text_input != self.text_input:
            if text_input is None:
                self.hidden = False  # put away until the field went: it went
            self.text_input = text_input
            self.tracker.reset()  # another field: no word being typed
            self.suggestions = []
        self.refresh()

    # -- where -------------------------------------------------------------------------------

    def _panels(self) -> list:
        lit = set((self.shell.wc_state or {}).get("lit") or [])
        out = []
        monitors = self.shell.monitors
        for i in range(monitors.get_n_items()):
            m = monitors.get_item(i)
            name = m.get_connector() or ""
            if name.startswith("DSI") and (not lit or name in lit):
                g = m.get_geometry()
                out.append(km.Panel(name, g.x, g.y, g.width, g.height))
        return out

    def _monitor(self, name: str):
        monitors = self.shell.monitors
        for i in range(monitors.get_n_items()):
            m = monitors.get_item(i)
            if m.get_connector() == name:
                return m
        return None

    def refresh(self) -> None:
        want = self.text_input is not None and not self.hidden
        panels = self._panels() if want else []
        pieces = km.pieces(
            panels, self.text_input, self.settings["arrange"], self.settings["share"]
        )
        for output in [o for o in self.windows if o not in {p.output for p in pieces}]:
            self.windows.pop(output).destroy()
        if not pieces:
            self._type(self.typist.release_all())
            self._move_back()
            self.pieces = []
            return
        self.pieces = pieces
        for piece in pieces:
            window = self.windows.get(piece.output)
            if window is None:
                monitor = self._monitor(piece.output)
                if monitor is None:
                    continue
                window = self.windows[piece.output] = KeyboardWindow(self.shell.app, monitor)
                view = window.view
                view.on_key = self._key
                view.on_hide = self._hide
                view.on_arrange = self._arrange
                view.on_resize = lambda dy, done, p=piece.output: self._resize(p, dy, done)
                view.on_reset = self._reset_size
                view.on_suggest = self._pick
            window.place(piece.height, reserve=not piece.whole_panel)
            window.present()
        self._show_keys()
        if pieces[0].whole_panel:
            self._move_up(panels, pieces[0].output)
        else:
            self._move_back()

    def _show_keys(self) -> None:
        rows = km.rows(self.typist.page)
        lookup = self._lookup()
        shift = self.typist.shift and self.typist.page == km.LETTERS
        labels = {k.id: km.label(k, lookup, shift) for row in rows for k in row}
        self._lookup_now = lookup
        for piece in self.pieces:
            window = self.windows.get(piece.output)
            if window is not None:
                window.view.show_suggestions(self.suggestions)
                window.view.show_keys(
                    piece,
                    rows,
                    labels,
                    self.typist.shift,
                    self.typist.caps,
                    self.settings["arrange"] == km.SPLIT,
                )

    def _lookup(self):
        """What the seat's layout in force types at a key (the keymap duo-wc gave GDK)."""
        display = Gdk.Display.get_default()
        group = ((self.shell.wc_state or {}).get("keyboard") or {}).get("active", 0) or 0

        def lookup(code: int, shifted: bool) -> str:
            try:
                ok, keys, keyvals = display.map_keycode(code + 8)
            except (TypeError, AttributeError):
                ok = False
            if ok:
                level = 1 if shifted else 0
                for key, keyval in zip(keys, keyvals):
                    if key.group == group and key.level == level:
                        ch = Gdk.keyval_to_unicode(keyval)
                        if ch:
                            return chr(ch)
            return us_lookup(code, shifted)

        return lookup

    # -- the stacked panels' windows --------------------------------------------------------

    def _move_up(self, panels: list, lower: str) -> None:
        upper = next((p.name for p in panels if p.name != lower), None)
        if upper is None:
            return
        state = self.shell.wc_state or {}
        windows = state.get("windows") or []
        typing = state.get("text_window")
        moved = {m[0] for m in self.moved}
        for window_id, target, back in km.stacked_moves(windows, lower, upper, typing):
            if window_id in moved:
                continue
            self.shell.link.request("move_window", window=window_id, target=target)
            self.moved.append((window_id, back))

    def _move_back(self) -> None:
        moved, self.moved = self.moved, []
        for window_id, back in moved:
            self.shell.link.request("move_window", window=window_id, target=back)

    # -- the keys and the bar ----------------------------------------------------------------

    def _key(self, key, pressed: bool) -> None:
        if pressed:
            self._feel()
            self._track(key)
        before = (self.typist.page, self.typist.shift, self.typist.caps)
        now = GLib.get_monotonic_time() / 1e6
        events = self.typist.press(key, now) if pressed else self.typist.release(key, now)
        self._type(events)
        if (self.typist.page, self.typist.shift, self.typist.caps) != before:
            self._show_keys()

    def _track(self, key) -> None:
        """The word being typed (for the suggestions), from the key going down."""
        lookup = getattr(self, "_lookup_now", None) or self._lookup()
        if key.kind == "char":
            shift = key.shifted or (self.typist.shift and self.typist.page == km.LETTERS)
            self.tracker.typed(lookup(key.code, shift))
        elif key.kind in ("space", "enter"):
            self.tracker.typed(" ")
        elif key.kind == "backspace":
            self.tracker.backspace()
        else:
            return
        self._suggest()

    def _suggest(self) -> None:
        self.suggestions = self.words.suggest(self.tracker.previous, self.tracker.current)
        for window in self.windows.values():
            window.view.show_suggestions(self.suggestions)

    def _pick(self, word: str) -> None:
        """A suggestion tapped: it takes the place of the word being typed, a space after it."""
        self._feel()
        lookup = getattr(self, "_lookup_now", None) or self._lookup()
        self._type(km.replace_word(self.tracker.current, word, lookup))
        self.tracker.current = ""
        self.tracker.previous = word.lower()
        if self.typist.shift and not self.typist.caps:
            self.typist.shift = False
            self._show_keys()
        self._suggest()

    def _feel(self) -> None:
        """A key's tap felt, as SwiftKey's: feedbackd's button-pressed (the phone's sound
        and vibration mode decide; nothing when vibration is off)."""
        haptics = getattr(self.shell, "haptics", None)
        if haptics is not None:
            haptics.trigger("button-pressed")

    def _reset_size(self) -> None:
        self.settings["share"] = km.DEFAULT_SHARE
        save_settings(self.home, self.settings)
        self.refresh()

    def _hide(self) -> None:
        """Put away for the app typed in: duo-wc keeps it away until a tap in its text field
        (or the field anew) brings it back (put_keyboard_away). An older duo-wc: hidden here,
        until the text field goes."""
        if self.shell.link.request("put_keyboard_away") is None:
            self.hidden = True
        self.refresh()

    def _arrange(self) -> None:
        self.settings["arrange"] = km.WHOLE if self.settings["arrange"] == km.SPLIT else km.SPLIT
        save_settings(self.home, self.settings)
        self.refresh()

    def _resize(self, output: str, dy: float, done: bool) -> None:
        piece = next((p for p in self.pieces if p.output == output), None)
        monitor = self._monitor(output)
        if piece is None or monitor is None or piece.whole_panel:
            return
        if self._drag_base is None:
            self._drag_base = piece.height
        share = km.share_after_drag(self._drag_base, dy, monitor.get_geometry().height)
        self.settings["share"] = share
        if done:
            self._drag_base = None
            save_settings(self.home, self.settings)
        self.refresh()
