"""The media player reader against a fake player on a private session bus.

Run through tests/mpris_integration.sh (dbus-run-session). The watcher must
report "Night Drive", report it paused after PlayPause, and report nothing
when the player disappears (the review focus: a player that vanishes).
"""

import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from gi.repository import GLib  # noqa: E402

from duofolio.mpris import MprisWatcher  # noqa: E402

here = os.path.dirname(os.path.abspath(__file__))
events = []
loop = GLib.MainLoop()
fake = subprocess.Popen([sys.executable, os.path.join(here, "fake_mpris.py")])
watcher = MprisWatcher(events.append)


def run_until(predicate, seconds):
    """Spin the loop until `predicate(events)` or the time is up."""
    done = [False]

    def check():
        if predicate(events):
            done[0] = True
            loop.quit()
            return False
        return True

    GLib.timeout_add(50, check)
    GLib.timeout_add_seconds(seconds, loop.quit)
    loop.run()
    return done[0]


def fail(message):
    print("FAIL:", message, events)
    fake.terminate()
    sys.exit(1)


GLib.timeout_add_seconds(1, lambda: (watcher.start(), False)[1])
if not run_until(lambda e: any(i and i.title == "Night Drive" and i.playing for i in e), 5):
    fail("no playing Night Drive")
events.clear()
watcher.play_pause()
if not run_until(lambda e: any(i and i.title == "Night Drive" and not i.playing for i in e), 5):
    fail("PlayPause did not show as paused")
events.clear()
fake.terminate()
fake.wait()
if not run_until(lambda e: None in e, 5):
    fail("the vanished player was not reported as nothing")
watcher.stop()
print("ok")
