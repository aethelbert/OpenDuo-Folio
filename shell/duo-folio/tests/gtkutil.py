"""Helpers for the container widget tests: spin the main loop, save a widget as a picture,
look at a picture's colours."""

import time

import cairo
import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
gi.require_version("Graphene", "1.0")
from gi.repository import Gdk, GLib, Graphene, Gsk, Gtk  # noqa: E402


def spin(ms=200):
    end = time.monotonic() + ms / 1000
    ctx = GLib.MainContext.default()
    while time.monotonic() < end:
        while ctx.pending():
            ctx.iteration(False)
        time.sleep(0.005)


def render(widget, path, background="#000000"):
    # the first snapshot after a relayout can come out empty under broadway
    Gtk.WidgetPaintable.new(widget).snapshot(
        Gtk.Snapshot(), widget.get_width(), widget.get_height()
    )
    spin(300)
    node = None
    for _ in range(20):
        w, h = widget.get_width(), widget.get_height()
        snap = Gtk.Snapshot()
        bg = Gdk.RGBA()
        bg.parse(background)
        snap.append_color(bg, Graphene.Rect().init(0, 0, w, h))
        Gtk.WidgetPaintable.new(widget).snapshot(snap, w, h)
        node = snap.to_node()
        if node is not None:
            break
        spin(100)
    renderer = Gsk.CairoRenderer()
    renderer.realize_for_display(Gdk.Display.get_default())
    renderer.render_texture(node, None).save_to_png(path)
    renderer.unrealize()


def colours(path):
    """The picture's pixels as a dict {(r, g, b): count}."""
    surface = cairo.ImageSurface.create_from_png(path)
    data = surface.get_data()
    stride, h, w = surface.get_stride(), surface.get_height(), surface.get_width()
    found = {}
    for y in range(h):
        row = y * stride
        for x in range(w):
            b, g, r = data[row + 4 * x], data[row + 4 * x + 1], data[row + 4 * x + 2]
            found[(r, g, b)] = found.get((r, g, b), 0) + 1
    return found


def has_colour(path, hex_colour, tolerance=12, minimum=20):
    """Whether at least `minimum` pixels are within `tolerance` of the colour."""
    h = hex_colour.lstrip("#")
    want = tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))
    total = 0
    for rgb, count in colours(path).items():
        if all(abs(a - b) <= tolerance for a, b in zip(rgb, want, strict=True)):
            total += count
    return total >= minimum
