"""A small picture of a theme (Settings > Appearance): a sheet on its ground with its type, a
button, one that is on and a slider, made as the theme makes them (duo-wc's material.rs, Folio's
material.py)."""

import math

import gi

gi.require_version("PangoCairo", "1.0")
from gi.repository import Gtk, Pango, PangoCairo  # noqa: E402

WHITE, BLACK = (1.0, 1.0, 1.0), (0.0, 0.0, 0.0)


def _rgb(colour):
    return tuple(int(colour[i : i + 2], 16) / 255 for i in (1, 3, 5))


def _mix(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b, strict=True))


def _path(cr, x, y, w, h, r):
    r = min(r, w / 2, h / 2)
    if r <= 0:
        cr.rectangle(x, y, w, h)
        return
    cr.new_sub_path()
    for cx, cy, turn in (
        (x + w - r, y + r, -0.5),
        (x + w - r, y + h - r, 0),
        (x + r, y + h - r, 0.5),
        (x + r, y + r, 1),
    ):
        cr.arc(cx, cy, r, turn * math.pi, (turn + 0.5) * math.pi)
    cr.close_path()


class ThemePreview(Gtk.DrawingArea):
    def __init__(self, name, theme):
        super().__init__()
        self.name, self.theme = name, theme
        self.colours = theme.colours["light"]
        self.set_content_height(104)
        self.set_hexpand(True)
        self.set_draw_func(self._draw)

    def show_colours(self, colours):
        self.colours = colours
        self.queue_draw()

    def _draw(self, _area, cr, w, h):
        c = {role: _rgb(colour) for role, colour in self.colours.items()}
        light = sum(c["background"]) > 1.5
        corner = self.theme.corner
        _path(cr, 0, 0, w, h, 8)
        cr.clip()
        cr.set_source_rgb(*c["background"])
        cr.paint()
        x, y, sw = 12, 12, w - 24
        self._thing(cr, "sheet", x, y, sw, h, corner, c["surface"], c, light)
        size = round(30 * self.theme.display_scale)
        self._text(cr, "Aa", x + 14, y + 8, self.theme.display, size, c["text"])
        self._text(cr, "12:30", x + sw - 14, y + 14, self.theme.font, 13, c["muted"], right=True)
        # a button, one that is on, a slider with its knob
        by = h - 38
        self._thing(cr, "button", x + 14, by, 36, 24, corner, c["raised"], c, light)
        self._thing(cr, "on", x + 60, by, 36, 24, corner, c["accent"], c, light)
        left, right = x + 110, x + sw - 14
        if right - left > 24:
            at = left + (right - left) * 0.62
            mid = by + 12
            groove = _mix(c["surface"], c["text"], 0.22)
            for x0, x1, colour in ((left, at, c["accent"]), (at, right, groove)):
                _path(cr, x0, mid - 2, x1 - x0, 4, min(corner, 2))
                cr.set_source_rgb(*colour)
                cr.fill()
            knob = c["raised"] if self.name in ("classic", "neumorphic") else c["accent"]
            if self.name == "skeuomorphic":
                knob = (0.93, 0.93, 0.95)
            self._thing(cr, "knob", at - 6, mid - 8, 12, 16, corner, knob, c, light)

    def _thing(self, cr, what, x, y, w, h, r, fill, c, light):
        """A box as the theme makes it (`what`: sheet, button, on, knob)."""
        name, pressable = self.name, what != "sheet"
        if name == "neumorphic" and pressable:  # between a light and a shadow
            glow, shade = (0.8, 0.14) if light else (0.06, 0.4)
            for colour, amount, by in ((WHITE, glow, -2.5), (BLACK, shade, 2.5)):
                for spread in (3, 2, 1, 0):
                    _path(cr, x + by - spread, y + by - spread, w + 2 * spread, h + 2 * spread, r)
                    cr.set_source_rgba(*colour, amount / 4)
                    cr.fill()
        elif name in ("skeuomorphic", "currier") and pressable:  # a short shadow
            _path(cr, x - 0.5, y + 1.5, w + 1, h, r)
            cr.set_source_rgba(*BLACK, 0.3 if name == "skeuomorphic" else 0.14)
            cr.fill()
        _path(cr, x, y, w, h, r)
        cr.set_source_rgb(*fill)
        cr.fill_preserve()
        if name == "skeuomorphic":
            import cairo

            gloss = cairo.LinearGradient(0, y, 0, y + h)
            top, bottom = (0.45, 0.1) if light or what == "on" else (0.1, 0.1)
            gloss.add_color_stop_rgba(0, *WHITE, top if pressable else top / 4)
            gloss.add_color_stop_rgba(0.5, *WHITE, 0)
            gloss.add_color_stop_rgba(1, *BLACK, bottom)
            cr.set_source(gloss)
            cr.fill_preserve()
        cr.new_path()
        if name == "classic":
            self._bevel(cr, x, y, w, h, fill, light, pushed=what == "on")
            return
        edge, wide = None, 1
        if name == "ink":
            edge, wide = c["text"], 1.5
        elif name == "skeuomorphic":
            edge = _mix(fill, BLACK, 0.4)
        elif name in ("affluent", "currier") and what != "on":
            edge = _mix(fill, c["text"], 0.12)
        if edge is not None:
            _path(cr, x + wide / 2, y + wide / 2, w - wide, h - wide, max(0, r - wide / 2))
            cr.set_source_rgb(*edge)
            cr.set_line_width(wide)
            cr.stroke()

    @staticmethod
    def _bevel(cr, x, y, w, h, fill, light, pushed):
        """A slab lit from the top left; pushed in, from the other side."""
        lit, dark = (WHITE, (0.04,) * 3) if light else ((0.62,) * 3, BLACK)
        inner = _mix(fill, BLACK, 0.4)
        if pushed:
            lit, dark = dark, lit
        for colour, d, sides in (
            (inner, 1, "br" if not pushed else "tl"),
            (lit, 0, "tl"),
            (dark, 0, "br"),
        ):
            cr.set_source_rgb(*colour)
            if sides == "tl":
                cr.rectangle(x + d, y + d, w - 2 * d, 1)
                cr.rectangle(x + d, y + d, 1, h - 2 * d)
            else:
                cr.rectangle(x + d, y + h - d - 1, w - 2 * d, 1)
                cr.rectangle(x + w - d - 1, y + d, 1, h - 2 * d)
            cr.fill()

    def _text(self, cr, text, x, y, family, size, colour, right=False):
        layout = PangoCairo.create_layout(cr)
        font = Pango.FontDescription()
        font.set_family(family)
        font.set_weight(
            self.theme.display_weight if family == self.theme.display and not right else 400
        )
        font.set_absolute_size(size * Pango.SCALE)
        layout.set_font_description(font)
        layout.set_text(text, -1)
        cr.set_source_rgb(*colour)
        cr.move_to(x - (layout.get_pixel_size()[0] if right else 0), y)
        PangoCairo.show_layout(cr, layout)
