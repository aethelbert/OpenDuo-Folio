"""The Journal's writing area: a dotted page you draw on.

`InkCanvas` keeps the committed strokes in a cached surface (rebuilt on
undo, erase, resize) and redraws only the stroke being written, so ink stays
smooth under software rendering. The gesture handlers are thin: they call
the public `stroke_*`, `erase_at` and `lasso_*` methods, which tests call too.
Coordinates in those methods are widget px; the page stores page units.
"""

from collections.abc import Callable

import cairo
from gi.repository import Gdk, Gtk

from . import (
    inkdraw,
    tokens,
)
from .history import History
from .selection import erase_hits, lasso_select
from .strokes import MAX_STROKES, Page, Point, new_stroke, smooth, stroke_chunks

PEN_WIDTH = 0.005  # page units
ERASER_PX = 14  # the eraser's reach, in widget px
DOT_SPACING = tokens.px(18)


class InkCanvas(Gtk.DrawingArea):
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
        self._eraser_end = False  # the Surface Pen's eraser end is the one down
        self.color = tokens.INK
        self.finger_writes = False  # only the pen writes unless the setting says so
        self.selection: list[str] = []
        self.page = page
        self.history = history
        self.on_changed = on_changed
        self.on_selection = on_selection
        self._live: list[Point] | None = None
        self._lasso: list[tuple[float, float]] | None = None
        self._cache: cairo.ImageSurface | None = None
        self._cache_key = None
        self._ignore = False
        self._start = (0.0, 0.0)
        self.set_draw_func(self._draw)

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
        return float(self.get_width() or self.get_content_width() or tokens.px(400))

    def _unit(self, x_px: float, y_px: float) -> tuple[float, float]:
        w = self._width()
        return (x_px / w, y_px / w)

    # -- writing ------------------------------------------------------------------

    def stroke_begin(self, x_px: float, y_px: float, pressure: float = 0.5) -> None:
        x, y = self._unit(x_px, y_px)
        self._live = [Point(x, y, pressure)]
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
        for chunk in stroke_chunks(points):
            if len(self.page.strokes) >= MAX_STROKES:
                break
            self.history.add(new_stroke(self.color, PEN_WIDTH, chunk))
        self.invalidate()
        if self.on_changed:
            self.on_changed()

    # -- erasing ------------------------------------------------------------------

    def erase_at(self, x_px: float, y_px: float) -> None:
        x, y = self._unit(x_px, y_px)
        ids = erase_hits(self.page.strokes, x, y, ERASER_PX / self._width())
        if ids and self.history.remove(ids):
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
        self._dispatch("move", x, y, self._pressure(gesture))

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

    def _committed(self, w: int, h: int) -> cairo.ImageSurface:
        scale = self.get_scale_factor() or 1
        key = (w, h, scale)
        if self._cache is None or self._cache_key != key:
            surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, w * scale, h * scale)
            surface.set_device_scale(scale, scale)
            inkdraw.draw_strokes(cairo.Context(surface), self.page.strokes, w)
            self._cache, self._cache_key = surface, key
        return self._cache

    def _paint(self, cr: cairo.Context, w: int, h: int, cached: bool = True) -> None:
        self._dots(cr, w, h)
        if cached:
            cr.set_source_surface(self._committed(w, h), 0, 0)
            cr.paint()
        else:
            inkdraw.draw_strokes(cr, self.page.strokes, w)
        if self._live:
            live = new_stroke(self.color, PEN_WIDTH, self._live)
            inkdraw.draw_strokes(cr, [live], w)
        self._selection_overlay(cr, w)
        if self._lasso and len(self._lasso) > 1:
            cr.set_source_rgb(*inkdraw.rgb(tokens.TIDE))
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
        cr.set_source_rgb(*inkdraw.rgb(tokens.TIDE))
        cr.set_line_width(2)
        cr.set_dash([6, 4])
        cr.rectangle(x0, y0, x1 - x0, y1 - y0)
        cr.stroke()
        cr.set_dash([])

    def _draw(self, _area, cr, w, h):
        self._paint(cr, w, h)

    def render_to_surface(self, w: int, h: int) -> cairo.ImageSurface:
        """The page as drawn at `w` x `h` (for tests and thumbnails of whole pages)."""
        surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, w, h)
        self._paint(cairo.Context(surface), w, h, cached=False)
        return surface
