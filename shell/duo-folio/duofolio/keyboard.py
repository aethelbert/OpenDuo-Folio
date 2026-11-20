"""Folio's on-screen keyboard, put together: when it shows, where, and what its keys type.

- duo-wc says when a text field wants a keyboard (its state's `text_input`: the panel of the
  window typed in, `text_window`: that window) and types the keys into the seat (`type_key`);
  Folio claims the keyboard (`claim_keyboard`, renewed) so the stock one stays hidden.
- Where and how (keysplace): Full, Split (the Fold's split layout) or Float, adjusted by its resize
  handles and moved (Move; a floating one by its grab bar or toolbar too), kept for each
  way the phone is held (~/.config/duo-folio/keyboard.json). A layer surface per part (the
  keyboard, or each half; KeyboardView), on the overlay layer, never focused, placed by its
  anchors and margins; the room it takes at a screen's bottom is reserved by a thin strip of
  its own (an exclusive zone), so the app shrinks above it. Stacked, nothing is reserved: the
  window typed in goes up meanwhile, and back after.
- The put-away button hides it until the text field is tapped again (put_keyboard_away).
"""

import os
import pathlib

import cairo
from gi.repository import Gdk, GLib, Gtk
from gi.repository import Gtk4LayerShell as LayerShell

from . import keysmodel as km
from . import keysplace as kp
from .keysmodel import us_lookup
from .keysview import KeyboardView

NAMESPACE = "duo-folio-keys"
ROOM_NAMESPACE = "duo-folio-keys-room"
HANDLE_ROOM = 30  # on the canvas, a part takes touches this far around it (its handles)
CLAIM_EVERY_S = 20
CLAIM_TTL_MS = 60000
EDGES = (LayerShell.Edge.TOP, LayerShell.Edge.BOTTOM, LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT)


def _layer_window(app, monitor, namespace) -> Gtk.Window:
    window = Gtk.Window(application=app)
    window.set_decorated(False)
    LayerShell.init_for_window(window)
    LayerShell.set_namespace(window, namespace)
    LayerShell.set_layer(window, LayerShell.Layer.OVERLAY)
    LayerShell.set_monitor(window, monitor)
    LayerShell.set_keyboard_mode(window, LayerShell.KeyboardMode.NONE)
    return window


class KeyboardWindow:
    """One part of the keyboard (the keyboard, or a half) on one screen."""

    def __init__(self, app, monitor):
        self.window = _layer_window(app, monitor, NAMESPACE)
        # Over everything at the screen's edges, the reserved room included (the strip's).
        LayerShell.set_exclusive_zone(self.window, -1)
        self.window.add_css_class("folio-keys-window")
        self.view = KeyboardView()
        self.window.set_child(self.view)
        self.placed = None

    def place(self, s: kp.Surface, panel: km.Panel, canvas: bool = False) -> None:
        """At the surface's place: docked anchored to the bottom (a half to its own corner),
        floating to the top left corner, by margins. On the canvas (resizing, moving) the
        window is the whole screen, see-through, touched only at the part and its handles."""
        key = (s.x, s.y, s.w, s.h, s.half, s.floating, canvas)
        if key == self.placed:
            return
        self.placed = key
        w = self.window
        if canvas:
            for edge in EDGES:
                LayerShell.set_anchor(w, edge, True)
                LayerShell.set_margin(w, edge, 0)
            self.view.canvas_size = (panel.w, panel.h)
            self.view.set_size_request(-1, -1)
            w.set_default_size(panel.w, panel.h)
            self._input(
                cairo.RectangleInt(
                    s.x - HANDLE_ROOM,
                    s.y - HANDLE_ROOM,
                    s.w + 2 * HANDLE_ROOM,
                    s.h + 2 * HANDLE_ROOM,
                )
            )
            self.view.queue_draw()
            return
        self.view.canvas_size = None
        self._input(None)
        if s.floating:
            anchors = {LayerShell.Edge.TOP: s.y, LayerShell.Edge.LEFT: s.x}
        elif s.half == "left":
            anchors = {LayerShell.Edge.BOTTOM: panel.h - s.y - s.h, LayerShell.Edge.LEFT: s.x}
        elif s.half == "right":
            anchors = {
                LayerShell.Edge.BOTTOM: panel.h - s.y - s.h,
                LayerShell.Edge.RIGHT: panel.w - s.x - s.w,
            }
        else:
            anchors = {
                LayerShell.Edge.BOTTOM: panel.h - s.y - s.h,
                LayerShell.Edge.LEFT: s.x,
                LayerShell.Edge.RIGHT: panel.w - s.x - s.w,
            }
        for edge in EDGES:
            LayerShell.set_anchor(w, edge, edge in anchors)
            LayerShell.set_margin(w, edge, int(anchors.get(edge, 0)))
        stretched = s.half in ("all", "split") and not s.floating
        w.set_default_size(-1 if stretched else s.w, s.h)
        self.view.set_size_request(-1 if stretched else s.w, s.h)

    def _input(self, rect) -> None:
        """Where the window takes touches: `rect` only, or everywhere (None)."""
        self._input_rect = rect
        surface = self.window.get_surface()
        if surface is not None:
            # everywhere: a rectangle bigger than any screen (GTK takes no None here)
            whole = cairo.RectangleInt(0, 0, 1 << 15, 1 << 15)
            surface.set_input_region(cairo.Region(rect if rect is not None else whole))

    def present(self) -> None:
        self.window.present()
        self._input(getattr(self, "_input_rect", None))

    def destroy(self) -> None:
        self.window.destroy()


class RoomWindow:
    """The keyboard's room at a screen's bottom: a strip that takes nothing but its exclusive
    zone (no input, nothing drawn), so the app's window shrinks above the keyboard."""

    def __init__(self, app, monitor):
        self.window = _layer_window(app, monitor, ROOM_NAMESPACE)
        for edge in (LayerShell.Edge.BOTTOM, LayerShell.Edge.LEFT, LayerShell.Edge.RIGHT):
            LayerShell.set_anchor(self.window, edge, True)
        self.window.add_css_class("folio-keys-room")
        self.window.set_default_size(-1, 1)
        self.window.connect("map", lambda *_a: self._no_input())
        self.room = None

    def _no_input(self) -> None:
        surface = self.window.get_surface()
        if surface is not None:
            surface.set_input_region(cairo.Region())

    def set_room(self, px: int) -> None:
        if px != self.room:
            self.room = px
            LayerShell.set_exclusive_zone(self.window, px)

    def present(self) -> None:
        self.window.present()

    def destroy(self) -> None:
        self.window.destroy()


class FolioKeyboard:
    def __init__(self, shell, home: pathlib.Path | None = None):
        self.shell = shell
        self.home = home or pathlib.Path(os.path.expanduser("~"))
        self.settings = kp.load(self.home)
        self.typist = km.Typist()
        self.words = km.Words()
        self.tracker = km.WordTracker()
        self.suggestions: list = []
        self.windows: dict = {}  # (output, half) -> KeyboardWindow
        self.rooms: dict = {}  # output -> RoomWindow
        self.surfaces: list = []
        self.panels: list = []
        self.ctx = kp.TALL
        self.text_input = None
        self.hidden = False
        self.moved: list = []  # (window id, back to) while stacked
        self._drag_base = None
        self.canvas = False  # a part is being resized or moved (KeyboardWindow.place)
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
        self.panels = panels
        self.ctx = kp.context(panels) if panels else self.ctx
        mode = self.settings.mode(self.ctx)
        surfaces, room = kp.surfaces(panels, self.text_input, mode, self.settings.tweak(self.ctx))
        if self.ctx == kp.STACKED:
            room = {}  # the window typed in goes up instead
        keys = {(s.output, s.half) for s in surfaces}
        for key in [k for k in self.windows if k not in keys]:
            self.windows.pop(key).destroy()
        for output in [o for o in self.rooms if o not in room]:
            self.rooms.pop(output).destroy()
        self.surfaces = surfaces
        if not surfaces:
            self._type(self.typist.release_all())
            self._move_back()
            self.canvas = False
            return
        by_name = {p.name: p for p in panels}
        for output, px in room.items():
            monitor = self._monitor(output)
            if monitor is None:
                continue
            strip = self.rooms.get(output) or self.rooms.setdefault(
                output, RoomWindow(self.shell.app, monitor)
            )
            strip.set_room(px)
            strip.present()
        for s in surfaces:
            window = self.windows.get((s.output, s.half))
            if window is None:
                monitor = self._monitor(s.output)
                if monitor is None:
                    continue
                window = self.windows[(s.output, s.half)] = KeyboardWindow(self.shell.app, monitor)
                view = window.view
                view.on_key = self._key
                view.on_hide = self._hide
                view.on_mode = self._mode
                view.on_handle = lambda name, dx, dy, done, o=s.output: self._handle(
                    o, name, dx, dy, done
                )
                view.on_reset = self._reset
                view.on_suggest = self._pick
                view.on_canvas = self._canvas
                view.on_numbers = self._numbers
            window.place(s, by_name[s.output], canvas=self.canvas)
            window.present()
        self._show_keys()
        if self.ctx == kp.STACKED and mode != kp.FLOAT:
            self._move_up(panels, surfaces[0].output)
        else:
            self._move_back()

    def _show_keys(self) -> None:
        numbers = self.settings.numbers
        rows = km.rows(self.typist.page, numbers)
        split = km.split_rows(self.typist.page, numbers)
        lookup = self._lookup()
        shift = self.typist.shift and self.typist.page == km.LETTERS
        every = [k for row in (*rows, *split[0], *split[1]) for k in row]
        labels = {k.id: km.label(k, lookup, shift) for k in every}
        self._lookup_now = lookup
        mode = self.settings.mode(self.ctx)
        for s in self.surfaces:
            window = self.windows.get((s.output, s.half))
            if window is not None:
                window.view.show_suggestions(self.suggestions)
                window.view.numbers = numbers
                window.view.show_keys(
                    s,
                    rows,
                    labels,
                    self.typist.shift,
                    self.typist.caps,
                    mode,
                    kp.modes(self.ctx),
                    split,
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

    def _hide(self) -> None:
        """Put away for the app typed in: duo-wc keeps it away until a tap in its text field
        (or the field anew) brings it back (put_keyboard_away). An older duo-wc: hidden here,
        until the text field goes."""
        if self.shell.link.request("put_keyboard_away") is None:
            self.hidden = True
        self.refresh()

    def _canvas(self, on: bool) -> None:
        """Resizing or moving starts or ends: every part on the canvas meanwhile (and every
        part in the resize mode when one is)."""
        resizing = on and any(w.view.resizing for w in self.windows.values())
        moving = on and any(w.view.moving for w in self.windows.values())
        for window in self.windows.values():
            window.view.resizing, window.view.moving = resizing, moving
            window.view.queue_draw()
        self.canvas = on
        self.refresh()

    def _mode(self, mode: str) -> None:
        """Full, Split or Float, for the way the phone is held now (kept)."""
        self.settings.set_mode(self.ctx, mode)
        kp.save(self.home, self.settings)
        self.refresh()

    def _numbers(self) -> None:
        """The number row on or off (everywhere, kept)."""
        self.settings.numbers = not self.settings.numbers
        kp.save(self.home, self.settings)
        self._show_keys()

    def _reset(self) -> None:
        self.settings.reset(self.ctx)
        kp.save(self.home, self.settings)
        self.refresh()

    def _handle(self, output: str, name: str, dx: float, dy: float, done: bool) -> None:
        """A resize handle (or a floating keyboard's grab bar) dragged by (dx, dy) on the
        screen since it was taken: from the adjustments as they were then (keysplace.drag)."""
        panel = next((p for p in self.panels if p.name == output), None)
        if panel is None:
            return
        if self._drag_base is None:
            self._drag_base = self.settings.tweak(self.ctx)
        mode = self.settings.mode(self.ctx)
        tweak = kp.drag(self._drag_base, mode, name, dx, dy, panel.w, panel.h)
        self.settings.set_tweak(self.ctx, tweak)
        if done:
            self._drag_base = None
            kp.save(self.home, self.settings)
        self.refresh()
