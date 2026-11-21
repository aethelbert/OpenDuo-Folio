"""Which shell the session's `duo-shell` becomes.

The session starts `duo-shell` and starts it again when it exits. With duo-folio installed it
becomes Folio (shell/duo-folio), OpenDuo's shell. Folio that keeps failing (three starts within
three minutes) gives way to this shell's services alone (notifications, the lock screen, calls),
which step aside after RETRY_S so Folio is tried again. Stdlib only: this runs before anything
else is loaded and must never stop the shell from starting.
"""

import os
import time

FOLIO = "/usr/local/bin/duo-folio"
WINDOW_S = 180
MAX_STARTS = 3
# The services alone run this long before Folio is tried again (main.py exits then).
RETRY_S = 600


def _starts(records, now):
    out = []
    for r in records:
        try:
            t = float(r)
        except ValueError:
            continue
        if t == t and abs(t) != float("inf") and 0 <= now - t < WINDOW_S:
            out.append(t)
    return out


def decide(installed: bool, records: list[str], now: float):
    """(use Folio?, the records to keep). Pure."""
    if not installed:
        return False, list(records)
    recent = _starts(records, now)
    if len(recent) >= MAX_STARTS:
        return False, [repr(t) for t in recent]
    return True, [*(repr(t) for t in recent), repr(now)]


def read_records(path: str) -> list[str]:
    try:
        with open(path) as f:
            return [line.strip() for line in f if line.strip()]
    except OSError:
        return []


def write_records(path: str, records: list[str]) -> None:
    with open(path, "w") as f:
        f.write("\n".join(records) + "\n")


def installed(folio: str = FOLIO) -> bool:
    return os.access(folio, os.X_OK)


def choose(folio: str = FOLIO, now: float | None = None):
    """The path of duo-folio to exec instead of this shell, or None. Never raises."""
    try:
        runtime = os.environ.get("XDG_RUNTIME_DIR") or "/tmp"
        path = os.path.join(runtime, "folio-starts")
        use, records = decide(
            installed(folio), read_records(path), time.time() if now is None else now
        )
        if records:
            try:
                write_records(path, records)
            except OSError:
                pass
        return folio if use else None
    except Exception:
        return None
