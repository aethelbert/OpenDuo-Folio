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


def _values() -> dict:
    values = {
        n: getattr(tokens, n)
        for n in dir(tokens)
        if n.isupper() and isinstance(getattr(tokens, n), str)
    }
    values["font"] = FONT
    for size in (11, 12, 22, 26):
        values["p%d" % size] = px(size)
    return values


def css() -> str:
    return JOURNAL % _values()
