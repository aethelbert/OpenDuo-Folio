"""Folio: a dual-screen shell for OpenDuo (the Journal, Today and a shared status bar)."""

# The GObject typelib versions are pinned here, before any module imports `gi.repository`. The
# pure modules (strokes, stores, models) need no GObject, so a missing one is not an error here:
# a view fails at its own import instead.
try:
    import gi
except ImportError:
    gi = None
if gi is not None:
    for _name, _version in (
        ("Gtk", "4.0"),
        ("Gdk", "4.0"),
        ("GdkPixbuf", "2.0"),
        ("Gtk4LayerShell", "1.0"),
    ):
        try:
            gi.require_version(_name, _version)
        except ValueError:
            pass
