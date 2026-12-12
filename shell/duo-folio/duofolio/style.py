"""Folio's stylesheet, built from the tokens so colours live in one place.

`css()` joins the sections of each view (Journal, Today, bar); mockup px are
turned into logical px with `tokens.px`.
"""

from . import tokens
from .tokens import px

FONT = 'Inter, Manrope, "Cantarell", sans-serif'
# Display type (the date, big numbers): a serif, as the design's paper is (EB Garamond).
SERIF = '"EB Garamond", "EB Garamond 12", Georgia, serif'

JOURNAL = """
.folio-journal { background: %(PAPER)s; color: %(INK)s; font-family: %(font)s; }
.folio-label { font-size: %(p11)dpx; font-weight: 700; letter-spacing: 0.16em; color: %(PAPER_DIM)s; }
.folio-title { font-size: %(p26)dpx; font-weight: 300; color: %(INK)s; }
.folio-date { font-size: %(p12)dpx; color: %(PAPER_DIM)s; }
.folio-canvas { border-radius: 8px; }
.folio-tool { min-width: 44px; min-height: 44px; padding: 0; border-radius: 8px; border: none;
  background: transparent; box-shadow: none; color: %(INK)s; }
.folio-tool:checked { background: alpha(%(INK)s, 0.12); }
.folio-tool:disabled { opacity: 0.35; }
.folio-dot { min-width: %(p22)dpx; min-height: %(p22)dpx; padding: 0; border-radius: 8px;
  border: 3px solid %(PAPER)s; box-shadow: none; }
.folio-dot:checked { box-shadow: 0 0 0 2px %(INK)s; }
.folio-dot-ink { background: %(INK)s; }
.folio-dot-amber { background: %(INK_AMBER)s; }
.folio-dot-tide { background: %(INK_TIDE)s; }
.folio-chip { min-height: 44px; padding: 0 16px; border-radius: 8px; border: none;
  background: %(INK)s; color: %(PAPER)s; font-weight: 600; box-shadow: none; }
.folio-chip-quiet { background: alpha(%(INK)s, 0.12); color: %(INK)s; }
.folio-hint { font-size: %(p11)dpx; font-weight: 600; color: %(PAPER_DIM)s; }
.folio-confirm { font-size: %(p13)dpx; font-weight: 600; color: %(INK)s; }
"""

TODAY = """
.folio-today { background: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s; }
.folio-today.wide .folio-weekday { font-size: %(p48)dpx; }
.folio-weekday { font-family: %(serif)s; font-size: %(p64)dpx; font-weight: 400; color: %(TEXT)s; }
.folio-dateline { font-size: %(p16)dpx; color: %(MIST)s; }
.folio-event-dot { background: %(TIDE)s; border-radius: 8px; min-width: 7px; min-height: 7px; }
.folio-event { font-size: %(p13)dpx; color: %(TEXT)s; }
.folio-section { font-size: %(p11)dpx; font-weight: 600; letter-spacing: 0.08em; color: %(MIST)s; }
.folio-empty { font-size: %(p13)dpx; color: %(MIST)s; }
.folio-ink-chip { background: %(PAPER)s; border-radius: 8px; padding: 4px; }
.folio-struck { opacity: 0.4; }
.folio-bar-amber { background: %(AMBER_TEXT)s; border-radius: 2px; min-width: 3px; }
.folio-tick { min-width: 44px; min-height: 44px; padding: 0; border-radius: 8px;
  border: 1px solid %(HAIRLINE)s; background: %(CARD)s; color: %(TIDE_LIGHT)s; box-shadow: none; }
.folio-slab { background: %(CARD)s; border-radius: 8px; padding: %(p12)dpx %(p14)dpx;
  border: 1px solid %(HAIRLINE)s; box-shadow: 0 2px 6px %(SHADOW_SOFT)s; color: %(TEXT)s; }
.folio-slab-label { font-size: %(p12)dpx; font-weight: 500; color: %(MIST)s; }
.folio-slab-main { font-family: %(serif)s; font-size: %(p18)dpx; font-weight: 400; color: %(TEXT)s; }
.folio-slab-sub { font-size: %(p13)dpx; color: %(SUB)s; }
.folio-badge { background: %(AMBER_TEXT)s; color: %(ON_AMBER)s; border-radius: 8px; font-size: %(p11)dpx;
  font-weight: 700; min-width: %(p20)dpx; min-height: %(p20)dpx; padding: 0 6px; }
.folio-big { font-family: %(serif)s; font-size: %(p34)dpx; font-weight: 400; color: %(TEXT)s; }
.folio-slab progressbar trough { min-height: 3px; background: %(TROUGH)s; border-radius: 2px;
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
.folio-pill { background: %(SLAB)s; border-radius: 8px; padding: 4px 8px 4px 12px; }
.folio-pill label { color: %(TEXT)s; }
.folio-pill image { color: %(MIST)s; }
.folio-menu-item { min-height: 44px; padding: 0 16px; border: none; box-shadow: none;
  background: transparent; color: %(TEXT)s; font-weight: 600; }
.folio-menu popover contents, popover.folio-menu > contents { background: %(SLAB)s; border-radius: 8px; }
.folio-glyph { min-width: 44px; min-height: 44px; padding: 0; border: none; box-shadow: none;
  background: transparent; color: %(AMBER_TEXT)s; }
.folio-more { color: %(MIST)s; font-size: %(p11)dpx; }
"""

POWER = """
.folio-power-window { background: transparent; }
.folio-power { background: alpha(%(NIGHT)s, 0.88); color: %(TEXT)s; font-family: %(font)s; }
.folio-power-item { background: %(SLAB)s; border-radius: 8px; padding: 10px 26px 10px 10px; border: none;
  box-shadow: none; color: %(TEXT)s; min-width: 220px; }
.folio-power-item:active { background: %(RAISED)s; }
.folio-power-round { background: %(RAISED)s; border-radius: 8px; min-width: 52px; min-height: 52px; }
.folio-power-item.danger .folio-power-round { background: %(AMBER)s; color: %(NIGHT)s; }
.folio-power-label { font-size: %(p16)dpx; font-weight: 600; }
.folio-notebook-gap { background: #000000; }
"""


# The classic shell's pieces Folio still runs (FolioShell is duo-shell's Shell): its notification
# banners, volume display, SIM PIN dialog, overview labels and questions, in Folio's palette,
# type and shapes (this stylesheet ranks above duo-shell's).
CLASSIC = """
.banner-card { background-color: %(CARD)s; color: %(TEXT)s; border: 1px solid %(HAIRLINE)s;
  border-radius: 8px; box-shadow: 0 8px 16px %(SHADOW)s; font-family: %(font)s; }
.banner-card.critical { border: 1px solid %(AMBER)s; }
.banner-card .app { color: %(AMBER_TEXT)s; font-weight: 700; }
.banner-card .when { color: %(MIST)s; }
.banner-card .summary { font-weight: 600; color: %(TEXT)s; }
.banner-card .body { color: %(MIST)s; }
.banner-card .actions button { background-color: %(RAISED)s; border-radius: 8px; color: %(TEXT)s; }
.volume-pill { background-color: %(SLAB)s; color: %(TEXT)s; border-radius: 8px; border: none;
  font-family: %(font)s; }
.volume-pill levelbar trough, .volume-pill levelbar block.empty { background-color: %(RAISED)s; }
.volume-pill levelbar block.filled { background-color: %(TIDE_LIGHT)s; }
.duo-overview-labels .card-label { color: %(TEXT)s; font-family: %(font)s; font-weight: 600; }
.duo-sim-pin .sim-sheet { background-color: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s;
  border-radius: 8px; }
.duo-sim-pin button.key { background-color: %(SLAB)s; color: %(TEXT)s; border: none; }
.duo-sim-pin button.key.ok { background-color: %(TIDE)s; color: #FFFFFF; }
.duo-confirm .confirm-card { background-color: %(SLAB)s; color: %(TEXT)s; border-radius: 8px;
  font-family: %(font)s; }
.duo-confirm .confirm-buttons button { border-radius: 8px; }
"""


def _values() -> dict:
    values = {
        n: getattr(tokens, n)
        for n in dir(tokens)
        if n.isupper() and isinstance(getattr(tokens, n), str)
    }
    values["font"] = FONT
    values["serif"] = SERIF
    # shades of the interface's colours the stylesheet needs (light or dark)
    values["SUB"] = tokens.mix(tokens.TEXT, tokens.MIST, 0.4)
    values["TROUGH"] = tokens.mix(tokens.SLAB, tokens.TEXT, 0.12)
    values["ON_AMBER"] = "#FFFFFF" if tokens.is_light() else "#1B1405"
    # cards: paper on a light ground with a hairline (design E), Night's slabs on a dark one
    light = tokens.is_light()
    values["CARD"] = tokens.RAISED if light else tokens.SLAB
    values["HAIRLINE"] = tokens.mix(values["CARD"], tokens.TEXT, 0.08)
    values["SHADOW"] = "rgba(0, 0, 0, %s)" % ("0.10" if light else "0.45")
    values["SHADOW_SOFT"] = "rgba(0, 0, 0, %s)" % ("0.05" if light else "0")
    for size in (8, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 26, 34, 48, 64):
        values["p%d" % size] = px(size)
    return values


def css() -> str:
    values = _values()
    return (JOURNAL + TODAY + BAR + POWER + CLASSIC) % values
