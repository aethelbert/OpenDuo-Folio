"""Folio's on-screen keyboard on one panel (or its half of it): drawn here, touched here.

One drawing area: the toolbar and the keys under it (keysmodel), as SwiftKey's on the Surface
Duo: the toolbar's put-away button, and its menu (Resize; Split or Join side by side). Resize
puts the keyboard in its resize mode: the keys dim inside an accent frame, a drag anywhere makes
it taller or lower, Reset and OK under it. Every finger is followed on its own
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
BUTTON_W = 64  # the toolbar's buttons
CHIP_W = 96  # the menu's chips, Reset and OK


class KeyboardView(Gtk.DrawingArea):
    def __init__(self):
        super().__init__(hexpand=True, vexpand=True)
        self.add_css_class("folio-keys")
        self.on_key: Callable[[km.Key, bool], None] = lambda _k, _p: None
        self.on_hide: Callable[[], None] = lambda: None
        self.on_arrange: Callable[[], None] = lambda: None
        self.on_resize: Callable[[float, bool], None] = lambda _dy, _done: None
        self.on_reset: Callable[[], None] = lambda: None
        self.on_suggest: Callable[[str], None] = lambda _word: None
        self.suggestions: list = []
        self.menu_open = False
        self.resizing = False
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

    def show_suggestions(self, words: list) -> None:
        """The words the toolbar suggests (keysmodel.Words), up to three."""
        words = list(words)[:3]
        if words != self.suggestions:
            self.suggestions = words
            self.queue_draw()

    def _lay_out(self, w: int, h: int) -> None:
        if (w, h) != self._size:
            half = self.piece.half if self.piece else "all"
            self.laid = km.lay_out(self.rows, w, h, half)
            self._size = (w, h)

    def bar_buttons(self, w: int) -> dict:
        """The toolbar's buttons (x, y, w, h), keyboard-local: the put-away button and the menu
        button; with the menu open its chips (Resize, Split / Join, close); resizing, none."""
        piece = self.piece
        if piece is None or self.resizing:
            return {}
        h = km.BAR_H - 8
        # The menu where there is something to adjust (stacked, the keyboard is the panel).
        has_menu = piece.half in ("all", "right") and (not piece.whole_panel or piece.can_split)
        if not self.menu_open:
            out = {}
            left, right = 6, w - 6
            if piece.hide:
                out["hide"] = (6, 4, BUTTON_W, h)
                left += BUTTON_W + 8
            if has_menu:
                out["menu"] = (w - BUTTON_W - 6, 4, BUTTON_W, h)
                right -= BUTTON_W + 8
            # The suggestion strip between them (the half with the menu, or the whole keyboard).
            if self.suggestions and (has_menu or piece.half == "all") and right > left:
                slot = (right - left) / len(self.suggestions)
                for i, _word in enumerate(self.suggestions):
                    out["s%d" % i] = (left + i * slot, 4, slot - 6, h)
            return out
        chips = []
        if not piece.whole_panel:
            chips.append("resize")
        if piece.can_split:
            chips.append("arrange")
        out, x = {}, 6
        for name in chips:
            out[name] = (x, 4, CHIP_W, h)
            x += CHIP_W + 8
        out["close"] = (w - BUTTON_W - 6, 4, BUTTON_W, h)
        return out

    def resize_buttons(self, w: int, h: int) -> dict:
        """The resize mode's Reset and OK (x, y, w, h), in the middle of the keyboard."""
        y = h / 2 + 12
        return {
            "reset": (w / 2 - CHIP_W - 8, y, CHIP_W, km.BAR_H),
            "ok": (w / 2 + 8, y, CHIP_W, km.BAR_H),
        }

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
        if self.resizing:
            for name, (bx, by, bw, bh) in self.resize_buttons(w, h).items():
                if bx <= x < bx + bw and by <= y < by + bh:
                    self._touch[sequence] = (name,)
                    return
            self._touch[sequence] = ("drag", y)
            return
        if y < km.BAR_H:
            for name, (bx, by, bw, bh) in self.bar_buttons(w).items():
                if bx <= x < bx + bw and by <= y < by + bh:
                    self._touch[sequence] = (name,)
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
            self.menu_open = False
            self.on_hide()
        elif what[0].startswith("s") and what[0][1:].isdigit():
            i = int(what[0][1:])
            if i < len(self.suggestions):
                self.on_suggest(self.suggestions[i])
        elif what[0] == "menu":
            self.menu_open = True
        elif what[0] == "close":
            self.menu_open = False
        elif what[0] == "resize":
            self.menu_open, self.resizing = False, True
        elif what[0] == "arrange":
            self.menu_open = False
            self.on_arrange()
        elif what[0] == "ok":
            self.resizing = False
        elif what[0] == "reset":
            self.on_reset()
        elif what[0] == "drag":
            self.on_resize((y if y is not None else what[1]) - what[1], True)
        self.queue_draw()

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
        # the toolbar: its buttons, or the menu's chips
        for name, (bx, by, bw, bh) in self.bar_buttons(w).items():
            ctx.set_source_rgb(*SPECIAL)
            _rounded(ctx, bx, by, bw, bh, bh / 2)
            ctx.fill()
            if name.startswith("s") and name[1:].isdigit():
                # a suggestion: plain text on the bar, the first one brighter
                word = self.suggestions[int(name[1:])]
                ctx.set_source_rgb(*BACKGROUND)
                _rounded(ctx, bx, by, bw, bh, bh / 2)
                ctx.fill()
                _text(ctx, word, bx, by, bw, bh, 15, TEXT if name == "s0" else DIM)
                continue
            text = {
                "hide": "⌄",
                "menu": "⋯",
                "close": "✕",
                "resize": "Resize",
                "arrange": "Join" if self.split else "Split",
            }[name]
            _text(
                ctx,
                text,
                bx,
                by,
                bw,
                bh,
                15 if len(text) == 1 else 12,
                TEXT if len(text) > 1 else DIM,
            )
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
        if self.resizing:
            self._draw_resizing(ctx, w, h)

    def _draw_resizing(self, ctx, w: int, h: int) -> None:
        """The resize mode over the keys: dimmed, an accent frame, the handle and its hint at
        the top, Reset and OK."""
        ctx.set_source_rgba(*BACKGROUND, 0.72)
        ctx.paint()
        ctx.set_source_rgb(*ON)
        ctx.set_line_width(2)
        _rounded(ctx, 2, 2, w - 4, h - 4, RADIUS)
        ctx.stroke()
        _rounded(ctx, w / 2 - 40, 10, 80, 6, 3)
        ctx.fill()
        _text(ctx, "Drag to resize", 0, 20, w, 28, 13, TEXT)
        for name, (bx, by, bw, bh) in self.resize_buttons(w, h).items():
            ctx.set_source_rgb(*(PRESSED if name == "ok" else SPECIAL))
            _rounded(ctx, bx, by, bw, bh, bh / 2)
            ctx.fill()
            _text(ctx, "OK" if name == "ok" else "Reset", bx, by, bw, bh, 13, TEXT)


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
