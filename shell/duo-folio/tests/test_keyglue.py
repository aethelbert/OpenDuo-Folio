"""Folio's part of the keyboard duo-wc draws (keyglue): the claim, the haptic, the suggestions."""

import os
import sqlite3
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio import keyglue


def presage_db(path):
    c = sqlite3.connect(path)
    c.execute("CREATE TABLE _1_gram (word TEXT, count INTEGER, UNIQUE(word))")
    c.execute("CREATE TABLE _2_gram (word_1 TEXT, word TEXT, count INTEGER, UNIQUE(word_1, word))")
    c.executemany(
        "INSERT INTO _1_gram VALUES (?, ?)",
        [("help", 29), ("held", 9), ("hello", 5), ("helped", 4), ("the", 100), ("you", 50)],
    )
    c.executemany(
        "INSERT INTO _2_gram VALUES (?, ?, ?)",
        [("thank", "you", 4), ("thank", "god", 1), ("say", "hello", 3)],
    )
    c.commit()
    c.close()


class Link:
    def __init__(self):
        self.requests = []

    def request(self, name, **kw):
        self.requests.append((name, kw))
        return {}


class Haptics:
    def __init__(self):
        self.played = []

    def trigger(self, event):
        self.played.append(event)


class Shell:
    def __init__(self):
        self.link = Link()
        self.haptics = Haptics()


class Suggestions(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.path = os.path.join(self.dir.name, "db")
        presage_db(self.path)
        self.words = keyglue.Words(self.path)

    def tearDown(self):
        self.words.db.close()
        self.dir.cleanup()

    def test_the_word_being_typed_is_completed_most_used_first(self):
        self.assertEqual(self.words.suggest("", "hel"), ["help", "held", "hello"])

    def test_after_a_word_its_usual_followers_come_first(self):
        self.assertEqual(self.words.suggest("say", "hel")[0], "hello")
        self.assertEqual(self.words.suggest("thank", ""), ["you", "god"])

    def test_without_the_database_nothing(self):
        self.assertEqual(keyglue.Words("/nonexistent/db").suggest("", "hel"), [])


class Glue(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        path = os.path.join(self.dir.name, "db")
        presage_db(path)
        self.shell = Shell()
        self.glue = keyglue.KeyboardGlue(self.shell, words_db=path, timers=False)

    def tearDown(self):
        self.glue.words.db.close()
        self.dir.cleanup()

    def test_it_claims_the_keyboard_for_duo_wc_to_draw(self):
        name, kw = self.shell.link.requests[0]
        self.assertEqual(name, "claim_keyboard")
        self.assertTrue(kw["own"] and kw["draw"])

    def test_a_key_down_is_felt(self):
        self.glue.on_event({"event": "keyboard_key", "kind": "char"})
        self.assertEqual(self.shell.haptics.played, ["button-pressed"])

    def test_the_word_being_typed_gets_suggestions(self):
        self.glue.on_event({"event": "keyboard_words", "previous": "", "current": "hel"})
        self.assertEqual(
            self.shell.link.requests[-1],
            ("set_keyboard_suggestions", {"words": ["help", "held", "hello"]}),
        )
        # nothing typed yet: none (and nothing asked twice for the same)
        n = len(self.shell.link.requests)
        self.glue.on_event({"event": "keyboard_words", "previous": "", "current": ""})
        self.assertEqual(self.shell.link.requests[-1], ("set_keyboard_suggestions", {"words": []}))
        self.glue.on_event({"event": "keyboard_words", "previous": "", "current": ""})
        self.assertEqual(len(self.shell.link.requests), n + 1)

    def test_other_events_are_not_its_own(self):
        self.glue.on_event({"event": "state"})
        self.assertEqual(self.shell.haptics.played, [])


if __name__ == "__main__":
    unittest.main()
