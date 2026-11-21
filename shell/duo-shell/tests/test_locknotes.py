"""The notifications on the lock screen (duoshell/locknotes.py): what the shell sends duo-lock
over the call card's channel, and what duo-lock takes from it."""

import json
import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from duoshell import locknotes  # noqa: E402
from duoshell import notifystore as ns  # noqa: E402


def store_with(*summaries, app="Chats", body="the message text"):
    s = ns.Store()
    for summary in summaries:
        s.notify(app, 0, "", summary, body, [], {}, -1, 1000.0)
    return s


class Message(unittest.TestCase):
    def test_newest_first_app_and_summary_only(self):
        msg = locknotes.message(store_with("Ana", "Ben").newest_first())
        self.assertEqual(
            msg, {"notes": [{"app": "Chats", "summary": "Ben"}, {"app": "Chats", "summary": "Ana"}]}
        )

    def test_the_body_never_leaves_the_shell(self):
        # a message's text stays off the lock screen: only who it is from
        line = json.dumps(locknotes.message(store_with("Ana").newest_first()))
        self.assertNotIn("the message text", line)

    def test_a_pin_lock_shows_only_the_app(self):
        # a PIN keeps the phone private: what a notification says (a code, a subject) stays off
        line = json.dumps(
            locknotes.message(store_with("Your code is 123456").newest_first(), False)
        )
        self.assertNotIn("123456", line)
        self.assertEqual(json.loads(line), {"notes": [{"app": "Chats", "summary": ""}]})

    def test_at_most_four_and_cut_short(self):
        notes = store_with(*["x" * 300 for _ in range(9)], app="a" * 100).newest_first()
        msg = locknotes.message(notes)
        self.assertEqual(len(msg["notes"]), locknotes.MAX_NOTES)
        self.assertLessEqual(len(msg["notes"][0]["summary"]), locknotes.MAX_SUMMARY)
        self.assertLessEqual(len(msg["notes"][0]["app"]), locknotes.MAX_APP)
        # one line on the channel stays well inside duo-lock's buffer
        self.assertLess(len(json.dumps(msg)), 2048)

    def test_passing_ones_are_left_out(self):
        s = ns.Store()
        s.notify("Files", 0, "", "Copied", "", [], {"transient": True}, -1, 1000.0)
        self.assertEqual(locknotes.message(s.newest_first()), {"notes": []})


class Parse(unittest.TestCase):
    def test_round_trip(self):
        msg = locknotes.message(store_with("Ana").newest_first())
        self.assertEqual(locknotes.parse(json.dumps(msg)), [{"app": "Chats", "summary": "Ana"}])

    def test_other_lines_are_not_notes(self):
        self.assertIsNone(locknotes.parse('{"card": null}'))
        self.assertIsNone(locknotes.parse("not json"))
        self.assertIsNone(locknotes.parse('{"notes": "nope"}'))

    def test_bad_entries_are_dropped_and_cut(self):
        line = json.dumps({"notes": [{"app": 3}, "x", {"app": "A", "summary": "s" * 500}] * 3})
        notes = locknotes.parse(line)
        self.assertLessEqual(len(notes), locknotes.MAX_NOTES)
        self.assertTrue(all(len(n["summary"]) <= locknotes.MAX_SUMMARY for n in notes))
        self.assertEqual(notes[0]["app"], "A")


if __name__ == "__main__":
    unittest.main()
