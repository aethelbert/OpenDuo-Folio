"""Folio's small drawn icons: SVG text, tinted and sized into a `Gtk.Image`."""

from gi.repository import Gdk, GdkPixbuf, Gio, GLib, Gtk

SVGS = {
    # An eraser: a slanted block, its rubber end shaded, on a line.
    "eraser": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" '
        'stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round">'
        '<path d="M14.6 4.2 L20.2 9.8 L11 19 H6.8 L3.9 16.1 Z"/>'
        '<path d="M9.4 9.4 L15 15" />'
        '<path d="M3.9 16.1 L9.4 9.4 L15 15 L11 19 H6.8 Z" fill="currentColor" fill-opacity="0.28"/>'
        '<path d="M13 20.4 H20.4"/></svg>'
    ),
    # A lasso: a dashed loop and its trailing rope.
    "lasso": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" '
        'stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">'
        '<ellipse cx="12.5" cy="9.5" rx="8" ry="5.6" stroke-dasharray="2.6 2.4"/>'
        '<path d="M7.4 13.8 C5.6 15.4 6.2 17.4 8.3 17.6 C10 17.8 10.6 19.6 9.2 21"/>'
        '<circle cx="7.4" cy="13.8" r="1.3" fill="currentColor"/></svg>'
    ),
    "more": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor">'
        '<circle cx="5" cy="12" r="1.5"/><circle cx="12" cy="12" r="1.5"/>'
        '<circle cx="19" cy="12" r="1.5"/></svg>'
    ),
    # A paperclip: what is clipped, until it is placed.
    "clip": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" '
        'stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">'
        '<path d="M19.2 11.4 L11.6 19 a4.6 4.6 0 0 1 -6.5 -6.5 L13 4.6 a3.1 3.1 0 0 1 4.4 4.4 '
        'L9.7 16.7 a1.55 1.55 0 0 1 -2.2 -2.2 L14.4 7.6"/></svg>'
    ),
    "pen": (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" '
        'stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round">'
        '<path d="M4.5 19.5 L5.6 15 L15.6 5 L19 8.4 L9 18.4 Z"/><path d="M13.6 7 L17 10.4"/></svg>'
    ),
}

# Rendered this many times larger than shown, then drawn down: crisp at the phone's 2.5 scale
# (a texture of the shown size is drawn up and blurs).
OVERSAMPLE = 4


def svg_image(name: str, size: int, colour: str) -> Gtk.Image:
    """A `Gtk.Image` of SVGS[name] at `size` px in `colour` (a hex string)."""
    data = SVGS[name].replace("currentColor", colour).encode()
    stream = Gio.MemoryInputStream.new_from_bytes(GLib.Bytes.new(data))
    big = size * OVERSAMPLE
    pixbuf = GdkPixbuf.Pixbuf.new_from_stream_at_scale(stream, big, big, True, None)
    image = Gtk.Image.new_from_paintable(Gdk.Texture.new_for_pixbuf(pixbuf))
    image.set_pixel_size(size)
    return image
