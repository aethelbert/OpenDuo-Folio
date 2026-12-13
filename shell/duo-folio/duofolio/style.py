"""Folio's stylesheet, built from the theme so colours, type and materials live in one place.

`css()` joins the sections of each view (Journal, Today, bar); mockup px are
turned into logical px with `tokens.px`. `%(button)s` and the like are the theme's materials
(material.py), `%(corner)dpx` its corners, `%(font)s` its text and `%(d24)s` its display type
(the date, the clock, big numbers) where the mockup says 24.
"""

from . import material, tokens
from .tokens import px

# Where Folio's stylesheet stands for GTK: above ~/.config/gtk-4.0/gtk.css (800), which is the
# apps' look (theme.py), and above duo-shell's (801).
PRIORITY = 802

JOURNAL = """
.folio-journal { background: %(PAPER)s; color: %(INK)s; font-family: %(font)s; }
.folio-page-title { %(d24)s color: %(INK)s;
  font-feature-settings: "lnum"; }
.folio-date { font-size: %(p12)dpx; color: %(PAPER_DIM)s; }
.folio-canvas { border-radius: %(corner)dpx; %(canvas)s }
.folio-tool { min-width: 44px; min-height: 44px; padding: 0; border-radius: %(corner)dpx; border: none;
  background: transparent; box-shadow: none; color: %(INK)s; }
.folio-tool:checked { %(pressed)s }
.folio-tool:disabled { opacity: 0.35; }
.folio-dot { min-width: %(p26)dpx; min-height: %(p26)dpx; padding: 0; border-radius: %(corner)dpx;
  border: 3px solid %(PAPER)s; box-shadow: none; margin: 0 2px; }
.folio-dot:checked { box-shadow: 0 0 0 2px %(INK)s; }
.folio-dot-ink { background: %(INK_SHOWN)s; }
.folio-dot-amber { background: %(AMBER_SHOWN)s; }
.folio-dot-tide { background: %(TIDE_SHOWN)s; }
.folio-chip { min-height: 44px; padding: 0 16px; border-radius: %(corner)dpx;
  font-weight: 600; %(on)s }
.folio-chip-quiet { %(button)s }
.folio-confirm { font-size: %(p13)dpx; font-weight: 600; color: %(INK)s; }
.folio-glance { border-radius: %(corner)dpx; padding: %(p8)dpx %(p12)dpx; %(button)s }
.folio-glance-label { font-size: %(p11)dpx; font-weight: 600;
  color: %(PAPER_DIM)s; }
.folio-glance-label.next { color: %(TIDE_LIGHT)s; }
.folio-glance-value { font-size: %(p13)dpx; color: %(INK)s; }
.folio-glance-empty { color: %(PAPER_DIM)s; }
.folio-glance .folio-ink-chip { padding: 0; background: transparent; }
.folio-hinge { min-width: 0; min-height: 0; padding: 0; border: none; box-shadow: none;
  background: %(HINGE)s; }
/* the hinge and its tray: rounded on the side away from the edge they lie on */
.folio-hinge, .folio-tray { border-radius: %(corner)dpx; }
.folio-hinge.edge-right, .folio-tray.edge-right { border-top-right-radius: 0;
  border-bottom-right-radius: 0; }
.folio-hinge.edge-left, .folio-tray.edge-left { border-top-left-radius: 0;
  border-bottom-left-radius: 0; }
.folio-hinge.edge-top, .folio-tray.edge-top { border-top-left-radius: 0;
  border-top-right-radius: 0; }
.folio-hinge.edge-bottom, .folio-tray.edge-bottom { border-bottom-left-radius: 0;
  border-bottom-right-radius: 0; }
.folio-hinge-grip { background: alpha(%(INK)s, 0.32); border-radius: 2px; }
.folio-hinge-dot { background: %(TIDE)s; border-radius: %(corner)dpx; min-width: %(p8)dpx;
  min-height: %(p8)dpx; }
.folio-tray { padding: %(p10)dpx %(p12)dpx; %(sheet)s }
.folio-tray-label { font-size: %(p12)dpx; font-weight: 600;
  color: %(PAPER_DIM)s; }
.folio-tray-when { font-size: %(p11)dpx; font-weight: 600; color: %(PAPER_TIDE)s; }
.folio-tray-text { font-size: %(p13)dpx; color: %(INK)s; }
.folio-tray-empty { font-size: %(p13)dpx; color: %(PAPER_DIM)s; }
.folio-tray .folio-tool { min-width: 36px; min-height: 36px; }
.folio-place { min-height: 36px; padding: 0 12px; border-radius: %(corner)dpx; font-weight: 600;
  %(on)s }
"""

TODAY = """
.folio-day, .folio-agenda-row, .folio-clipping { margin: %(reach)dpx; }
.folio-today { background: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s; }
.folio-clock { %(d48)s color: %(TEXT)s;
  font-feature-settings: "lnum", "tnum"; }
.folio-today.wide .folio-clock { %(d64)s }
.folio-dateline { font-size: %(p14)dpx; color: %(MIST)s; }
.folio-event-dot { background: %(TIDE)s; border-radius: %(corner)dpx; min-width: 7px; min-height: 7px; }
.folio-event { font-size: %(p13)dpx; color: %(TEXT)s; }
.folio-tab { min-height: 0; padding: %(p6)dpx %(p12)dpx; border-radius: %(corner)dpx; font-size: %(p13)dpx;
  font-weight: 500; %(button)s }
.folio-tab:checked { %(on)s }
.folio-section { font-size: %(p12)dpx; font-weight: 600; color: %(MIST)s; }
.folio-empty { font-size: %(p13)dpx; color: %(MIST)s; }
.folio-ink-chip { background: %(PAPER)s; border-radius: %(corner)dpx; padding: 4px; }
.folio-struck { opacity: 0.4; }
.folio-past { opacity: 0.5; }
.folio-tick { min-width: 40px; min-height: 40px; padding: 0; border-radius: %(corner)dpx;
  %(button)s }
.folio-tick image { color: %(TIDE_LIGHT)s; }
.folio-day { padding: %(p8)dpx %(p12)dpx; border-radius: %(corner)dpx; border: 1px solid alpha(%(TEXT)s, 0.08);
  background: transparent; box-shadow: none; color: %(TEXT)s; }
.folio-day.selected { %(card)s }
.folio-day-dow { font-size: %(p11)dpx; font-weight: 600; color: %(MIST)s; }
.folio-day-num { %(d26)s color: %(TEXT)s;
  font-feature-settings: "lnum"; }
.folio-day-title { font-size: %(p14)dpx; font-weight: 500; color: %(TEXT)s; }
.folio-agenda-row { border-radius: %(corner)dpx;
  padding: %(p8)dpx %(p8)dpx %(p8)dpx %(p12)dpx; %(card)s }
.folio-agenda-time { font-size: %(p13)dpx; font-weight: 600; color: %(TIDE_LIGHT)s; }
.folio-agenda-text { font-size: %(p14)dpx; color: %(TEXT)s; }
.folio-clip { min-width: %(p32)dpx; min-height: %(p32)dpx; padding: 0; border-radius: %(corner)dpx;
  %(button)s }
.folio-clip-wide { min-height: 36px; padding: 0 10px; border-radius: %(corner)dpx;
  font-size: %(p12)dpx; font-weight: 600; %(button)s }
/* in the hinge: the accent, at once (no fade: the tap's answer) */
.folio-clip, .folio-clip-wide { transition: none; }
.folio-clip.clipped, .folio-clip-wide.clipped { %(on)s }
.folio-clipping { border-radius: %(corner)dpx; padding: %(p8)dpx; %(card)s }
.folio-clipping-ink { background: %(PAPER)s; border-radius: %(corner)dpx; }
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
.folio-pill { background: %(SLAB)s; border-radius: %(corner)dpx; padding: 4px 8px 4px 12px; }
.folio-pill label { color: %(TEXT)s; }
.folio-pill image { color: %(MIST)s; }
.folio-menu-item { min-height: 44px; padding: 0 16px; border: none; box-shadow: none;
  background: transparent; color: %(TEXT)s; font-weight: 600; }
.folio-menu popover contents, popover.folio-menu > contents { background: %(SLAB)s; border-radius: %(corner)dpx; }
.folio-glyph { min-width: 44px; min-height: 44px; padding: 0; border: none; box-shadow: none;
  background: transparent; color: %(AMBER_TEXT)s; }
.folio-more { color: %(MIST)s; font-size: %(p11)dpx; }
"""

POWER = """
.folio-power-window { background: transparent; }
.folio-power { background: alpha(%(NIGHT)s, 0.88); color: %(TEXT)s; font-family: %(font)s; }
.folio-power-item { border-radius: %(corner)dpx; padding: 10px 26px 10px 10px; min-width: 220px;
  %(button)s }
.folio-power-item:active { %(pressed)s }
.folio-power-round { background: alpha(%(TEXT)s, 0.08); border-radius: %(corner)dpx; min-width: 52px; min-height: 52px; }
.folio-power-item.danger .folio-power-round { background: %(AMBER)s; color: %(ON_AMBER)s; }
.folio-power-label { font-size: %(p16)dpx; font-weight: 600; }
.folio-notebook-gap { background: #000000; }
"""


# The classic shell's pieces Folio still runs (FolioShell is duo-shell's Shell): its notification
# banners, volume display, SIM PIN dialog, overview labels and questions, in Folio's palette,
# type and shapes (this stylesheet ranks above duo-shell's).
CLASSIC = """
.banner-card { border-radius: %(corner)dpx; font-family: %(font)s; %(sheet)s }
.banner-card.critical { border: 1px solid %(AMBER)s; }
.banner-card .app { color: %(AMBER_TEXT)s; font-weight: 700; }
.banner-card .when { color: %(MIST)s; }
.banner-card .summary { font-weight: 600; color: %(TEXT)s; }
.banner-card .body { color: %(MIST)s; }
.banner-card .actions button { border-radius: %(corner)dpx; %(button)s }
.volume-pill { border-radius: %(corner)dpx; font-family: %(font)s; %(sheet)s }
.volume-pill levelbar trough, .volume-pill levelbar block.empty { background-color: %(TROUGH)s; }
.volume-pill levelbar block.filled { background-color: %(TIDE_LIGHT)s; }
.duo-overview-labels .card-label { color: %(TEXT)s; font-family: %(font)s; font-weight: 600; }
.duo-sim-pin .sim-sheet { background-color: %(NIGHT)s; color: %(TEXT)s; font-family: %(font)s;
  border-radius: %(corner)dpx; }
.duo-sim-pin button.key { %(button)s }
.duo-sim-pin button.key.ok { %(on)s }
.duo-confirm .confirm-card { border-radius: %(corner)dpx; font-family: %(font)s; %(sheet)s }
.duo-confirm .confirm-buttons button { border-radius: %(corner)dpx; %(button)s }
"""


def font(family: str) -> str:
    """`family` as a stylesheet's font-family, with what stands in for it."""
    other = "serif" if "Garamond" in family else "sans-serif"
    return '"%s", "DejaVu Sans", %s' % (family, other)


def _values() -> dict:
    look = tokens.LOOK
    values = {
        n: getattr(tokens, n)
        for n in dir(tokens)
        if n.isupper() and isinstance(getattr(tokens, n), str)
    }
    values["font"] = font(look.font)
    values["corner"] = look.corner
    values["reach"] = material.REACH.get(look.theme, 0)
    shades = material.shades(look.theme, values)
    values.update(material.skins(look.theme, shades))
    values["TROUGH"] = tokens.mix(tokens.SLAB, tokens.TEXT, 0.12)
    # Classic writes in a well; elsewhere the page's own paper is enough
    values["canvas"] = (
        "padding: 2px; " + material.skins("classic", shades)["well"]
        if look.theme == "classic"
        else ""
    )
    # the pens' swatches, as their ink shows; the hinge's strip on the page
    values["INK_SHOWN"] = tokens.ink_shown(tokens.PEN_INK)
    values["AMBER_SHOWN"] = tokens.ink_shown(tokens.INK_AMBER)
    values["TIDE_SHOWN"] = tokens.ink_shown(tokens.INK_TIDE)
    values["HINGE"] = tokens.mix(tokens.PAPER, tokens.INK, 0.1)
    for size in (6, 8, 10, 11, 12, 13, 14, 15, 16, 18, 20, 22, 24, 26, 32, 34, 48, 64):
        values["p%d" % size] = px(size)
    for size in (24, 26, 48, 64):
        values["d%d" % size] = "font-family: %s; font-size: %dpx; font-weight: %d;" % (
            font(look.display),
            round(px(size) * look.display_scale),
            look.display_weight,
        )
    return values


def css() -> str:
    values = _values()
    return (JOURNAL + TODAY + BAR + POWER + CLASSIC) % values
