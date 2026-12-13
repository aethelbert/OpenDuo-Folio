"""The Journal's files: pages on disk, saved atomically, recovered when bad.

One JSON file per page, `page-0001.json`, in a folder of the user's data, and
`page-0001.cleared.json` for the ink of the page's last clear (kept until the next
clear of that page, so it can be brought back after a restart too). A
save goes through a temporary file in the same folder and `os.replace`, so
the old file is whole until the new one is; a file that cannot be read or
fails validation is moved aside as `<name>.bad` (then `.bad.1`, ...) and
replaced by an empty page: a damaged page never stops the shell.
"""

import datetime
import json
import os
import pathlib
import re
import sys
import time
from collections.abc import Callable
from typing import TypeVar

from .strokes import Page, page_from_dict, page_to_dict

T = TypeVar("T")

_PAGE_FILE = re.compile(r"^page-(\d{4,})\.json$")


def log(*args):
    print("duo-folio:", *args, file=sys.stderr, flush=True)


def set_aside(path: pathlib.Path) -> pathlib.Path:
    """Rename a bad file to `<name>.bad` (or `.bad.1`, `.bad.2`...): never overwrites one."""
    target = path.with_name(path.name + ".bad")
    n = 0
    while target.exists():
        n += 1
        target = path.with_name("%s.bad.%d" % (path.name, n))
    path.rename(target)
    log("a damaged file was moved aside: %s -> %s" % (path.name, target.name))
    return target


def atomic_write_json(path: pathlib.Path, value) -> None:
    """Write JSON through a temporary file and `os.replace`; the old file survives a failure."""
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    try:
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(value, f, separators=(",", ":"))
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, path)
    except BaseException:
        tmp.unlink(missing_ok=True)
        raise


def read_or_aside(path: pathlib.Path, build: Callable[[object], T]) -> T | None:
    """`build(parsed JSON)` (raising `ValueError` for a bad shape) of the file; `None` when
    it is missing, or when it is unreadable or invalid (then it is set aside first)."""
    try:
        text = path.read_text(encoding="utf-8")
    except FileNotFoundError:
        return None
    except (OSError, UnicodeDecodeError):
        set_aside(path)
        return None
    try:
        return build(json.loads(text))
    except (ValueError, TypeError, OverflowError, RecursionError):
        set_aside(path)
        return None


def today_iso() -> str:
    """Today, in the phone's time zone as it is set now: a running program keeps the one it
    started with until it is told to look again."""
    time.tzset()
    return datetime.date.today().isoformat()


class JournalStore:
    def __init__(self, root: pathlib.Path, today: Callable[[], str] = today_iso):
        self.root = pathlib.Path(root)
        self.today = today

    def _path(self, number: int) -> pathlib.Path:
        return self.root / ("page-%04d.json" % number)

    def numbers(self) -> list[int]:
        if not self.root.is_dir():
            return []
        found = []
        for entry in self.root.iterdir():
            m = _PAGE_FILE.match(entry.name)
            if m:
                found.append(int(m.group(1)))
        return sorted(found)

    def today_number(self) -> int:
        """Today's page (the owner, 2026-12-13: the Journal is always on the current date): the
        last page when it was begun today, or when nothing was ever written on it (load dates it
        today); else the one after it. It is a file only once something is on it."""
        numbers = self.numbers()
        if not numbers:
            return 1
        last = self.load(numbers[-1])
        return last.number if last.created >= self.today() else last.number + 1

    def load(self, number: int) -> Page:
        def build(data) -> Page:
            page = page_from_dict(data)
            if page.number != number:
                raise ValueError("page %d holds page %d" % (number, page.number))
            return page

        page = read_or_aside(self._path(number), build)
        if page is None:
            return Page(number, self.today(), [])
        if not _holds(page) and not self._cleared_path(number).exists():
            if number == self.numbers()[-1]:
                page.created = self.today()  # begun when it is first written on
        return page

    def pages_newest(self, limit: int) -> list[Page]:
        """The last `limit` pages, newest first (Today's "Days")."""
        return [self.load(n) for n in reversed(self.numbers()[-limit:])] if limit > 0 else []

    def save(self, page: Page) -> None:
        atomic_write_json(self._path(page.number), page_to_dict(page))

    def _cleared_path(self, number: int) -> pathlib.Path:
        return self.root / ("page-%04d.cleared.json" % number)

    def keep_cleared(self, page: Page) -> None:
        """Keep the ink of a page about to be cleared (replacing what an earlier clear kept)."""
        atomic_write_json(self._cleared_path(page.number), page_to_dict(page))

    def cleared(self, number: int) -> Page | None:
        """What the page's last clear took, or None."""

        def build(data) -> Page:
            page = page_from_dict(data)
            if page.number != number:
                raise ValueError("page %d's clear holds page %d" % (number, page.number))
            return page

        return read_or_aside(self._cleared_path(number), build)

    def next_number(self, current: int) -> int | None:
        """The next page, or a new one after the last page only when it has ink (or a card)."""
        numbers = self.numbers()
        if current + 1 in numbers:
            return current + 1
        if current >= (numbers[-1] if numbers else 0) and _holds(self.load(current)):
            return current + 1
        return None

    def previous_number(self, current: int) -> int | None:
        return current - 1 if current > 1 else None

    def prune_trailing_empty(self) -> None:
        """Remove empty pages at the end (page 1 always stays)."""
        numbers = self.numbers()
        while len(numbers) > 1:
            last = numbers[-1]
            if _holds(self.load(last)) or self._cleared_path(last).exists():
                break
            self._path(last).unlink(missing_ok=True)
            numbers.pop()


def _holds(page: Page) -> bool:
    """Whether a page holds anything: ink, or a card placed from the hinge."""
    return bool(page.strokes or page.cards)


def missing_strokes(kept: Page | None, page: Page) -> list:
    """The kept strokes that are not on the page (an undo may have brought some back)."""
    if kept is None:
        return []
    there = {s.id for s in page.strokes}
    return [s for s in kept.strokes if s.id not in there]
