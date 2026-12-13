"""Folio's stylesheet and the apps' parse without an error in every theme (a bad rule is dropped
silently otherwise), and Folio's styles the classic shell's pieces Folio still uses (banners, volume, SIM PIN, labels, confirm)."""

import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.path.insert(0, os.path.join(HERE, "..", "..", "duo-settings"))

import gi  # noqa: E402

gi.require_version("Gtk", "4.0")
from duosettings import colourprefs as cp  # noqa: E402
from gi.repository import Gtk  # noqa: E402

from duofolio import style, theme, tokens  # noqa: E402

errors = []
provider = Gtk.CssProvider()
provider.connect(
    "parsing-error", lambda _p, s, error: errors.append("%s: %s" % (s.to_string(), error.message))
)
failures = []
path = os.path.join(tempfile.mkdtemp(), "colours.json")
for name in cp.THEMES:
    for scheme in cp.SCHEMES:
        cp.save(cp.Look(name, scheme), path)
        tokens.apply_colours(path)
        for what, sheet in (("Folio's", style.css()), ("the apps'", theme.gtk4_css())):
            errors.clear()
            provider.load_from_data(sheet.encode())
            if errors:
                failures.append("%s %s, %s: %r" % (name, scheme, what, errors))
css = style.css()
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
