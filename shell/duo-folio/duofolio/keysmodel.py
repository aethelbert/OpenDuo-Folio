"""Folio's on-screen keyboard, the pure part: its keys, where it goes, how they are laid out.

As on the Surface Duo's Android (the owner's): over stacked panels the keyboard is the whole
lower panel; side by side it is split, a half at the bottom of each panel, or whole on the
panel being typed on (the owner's choice, kept); on one panel it is the full width along the
bottom. Its bar has a button that puts it away and, side by side, one that splits or joins it;
dragging the bar makes it taller or lower (kept too). The keys go into the seat by their place
(duo-wc's `type_key`): a character key shows what the seat's layout types there.
"""

import json
import pathlib
from dataclasses import dataclass

# evdev codes (linux/input-event-codes.h)
LEFTSHIFT = 42
BACKSPACE = 14
ENTER = 28
SPACE = 57
COMMA = 51
DOT = 52

LETTERS = "letters"
SYMBOLS = "symbols"
SPLIT = "split"
WHOLE = "whole"

# The bar over the keys (logical px): the put-away and split buttons, the handle to drag.
BAR_H = 40
# How much of a panel the keyboard takes (side by side, one panel), at least and at most.
MIN_SHARE = 0.28
MAX_SHARE = 0.6
DEFAULT_SHARE = 0.4
# A row is this many key units wide.
ROW_UNITS = 10


@dataclass(frozen=True)
class Key:
    id: str
    kind: str  # char, shift, backspace, enter, space, page
    code: int = 0
    shifted: bool = False  # typed with Shift held (the symbols page's !, @, # ...)
    units: float = 1.0


def _chars(prefix, codes, shifted=False):
    return [
        Key("%s%02d%s" % (prefix, i + 1, "s" if shifted else ""), "char", c, shifted)
        for i, c in enumerate(codes)
    ]


def rows(page: str) -> list[list[Key]]:
    """The keys of a page, row by row (top first)."""
    to_symbols = Key("symbols", "page", 0, False, 1.5)
    to_letters = Key("letters", "page", 0, False, 1.5)
    bottom = [
        Key("comma", "char", COMMA),
        Key("space", "space", SPACE, False, 5.0),
        Key("dot", "char", DOT),
        Key("enter", "enter", ENTER, False, 1.5),
    ]
    if page == SYMBOLS:
        digits = list(range(2, 12))  # 1 .. 0
        signs = [12, 13, 26, 27, 39, 40, 53, 43, 41]  # - = [ ] ; ' / \ `
        return [
            _chars("ae", digits),
            _chars("ae", digits, shifted=True),
            [*_chars("sy", signs), Key("backspace", "backspace", BACKSPACE)],
            [to_letters, *bottom],
        ]
    return [
        _chars("ad", range(16, 26)),  # q .. p
        _chars("ac", range(30, 39)),  # a .. l
        [
            Key("shift", "shift", LEFTSHIFT, False, 1.5),
            *_chars("ab", range(44, 51)),  # z .. m
            Key("backspace", "backspace", BACKSPACE, False, 1.5),
        ],
        [to_symbols, *bottom],
    ]


def typable(code: int) -> bool:
    """The codes duo-wc's type_key takes (crate::fkeys::typable): what these pages send."""
    char = set(range(2, 14)) | set(range(16, 28)) | set(range(30, 42)) | set(range(43, 54))
    return code in char or code in (LEFTSHIFT, BACKSPACE, ENTER, SPACE, 15, 1)


def label(key: Key, lookup, shift: bool) -> str:
    """What `key` shows: a character key what the seat's layout types there (`lookup(code,
    shifted)`), with Shift when it is in force or the key is a shifted sign."""
    if key.kind == "char":
        return lookup(key.code, key.shifted or shift) or lookup(key.code, False) or ""
    if key.kind == "page":
        return "ABC" if key.id == LETTERS else "?123"
    return {"shift": "⇧", "backspace": "⌫", "enter": "⏎", "space": ""}.get(key.kind, "")


@dataclass(frozen=True)
class Panel:
    name: str
    x: int
    y: int
    w: int
    h: int


@dataclass(frozen=True)
class Piece:
    """The keyboard, or a half of it, on one panel."""

    output: str
    height: int  # logical px, from the panel's bottom
    half: str  # all, left, right
    whole_panel: bool  # stacked: the whole lower panel
    can_split: bool  # side by side: it may be split or joined
    hide: bool  # its bar has the put-away button
    arrange: bool  # its bar has the split / join button


def _clamp(share: float) -> float:
    return min(MAX_SHARE, max(MIN_SHARE, share))


def pieces(panels: list, focus: str | None, arrange: str, share: float) -> list[Piece]:
    """Where the keyboard goes over the lit `panels`, typing on the panel `focus`."""
    if not panels:
        return []
    share = _clamp(share)
    if len(panels) >= 2:
        a, b = sorted(panels[:2], key=lambda p: (p.x, p.y))
        if abs(b.y - a.y) > abs(b.x - a.x):
            lower = max(panels[:2], key=lambda p: p.y)
            return [Piece(lower.name, lower.h, "all", True, False, True, False)]
        if arrange == SPLIT:
            return [
                Piece(a.name, round(a.h * share), "left", False, True, True, False),
                Piece(b.name, round(b.h * share), "right", False, True, False, True),
            ]
        panel = next((p for p in panels[:2] if p.name == focus), a)
        return [Piece(panel.name, round(panel.h * share), "all", False, True, True, True)]
    panel = panels[0]
    return [Piece(panel.name, round(panel.h * share), "all", False, False, True, False)]


def share_after_drag(height: float, dy: float, panel_h: float) -> float:
    """The keyboard `height` high, its bar dragged by `dy` (down +): its new share of the panel."""
    return _clamp((height - dy) / max(1.0, panel_h))


@dataclass(frozen=True)
class Laid:
    key: Key
    x: float
    y: float
    w: float
    h: float


def lay_out(page_rows: list, width: float, height: float, half: str) -> list[Laid]:
    """The keys in a keyboard (or half) `width` x `height`, below its bar. A whole row is
    centred across the width; split, each row is cut at its middle and each half spreads over
    its own panel (a key across the middle, the space bar, has a part on each)."""
    row_h = (height - BAR_H) / max(1, len(page_rows))
    out = []
    for r, row in enumerate(page_rows):
        total = sum(k.units for k in row)
        y = BAR_H + r * row_h
        spans, a = [], 0.0
        for key in row:
            spans.append((key, a, a + key.units))
            a += key.units
        if half == "all":
            unit = width / ROW_UNITS
            x0 = (width - total * unit) / 2
            out.extend(Laid(k, x0 + s * unit, y, (e - s) * unit, row_h) for k, s, e in spans)
            continue
        middle = total / 2
        unit = width / (ROW_UNITS / 2)
        for key, s, e in spans:
            if half == "left":
                s2, e2 = s, min(e, middle)
                x = width - (middle - s2) * unit  # the row's middle at the panel's inner edge
            else:
                s2, e2 = max(s, middle), e
                x = (s2 - middle) * unit
            if e2 - s2 > 1e-9:
                out.append(Laid(key, x, y, (e2 - s2) * unit, row_h))
    return out


def key_at(laid: list[Laid], x: float, y: float) -> Laid | None:
    """The key under (x, y), keyboard-local."""
    for k in laid:
        if k.x <= x < k.x + k.w and k.y <= y < k.y + k.h:
            return k
    return None


def stacked_moves(windows: list, lower: str, upper: str, typing) -> list[tuple]:
    """Over stacked panels the keyboard is the lower panel: the window typed in (`typing`, its
    id) goes up meanwhile if it is there (or spanned). Only that one: moving another would take
    the keyboard focus from it. (id, where to, where back), for duo-wc's move_window."""
    for w in windows:
        if w.get("id") != typing or typing is None or w.get("minimized"):
            continue
        placement = w.get("placement")
        if placement == "span":
            return [(w["id"], upper, "span")]
        if isinstance(placement, dict) and placement.get("output") == lower:
            return [(w["id"], upper, lower)]
    return []


# Shift tapped twice within this long (s) stays on (caps) until tapped again.
DOUBLE_TAP_S = 0.4


class Typist:
    """What the keys type (the key events for duo-wc's type_key) and the keyboard's own
    state: the page, Shift. Shift tapped once capitalises the next character only; tapped
    twice quickly it stays on until tapped again. A shifted sign (the symbols page's !, @ ...)
    is typed with Shift held. Every other key goes down and up as the finger does, so the app
    repeats a held one (Backspace) as it would a hardware key's."""

    def __init__(self):
        self.page = LETTERS
        self.shift = False
        self.caps = False
        self._last_shift = None
        self._down: dict = {}  # key id -> the codes sent down for it, in order

    def press(self, key: Key, now: float) -> list[tuple]:
        if key.kind in ("shift", "page"):
            return []
        codes = []
        if key.kind == "char" and (key.shifted or (self.shift and self.page == LETTERS)):
            codes.append(LEFTSHIFT)
        codes.append(key.code)
        self._down[key.id] = codes
        return [(c, True) for c in codes]

    def release(self, key: Key, now: float) -> list[tuple]:
        if key.kind == "shift":
            if (
                self.shift
                and not self.caps
                and self._last_shift is not None
                and (now - self._last_shift < DOUBLE_TAP_S)
            ):
                self.caps = True
            elif self.shift:
                self.shift = self.caps = False
            else:
                self.shift = True
            self._last_shift = now
            return []
        if key.kind == "page":
            self.page = LETTERS if key.id == LETTERS else SYMBOLS
            return []
        codes = self._down.pop(key.id, [])
        if key.kind == "char" and self.shift and not self.caps and self.page == LETTERS:
            self.shift = False
        return [(c, False) for c in reversed(codes)]

    def release_all(self) -> list[tuple]:
        out = [(c, False) for codes in self._down.values() for c in reversed(codes)]
        self._down.clear()
        return out


# What a character key shows when the seat's keymap cannot be read (US).
_US = dict(zip(range(16, 26), "qwertyuiop"))
_US.update(zip(range(30, 39), "asdfghjkl"))
_US.update(zip(range(44, 51), "zxcvbnm"))
_US.update(zip(range(2, 12), "1234567890"))
_US.update(dict(zip([12, 13, 26, 27, 39, 40, 53, 43, 41, 51, 52], "-=[];'/\\`,.")))
_US_SHIFT = dict(zip(range(2, 12), "!@#$%^&*()"))
_US_SHIFT.update(dict(zip([12, 13, 26, 27, 39, 40, 53, 43, 41, 51, 52], '_+{}:"?|~<>')))


def us_lookup(code: int, shifted: bool) -> str:
    if shifted:
        return _US_SHIFT.get(code) or _US.get(code, "").upper()
    return _US.get(code, "")


SETTINGS = ".config/duo-folio/keyboard.json"


def load_settings(home: pathlib.Path) -> dict:
    try:
        data = json.loads((home / SETTINGS).read_text())
    except (OSError, ValueError):
        data = {}
    share = data.get("share")
    arrange = data.get("arrange")
    return {
        "share": float(share) if isinstance(share, (int, float)) else DEFAULT_SHARE,
        "arrange": arrange if arrange in (SPLIT, WHOLE) else SPLIT,
    }


def save_settings(home: pathlib.Path, settings: dict) -> None:
    path = home / SETTINGS
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(path.name + ".tmp")
        tmp.write_text(json.dumps(settings))
        tmp.replace(path)
    except OSError:
        pass


# The phone's word statistics (Presage's English n-grams, libpresage-data; what the stock
# keyboard's suggestions come from), read-only.
WORDS_DB = "/usr/share/presage/database_en.db"
SUGGESTIONS = 3


class Words:
    """Suggestions as SwiftKey's strip: the word being typed completed, the most used first,
    the usual followers of the word before it first of all; after a space, the usual next
    words. Nothing when the statistics are not there."""

    def __init__(self, path: str = WORDS_DB):
        import sqlite3

        try:
            self.db = sqlite3.connect("file:%s?mode=ro" % path, uri=True)
            self.db.execute("SELECT 1 FROM _1_gram LIMIT 1")
        except sqlite3.Error:
            self.db = None

    def suggest(self, previous: str, prefix: str, n: int = SUGGESTIONS) -> list:
        import sqlite3

        if self.db is None or (not previous and not prefix):
            return []
        # A range on the word (its index), not LIKE (a scan of every word at every key).
        low = prefix.lower()
        high = low + "\U0010ffff"
        out: list = []
        try:
            if previous:
                rows = self.db.execute(
                    "SELECT word FROM _2_gram WHERE word_1 = ? AND word >= ? AND word < ? "
                    "ORDER BY count DESC LIMIT ?",
                    (previous.lower(), low, high, n),
                )
                out.extend(r[0] for r in rows)
            if prefix and len(out) < n:
                rows = self.db.execute(
                    "SELECT word FROM _1_gram WHERE word >= ? AND word < ? "
                    "ORDER BY count DESC LIMIT ?",
                    (low, high, n * 2),
                )
                out.extend(w for (w,) in rows if w not in out and w != prefix.lower())
        except sqlite3.Error:
            return []
        return [w for w in out if w.isalpha()][:n]


class WordTracker:
    """The word being typed and the one before it, from what the keys typed."""

    def __init__(self):
        self.previous = ""
        self.current = ""

    def typed(self, char: str) -> None:
        if char.isalpha() or (char == "'" and self.current):
            self.current += char
        else:
            if self.current:
                self.previous = self.current.lower()
            self.current = ""

    def backspace(self) -> None:
        self.current = self.current[:-1]

    def reset(self) -> None:
        self.previous = self.current = ""


def replace_word(current: str, word: str, lookup) -> list:
    """The key events that put `word` (and a space) in place of `current`: as many Backspaces,
    then its letters by the keys the layout types them with (`lookup`); a capital the owner
    typed first is kept."""
    if current[:1].isupper():
        word = word[:1].upper() + word[1:]
    where = {}
    for code in sorted(typable_codes()):
        for shifted in (False, True):
            ch = lookup(code, shifted)
            if ch and ch not in where:
                where[ch] = (code, shifted)
    events = []
    for _ in current:
        events += [(BACKSPACE, True), (BACKSPACE, False)]
    for ch in word:
        if ch not in where:
            continue
        code, shifted = where[ch]
        if shifted:
            events.append((LEFTSHIFT, True))
        events += [(code, True), (code, False)]
        if shifted:
            events.append((LEFTSHIFT, False))
    return events + [(SPACE, True), (SPACE, False)]


def typable_codes() -> set:
    return {c for c in range(1, 60) if typable(c)} - {LEFTSHIFT, BACKSPACE, ENTER, SPACE, 15, 1}
