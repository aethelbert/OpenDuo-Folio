"""Folio's small drawn icons: SVG text, tinted and sized into a `Gtk.Image`."""

from gi.repository import Gdk, GdkPixbuf, Gio, GLib, Gtk  # noqa: E402,I001

from . import _gi  # noqa: F401

SVGS = {
    "eraser": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" '
        'stroke="currentColor" stroke-width="1.7" stroke-linejoin="round">'
        '<path d="M3 13 L11 5 L16 10 L9 17 H5 Z"/><path d="M9 17 H17"/></svg>'
    ),
    "lasso": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" '
        'stroke="currentColor" stroke-width="1.7" stroke-linecap="round">'
        '<ellipse cx="10" cy="8" rx="7" ry="5" stroke-dasharray="2.5 2.5"/>'
        '<path d="M6 12 C5 15 8 17 9 18"/></svg>'
    ),
    "pen": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" '
        'stroke="currentColor" stroke-width="1.8" stroke-linejoin="round">'
        '<path d="M4 16 L5 12 L13 4 L16 7 L8 15 Z"/></svg>'
    ),
}


def svg_image(name: str, size: int, colour: str) -> Gtk.Image:
    """A `Gtk.Image` of SVGS[name] at `size` px in `colour` (a hex string)."""
    data = SVGS[name].replace("currentColor", colour).encode()
    stream = Gio.MemoryInputStream.new_from_bytes(GLib.Bytes.new(data))
    pixbuf = GdkPixbuf.Pixbuf.new_from_stream_at_scale(stream, size, size, True, None)
    image = Gtk.Image.new_from_paintable(Gdk.Texture.new_for_pixbuf(pixbuf))
    image.set_pixel_size(size)
    return image
