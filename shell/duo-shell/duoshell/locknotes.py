"""The notifications on the lock screen: what the shell sends duo-lock and what duo-lock takes.

They travel as one line over the call card's channel (calls.LockChannel: a socketpair the shell
passes to duo-lock), {"notes": [{"app", "summary"}, ...]}, newest first, sent again whenever
the list changes. Only the app and the summary (who wrote, what happened), never the body: a
message's text stays off the lock screen, as Android's "hide sensitive content" does. Passing
(transient) notifications are left out. At most MAX_NOTES, each cut short, so a line stays far
inside duo-lock's buffer.

Pure; tests/test_locknotes.py.
"""

import json

MAX_NOTES = 4
MAX_APP = 40
MAX_SUMMARY = 90


def _cut(text, limit):
    text = " ".join(str(text).split())
    return text if len(text) <= limit else text[: limit - 1].rstrip() + "…"


def message(notes):
    """The shell's line for `notes` (notifystore notifications, newest first)."""
    out = []
    for n in notes:
        if n.transient:
            continue
        out.append({"app": _cut(n.app_name, MAX_APP), "summary": _cut(n.summary, MAX_SUMMARY)})
        if len(out) == MAX_NOTES:
            break
    return {"notes": out}


def parse(line):
    """duo-lock's side: the notifications in a line from the shell, or None when the line is
    not about them."""
    try:
        msg = json.loads(line)
    except (ValueError, TypeError):
        return None
    if not isinstance(msg, dict) or not isinstance(msg.get("notes"), list):
        return None
    out = []
    for item in msg["notes"]:
        if not isinstance(item, dict):
            continue
        app, summary = item.get("app"), item.get("summary")
        if not isinstance(app, str) or not isinstance(summary, str):
            continue
        out.append({"app": _cut(app, MAX_APP), "summary": _cut(summary, MAX_SUMMARY)})
        if len(out) == MAX_NOTES:
            break
    return out
