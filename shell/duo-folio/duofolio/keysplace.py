"""Where Folio's keyboard goes, in which mode, and how its handles change it (pure).

The owner's design, after SwiftKey and Gboard on foldables and the iPad's split keyboard (the
iPhone Duo's in landscape):

- **Full**: along the bottom of the screen typed on (stacked: the whole lower screen, at first).
- **Split**: where two thumbs have room (a wide screen: one screen on its side, or the lower of
  stacked screens) one keyboard across the width, its halves' keys at the far left and far
  right under the thumbs (keysmodel.split_rows), the keyboard's background
  joining them through the middle; side by side, a half at the bottom of each screen. Not on a
  tall single screen.
- The keys as Samsung's keyboard on the Galaxy Z Fold (keysmodel), the number row over them
  unless turned off (`Settings.numbers`); docked at the bottom, a strip under the keys keeps the
  handle (the swipe-up cue) in view, as on the Fold.
- **Float**: a compact keyboard over the app, moved by its grab bar, sized from its corner.
- **Resize** (Full and Split): the top edge sets the height, the bottom edge lifts it off the
  bottom, the left and right edges pull it in; Split's inner edges set the halves' width.
- **Move** (any mode): a docked keyboard goes up off the bottom and sideways keeping its width;
  a floating one goes anywhere on its screen (its grab bar and toolbar move it at any time).

The mode and the adjustments are kept for each way the phone is held (`Settings`).
"""

import json
import pathlib
from dataclasses import asdict, dataclass, fields, replace

FULL = "full"
SPLIT = "split"
FLOAT = "float"

TALL = "tall"  # one screen, upright
WIDE = "wide"  # one screen on its side
BOOK = "book"  # two screens side by side
STACKED = "stacked"  # two screens one above the other

MIN_HEIGHT = 0.22  # of the screen's height
MAX_HEIGHT = 1.0
MIN_WIDTH_SHARE = 0.45  # Full keeps at least this much of the width
MIN_HALF, MAX_HALF = 0.2, 0.48  # a split half's share of a wide screen
MAX_LIFT = 0.5  # the bottom edge lifts it at most half the screen
FLOAT_MIN_W = 260
FLOAT_ASPECT = 0.55  # a floating keyboard's keys: this high for its width
BAR_H = 40  # the toolbar (keysmodel.BAR_H)
GRAB_H = 22  # a floating keyboard's grab bar, under its keys
FLOAT_GAP = 24  # a new floating keyboard's distance from the bottom
# Docked at the bottom, the keyboard keeps a strip under its keys for the handle (the swipe-up
# cue), as on the Fold: the shell's handle window's height (app.HandleWindow, tokens.px(16)).
NAV_H = 20


@dataclass
class Tweak:
    """The adjustments of one way of holding the phone."""

    height: float = 0.4  # share of the screen's height
    bottom: float = 0.0  # lifted off the bottom (px)
    left: float = 0.0  # pulled in from the left (px)
    right: float = 0.0  # ... from the right
    half: float = 0.3  # Split on a wide screen: a half's share of the width
    fx: float = -1.0  # Float: where (px, the screen's own; -1: low in the middle)
    fy: float = -1.0
    fw: float = 0.0  # Float: how wide (0: the default)


@dataclass(frozen=True)
class Surface:
    """The keyboard, or a half of it, on one screen (logical px, the screen's own)."""

    output: str
    x: int
    y: int
    w: int
    h: int
    half: str  # all; split (both halves, joined); left, right (a half on each screen)
    floating: bool
    hide: bool  # its toolbar has the put-away button
    menu: bool  # ... and the menu (modes, resize)
    split_w: int = 0  # split: each half's keys, this wide at either end
    nav: int = 0  # the handle's strip under the keys (docked at the bottom)


def context(panels: list) -> str:
    if len(panels) >= 2:
        a, b = panels[0], panels[1]
        return STACKED if abs(b.y - a.y) > abs(b.x - a.x) else BOOK
    if panels and panels[0].w > panels[0].h:
        return WIDE
    return TALL


def modes(ctx: str) -> list:
    return [FULL, FLOAT] if ctx == TALL else [FULL, SPLIT, FLOAT]


def default_tweak(ctx: str) -> Tweak:
    return Tweak(height={STACKED: 1.0, WIDE: 0.45}.get(ctx, 0.4))


def _clamp(v, lo, hi):
    return max(lo, min(hi, v))


def _height(t: Tweak, panel_h: int) -> int:
    h = round(panel_h * _clamp(t.height, MIN_HEIGHT, MAX_HEIGHT))
    return max(1, min(h, panel_h - round(t.bottom)))


def float_size(t: Tweak, panel_w: int) -> tuple:
    w = round(t.fw) if t.fw > 0 else round(min(panel_w * 0.9, 380))
    w = int(_clamp(w, min(FLOAT_MIN_W, panel_w), panel_w))
    return w, round(w * FLOAT_ASPECT) + BAR_H + GRAB_H


def surfaces(panels: list, focus: str | None, mode: str, t: Tweak) -> tuple:
    """The keyboard's surfaces over the lit `panels` (keysmodel.Panel), typing on `focus`, and
    the room it takes at each screen's bottom (the app shrinks above it)."""
    if not panels:
        return [], {}
    ctx = context(panels)
    if mode not in modes(ctx):
        mode = FULL
    if ctx == STACKED:
        here = max(panels[:2], key=lambda p: p.y)
    elif ctx == BOOK:
        here = next((p for p in panels[:2] if p.name == focus), panels[0])
    else:
        here = panels[0]
    if mode == FLOAT:
        w, h = float_size(t, here.w)
        x = round(t.fx) if t.fx >= 0 else round((here.w - w) / 2)
        y = round(t.fy) if t.fy >= 0 else here.h - h - FLOAT_GAP
        x, y = int(_clamp(x, 0, here.w - w)), int(_clamp(y, 0, max(0, here.h - h)))
        return [Surface(here.name, x, y, w, h, "all", True, True, True)], {}
    bottom = round(_clamp(t.bottom, 0, 10_000))
    nav = NAV_H if bottom == 0 else 0
    if mode == SPLIT and ctx == BOOK:
        a, b = sorted(panels[:2], key=lambda p: p.x)
        out, room = [], {}
        for p, half, x, w in (
            (a, "left", round(t.left), a.w - round(t.left)),
            (b, "right", 0, b.w - round(t.right)),
        ):
            h = _height(t, p.h)
            out.append(
                Surface(
                    p.name,
                    x,
                    p.h - bottom - h,
                    w,
                    h,
                    half,
                    False,
                    half == "left",
                    half == "right",
                    0,
                    nav,
                )
            )
            room[p.name] = h + bottom
        return out, room
    h = _height(t, here.h)
    y = here.h - bottom - h
    w = here.w - round(t.left) - round(t.right)
    if mode == SPLIT:
        hw = min(round(here.w * _clamp(t.half, MIN_HALF, MAX_HALF)), w // 2)
        s = Surface(here.name, round(t.left), y, w, h, "split", False, True, True, hw, nav)
        return [s], {here.name: h + bottom}
    return [Surface(here.name, round(t.left), y, w, h, "all", False, True, True, 0, nav)], {
        here.name: h + bottom
    }


def drag(
    t: Tweak, mode: str, handle: str, dx: float, dy: float, panel_w: int, panel_h: int
) -> Tweak:
    """`t` after the handle `handle` was dragged by (dx, dy) (px, down and right +), within limits."""
    if handle == "top":
        h = panel_h * t.height - dy
        return replace(t, height=_clamp(h / panel_h, MIN_HEIGHT, MAX_HEIGHT))
    if handle == "bottom":
        return replace(t, bottom=_clamp(t.bottom - dy, 0, panel_h * MAX_LIFT))
    room = panel_w * (1 - MIN_WIDTH_SHARE)
    if handle == "left":
        return replace(t, left=_clamp(t.left + dx, 0, max(0, room - t.right)))
    if handle == "right":
        return replace(t, right=_clamp(t.right - dx, 0, max(0, room - t.left)))
    if handle in ("inner-left", "inner-right"):
        sign = 1 if handle == "inner-left" else -1
        return replace(t, half=_clamp((panel_w * t.half + sign * dx) / panel_w, MIN_HALF, MAX_HALF))
    if handle == "move" and mode != FLOAT:
        shift = _clamp(dx, -t.left, t.right)
        return replace(
            t,
            bottom=_clamp(t.bottom - dy, 0, panel_h * MAX_LIFT),
            left=t.left + shift,
            right=t.right - shift,
        )
    if handle == "move":
        w, h = float_size(t, panel_w)
        x = t.fx if t.fx >= 0 else (panel_w - w) / 2
        y = t.fy if t.fy >= 0 else panel_h - h - FLOAT_GAP
        return replace(
            t, fx=_clamp(x + dx, 0, panel_w - w), fy=_clamp(y + dy, 0, max(0, panel_h - h))
        )
    if handle == "corner":
        w, _h = float_size(t, panel_w)
        return replace(t, fw=_clamp(w + dx, min(FLOAT_MIN_W, panel_w), panel_w))
    return t


class Settings:
    """The mode and the adjustments for each way of holding the phone."""

    def __init__(self, contexts: dict, numbers: bool = True):
        self.contexts = contexts
        self.numbers = numbers  # the number row over the letters (everywhere)

    @classmethod
    def load(cls, data: dict) -> "Settings":
        contexts = {}
        names = {f.name for f in fields(Tweak)}
        for ctx, entry in ((data or {}).get("contexts") or {}).items():
            if ctx not in (TALL, WIDE, BOOK, STACKED) or not isinstance(entry, dict):
                continue
            mode = entry.get("mode") if entry.get("mode") in modes(ctx) else FULL
            tweak = default_tweak(ctx)
            for k, v in (entry.get("tweak") or {}).items():
                if k in names and isinstance(v, (int, float)):
                    setattr(tweak, k, float(v))
            contexts[ctx] = {"mode": mode, "tweak": tweak}
        numbers = (data or {}).get("numbers")
        return cls(contexts, numbers if isinstance(numbers, bool) else True)

    def dump(self) -> dict:
        return {
            "contexts": {
                ctx: {"mode": e["mode"], "tweak": asdict(e["tweak"])}
                for ctx, e in self.contexts.items()
            },
            "numbers": self.numbers,
        }

    def _entry(self, ctx: str) -> dict:
        return self.contexts.setdefault(ctx, {"mode": FULL, "tweak": default_tweak(ctx)})

    def mode(self, ctx: str) -> str:
        return self._entry(ctx)["mode"]

    def set_mode(self, ctx: str, mode: str) -> None:
        if mode in modes(ctx):
            self._entry(ctx)["mode"] = mode

    def tweak(self, ctx: str) -> Tweak:
        return replace(self._entry(ctx)["tweak"])

    def set_tweak(self, ctx: str, tweak: Tweak) -> None:
        self._entry(ctx)["tweak"] = replace(tweak)

    def reset(self, ctx: str) -> None:
        self._entry(ctx)["tweak"] = default_tweak(ctx)


SETTINGS = ".config/duo-folio/keyboard.json"


def load(home: pathlib.Path) -> Settings:
    try:
        return Settings.load(json.loads((home / SETTINGS).read_text()))
    except (OSError, ValueError, AttributeError):
        return Settings({})


def save(home: pathlib.Path, settings: Settings) -> None:
    path = home / SETTINGS
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(path.name + ".tmp")
        tmp.write_text(json.dumps(settings.dump()))
        tmp.replace(path)
    except OSError:
        pass
