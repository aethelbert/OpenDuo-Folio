"""Folio's stylesheet, built from the tokens so colours live in one place.

`css()` joins the sections of each view (Journal, Today, bar); mockup px are
turned into logical px with `tokens.px`.
"""

from . import tokens
from .tokens import px

FONT = 'Manrope, "Cantarell", sans-serif'

JOURNAL = """
.folio-journal { background: %(PAPER)s; color: %(INK)s; font-family: %(font)s; }
.folio-label { font-size: %(p11)dpx; font-weight: 700; letter-spacing: 0.16em; color: %(PAPER_DIM)s; }
.folio-title { font-size: %(p26)dpx; font-weight: 300; color: %(INK)s; }
.folio-date { font-size: %(p12)dpx; color: %(PAPER_DIM)s; }
.folio-canvas { border-radius: %(p12)dpx; }
.folio-tool { min-width: 44px; min-height: 44px; padding: 0; border-radius: 10px; border: none;
  background: transparent; box-shadow: none; color: %(INK)s; }
.folio-tool:checked { background: alpha(%(INK)s, 0.12); }
.folio-tool:disabled { opacity: 0.35; }
.folio-dot { min-width: %(p22)dpx; min-height: %(p22)dpx; padding: 0; border-radius: 50%%;
  border: 3px solid %(PAPER)s; box-shadow: none; }
.folio-dot:checked { box-shadow: 0 0 0 2px %(INK)s; }
.folio-dot-ink { background: %(INK)s; }
.folio-dot-amber { background: %(AMBER)s; }
.folio-dot-tide { background: %(TIDE)s; }
.folio-chip { min-height: 44px; padding: 0 16px; border-radius: 999px; border: none;
  background: %(INK)s; color: %(PAPER)s; font-weight: 600; box-shadow: none; }
.folio-chip-quiet { background: alpha(%(INK)s, 0.12); color: %(INK)s; }
.folio-hint { font-size: %(p11)dpx; font-weight: 600; color: %(PAPER_DIM)s; }
"""

TODAY = """
.folio-today { background: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s; }
.folio-weekday { font-size: %(p64)dpx; font-weight: 200; letter-spacing: -0.03em; color: %(TEXT)s; }
.folio-dateline { font-size: %(p16)dpx; color: %(MIST)s; }
.folio-section { font-size: %(p11)dpx; font-weight: 700; letter-spacing: 0.16em; color: %(DIM)s; }
.folio-empty { font-size: %(p13)dpx; color: %(MIST)s; }
.folio-ink-chip { background: %(PAPER)s; border-radius: %(p8)dpx; padding: 4px; }
.folio-struck { opacity: 0.4; }
.folio-bar-amber { background: %(AMBER_TEXT)s; border-radius: 2px; min-width: 3px; }
.folio-tick { min-width: 44px; min-height: 44px; padding: 0; border-radius: 12px; border: none;
  background: %(SLAB)s; color: %(TIDE_LIGHT)s; box-shadow: none; }
.folio-slab { background: %(SLAB)s; border-radius: %(p12)dpx; padding: %(p12)dpx %(p14)dpx; border: none;
  box-shadow: none; color: %(TEXT)s; }
.folio-slab-label { font-size: %(p12)dpx; font-weight: 600; color: %(MIST)s; }
.folio-slab-main { font-size: %(p15)dpx; font-weight: 600; color: %(TEXT)s; }
.folio-slab-sub { font-size: %(p13)dpx; color: #C3CADA; }
.folio-badge { background: %(AMBER_TEXT)s; color: #1B1405; border-radius: %(p10)dpx; font-size: %(p11)dpx;
  font-weight: 700; min-width: %(p20)dpx; min-height: %(p20)dpx; padding: 0 6px; }
.folio-big { font-size: %(p34)dpx; font-weight: 200; color: %(TEXT)s; }
.folio-slab progressbar trough { min-height: 3px; background: #2C3756; border-radius: 2px;
  border: none; box-shadow: none; outline: none; }
.folio-slab progressbar progress { min-height: 3px; background: %(TIDE_LIGHT)s; border-radius: 2px;
  border: none; box-shadow: none; }
"""

BAR = """
.folio-bar { font-family: %(font)s; font-size: %(p12)dpx; font-weight: 600; }
.folio-bar-left { background: %(PAPER)s; color: %(INK)s; }
.folio-bar-right { background: %(NIGHT)s; color: %(TEXT)s; }
.folio-bar-dim { color: %(PAPER_DIM)s; font-weight: 500; }
.folio-pill-button { min-height: 44px; min-width: 44px; padding: 0 4px; background: transparent;
  border: none; box-shadow: none; color: %(TEXT)s; }
.folio-pill { background: %(SLAB)s; border-radius: %(p8)dpx; padding: 4px 8px 4px 12px; }
.folio-pill label { color: %(TEXT)s; }
.folio-pill image { color: %(MIST)s; }
.folio-menu-item { min-height: 44px; padding: 0 16px; border: none; box-shadow: none;
  background: transparent; color: %(TEXT)s; font-weight: 600; }
.folio-menu popover contents, popover.folio-menu > contents { background: %(SLAB)s; border-radius: 12px; }
.folio-glyph { min-width: 44px; min-height: 44px; padding: 0; border: none; box-shadow: none;
  background: transparent; color: %(AMBER_TEXT)s; }
.folio-more { color: %(MIST)s; font-size: %(p11)dpx; }
"""

DRAWERS = """
.folio-drawer { background: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s; }
.folio-handle { background: alpha(%(MIST)s, 0.55); border-radius: 3px; }
.folio-drawer-title { font-size: %(p34)dpx; font-weight: 300; }
.folio-drawer-heading { font-size: %(p12)dpx; font-weight: 700; letter-spacing: 1.5px; color: %(DIM)s; }
.folio-app { min-height: 96px; border-radius: 16px; padding: 8px 4px; background: transparent; }
.folio-app:active { background: %(SLAB)s; }
.folio-app-label { font-size: %(p13)dpx; color: %(TEXT)s; }
.folio-shade-time { font-size: %(p64)dpx; font-weight: 300; }
.folio-shade-date { font-size: %(p16)dpx; font-weight: 600; color: %(MIST)s; }
.folio-tile { min-height: 76px; border-radius: 18px; background: %(SLAB)s; color: %(TEXT)s;
  border: none; box-shadow: none; font-size: %(p12)dpx; font-weight: 600; }
.folio-tile.on { background: %(TIDE)s; color: #FFFFFF; }
.folio-tile:disabled { opacity: 0.45; }
.folio-note { background: %(SLAB)s; border-radius: 16px; padding: 6px 4px 6px 12px; }
.folio-note button { color: %(TEXT)s; }
.folio-note-app { font-size: %(p11)dpx; font-weight: 700; color: %(AMBER_TEXT)s; }
.folio-note-summary { font-size: %(p15)dpx; font-weight: 600; }
.folio-dim { color: %(MIST)s; }
.folio-text-button { color: %(TIDE_LIGHT)s; background: transparent; border: none; box-shadow: none;
  font-weight: 700; }
"""


def _values() -> dict:
    values = {
        n: getattr(tokens, n)
        for n in dir(tokens)
        if n.isupper() and isinstance(getattr(tokens, n), str)
    }
    values["font"] = FONT
    for size in (8, 10, 11, 12, 13, 14, 15, 16, 20, 22, 26, 34, 64):
        values["p%d" % size] = px(size)
    return values


def css() -> str:
    values = _values()
    return (JOURNAL + TODAY + BAR + DRAWERS) % values
