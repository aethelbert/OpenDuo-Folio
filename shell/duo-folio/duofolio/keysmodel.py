"""Folio's on-screen keyboard, the pure part: its keys, where it goes, how they are laid out.

As on the Surface Duo's Android (the owner's): over stacked panels the keyboard is the whole
lower panel; side by side it is split, a half at the bottom of each panel, or whole on the
panel being typed on (the owner's choice, kept); on one panel it is the full width along the
bottom. Its bar has a button that puts it away and, side by side, one that splits or joins it;
dragging the bar makes it taller or lower (kept too). The keys go into the seat by their place
(duo-wc's `type_key`): a character key shows what the seat's layout types there.
"""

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

# The bar over the keys (logical px): the put-away and split buttons, the handle to drag.
BAR_H = 40
# A row is this many key units wide.
ROW_UNITS = 10


@dataclass(frozen=True)
class Key:
    id: str
    kind: str  # char, shift, backspace, enter, space, page
    code: int = 0
    shifted: bool = False  # typed with Shift held (the symbols page's !, @, # ...)
    units: float = 1.0


def _chars(prefix, codes, shifted=False, start=0):
    return [
        Key("%s%02d%s" % (prefix, start + i + 1, "s" if shifted else ""), "char", c, shifted)
        for i, c in enumerate(codes)
    ]


def goes_to(key: Key) -> str:
    """The page a page key turns to (a split keyboard has one on each side)."""
    return LETTERS if key.id.startswith(LETTERS) else SYMBOLS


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


def split_rows(page: str) -> tuple:
    """A page as iOS splits it (the iPad's split keyboard; the iPhone Duo's in landscape): a
    keyboard for each thumb, Q-T / A-G / Z-V on the left, Y-P / H-L / B-M on the right, Shift,
    the space bar and the page key on both sides, Backspace and Return on the right."""
    space = Key("space", "space", SPACE, False, 3.5)
    space2 = Key("space-r", "space", SPACE, False, 3.5)
    backspace = Key("backspace", "backspace", BACKSPACE, False, 1.5)
    enter = Key("enter", "enter", ENTER, False, 2.0)
    if page == SYMBOLS:
        signs = [12, 13, 26, 27, 39, 40, 53, 43, 41]  # - = [ ] ; ' / \ `
        left = [
            _chars("ae", range(2, 7)),
            _chars("ae", range(2, 7), shifted=True),
            _chars("sy", signs[:5]),
            [Key("letters", "page", 0, False, 1.5), space],
        ]
        right = [
            [*_chars("ae", range(7, 12), start=5), backspace],
            [*_chars("ae", range(7, 12), shifted=True, start=5), enter],
            [
                *_chars("sy", signs[5:], start=5),
                Key("comma", "char", COMMA),
                Key("dot", "char", DOT),
            ],
            [space2, Key("letters-r", "page", 0, False, 1.5)],
        ]
        return left, right
    left = [
        _chars("ad", range(16, 21)),  # q .. t
        _chars("ac", range(30, 35)),  # a .. g
        [Key("shift", "shift", LEFTSHIFT, False, 1.5), *_chars("ab", range(44, 48))],  # z .. v
        [Key("symbols", "page", 0, False, 1.5), space],
    ]
    right = [
        [*_chars("ad", range(21, 26), start=5), backspace],  # y .. p
        [*_chars("ac", range(35, 39), start=5), enter],  # h .. l
        [
            *_chars("ab", range(48, 51), start=4),  # b n m
            Key("comma", "char", COMMA),
            Key("dot", "char", DOT),
            Key("shift-r", "shift", LEFTSHIFT, False, 1.5),
        ],
        [space2, Key("symbols-r", "page", 0, False, 1.5)],
    ]
    return left, right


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
        return "ABC" if goes_to(key) == LETTERS else "?123"
    return {"shift": "⇧", "backspace": "⌫", "enter": "⏎", "space": ""}.get(key.kind, "")


@dataclass(frozen=True)
class Panel:
    name: str
    x: int
    y: int
    w: int
    h: int


@dataclass(frozen=True)
class Laid:
    key: Key
    x: float
    y: float
    w: float
    h: float


def lay_out(page_rows: list, width: float, height: float, half: str) -> list[Laid]:
    """The keys in a keyboard (or half) `width` x `height`, below its bar. A whole row is
    centred across the width. Split, each key goes whole to the side its middle is on (the
    space bar, across the middle, has a part on each), each half's keys start at its inner
    edge, sized so its widest row fills it."""
    row_h = (height - BAR_H) / max(1, len(page_rows))
    out = []
    halves = []
    widest = 1.0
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
        sides = {side: _side(spans, total / 2, side) for side in ("left", "right")}
        if sides[half]:
            halves.append((y, sides[half]))
        widest = max([widest, *(sum(e - s for _k, s, e in m) for m in sides.values())])
    if half == "all":
        return out
    unit = width / max(widest, ROW_UNITS / 2)
    for y, mine in halves:
        inner = max(e for _k, _s, e in mine) if half == "left" else min(s for _k, s, _e in mine)
        for key, s2, e2 in mine:
            x = width - (inner - s2) * unit if half == "left" else (s2 - inner) * unit
            out.append(Laid(key, x, y, (e2 - s2) * unit, row_h))
    return out


def lay_out_split(
    left_rows: list, right_rows: list, width: float, height: float, half_w: float
) -> list[Laid]:
    """A split keyboard `width` x `height` (split_rows): the left keys within `half_w` of its
    left edge, the right within `half_w` of its right edge, the background between them. One
    key size on both sides, so the widest row of either fills its half; each row centred in its
    half."""
    count = max(len(left_rows), len(right_rows), 1)
    row_h = (height - BAR_H) / count
    widest = max([1.0, *(sum(k.units for k in row) for row in (*left_rows, *right_rows))])
    unit = half_w / widest
    out = []
    for rows_, x_half in ((left_rows, 0.0), (right_rows, width - half_w)):
        for r, row in enumerate(rows_):
            x = x_half + (half_w - sum(k.units for k in row) * unit) / 2
            for key in row:
                out.append(Laid(key, x, BAR_H + r * row_h, key.units * unit, row_h))
                x += key.units * unit
    return out


def _side(spans: list, middle: float, side: str) -> list:
    """A row's keys on one side of a split: each whole on the side its middle is on, the
    space bar across the middle a part on each."""
    mine = []
    for key, s, e in spans:
        if key.kind == "space" and s < middle < e:
            mine.append((key, *((s, middle) if side == "left" else (middle, e))))
        elif ((s + e) / 2 < middle) == (side == "left"):
            mine.append((key, s, e))
    return mine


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
            self.page = goes_to(key)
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
