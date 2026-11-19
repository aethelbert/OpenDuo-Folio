#!/usr/bin/env python3
"""Seed a Folio data directory for a proof run: one Journal page of handwriting-like strokes,
two tasks and one pin, written through the real stores.

    seed_journal.py DATA_DIR      # e.g. the simulator profile's data/duo-folio

Refuses to write over an existing Journal (FileExistsError): it never touches ink it did not
write.
"""

import datetime
import math
import os
import pathlib
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from duofolio.clips import ClipStore
from duofolio.journalstore import JournalStore
from duofolio.strokes import Page, Point, new_stroke

INK = "#1B2A4E"


def _word(x: float, y: float, length: float, seed: int) -> list[Point]:
    """A line of looping scribble, like handwriting seen from far away."""
    points = []
    steps = 60
    for i in range(steps + 1):
        t = i / steps
        px = x + length * t + 0.012 * math.cos(t * 9 * math.pi + seed)
        py = y + 0.018 * math.sin(t * 9 * math.pi + seed) + 0.004 * math.sin(seed + t * 3)
        points.append(Point(px, py, 0.4 + 0.3 * math.sin(t * math.pi)))
    return points


def seed(data_dir: pathlib.Path) -> None:
    journal = data_dir / "journal"
    if journal.exists() and any(journal.iterdir()):
        raise FileExistsError(str(journal))
    today = datetime.date.today().isoformat()
    lines = [
        new_stroke(INK, 0.004, _word(0.08, 0.20 + 0.11 * row, 0.55 + 0.06 * (row % 3), row))
        for row in range(6)
    ]
    ring = [
        Point(0.78 + 0.07 * math.cos(a / 20 * math.pi), 0.30 + 0.07 * math.sin(a / 20 * math.pi))
        for a in range(0, 41)
    ]
    lines.append(new_stroke("#E0A030", 0.006, ring))
    store = JournalStore(journal, lambda: today)
    store.save(Page(1, today, lines))
    tasks = ClipStore(data_dir / "tasks.json")
    tasks.add(1, [lines[0]], today)
    tasks.add(1, [lines[2]], today)
    ClipStore(data_dir / "pins.json").add(1, [lines[4]], today)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    seed(pathlib.Path(sys.argv[1]))
    print("seeded", sys.argv[1])
