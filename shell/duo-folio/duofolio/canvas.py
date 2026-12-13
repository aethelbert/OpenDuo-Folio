"""The Journal's writing area: a dotted page you draw on.

`InkCanvas` keeps the page (its dots and committed strokes) as one texture, made when the
page changes (a finished stroke is added to it; undo, erase and a new size remake it). A frame
while writing hands GTK that same texture, which stays on the GPU, and draws only the stroke
being written, within its bounds: on the phone the whole page re-rasterised and uploaded at
every pen move made each frame take 15-28 ms (measured), so ink lagged and came in jumps.
The pen's samples GTK merged between two frames come back from the stylus gesture's backlog,
so a fast stroke keeps its shape (without them a curve was a few straight lines).

The gesture handlers are thin: they call the public `stroke_*`, `erase_at` and `lasso_*`
methods, which tests call too. Coordinates in those methods are widget px; the page stores
page units.
"""

import sys
from collections.abc import Callable

import cairo
import gi

gi.require_version("Graphene", "1.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Gdk, GLib, Graphene, Gtk, Pango, PangoCairo  # noqa: E402

from . import (  # noqa: E402
    inkdraw,
    tokens,
)
from .hinge import CARD_H, CARD_W, card_at  # noqa: E402
from .history import History  # noqa: E402
from .pentool import PenTool  # noqa: E402
from .selection import erase_hits, lasso_select  # noqa: E402
from .strokes import (  # noqa: E402
    MAX_STROKES,
    Card,
    Page,
    Point,
    Stroke,
    new_stroke,
    smooth,
    stroke_chunks,
)

ERASER_PX = 14  # the eraser's reach, in widget px
DOT_SPACING = tokens.px(18)


class InkCanvas(Gtk.Widget):
    def __init__(
        self,
        page: Page,
        history: History,
        on_changed: Callable[[], None] | None = None,
        on_selection: Callable[[list[str]], None] | None = None,
    ):
        super().__init__()
        self.add_css_class("folio-canvas")
        self.set_hexpand(True)
        self.set_vexpand(True)
        self.set_overflow(Gtk.Overflow.HIDDEN)
        self.tool = "pen"  # "pen" | "eraser" | "lasso"
        self.kind = "pen"  # strokes.KINDS
        self.width = PenTool.width
        # Told when something begins on the page (the pen came down to write, erase or lasso).
        self.on_begin: Callable[[], None] = lambda: None
        self._eraser_end = False  # the Surface Pen's eraser end is the one down
        self.color = tokens.PEN_INK
        self.finger_writes = False  # only the pen writes unless the setting says so
        self.selection: list[str] = []
        self.page = page
        self.history = history
        self.on_changed = on_changed
        self.on_selection = on_selection
        self._live: list[Point] | None = None
        self._with = (self.color, self.width, self.kind)  # what the live stroke is drawn with
        self._lasso: list[tuple[float, float]] | None = None
        self._cache: cairo.ImageSurface | None = None  # the page drawn: dots and strokes
        self._cache_key = None
        self._texture: Gdk.Texture | None = None  # ... as GTK's texture
        self._ignore = False
        self._start = (0.0, 0.0)

        drag = Gtk.GestureDrag()
        drag.set_touch_only(False)
        drag.connect("drag-begin", self._drag_begin)
        drag.connect("drag-update", self._drag_update)
        drag.connect("drag-end", self._drag_end)
        self.add_controller(drag)
        stylus = Gtk.GestureStylus()
        stylus.connect("down", lambda g, x, y: self._pen_down(g, x, y))
        stylus.connect("motion", lambda g, x, y: self._pen_move(g, x, y))
        stylus.connect("up", lambda g, x, y: self._pen_up(x, y))
        self.add_controller(stylus)

    def set_pen(self, pen: PenTool) -> None:
        """The pen one writes with from here on (a stroke being written stays as it began)."""
        if pen.tool != "lasso" and self.tool == "lasso":
            self.clear_selection()
        self.tool, self.kind, self.color, self.width = pen.tool, pen.kind, pen.color, pen.width

    def busy(self) -> bool:
        """Something is being written or lassoed."""
        return self._live is not None or self._lasso is not None

    # -- page ---------------------------------------------------------------------

    def set_page(self, page: Page, history: History) -> None:
        self.page, self.history = page, history
        self._live = self._lasso = None
        self.clear_selection()
        self.invalidate()

    def invalidate(self) -> None:
        """The committed strokes changed: rebuild the cache and redraw."""
        self._cache_key = None
        self.queue_draw()

    def undo(self) -> None:
        if self.history.undo():
            self._after_change()

    def redo(self) -> None:
        if self.history.redo():
            self._after_change()

    def _after_change(self) -> None:
        self.selection = [s for s in self.selection if any(p.id == s for p in self.page.strokes)]
        self.invalidate()
        if self.on_changed:
            self.on_changed()

    # -- units --------------------------------------------------------------------

    def _width(self) -> float:
        return float(self.get_width() or tokens.px(400))

    def _unit(self, x_px: float, y_px: float) -> tuple[float, float]:
        w = self._width()
        return (x_px / w, y_px / w)

    # -- writing ------------------------------------------------------------------

    def stroke_begin(self, x_px: float, y_px: float, pressure: float = 0.5) -> None:
        x, y = self._unit(x_px, y_px)
        self._live = [Point(x, y, pressure)]
        self._with = (self.color, self.width, self.kind)
        self.queue_draw()

    def stroke_move(self, x_px: float, y_px: float, pressure: float = 0.5) -> None:
        if self._live is None:
            return
        x, y = self._unit(x_px, y_px)
        self._live.append(Point(x, y, pressure))
        self.queue_draw()

    def stroke_end(self) -> None:
        if self._live is None:
            return
        points, self._live = smooth(self._live), None
        # What is written must be readable again: long strokes are split, and a full page
        # (MAX_STROKES) takes no more ink rather than saving a page the reader would refuse.
        added = []
        for chunk in stroke_chunks(points):
            if len(self.page.strokes) >= MAX_STROKES:
                break
            stroke = self._stroke(chunk)
            self.history.add(stroke)
            added.append(stroke)
        self._add_to_page(added)
        if self.on_changed:
            self.on_changed()

    def _stroke(self, points: list[Point]) -> Stroke:
        color, width, kind = self._with
        return new_stroke(color, width, points, kind)

    # -- erasing ------------------------------------------------------------------

    def erase_at(self, x_px: float, y_px: float) -> None:
        """Rub out the ink under the eraser; where there is none, a card placed there."""
        x, y = self._unit(x_px, y_px)
        ids = erase_hits(self.page.strokes, x, y, ERASER_PX / self._width())
        if ids and self.history.remove(ids):
            self._after_change()
            return
        card = card_at(self.page.cards, x, y)
        if card is not None and self.history.remove_card(card.id):
            self._after_change()

    def add_card(self, card: Card) -> None:
        """A card on the page (from the hinge), as one step undo takes back."""
        self.history.add_card(card)
        self._after_change()

    def clear_page(self) -> None:
        """Every stroke goes, as one step (one undo brings them all back)."""
        ids = [s.id for s in self.page.strokes]
        if ids and self.history.remove(ids):
            self.clear_selection()
            self._after_change()

    # -- lasso --------------------------------------------------------------------

    def lasso_begin(self, x_px: float, y_px: float) -> None:
        self._lasso = [self._unit(x_px, y_px)]
        self.clear_selection()
        self.queue_draw()

    def lasso_move(self, x_px: float, y_px: float) -> None:
        if self._lasso is not None:
            self._lasso.append(self._unit(x_px, y_px))
            self.queue_draw()

    def lasso_end(self) -> list[str]:
        polygon, self._lasso = self._lasso or [], None
        self.selection = lasso_select(self.page.strokes, polygon)
        self.queue_draw()
        if self.on_selection:
            self.on_selection(list(self.selection))
        return list(self.selection)

    def clear_selection(self) -> None:
        had = bool(self.selection)
        self.selection = []
        self.queue_draw()
        if had and self.on_selection:
            self.on_selection([])

    # -- input --------------------------------------------------------------------

    def set_eraser_end(self, on: bool) -> None:
        """The pen's eraser end is touching: it erases, whichever tool is selected."""
        self._eraser_end = on

    def _dispatch(self, phase: str, x: float, y: float, pressure: float = 0.5) -> None:
        tool = "eraser" if self._eraser_end else self.tool
        if phase == "begin":
            self.on_begin()
        if tool == "pen":
            if phase == "begin":
                self.stroke_begin(x, y, pressure)
            elif phase == "move":
                self.stroke_move(x, y, pressure)
            else:
                self.stroke_end()
        elif tool == "eraser":
            if phase != "end":
                self.erase_at(x, y)
        elif phase == "begin":
            self.lasso_begin(x, y)
        elif phase == "move":
            self.lasso_move(x, y)
        else:
            self.lasso_end()

    def _drag_begin(self, gesture, x, y):
        device = gesture.get_device()
        source = device.get_source() if device else None
        # The pen has its own gesture; a finger writes only when allowed.
        self._ignore = source == Gdk.InputSource.PEN or (
            source == Gdk.InputSource.TOUCHSCREEN and not self.finger_writes
        )
        self._start = (x, y)
        if not self._ignore:
            self._dispatch("begin", x, y)

    def _drag_update(self, _gesture, dx, dy):
        if not self._ignore:
            self._dispatch("move", self._start[0] + dx, self._start[1] + dy)

    def _drag_end(self, _gesture, _dx, _dy):
        if not self._ignore:
            self._dispatch("end", 0, 0)

    @staticmethod
    def _pressure(gesture) -> float:
        ok, value = gesture.get_axis(Gdk.AxisUse.PRESSURE)
        return value if ok else 0.5

    def _pen_down(self, gesture, x, y):
        self._ignore = True  # the drag gesture must not also write this stroke
        tool = gesture.get_device_tool()
        self.set_eraser_end(bool(tool) and tool.get_tool_type() == Gdk.DeviceToolType.ERASER)
        self._dispatch("begin", x, y, self._pressure(gesture))

    def _pen_move(self, gesture, x, y):
        ok, backlog = gesture.get_backlog()
        for sample in self.samples(backlog if ok else []):
            self._dispatch("move", *sample)
        self._dispatch("move", x, y, self._pressure(gesture))

    @staticmethod
    def samples(backlog) -> list[tuple[float, float, float]]:
        """The pen's samples GTK merged before this motion (Gdk.TimeCoord: widget px), as
        (x, y, pressure); 0.5 where the pen gave no pressure."""
        x_axis, y_axis = int(Gdk.AxisUse.X), int(Gdk.AxisUse.Y)
        p_axis, p_flag = int(Gdk.AxisUse.PRESSURE), int(Gdk.AxisFlags.PRESSURE)
        out = []
        for coord in backlog or []:
            axes = coord.axes
            pressure = axes[p_axis] if int(coord.flags) & p_flag else 0.5
            out.append((axes[x_axis], axes[y_axis], pressure))
        return out

    def _pen_up(self, x, y):
        self._dispatch("end", x, y)
        self.set_eraser_end(False)

    # -- drawing ------------------------------------------------------------------

    def _dots(self, cr: cairo.Context, w: float, h: float) -> None:
        cr.set_source_rgb(*inkdraw.rgb(tokens.WRITING))
        cr.paint()
        cr.set_source_rgb(*inkdraw.rgb(tokens.DOTS))
        step = DOT_SPACING
        y = step / 2
        while y < h:
            x = step / 2
            while x < w:
                cr.arc(x, y, 1.0, 0, 6.2832)
                cr.fill()
                x += step
            y += step

    def _scale(self) -> float:
        """The screen's scale (fractional: 2.5 on the phone), for a texture as sharp as it."""
        native = self.get_native()
        surface = native.get_surface() if native is not None else None
        return (surface.get_scale() if surface is not None else 0) or self.get_scale_factor() or 1

    def _page_texture(self, w: int, h: int) -> Gdk.Texture:
        """The page (dots and committed strokes) as a texture, made again only when the page
        or the size changed."""
        scale = self._scale()
        key = (w, h, scale)
        if self._cache is None or self._cache_key != key:
            pw, ph = max(1, round(w * scale)), max(1, round(h * scale))
            surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, pw, ph)
            surface.set_device_scale(pw / w, ph / h)
            cr = cairo.Context(surface)
            self._dots(cr, w, h)
            draw_cards(cr, self.page.cards, w)
            inkdraw.draw_strokes(cr, self.page.strokes, w)
            self._cache, self._cache_key, self._texture = surface, key, None
        if self._texture is None:
            self._texture = _texture(self._cache)
        return self._texture

    def _add_to_page(self, strokes: list) -> None:
        """Finished strokes go onto the page's picture as they are (not the whole page drawn
        again), then to GTK as its new texture."""
        if self._cache is not None and self._cache_key is not None and strokes:
            inkdraw.draw_strokes(cairo.Context(self._cache), strokes, self._cache_key[0])
            self._texture = None
            self.queue_draw()
        else:
            self.invalidate()

    def do_snapshot(self, snapshot) -> None:
        w, h = self.get_width(), self.get_height()
        if w <= 0 or h <= 0:
            return
        snapshot.append_texture(self._page_texture(w, h), Graphene.Rect().init(0, 0, w, h))
        if self._live:
            # only where the stroke being written is: a small picture each frame
            reach = self._with[1] * w * 1.7 + 2
            xs, ys = [p.x * w for p in self._live], [p.y * w for p in self._live]
            x0, y0 = max(0, min(xs) - reach), max(0, min(ys) - reach)
            x1, y1 = min(w, max(xs) + reach), min(h, max(ys) + reach)
            if x1 > x0 and y1 > y0:
                cr = snapshot.append_cairo(Graphene.Rect().init(x0, y0, x1 - x0, y1 - y0))
                inkdraw.draw_strokes(cr, [self._stroke(self._live)], w)
        if self.selection or (self._lasso and len(self._lasso) > 1):
            self._overlays(snapshot.append_cairo(Graphene.Rect().init(0, 0, w, h)), w)

    def _overlays(self, cr: cairo.Context, w: int) -> None:
        self._selection_overlay(cr, w)
        if self._lasso and len(self._lasso) > 1:
            cr.set_source_rgb(*inkdraw.rgb(tokens.PAPER_TIDE))
            cr.set_line_width(2)
            cr.set_dash([6, 4])
            cr.move_to(self._lasso[0][0] * w, self._lasso[0][1] * w)
            for x, y in self._lasso[1:]:
                cr.line_to(x * w, y * w)
            cr.stroke()
            cr.set_dash([])

    def _selection_overlay(self, cr: cairo.Context, w: int) -> None:
        chosen = [s for s in self.page.strokes if s.id in self.selection]
        if not chosen:
            return
        boxes = [s.bbox() for s in chosen]
        x0, y0 = min(b[0] for b in boxes) * w - 8, min(b[1] for b in boxes) * w - 8
        x1, y1 = max(b[2] for b in boxes) * w + 8, max(b[3] for b in boxes) * w + 8
        cr.set_source_rgb(*inkdraw.rgb(tokens.PAPER_TIDE))
        cr.set_line_width(2)
        cr.set_dash([6, 4])
        cr.rectangle(x0, y0, x1 - x0, y1 - y0)
        cr.stroke()
        cr.set_dash([])

    def render_to_surface(self, w: int, h: int) -> cairo.ImageSurface:
        """The page as drawn at `w` x `h` (for tests and thumbnails of whole pages)."""
        surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h)
        cr = cairo.Context(surface)
        self._dots(cr, w, h)
        draw_cards(cr, self.page.cards, w)
        inkdraw.draw_strokes(cr, self.page.strokes, w)
        if self._live:
            inkdraw.draw_strokes(cr, [self._stroke(self._live)], w)
        self._overlays(cr, w)
        return surface


def _rounded(cr: cairo.Context, x: float, y: float, w: float, h: float, r: float) -> None:
    cr.new_sub_path()
    cr.arc(x + w - r, y + r, r, -1.5708, 0)
    cr.arc(x + w - r, y + h - r, r, 0, 1.5708)
    cr.arc(x + r, y + h - r, r, 1.5708, 3.1416)
    cr.arc(x + r, y + r, r, 3.1416, 4.7124)
    cr.close_path()


def _text(cr: cairo.Context, text: str, size_px: int, weight, colour: str, width: float) -> float:
    """One line of the theme's type at `size_px`, cut with an ellipsis at `width`; its height."""
    layout = PangoCairo.create_layout(cr)
    font = Pango.FontDescription.from_string("%s, sans-serif" % tokens.LOOK.font)
    font.set_absolute_size(size_px * Pango.SCALE)
    font.set_weight(weight)
    layout.set_font_description(font)
    layout.set_width(int(max(1.0, width) * Pango.SCALE))
    layout.set_ellipsize(Pango.EllipsizeMode.END)
    layout.set_text(text, -1)
    cr.set_source_rgb(*inkdraw.rgb(colour))
    PangoCairo.show_layout(cr, layout)
    return layout.get_pixel_size()[1]


def draw_cards(cr: cairo.Context, cards: list[Card], w: float) -> None:
    """The page's cards (agenda items placed from the hinge): paper cards a little askew, as
    if laid on the page, under the ink (what is written over one stays on top)."""
    for card in cards:
        cw, ch = CARD_W * w, CARD_H * w
        pad = max(8.0, 0.08 * ch + 4)
        cr.save()
        cr.translate(card.x * w + cw / 2, card.y * w + ch / 2)
        cr.rotate(-0.025)
        cr.translate(-cw / 2, -ch / 2)
        _rounded(cr, 0, 2, cw, ch, tokens.LOOK.corner)
        cr.set_source_rgba(0, 0, 0, 0.07)
        cr.fill()
        _rounded(cr, 0, 0, cw, ch, tokens.LOOK.corner)
        cr.set_source_rgb(*inkdraw.rgb(tokens.RAISED))
        cr.fill_preserve()
        cr.set_source_rgba(*inkdraw.rgb(tokens.INK), 0.14)
        cr.set_line_width(1)
        cr.stroke()
        cr.move_to(pad, pad)
        used = _text(
            cr,
            card.label or "Event",
            tokens.px(11),
            Pango.Weight.SEMIBOLD,
            tokens.PAPER_TIDE,
            cw - 2 * pad,
        )
        cr.move_to(pad, pad + used + 2)
        _text(cr, card.text, tokens.px(13), Pango.Weight.MEDIUM, tokens.INK, cw - 2 * pad)
        cr.restore()


# cairo's ARGB32 is a native-endian 32-bit word: B, G, R, A in memory on little-endian
# machines (GDK_MEMORY_DEFAULT, a C macro GObject introspection does not carry).
_CAIRO_FORMAT = (
    Gdk.MemoryFormat.B8G8R8A8_PREMULTIPLIED
    if sys.byteorder == "little"
    else Gdk.MemoryFormat.A8R8G8B8_PREMULTIPLIED
)


def _texture(surface: cairo.ImageSurface) -> Gdk.Texture:
    """A cairo image as GTK's texture."""
    surface.flush()
    data = GLib.Bytes.new(bytes(surface.get_data()))
    return Gdk.MemoryTexture.new(
        surface.get_width(), surface.get_height(), _CAIRO_FORMAT, data, surface.get_stride()
    )
