"""The Folio shell's own settings: one JSON object in the user's config folder."""

import pathlib

from .journalstore import atomic_write_json, read_or_aside

FINGER_WRITES = "finger_writes"  # off by default: only the pen writes; on, a finger writes too


def _object(data) -> dict:
    if not isinstance(data, dict):
        raise ValueError("settings are an object")
    return data


class SettingsStore:
    def __init__(self, path: pathlib.Path):
        self.path = pathlib.Path(path)
        self._data = read_or_aside(self.path, _object) or {}

    def get(self, key: str, default=None):
        return self._data.get(key, default)

    def set(self, key: str, value) -> None:
        self._data[key] = value
        atomic_write_json(self.path, self._data)


def finger_writes(store: "SettingsStore") -> bool:
    """Whether a finger writes in the Journal (the setting; off unless the owner turned it on)."""
    return bool(store.get(FINGER_WRITES, False))
