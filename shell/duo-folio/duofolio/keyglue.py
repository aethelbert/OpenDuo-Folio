"""Folio's part of its on-screen keyboard, which duo-wc draws, touches and types itself
(compositor/duo-wc/src/fkstate.rs: a key reaches the app in the same turn of the compositor's
event loop as the finger, no client between).

- The claim: renewed, with `draw`, so duo-wc draws Folio's keyboard and keeps the stock one
  hidden; if Folio goes away the claim lapses and the phone has its stock keyboard again.
- The haptic: each key down is an event (`keyboard_key`); feedbackd's button-pressed plays
  (the phone's sound and vibration mode decide).
- The suggestions: the word being typed is an event (`keyboard_words`); the phone's word
  statistics (Presage's English n-grams) answer it (`set_keyboard_suggestions`), and duo-wc
  replaces the word with the one tapped.
"""

from gi.repository import GLib

CLAIM_EVERY_S = 20
CLAIM_TTL_MS = 60000

# The phone's word statistics (Presage's English n-grams, libpresage-data), read-only.
WORDS_DB = "/usr/share/presage/database_en.db"
SUGGESTIONS = 3


class Words:
    """Suggestions as SwiftQuay's strip: the word being typed completed, the most used first,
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
                    "SELECT word FROM _1_gram WHERE word >= ? AND word < ? ORDER BY count DESC LIMIT ?",
                    (low, high, n * 2),
                )
                out.extend(w for (w,) in rows if w not in out and w != prefix.lower())
        except sqlite3.Error:
            return []
        return [w for w in out if w.isalpha()][:n]


class KeyboardGlue:
    def __init__(self, shell, words_db: str = WORDS_DB, timers: bool = True):
        self.shell = shell
        self.words = Words(words_db)
        self._sent = None
        self._claim()
        if timers:
            GLib.timeout_add_seconds(CLAIM_EVERY_S, self._claim)

    def _claim(self) -> bool:
        self.shell.link.request("claim_keyboard", own=True, ttl_ms=CLAIM_TTL_MS, draw=True)
        return True

    def on_event(self, message: dict) -> None:
        event = message.get("event")
        if event == "keyboard_key":
            haptics = getattr(self.shell, "haptics", None)
            if haptics is not None:
                haptics.trigger("button-pressed")
        elif event == "keyboard_words":
            words = self.words.suggest(message.get("previous") or "", message.get("current") or "")
            if words != self._sent:
                self._sent = words
                self.shell.link.request("set_keyboard_suggestions", words=words)
