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
.folio-today.wide .folio-weekday { font-size: %(p48)dpx; }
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
.folio-shade-time { font-size: %(p48)dpx; font-weight: 300; }
.folio-shade-date { font-size: %(p13)dpx; font-weight: 600; color: %(MIST)s; }
.folio-drawer-heading { font-size: %(p11)dpx; }
.folio-quick { min-height: 58px; min-width: 58px; padding: 0; border-radius: 18px; background: %(SLAB)s;
  color: %(TEXT)s; border: none; box-shadow: none; }
.folio-quick image { -gtk-icon-size: 20px; }
.folio-quick.on { background: %(TIDE_LIGHT)s; color: %(NIGHT)s; }
.folio-quick.accent { background: %(AMBER)s; color: %(NIGHT)s; }
.folio-quick:disabled { opacity: 0.4; }
.folio-pill-outline { border-radius: 999px; border: 1px solid alpha(%(MIST)s, 0.35); background: transparent;
  color: %(TEXT)s; padding: 4px 14px; box-shadow: none; font-weight: 600; font-size: %(p13)dpx; }
.folio-pill-outline:checked { background: %(TIDE)s; border-color: %(TIDE)s; }
.folio-card { background: %(SLAB)s; border-radius: 18px; padding: 12px 14px; }
.folio-plain { background: transparent; border: none; box-shadow: none; padding: 0; color: %(TEXT)s; }
.folio-note-app { font-size: %(p12)dpx; font-weight: 700; color: %(AMBER_TEXT)s; }
.folio-note-summary { font-size: %(p15)dpx; font-weight: 500; color: %(TEXT)s; }
.folio-dim-small { font-size: %(p11)dpx; color: %(MIST)s; }
.folio-dismiss { min-width: 28px; min-height: 28px; padding: 0; background: transparent; border: none;
  box-shadow: none; color: %(MIST)s; }
.folio-action { border-radius: 12px; background: %(RAISED)s; color: %(TEXT)s; border: none; box-shadow: none;
  padding: 6px 14px; font-weight: 600; font-size: %(p13)dpx; }
.folio-art { background: %(AMBER)s; border-radius: 12px; }
.folio-media-bar progress { background: %(TIDE_LIGHT)s; border-radius: 2px; min-height: 4px; }
.folio-media-bar trough { background: %(RAISED)s; border-radius: 2px; min-height: 4px; border: none; }
.folio-round, .folio-round-small { border-radius: 14px; background: %(RAISED)s; color: %(TEXT)s; border: none;
  box-shadow: none; min-width: 44px; min-height: 44px; padding: 0; }
.folio-brightness { background: %(RAISED)s; border-radius: 16px; padding: 8px 12px; min-height: 40px;
  color: %(TEXT)s; font-weight: 600; }
.folio-brightness scale trough { background: %(SLAB)s; background-image: none; border: none;
  min-height: 6px; border-radius: 3px; }
.folio-brightness scale highlight { background: %(TIDE_LIGHT)s; border-radius: 3px; }
.folio-setting { min-height: 64px; border-radius: 16px; background: %(SLAB)s; color: %(TEXT)s; border: none;
  box-shadow: none; padding: 8px 12px; }
.folio-setting.on { background: %(TIDE_LIGHT)s; color: %(NIGHT)s; }
.folio-setting.accent { background: %(AMBER)s; color: %(NIGHT)s; }
.folio-setting:disabled { opacity: 0.45; }
.folio-setting-title { font-size: %(p14)dpx; font-weight: 600; }
.folio-setting-sub { font-size: %(p11)dpx; opacity: 0.8; }
.folio-dim { color: %(MIST)s; }
.folio-text-button { color: %(TIDE_LIGHT)s; background: transparent; border: none; box-shadow: none;
  font-weight: 700; }
.folio-power-window { background: transparent; }
.folio-power { background: alpha(%(NIGHT)s, 0.88); color: %(TEXT)s; font-family: %(font)s; }
.folio-power-item { background: %(SLAB)s; border-radius: 22px; padding: 10px 26px 10px 10px; border: none;
  box-shadow: none; color: %(TEXT)s; min-width: 220px; }
.folio-power-item:active { background: %(RAISED)s; }
.folio-power-round { background: %(RAISED)s; border-radius: 999px; min-width: 52px; min-height: 52px; }
.folio-power-item.danger .folio-power-round { background: %(AMBER)s; color: %(NIGHT)s; }
.folio-power-label { font-size: %(p16)dpx; font-weight: 600; }
.folio-notebook-gap { background: #000000; }
.folio-search { background: %(SLAB)s; color: %(TEXT)s; border-radius: 14px; min-height: 44px;
  border: none; box-shadow: none; padding: 0 12px; }
.folio-handle-window { background: transparent; }
/* Folio's keyboard: its parts draw themselves (a floating one rounded), its room nothing. */
.folio-keys-window, .folio-keys-room { background: transparent; }
.folio-app-handle { background: alpha(%(MIST)s, 0.75); border-radius: 3px;
  box-shadow: 0 0 3px rgba(0, 0, 0, 0.35); }
"""


# The classic shell's pieces Folio still runs (FolioShell is duo-shell's Shell): its notification
# banners, volume display, SIM PIN dialog, overview labels and questions, in Folio's palette,
# type and shapes (this stylesheet ranks above duo-shell's).
CLASSIC = """
.banner-card { background-color: %(SLAB)s; color: %(TEXT)s; border: none; border-radius: 18px;
  box-shadow: 0 8px 22px rgba(0, 0, 0, 0.45); font-family: %(font)s; }
.banner-card.critical { border: 1px solid %(AMBER)s; }
.banner-card .app { color: %(AMBER_TEXT)s; font-weight: 700; }
.banner-card .when { color: %(MIST)s; }
.banner-card .summary { font-weight: 600; color: %(TEXT)s; }
.banner-card .body { color: %(MIST)s; }
.banner-card .actions button { background-color: %(RAISED)s; border-radius: 12px; color: %(TEXT)s; }
.volume-pill { background-color: %(SLAB)s; color: %(TEXT)s; border-radius: 18px; border: none;
  font-family: %(font)s; }
.volume-pill levelbar trough, .volume-pill levelbar block.empty { background-color: %(RAISED)s; }
.volume-pill levelbar block.filled { background-color: %(TIDE_LIGHT)s; }
.duo-overview-labels .card-label { color: %(TEXT)s; font-family: %(font)s; font-weight: 600; }
.duo-sim-pin .sim-sheet { background-color: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s;
  border-radius: 24px; }
.duo-sim-pin button.key { background-color: %(SLAB)s; color: %(TEXT)s; border: none; }
.duo-sim-pin button.key.ok { background-color: %(TIDE)s; color: #FFFFFF; }
.duo-confirm .confirm-card { background-color: %(SLAB)s; color: %(TEXT)s; border-radius: 22px;
  font-family: %(font)s; }
.duo-confirm .confirm-buttons button { border-radius: 12px; }
"""


def _values() -> dict:
    values = {
        n: getattr(tokens, n)
        for n in dir(tokens)
        if n.isupper() and isinstance(getattr(tokens, n), str)
    }
    values["font"] = FONT
    for size in (8, 10, 11, 12, 13, 14, 15, 16, 20, 22, 26, 34, 48, 64):
        values["p%d" % size] = px(size)
    return values


def css() -> str:
    values = _values()
    return (JOURNAL + TODAY + BAR + DRAWERS + CLASSIC) % values
