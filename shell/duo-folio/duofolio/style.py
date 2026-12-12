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
.folio-page-title { font-family: %(serif)s; font-size: %(p24)dpx; font-weight: 400; color: %(INK)s;
  font-feature-settings: "lnum"; }
.folio-date { font-size: %(p12)dpx; color: %(PAPER_DIM)s; }
.folio-canvas { border-radius: 8px; }
.folio-tool { min-width: 44px; min-height: 44px; padding: 0; border-radius: 8px; border: none;
  background: transparent; box-shadow: none; color: %(INK)s; }
.folio-tool:checked { background: alpha(%(INK)s, 0.12); }
.folio-tool:disabled { opacity: 0.35; }
.folio-dot { min-width: %(p26)dpx; min-height: %(p26)dpx; padding: 0; border-radius: 8px;
  border: 3px solid %(PAPER)s; box-shadow: none; margin: 0 2px; }
.folio-dot:checked { box-shadow: 0 0 0 2px %(INK)s; }
.folio-dot-ink { background: %(INK)s; }
.folio-dot-amber { background: %(INK_AMBER)s; }
.folio-dot-tide { background: %(INK_TIDE)s; }
.folio-chip { min-height: 44px; padding: 0 16px; border-radius: 8px; border: none;
  background: %(INK)s; color: %(PAPER)s; font-weight: 600; box-shadow: none; }
.folio-chip-quiet { background: alpha(%(INK)s, 0.12); color: %(INK)s; }
.folio-confirm { font-size: %(p13)dpx; font-weight: 600; color: %(INK)s; }
.folio-glance { background: %(PAPER_CARD)s; border-radius: 8px; padding: %(p8)dpx %(p12)dpx;
  border: 1px solid alpha(%(INK)s, 0.12); box-shadow: none; color: %(INK)s; }
.folio-glance-label { font-size: %(p10)dpx; font-weight: 600; letter-spacing: 0.08em;
  color: %(PAPER_DIM)s; }
.folio-glance-label.next { color: %(TIDE_LIGHT)s; }
.folio-glance-value { font-size: %(p13)dpx; color: %(INK)s; }
.folio-glance-empty { color: %(PAPER_DIM)s; }
.folio-glance .folio-ink-chip { padding: 0; background: transparent; }
.folio-hinge { min-width: 0; min-height: 0; padding: 0; border: none; box-shadow: none;
  background: %(HINGE)s; }
/* the hinge and its tray: rounded on the side away from the edge they lie on */
.folio-hinge, .folio-tray { border-radius: 8px; }
.folio-hinge.edge-right, .folio-tray.edge-right { border-top-right-radius: 0;
  border-bottom-right-radius: 0; }
.folio-hinge.edge-left, .folio-tray.edge-left { border-top-left-radius: 0;
  border-bottom-left-radius: 0; }
.folio-hinge.edge-top, .folio-tray.edge-top { border-top-left-radius: 0;
  border-top-right-radius: 0; }
.folio-hinge.edge-bottom, .folio-tray.edge-bottom { border-bottom-left-radius: 0;
  border-bottom-right-radius: 0; }
.folio-hinge-grip { background: alpha(%(INK)s, 0.32); border-radius: 2px; }
.folio-hinge-dot { background: %(TIDE)s; border-radius: 8px; min-width: %(p8)dpx;
  min-height: %(p8)dpx; }
.folio-tray { background: %(PAPER_CARD)s; padding: %(p10)dpx %(p12)dpx;
  border: 1px solid alpha(%(INK)s, 0.12); box-shadow: 0 8px 16px rgba(0, 0, 0, 0.10); }
.folio-tray-label { font-size: %(p12)dpx; font-weight: 600; letter-spacing: 0.04em;
  color: %(PAPER_DIM)s; }
.folio-tray-when { font-size: %(p11)dpx; font-weight: 600; color: %(PAPER_TIDE)s; }
.folio-tray-text { font-size: %(p13)dpx; color: %(INK)s; }
.folio-tray-empty { font-size: %(p13)dpx; color: %(PAPER_DIM)s; }
.folio-tray .folio-tool { min-width: 36px; min-height: 36px; }
.folio-place { min-height: 36px; padding: 0 12px; border-radius: 8px; border: none;
  background: %(TIDE)s; color: %(ON_TIDE)s; font-weight: 600; box-shadow: none; }
"""

TODAY = """
.folio-today { background: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s; }
.folio-clock { font-family: %(serif)s; font-size: %(p48)dpx; font-weight: 400; color: %(TEXT)s;
  font-feature-settings: "lnum", "tnum"; }
.folio-today.wide .folio-clock { font-size: %(p64)dpx; }
.folio-dateline { font-size: %(p14)dpx; color: %(MIST)s; }
.folio-event-dot { background: %(TIDE)s; border-radius: 8px; min-width: 7px; min-height: 7px; }
.folio-event { font-size: %(p13)dpx; color: %(TEXT)s; }
.folio-tab { min-height: 0; padding: %(p6)dpx %(p12)dpx; border-radius: 8px; font-size: %(p13)dpx;
  font-weight: 500; background: transparent; border: 1px solid alpha(%(TEXT)s, 0.16);
  color: %(TEXT)s; box-shadow: none; }
.folio-tab:checked { background: %(TEXT)s; color: %(SLAB)s; border-color: %(TEXT)s; }
.folio-section { font-size: %(p11)dpx; font-weight: 600; letter-spacing: 0.08em; color: %(MIST)s; }
.folio-empty { font-size: %(p13)dpx; color: %(MIST)s; }
.folio-ink-chip { background: %(PAPER)s; border-radius: 8px; padding: 4px; }
.folio-struck { opacity: 0.4; }
.folio-past { opacity: 0.5; }
.folio-tick { min-width: 40px; min-height: 40px; padding: 0; border-radius: 8px;
  border: 1px solid %(HAIRLINE)s; background: %(CARD)s; color: %(TIDE_LIGHT)s; box-shadow: none; }
.folio-day { padding: %(p8)dpx %(p12)dpx; border-radius: 8px; border: 1px solid alpha(%(TEXT)s, 0.08);
  background: transparent; box-shadow: none; color: %(TEXT)s; }
.folio-day.selected { background: %(CARD)s; border-color: %(HAIRLINE)s;
  box-shadow: 0 2px 6px %(SHADOW_SOFT)s; }
.folio-day-dow { font-size: %(p10)dpx; font-weight: 600; letter-spacing: 0.06em; color: %(MIST)s; }
.folio-day-num { font-family: %(serif)s; font-size: %(p26)dpx; color: %(TEXT)s;
  font-feature-settings: "lnum"; }
.folio-day-title { font-size: %(p14)dpx; font-weight: 500; color: %(TEXT)s; }
.folio-agenda-row { background: %(CARD)s; border: 1px solid %(HAIRLINE)s; border-radius: 8px;
  padding: %(p8)dpx %(p8)dpx %(p8)dpx %(p12)dpx; }
.folio-agenda-time { font-size: %(p13)dpx; font-weight: 600; color: %(TIDE_LIGHT)s; }
.folio-agenda-text { font-size: %(p14)dpx; color: %(TEXT)s; }
.folio-clip { min-width: %(p32)dpx; min-height: %(p32)dpx; padding: 0; border-radius: 8px;
  border: none; background: %(OFF)s; color: %(TEXT)s; box-shadow: none; }
.folio-clip-wide { min-height: 36px; padding: 0 10px; border-radius: 8px; border: none;
  background: %(OFF)s; color: %(TEXT)s; font-size: %(p12)dpx; font-weight: 600; box-shadow: none; }
/* in the hinge: the accent, at once (no fade: the tap's answer) */
.folio-clip, .folio-clip-wide { transition: none; }
.folio-clip.clipped, .folio-clip-wide.clipped { background: %(TIDE)s; color: %(ON_TIDE)s; }
.folio-clipping { background: %(CARD)s; border: 1px solid %(HAIRLINE)s; border-radius: 8px;
  padding: %(p8)dpx; }
.folio-clipping-ink { background: %(PAPER)s; border-radius: 8px; }
.folio-clipping-title { font-size: %(p12)dpx; font-weight: 600; color: %(TEXT)s; }
.folio-hint-today { font-size: %(p12)dpx; color: %(MIST)s; }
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
.duo-sim-pin button.key.ok { background-color: %(TIDE)s; color: %(ON_TIDE)s; }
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
    # the Journal's own cards and the hinge: on paper, whatever the interface's colours
    values["PAPER_CARD"] = tokens.mix(tokens.WRITING, "#FFFFFF", 0.7)
    values["HINGE"] = tokens.mix(tokens.PAPER, tokens.INK, 0.1)
    for size in (6, 8, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 32, 34, 48, 64):
        values["p%d" % size] = px(size)
    return values


def css() -> str:
    values = _values()
    return (JOURNAL + TODAY + BAR + POWER + CLASSIC) % values
