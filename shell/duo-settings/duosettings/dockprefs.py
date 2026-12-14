"""Folio's dock and app drawer settings, as Settings > App drawer reads and writes them.

Both are duo-wc's own (compositor/duo-wc/src/thinbar.rs, dockstate.rs); duo-wc keeps their settings
in ~/.config/duo-folio/dock.json (dockprefs.rs) and reads the file again after another writer
changed it. This module changes only what Settings shows (whether the dock is a thin line beside an
app, the drawer's grids, the icon size, the labels, the icon shape, the hidden apps) and keeps the
rest (the favourites, `pinned`, which the drawer writes; `thin_at_home`, which a finger pushing the
dock away sets) as it is. The defaults and limits are dockprefs.rs's.
"""

import json
import os

PATH = os.path.join(
    os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config"),
    "duo-folio",
    "dock.json",
)

SIZES = [("small", "Small"), ("medium", "Medium"), ("large", "Large")]
SHAPES = [("app", "As each app draws it"), ("squircle", "Rounded square"), ("circle", "Circle")]
MIN_COLUMNS, MAX_COLUMNS = 3, 8
MIN_ROWS, MAX_ROWS = 3, 12
DEFAULTS = {"stacked": (5, 8), "side": (4, 6)}


def _read(path: str) -> dict:
    try:
        with open(path) as f:
            data = json.load(f)
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def _grid(data: dict, name: str) -> tuple:
    grid = data.get("grid")
    g = grid.get(name) if isinstance(grid, dict) else None
    g = g if isinstance(g, dict) else {}
    default_c, default_r = DEFAULTS[name]

    def num(key, low, high, default):
        v = g.get(key)
        if isinstance(v, bool) or not isinstance(v, int) or v <= 0:
            return default
        return max(low, min(high, v))

    return (
        num("columns", MIN_COLUMNS, MAX_COLUMNS, default_c),
        num("rows", MIN_ROWS, MAX_ROWS, default_r),
    )


def load(path: str = PATH) -> dict:
    """The settings Settings shows, with duo-wc's defaults for anything missing or bad."""
    data = _read(path)
    sizes = [v for v, _n in SIZES]
    shapes = [v for v, _n in SHAPES]
    hidden = data.get("hidden")
    return {
        "stacked": _grid(data, "stacked"),
        "side": _grid(data, "side"),
        "icon_size": data.get("icon_size") if data.get("icon_size") in sizes else "medium",
        "labels": data.get("labels") if isinstance(data.get("labels"), bool) else True,
        "thin_beside_apps": data.get("thin_beside_apps") is not False,
        "shape": data.get("shape") if data.get("shape") in shapes else "squircle",
        "hidden": [h for h in hidden if isinstance(h, str)] if isinstance(hidden, list) else [],
    }


def update(path: str = PATH, **changes) -> None:
    """Change these settings (`stacked` and `side` as (columns, rows)), the rest of the file
    kept; written whole, then renamed into place."""
    data = _read(path)
    data.setdefault("v", 1)
    current = load(path)
    grid = data.get("grid") if isinstance(data.get("grid"), dict) else {}
    for name in ("stacked", "side"):
        columns, rows = changes.pop(name, current[name])
        grid[name] = {"columns": int(columns), "rows": int(rows)}
    data["grid"] = grid
    for key, value in changes.items():
        data[key] = value
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(data, f)
    os.replace(tmp, path)
