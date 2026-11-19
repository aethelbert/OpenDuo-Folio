"""Tasks and pins: lassoed ink kept with its own copy.

A clip is a copy of some strokes (so erasing the page's ink, or a page file
moved aside as bad, never empties it), the page it came from and a created
date. The Journal keeps two stores: tasks (shown in Today's "Next") and pins.
"""

import copy
import pathlib
from dataclasses import dataclass, field

from .journalstore import atomic_write_json, read_or_aside
from .strokes import Stroke, new_id, stroke_from_dict, stroke_to_dict

VERSION = 1


@dataclass
class Clip:
    id: str
    page: int
    created: str
    strokes: list[Stroke] = field(default_factory=list)
    done: bool = False


def _clip_to_dict(c: Clip) -> dict:
    return {
        "id": c.id,
        "page": c.page,
        "created": c.created,
        "done": c.done,
        "strokes": [stroke_to_dict(s) for s in c.strokes],
    }


def _clip_from_dict(d) -> Clip:
    if not isinstance(d, dict):
        raise ValueError("a clip is an object")
    cid, page, created, done = d.get("id"), d.get("page"), d.get("created"), d.get("done", False)
    if not isinstance(cid, str) or not cid:
        raise ValueError("a clip needs an id")
    if isinstance(page, bool) or not isinstance(page, int) or page < 1:
        raise ValueError("a clip's page is 1 or more")
    if not isinstance(created, str) or not isinstance(done, bool):
        raise ValueError("a clip has a created date and a done flag")
    raw = d.get("strokes")
    if not isinstance(raw, list) or not raw:
        raise ValueError("a clip has strokes")
    return Clip(cid, page, created, [stroke_from_dict(s) for s in raw], done)


def _clips_from_data(data) -> list[Clip]:
    if not isinstance(data, dict) or data.get("v") != VERSION:
        raise ValueError("unknown clips file")
    raw = data.get("clips")
    if not isinstance(raw, list):
        raise ValueError("clips are a list")
    return [_clip_from_dict(c) for c in raw]


class ClipStore:
    def __init__(self, path: pathlib.Path):
        self.path = pathlib.Path(path)
        self._clips: list[Clip] = read_or_aside(self.path, _clips_from_data) or []

    def _save(self) -> None:
        atomic_write_json(
            self.path, {"v": VERSION, "clips": [_clip_to_dict(c) for c in self._clips]}
        )

    def add(self, page: int, strokes: list[Stroke], created: str) -> Clip:
        clip = Clip(new_id(), page, created, copy.deepcopy(strokes))
        self._clips.append(clip)
        self._save()
        return clip

    def items(self) -> list[Clip]:
        """All clips, newest first."""
        return list(reversed(self._clips))

    def get(self, clip_id: str) -> Clip | None:
        return next((c for c in self._clips if c.id == clip_id), None)

    def set_done(self, clip_id: str, done: bool) -> None:
        clip = self.get(clip_id)
        if clip is not None and clip.done != done:
            clip.done = done
            self._save()

    def pending(self, limit: int) -> list[Clip]:
        return [c for c in self.items() if not c.done][:limit]

    def newest(self) -> Clip | None:
        return self._clips[-1] if self._clips else None
