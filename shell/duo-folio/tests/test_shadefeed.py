"""What Folio sends duo-wc's shade (duofolio.shadefeed)."""

import unittest
from types import SimpleNamespace

from duofolio.shadefeed import MAX_NOTES, icon_name, shade_list


def note(nid, at, summary="Hello", body="Line one\nLine two", actions=(), app="Chat", icon=None):
    return SimpleNamespace(
        id=nid,
        app_name=app,
        summary=summary,
        body=body,
        at=at,
        actions=list(actions),
        key=lambda: app or str(nid),
        icon=lambda: icon,
    )


class ShadeListTest(unittest.TestCase):
    def test_fields_as_duo_wc_reads_them(self):
        notes = [
            note(7, 1000.0, actions=[("default", ""), ("reply", "Reply")], icon=("name", "chat"))
        ]
        got = shade_list(notes, 1030.0, lambda at: "09:00", lambda n: "chat")
        self.assertEqual(
            got,
            [
                {
                    "id": 7,
                    "app": "Chat",
                    "summary": "Hello",
                    "body": "Line one",
                    "time": "now",
                    "icon": "chat",
                    "actions": [["reply", "Reply"]],
                }
            ],
        )

    def test_an_older_one_has_its_time(self):
        got = shade_list([note(1, 1000.0)], 1000.0 + 3600, lambda at: "09:00", lambda n: None)
        self.assertEqual(got[0]["time"], "09:00")
        self.assertEqual(got[0]["icon"], "")

    def test_no_summary_takes_the_app(self):
        got = shade_list([note(1, 0.0, summary="")], 0.0, str, lambda n: None)
        self.assertEqual(got[0]["summary"], "Chat")

    def test_capped(self):
        notes = [note(i, 0.0, actions=[(str(k), "x") for k in range(6)]) for i in range(80)]
        got = shade_list(notes, 0.0, str, lambda n: None)
        self.assertEqual(len(got), MAX_NOTES)
        self.assertEqual(len(got[0]["actions"]), 3)


class IconNameTest(unittest.TestCase):
    def test_a_name_or_a_file(self):
        self.assertEqual(icon_name(("name", "mail-unread"), lambda d: None), "mail-unread")
        self.assertEqual(icon_name(("file", "/tmp/a.png"), lambda d: None), "/tmp/a.png")

    def test_a_desktop_entry_gives_its_icon(self):
        self.assertEqual(icon_name(("desktop", "org.x.Chat"), lambda d: "chat-app"), "chat-app")
        self.assertIsNone(icon_name(("desktop", "org.x.Chat"), lambda d: None))
        self.assertIsNone(icon_name(None, lambda d: "x"))


if __name__ == "__main__":
    unittest.main()
