"""Folio's on-screen keyboard on one screen (or its half of it): drawn here, touched here.

One drawing area: the toolbar and the keys under it (keysmodel), after SwiftKey and Gboard on
foldables. The toolbar has the put-away button, the suggestion strip and the menu button; the
menu offers the modes (Full, Split, Float: keysplace), Resize, Move and the number row. Split
on a wide screen is one keyboard, the Fold's halves against its two ends (keysmodel.split_rows),
its background between them. Docked at the bottom, a strip under the keys shows the handle (the
swipe-up cue) as the shell's own does. Resize shows the keyboard's frame with a handle on each side: the top edge sets the
height, the bottom edge lifts it, the left and right edges pull it in, the halves' inner edges
set their width; a floating keyboard has a handle at its corner. Move: a drag anywhere on the
keyboard moves it. A floating keyboard moves by its grab bar, under its keys, and by its
toolbar where it has no button, at any time. A handle's
drag is measured on the screen (the surface's place, `surface.x/y`, added), so the keyboard
following the finger does not change what the finger did.

Every finger is followed on its own (EventControllerLegacy: touches by sequence), so fast typing
with overlapping touches types every key. What a key does is the shell's (on_key); the window
never takes the keyboard focus, so the app's text field keeps it.
"""

from collections.abc import Callable

import gi

gi.require_version("PangoCairo", "1.0")
from gi.repository import Gdk, Gtk, Pango, PangoCairo  # noqa: E402

from . import keysmodel as km  # noqa: E402
from . import keysplace as kp  # noqa: E402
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
BUTTON_W = 56  # the toolbar's buttons
CHIP_W = 96  # Reset and OK
HANDLE = 44  # a resize handle's reach (px)
NARROW = 320  # a part narrower than this opens its menu as a list over the keys
HANDLE_PILL = (tokens.px(112), tokens.px(5))  # the shell's handle (app.HandleWindow)
MODE_NAMES = {kp.FULL: "Full", kp.SPLIT: "Split", kp.FLOAT: "Float"}


class KeyboardView(Gtk.DrawingArea):
    def __init__(self):
        super().__init__(hexpand=True, vexpand=True)
        self.add_css_class("folio-keys")
        self.on_key: Callable[[km.Key, bool], None] = lambda _k, _p: None
        self.on_hide: Callable[[], None] = lambda: None
        self.on_mode: Callable[[str], None] = lambda _m: None
        self.on_handle: Callable[[str, float, float, bool], None] = lambda _n, _x, _y, _d: None
        self.on_reset: Callable[[], None] = lambda: None
        self.on_suggest: Callable[[str], None] = lambda _word: None
        self.on_numbers: Callable[[], None] = lambda: None
        self.numbers = False  # the number row is on (its menu chip shows so)
        # Resizing or moving, the part asks for the canvas: its window over the whole screen,
        # see-through, the part drawn at its place in it (the finger's place is then the
        # screen's, steady while the part moves). `canvas_size`: the screen's, while asked.
        self.on_canvas: Callable[[bool], None] = lambda _on: None
        self.canvas_size: tuple | None = None
        self.suggestions: list = []
        self.menu_open = False
        self.resizing = False
        self.moving = False
        self.split: tuple | None = None  # (left rows, right rows): keysmodel.split_rows
        self.surface: kp.Surface | None = None
        self.mode = kp.FULL
        self.offered: list = [kp.FULL, kp.FLOAT]
        self.rows: list = km.rows(km.LETTERS)
        self.labels: dict = {}
        self.shift = self.caps = False
        self.laid: list = []
        self._size = (0, 0)
        self._touch: dict = {}  # sequence -> ("key", Laid) | (button,) | ("handle", name, gx, gy)
        self.set_draw_func(self._draw)
        legacy = Gtk.EventControllerLegacy()
        legacy.connect("event", self._event)
        self.add_controller(legacy)

    # -- what it shows ----------------------------------------------------------------------

    def show_keys(self, surface, rows, labels, shift, caps, mode, offered, split=None) -> None:
        """`rows`: the page's keys (keysmodel.rows); `split`: the same page split (split_rows),
        for a split keyboard or half."""
        self.surface, self.rows, self.labels = surface, rows, labels
        self.split = split
        self.shift, self.caps = shift, caps
        self.mode, self.offered = mode, list(offered)
        self._size = (0, 0)  # laid out again on the next draw
        self.queue_draw()

    def show_suggestions(self, words: list) -> None:
        """The words the toolbar suggests (keysmodel.Words), up to three."""
        words = list(words)[:3]
        if words != self.suggestions:
            self.suggestions = words
            self.queue_draw()

    @property
    def floating(self) -> bool:
        return bool(self.surface and self.surface.floating)

    def _lay_out(self, w: int, h: int) -> None:
        if (w, h) != self._size:
            half = self.surface.half if self.surface else "all"
            keys_h = (
                h - (kp.GRAB_H if self.floating else 0) - (self.surface.nav if self.surface else 0)
            )
            if half == "all":
                self.laid = km.lay_out(self.rows, w, keys_h)
            else:
                left, right = self.split or km.split_rows(km.LETTERS)
                if half == "split":
                    self.laid = km.lay_out_split(left, right, w, keys_h, self.surface.split_w)
                else:
                    # a half on each screen: its side of the split, the same key size on both
                    mine = {k.id for row in (left if half == "left" else right) for k in row}
                    laid = km.lay_out_split(left, right, w, keys_h, w)
                    self.laid = [k for k in laid if k.key.id in mine]
            self._size = (w, h)

    def bar_buttons(self, w: int) -> dict:
        """The toolbar's buttons (x, y, w, h), keyboard-local: the put-away button, the menu
        button and the suggestions between them; with the menu open its chips (the modes,
        Resize, close); resizing, none."""
        s = self.surface
        if s is None or self.resizing or self.moving:
            return {}
        h = km.BAR_H - 8
        if not self.menu_open:
            out = {}
            left, right = 6, w - 6
            if s.hide:
                out["hide"] = (6, 4, BUTTON_W, h)
                left += BUTTON_W + 8
            if s.menu:
                out["menu"] = (w - BUTTON_W - 6, 4, BUTTON_W, h)
                right -= BUTTON_W + 8
            if self.suggestions and (s.menu or s.half == "all") and right > left:
                slot = (right - left) / len(self.suggestions)
                for i, _word in enumerate(self.suggestions):
                    out["s%d" % i] = (left + i * slot, 4, slot - 6, h)
            return out
        chips = ["mode-" + m for m in self.offered] + ["resize", "move", "numbers"]
        out = {"close": (w - BUTTON_W - 6, 4, BUTTON_W, h)}
        if w < NARROW:
            # A narrow keyboard: the chips in two columns, over the keys.
            cw = (w - 24 - 8) / 2
            for i, name in enumerate(chips):
                out[name] = (12 + (i % 2) * (cw + 8), km.BAR_H + 6 + (i // 2) * (h + 8), cw, h)
            return out
        room = w - BUTTON_W - 18
        chip_w = min(84.0, (room - 6 * (len(chips) - 1)) / len(chips))
        x = 6.0
        for name in chips:
            out[name] = (x, 4, chip_w, h)
            x += chip_w + 6
        return out

    def handles(self, w: int, h: int) -> dict:
        """The resize mode's handles (x, y, w, h), keyboard-local, by name (keysplace.drag)."""
        s = self.surface
        if s is None or not self.resizing:
            return {}
        if s.floating:
            return {"corner": (w - HANDLE, h - HANDLE - kp.GRAB_H, HANDLE, HANDLE)}
        out = {
            "top": (w / 2 - 60, 0, 120, HANDLE / 2 + 6),
            "bottom": (w / 2 - 60, h - HANDLE / 2 - 6, 120, HANDLE / 2 + 6),
        }
        mid = h / 2 - HANDLE
        side = HANDLE / 2 + 6
        if s.half == "split":
            out["left"] = (0, mid, side, HANDLE * 2)
            out["inner-left"] = (s.split_w, mid, side, HANDLE * 2)
            out["inner-right"] = (w - s.split_w - side, mid, side, HANDLE * 2)
            out["right"] = (w - side, mid, side, HANDLE * 2)
        elif s.half == "left":
            out["left"] = (0, mid, HANDLE / 2 + 6, HANDLE * 2)
            out["inner-left"] = (w - HANDLE / 2 - 6, mid, HANDLE / 2 + 6, HANDLE * 2)
        elif s.half == "right":
            out["inner-right"] = (0, mid, HANDLE / 2 + 6, HANDLE * 2)
            out["right"] = (w - HANDLE / 2 - 6, mid, HANDLE / 2 + 6, HANDLE * 2)
        else:
            out["left"] = (0, mid, HANDLE / 2 + 6, HANDLE * 2)
            out["right"] = (w - HANDLE / 2 - 6, mid, HANDLE / 2 + 6, HANDLE * 2)
        return out

    def resize_buttons(self, w: int, h: int) -> dict:
        """The resize mode's Reset and OK (x, y, w, h), in the middle of the keyboard; moving,
        OK (Done) alone."""
        y = h / 2 - km.BAR_H / 2
        bw = min(CHIP_W, (w - 3 * 8) / 2)
        if self.moving:
            return {"ok": (w / 2 - bw / 2, y, bw, km.BAR_H)}
        return {"reset": (w / 2 - bw - 4, y, bw, km.BAR_H), "ok": (w / 2 + 4, y, bw, km.BAR_H)}

    def grab_bar(self, w: int, h: int):
        """A floating keyboard's grab bar under its keys (moves it); None docked."""
        return (0, h - kp.GRAB_H, w, kp.GRAB_H) if self.floating else None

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
            self.touch_end(sequence, x if ok else None, y if ok else None)
        elif kind == Gdk.EventType.TOUCH_CANCEL:
            self.touch_cancel()
        else:
            return False
        return True

    def on_canvas_now(self) -> bool:
        """Whether the window is the canvas now (it has the screen's size)."""
        return self.canvas_size is not None and (self.get_width(), self.get_height()) == tuple(
            self.canvas_size
        )

    def _offset(self) -> tuple:
        s = self.surface
        return (s.x, s.y) if s is not None and self.on_canvas_now() else (0, 0)

    def _part_size(self) -> tuple:
        s = self.surface
        if s is not None and self.on_canvas_now():
            return s.w, s.h
        return self.get_width(), self.get_height()

    def _on_screen(self, x: float, y: float) -> tuple:
        if self.on_canvas_now():
            return (x, y)  # the canvas is the screen
        s = self.surface
        return (x + (s.x if s else 0), y + (s.y if s else 0))

    def touch_begin(self, sequence, sx: float, sy: float) -> None:
        w, h = self._part_size()
        self._lay_out(w, h)
        ox, oy = self._offset()
        x, y = sx - ox, sy - oy  # the part's own coordinates
        raw = (sx, sy)

        def inside(r):
            return r[0] <= x < r[0] + r[2] and r[1] <= y < r[1] + r[3]

        grab = self.grab_bar(w, h)
        if self.moving:
            if inside(self.resize_buttons(w, h)["ok"]):
                self._touch[sequence] = ("ok",)
            else:
                self._touch[sequence] = ("handle", "move", *self._on_screen(*raw))
            return
        if self.resizing:
            for name, r in self.resize_buttons(w, h).items():
                if inside(r):
                    self._touch[sequence] = (name,)
                    return
            for name, r in self.handles(w, h).items():
                if inside(r):
                    self._touch[sequence] = ("handle", name, *self._on_screen(*raw))
                    return
            if grab and inside(grab):
                self._touch[sequence] = ("handle", "move", *self._on_screen(*raw))
            return
        if grab and inside(grab):
            self._touch[sequence] = ("handle", "move", *self._on_screen(*raw))
            self.on_canvas(True)  # moved on the canvas
            return
        if y < km.BAR_H or self.menu_open:
            for name, r in self.bar_buttons(w).items():
                if inside(r):
                    self._touch[sequence] = (name,)
                    return
            if self.menu_open:
                # beside the menu's chips: the menu closes, nothing is typed
                self._touch[sequence] = ("close",)
            elif self.floating:
                # a floating keyboard's toolbar, where it has no button: moves it
                self._touch[sequence] = ("handle", "move", *self._on_screen(*raw))
                self.on_canvas(True)
            return
        hit = km.key_at(self.laid, x, y)
        if hit is not None:
            self._touch[sequence] = ("key", hit)
            self.on_key(hit.key, True)
            self.queue_draw()

    def touch_move(self, sequence, x: float, y: float) -> None:
        what = self._touch.get(sequence)
        if what and what[0] == "handle":
            gx, gy = self._on_screen(x, y)
            self.on_handle(what[1], gx - what[2], gy - what[3], False)

    def touch_end(self, sequence, x: float | None = None, y: float | None = None) -> None:
        what = self._touch.pop(sequence, None)
        if not what:
            return
        name = what[0]
        if name == "key":
            self.on_key(what[1].key, False)
        elif name == "handle":
            gx, gy = (
                self._on_screen(x, y) if x is not None and y is not None else (what[2], what[3])
            )
            self.on_handle(what[1], gx - what[2], gy - what[3], True)
            if what[1] == "move" and not (self.resizing or self.moving):
                self.on_canvas(False)
        elif name == "hide":
            self.menu_open = False
            self.on_hide()
        elif name.startswith("s") and name[1:].isdigit():
            i = int(name[1:])
            if i < len(self.suggestions):
                self.on_suggest(self.suggestions[i])
        elif name == "menu":
            self.menu_open = True
        elif name == "close":
            self.menu_open = False
        elif name.startswith("mode-"):
            self.menu_open = False
            self.on_mode(name[5:])
        elif name == "resize":
            self.menu_open, self.resizing = False, True
            self.on_canvas(True)
        elif name == "numbers":
            self.menu_open = False
            self.on_numbers()
        elif name == "move":
            self.menu_open, self.moving = False, True
            self.on_canvas(True)
        elif name == "ok":
            self.resizing = self.moving = False
            self.on_canvas(False)
        elif name == "reset":
            self.on_reset()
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
        if self.on_canvas_now():
            import cairo

            # the canvas: see-through but for the part, drawn at its place
            ctx.save()
            ctx.set_operator(cairo.OPERATOR_CLEAR)
            ctx.paint()
            ctx.restore()
            ox, oy = self._offset()
            pw, ph = self._part_size()
            ctx.translate(ox, oy)
            ctx.rectangle(0, 0, pw, ph)
            ctx.clip()
            self._draw_part(ctx, pw, ph)
            return
        self._draw_part(ctx, w, h)

    def _draw_part(self, ctx, w: int, h: int) -> None:
        self._lay_out(w, h)
        ctx.set_source_rgb(*BACKGROUND)
        if self.floating:
            _rounded(ctx, 0, 0, w, h, 14)
            ctx.fill()
        else:
            ctx.paint()
        self._draw_bar(ctx, w, h, over_keys=False)
        pressed = set(self.pressed())
        self._draw_keys(ctx, pressed)
        if self.menu_open and w < NARROW:
            ctx.set_source_rgba(*BACKGROUND, 0.85)
            ctx.rectangle(0, km.BAR_H, w, h - km.BAR_H)
            ctx.fill()
            self._draw_bar(ctx, w, h, over_keys=True)
        nav = self.surface.nav if self.surface else 0
        if nav:
            # the handle, where the shell's own is (app.HandleWindow: centred in its strip)
            ctx.set_source_rgba(*DIM, 0.75)
            _rounded(
                ctx, w / 2 - HANDLE_PILL[0] / 2, h - nav / 2 - HANDLE_PILL[1] / 2, *HANDLE_PILL, 3
            )
            ctx.fill()
        grab = self.grab_bar(w, h)
        if grab:
            ctx.set_source_rgb(*DIM)
            _rounded(ctx, w / 2 - 30, grab[1] + grab[3] / 2 - 2.5, 60, 5, 2.5)
            ctx.fill()
        if self.resizing:
            self._draw_resizing(ctx, w, h)
        elif self.moving:
            self._draw_moving(ctx, w, h)

    def _draw_bar(self, ctx, w: int, h: int, over_keys: bool) -> None:
        for name, (bx, by, bw, bh) in self.bar_buttons(w).items():
            if (by >= km.BAR_H) != over_keys:
                continue
            if name.startswith("s") and name[1:].isdigit():
                # a suggestion: plain text on the bar, the first one brighter
                word = self.suggestions[int(name[1:])]
                _text(ctx, word, bx, by, bw, bh, 15, TEXT if name == "s0" else DIM)
                continue
            current = name == "mode-" + self.mode or (name == "numbers" and self.numbers)
            ctx.set_source_rgb(*(PRESSED if current else SPECIAL))
            _rounded(ctx, bx, by, bw, bh, bh / 2)
            ctx.fill()
            text = {
                "hide": "⌄",
                "menu": "⋯",
                "close": "✕",
                "resize": "Resize",
                "move": "Move",
                "numbers": "123",
            }.get(name)
            if text is None:
                text = MODE_NAMES.get(name[5:], name)
            size = 15 if len(text) == 1 else 12
            _text(ctx, text, bx, by, bw, bh, size, TEXT if len(text) > 1 or current else DIM)

    def _draw_keys(self, ctx, pressed: set) -> None:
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

    def _draw_resizing(self, ctx, w: int, h: int) -> None:
        """The resize mode over the keys: dimmed, an accent frame, its handles, Reset and OK."""
        ctx.set_source_rgba(*BACKGROUND, 0.72)
        ctx.paint()
        ctx.set_source_rgb(*ON)
        ctx.set_line_width(2)
        _rounded(ctx, 2, 2, w - 4, h - 4, RADIUS)
        ctx.stroke()
        for name, (hx, _hy, hw, _hh) in self.handles(w, h).items():
            ctx.set_source_rgb(*ON)
            if name in ("top", "bottom"):
                y = 6 if name == "top" else h - 12
                _rounded(ctx, w / 2 - 40, y, 80, 6, 3)
            elif name == "corner":
                _rounded(ctx, w - 26, h - kp.GRAB_H - 26, 18, 18, 4)
            elif name.startswith("inner"):
                _rounded(ctx, hx + hw / 2 - 3, h / 2 - 30, 6, 60, 3)
            else:
                x = 6 if hx < w / 2 else w - 12
                _rounded(ctx, x, h / 2 - 30, 6, 60, 3)
            ctx.fill()
        hint = "Drag the corner to resize" if self.floating else "Drag the edges"
        _text(ctx, hint, 0, h / 2 - km.BAR_H - 34, w, 28, 13, TEXT)
        for name, (bx, by, bw, bh) in self.resize_buttons(w, h).items():
            ctx.set_source_rgb(*(PRESSED if name == "ok" else SPECIAL))
            _rounded(ctx, bx, by, bw, bh, bh / 2)
            ctx.fill()
            _text(ctx, "OK" if name == "ok" else "Reset", bx, by, bw, bh, 13, TEXT)

    def _draw_moving(self, ctx, w: int, h: int) -> None:
        """The move mode over the keys: dimmed, an accent frame, the hint, Done."""
        ctx.set_source_rgba(*BACKGROUND, 0.72)
        ctx.paint()
        ctx.set_source_rgb(*ON)
        ctx.set_line_width(2)
        _rounded(ctx, 2, 2, w - 4, h - 4, RADIUS)
        ctx.stroke()
        _text(ctx, "✥  Drag to move the keyboard", 0, h / 2 - km.BAR_H - 34, w, 28, 13, TEXT)
        bx, by, bw, bh = self.resize_buttons(w, h)["ok"]
        ctx.set_source_rgb(*PRESSED)
        _rounded(ctx, bx, by, bw, bh, bh / 2)
        ctx.fill()
        _text(ctx, "Done", bx, by, bw, bh, 13, TEXT)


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
