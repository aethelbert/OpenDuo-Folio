"""Folio's on-screen keyboard on one panel (or its half of it): drawn here, touched here.

One drawing area: the bar (the put-away button, the split / join button, the handle to drag it
taller or lower) and the keys under it (keysmodel). Every finger is followed on its own
(EventControllerLegacy: touches by sequence), so fast typing with overlapping touches types
every key. What a key does is the shell's (on_key); the window it is in never takes the
keyboard focus, so the app's text field keeps it.
"""

from collections.abc import Callable

import gi

gi.require_version("PangoCairo", "1.0")
from gi.repository import Gdk, Gtk, Pango, PangoCairo  # noqa: E402

from . import keysmodel as km  # noqa: E402
from . import tokens  # noqa: E402


def _rgb(hex_colour: str) -> tuple:
    h = hex_colour.lstrip("#")
    return tuple(int(h[i : i + 2], 16) / 255 for i in (0, 2, 4))


BACKGROUND = _rgb(tokens.OFF)
KEY = _rgb(tokens.RAISED)
SPECIAL = _rgb(tokens.SLAB)
PRESSED = _rgb(tokens.TIDE)
ON = _rgb(tokens.TIDE_LIGHT)
TEXT = _rgb(tokens.TEXT)
DIM = _rgb(tokens.MIST)

GAP = 4  # between key caps (logical px)
RADIUS = 7
BUTTON_W = 64  # the bar's buttons


class KeyboardView(Gtk.DrawingArea):
    def __init__(self):
        super().__init__(hexpand=True, vexpand=True)
        self.add_css_class("folio-keys")
        self.on_key: Callable[[km.Key, bool], None] = lambda _k, _p: None
        self.on_hide: Callable[[], None] = lambda: None
        self.on_arrange: Callable[[], None] = lambda: None
        self.on_resize: Callable[[float, bool], None] = lambda _dy, _done: None
        self.piece: km.Piece | None = None
        self.rows: list = km.rows(km.LETTERS)
        self.labels: dict = {}
        self.shift = self.caps = False
        self.split = False
        self.laid: list = []
        self._size = (0, 0)
        self._touch: dict = {}  # sequence -> ("key", Laid) | ("hide",) | ("arrange",) | ("drag", y0)
        self.set_draw_func(self._draw)
        legacy = Gtk.EventControllerLegacy()
        legacy.connect("event", self._event)
        self.add_controller(legacy)

    # -- what it shows ----------------------------------------------------------------------

    def show_keys(self, piece, rows, labels, shift, caps, split) -> None:
        self.piece, self.rows, self.labels = piece, rows, labels
        self.shift, self.caps, self.split = shift, caps, split
        self._size = (0, 0)  # laid out again on the next draw
        self.queue_draw()

    def _lay_out(self, w: int, h: int) -> None:
        if (w, h) != self._size:
            half = self.piece.half if self.piece else "all"
            self.laid = km.lay_out(self.rows, w, h, half)
            self._size = (w, h)

    def bar_buttons(self, w: int) -> dict:
        """The bar's buttons (x, y, w, h), keyboard-local."""
        out = {}
        if self.piece is not None and self.piece.hide:
            out["hide"] = (6, 4, BUTTON_W, km.BAR_H - 8)
        if self.piece is not None and self.piece.arrange:
            out["arrange"] = (w - BUTTON_W - 6, 4, BUTTON_W, km.BAR_H - 8)
        return out

    # -- touches ----------------------------------------------------------------------------

    def _event(self, controller, event) -> bool:
        # PyGObject hands the "event" signal no event (GdkEvent is not a boxed type it can
        # pass): the controller has it.
        event = event or controller.get_current_event()
        if event is None:
            return False
        kind = event.get_event_type()
        ok, x, y = event.get_position()
        sequence = event.get_event_sequence()
        if kind in (Gdk.EventType.TOUCH_BEGIN, Gdk.EventType.BUTTON_PRESS) and ok:
            self.touch_begin(sequence, x, y)
        elif kind in (Gdk.EventType.TOUCH_UPDATE, Gdk.EventType.MOTION_NOTIFY) and ok:
            self.touch_move(sequence, x, y)
        elif kind in (Gdk.EventType.TOUCH_END, Gdk.EventType.BUTTON_RELEASE):
            self.touch_end(sequence, y if ok else None)
        elif kind == Gdk.EventType.TOUCH_CANCEL:
            self.touch_cancel()
        else:
            return False
        return True

    def touch_begin(self, sequence, x: float, y: float) -> None:
        w, h = self.get_width(), self.get_height()
        self._lay_out(w, h)
        if y < km.BAR_H:
            for name, (bx, by, bw, bh) in self.bar_buttons(w).items():
                if bx <= x < bx + bw and by <= y < by + bh:
                    self._touch[sequence] = (name,)
                    return
            self._touch[sequence] = ("drag", y)
            return
        hit = km.key_at(self.laid, x, y)
        if hit is not None:
            self._touch[sequence] = ("key", hit)
            self.on_key(hit.key, True)
            self.queue_draw()

    def touch_move(self, sequence, _x: float, y: float) -> None:
        what = self._touch.get(sequence)
        if what and what[0] == "drag":
            self.on_resize(y - what[1], False)

    def touch_end(self, sequence, y: float | None) -> None:
        what = self._touch.pop(sequence, None)
        if not what:
            return
        if what[0] == "key":
            self.on_key(what[1].key, False)
            self.queue_draw()
        elif what[0] == "hide":
            self.on_hide()
        elif what[0] == "arrange":
            self.on_arrange()
        elif what[0] == "drag":
            self.on_resize((y if y is not None else what[1]) - what[1], True)

    def touch_cancel(self) -> None:
        for what in self._touch.values():
            if what[0] == "key":
                self.on_key(what[1].key, False)
        self._touch.clear()
        self.queue_draw()

    def pressed(self) -> list:
        return [what[1].key.id for what in self._touch.values() if what[0] == "key"]

    # -- drawing ----------------------------------------------------------------------------

    def _draw(self, _area, ctx, w: int, h: int) -> None:
        self._lay_out(w, h)
        ctx.set_source_rgb(*BACKGROUND)
        ctx.paint()
        # the bar: its handle in the middle, its buttons at the ends
        ctx.set_source_rgb(*DIM)
        _rounded(ctx, w / 2 - 28, km.BAR_H / 2 - 2.5, 56, 5, 2.5)
        ctx.fill()
        for name, (bx, by, bw, bh) in self.bar_buttons(w).items():
            ctx.set_source_rgb(*SPECIAL)
            _rounded(ctx, bx, by, bw, bh, bh / 2)
            ctx.fill()
            text = "⌄" if name == "hide" else ("Join" if self.split else "Split")
            _text(ctx, text, bx, by, bw, bh, 15 if name == "hide" else 12, DIM)
        pressed = set(self.pressed())
        for laid in self.laid:
            key = laid.key
            x, y, kw, kh = laid.x + GAP / 2, laid.y + GAP / 2, laid.w - GAP, laid.h - GAP
            if key.id in pressed:
                ctx.set_source_rgb(*PRESSED)
            elif key.kind == "shift" and (self.shift or self.caps):
                ctx.set_source_rgb(*(PRESSED if self.caps else SPECIAL))
            else:
                ctx.set_source_rgb(*(KEY if key.kind in ("char", "space") else SPECIAL))
            _rounded(ctx, x, y, kw, kh, RADIUS)
            ctx.fill()
            if key.kind == "shift" and self.shift and not self.caps:
                ctx.set_source_rgb(*ON)
                ctx.set_line_width(1.5)
                _rounded(ctx, x + 0.75, y + 0.75, kw - 1.5, kh - 1.5, RADIUS)
                ctx.stroke()
            label = self.labels.get(key.id, "")
            if label:
                size = 20 if key.kind == "char" and len(label) == 1 else 15
                _text(ctx, label, x, y, kw, kh, size, TEXT)


def _rounded(ctx, x, y, w, h, r) -> None:
    r = max(0.0, min(r, w / 2, h / 2))
    ctx.new_sub_path()
    ctx.arc(x + w - r, y + r, r, -1.5708, 0)
    ctx.arc(x + w - r, y + h - r, r, 0, 1.5708)
    ctx.arc(x + r, y + h - r, r, 1.5708, 3.1416)
    ctx.arc(x + r, y + r, r, 3.1416, 4.7124)
    ctx.close_path()


def _text(ctx, text, x, y, w, h, size, colour) -> None:
    layout = PangoCairo.create_layout(ctx)
    layout.set_font_description(Pango.FontDescription.from_string("Manrope %d" % size))
    layout.set_text(text, -1)
    tw, th = layout.get_pixel_size()
    ctx.set_source_rgb(*colour)
    ctx.move_to(x + (w - tw) / 2, y + (h - th) / 2)
    PangoCairo.show_layout(ctx, layout)
