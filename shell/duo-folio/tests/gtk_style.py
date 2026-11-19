"""Folio's stylesheet parses without an error (a bad rule is dropped silently otherwise), and it
styles the classic shell's pieces Folio still uses (banners, volume, SIM PIN, labels, confirm)."""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
from gi.repository import Gtk  # noqa: E402

from duofolio import style  # noqa: E402

errors = []
provider = Gtk.CssProvider()
provider.connect("parsing-error", lambda _p, _s, error: errors.append(error.message))
css = style.css()
provider.load_from_data(css.encode())
failures = [] if not errors else ["parsing errors: %r" % errors]
for selector in (
    ".banner-card",
    ".volume-pill",
    ".duo-overview-labels .card-label",
    ".duo-sim-pin .sim-sheet",
    ".duo-sim-pin button.key",
    ".duo-confirm .confirm-card",
):
    if selector not in css:
        failures.append("no Folio rule for %s" % selector)
for f in failures:
    print("FAIL:", f, flush=True)
sys.exit(1 if failures else 0)
