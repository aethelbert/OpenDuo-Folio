"""Drawing strokes with pycairo (no GTK): the Journal's canvas and the thumbnails share it."""

import cairo

from . import tokens
from .strokes import Stroke, curve_segments

MIN_LINE_PX = 1.2  # a thumbnail's lines never vanish


def rgb(hex_colour: str) -> tuple[float, float, float]:
    h = hex_colour.lstrip("#")
    return tuple(int(h[i : i + 2], 16) / 255 for i in (0, 2, 4))


def draw_strokes(cr: cairo.Context, strokes: list[Stroke], width_px: float) -> None:
    """Draw `strokes` (page units) with `width_px` device px per page unit. Round caps and
    joins, in its colour as the theme's paper shows it (tokens.ink_shown); pressure swells a line between 0.6 and 1.4 of its width; a dot is a disc. The line
    is a smooth curve through the points (strokes.curve_segments)."""
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    cr.set_line_join(cairo.LINE_JOIN_ROUND)
    for s in strokes:
        r, g, b = rgb(tokens.ink_shown(s.color))
        cr.set_source_rgb(r, g, b)
        base = max(MIN_LINE_PX, s.width * width_px)
        pts = s.points
        if len(pts) == 1:
            cr.arc(pts[0].x * width_px, pts[0].y * width_px, base * 0.8, 0, 6.2832)
            cr.fill()
            continue
        k = width_px
        for (sx, sy), (cx, cy), (ex, ey), p in curve_segments(pts):
            cr.set_line_width(base * (0.6 + 0.8 * p))
            cr.move_to(sx * k, sy * k)
            # the quadratic piece as cairo's cubic
            cr.curve_to(
                (sx + 2 / 3 * (cx - sx)) * k,
                (sy + 2 / 3 * (cy - sy)) * k,
                (ex + 2 / 3 * (cx - ex)) * k,
                (ey + 2 / 3 * (cy - ey)) * k,
                ex * k,
                ey * k,
            )
            cr.stroke()


def thumbnail(strokes: list[Stroke], width_px: int, height_px: int) -> cairo.ImageSurface:
    """The strokes' bounding box fitted into `width_px` x `height_px` with a margin, on a
    transparent ground."""
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, width_px, height_px)
    if not strokes:
        return surface
    boxes = [s.bbox() for s in strokes]
    x0, y0 = min(b[0] for b in boxes), min(b[1] for b in boxes)
    x1, y1 = max(b[2] for b in boxes), max(b[3] for b in boxes)
    margin = 0.08 * min(width_px, height_px)
    bw, bh = max(x1 - x0, 1e-3), max(y1 - y0, 1e-3)
    scale = min((width_px - 2 * margin) / bw, (height_px - 2 * margin) / bh)
    cr = cairo.Context(surface)
    cr.translate(
        (width_px - bw * scale) / 2 - x0 * scale, (height_px - bh * scale) / 2 - y0 * scale
    )
    draw_strokes(cr, strokes, scale)
    return surface
