"""Folio's visual tokens: colours and the mockup-to-logical size scale.

Colours are the mockups' (the Folio design canvas): Night for glancing, Paper
for ink. Sizes in the mockups were drawn at 432x608 per panel; a panel is
538x757 logical px, so a mockup px is 1.245 logical px.
"""

NIGHT = "#0F1526"  # glance surfaces
SLAB = "#1B2440"  # tiles on Night
RAISED = "#263152"  # raised keys, buttons on Night
OFF = "#050810"  # OLED black
PAPER = "#F3EFE6"  # the Journal's sheet
WRITING = "#F7F4EC"  # the Journal's dotted writing area
DOTS = "#D9D1BF"  # its dots
INK = "#1E2B4F"  # text and the default pen
AMBER = "#E0A33A"  # needs you (fills)
AMBER_TEXT = "#F2B54A"  # amber glyphs and text on dark
TIDE = "#2E7D74"  # in progress (fills)
TIDE_LIGHT = "#4FC3B5"  # tide on dark
MIST = "#A3ADC2"  # secondary text on dark
DIM = "#7D879C"  # labels on dark
PAPER_DIM = "#8C8573"  # labels on paper
TEXT = "#EEF1F7"  # text on dark

BAR_HEIGHT = 48  # the shell's bar (exclusive zone); the mockup's smaller bar is drawing scale
MOCKUP_TO_LOGICAL = 1.245


def px(mockup: float) -> int:
    """A size drawn in the mockups, in logical px."""
    return round(mockup * MOCKUP_TO_LOGICAL)
