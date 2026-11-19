"""The eraser's and the lasso's hit tests, in page units (pure)."""

import math

from .strokes import Stroke

MIN_LASSO_AREA = 1e-4  # page units squared: a smaller loop is a slip, not a selection
LASSO_SHARE = 0.6  # a stroke is selected when this share of its points is inside


def _segment_distance(px: float, py: float, ax: float, ay: float, bx: float, by: float) -> float:
    dx, dy = bx - ax, by - ay
    length2 = dx * dx + dy * dy
    if length2 == 0:
        return math.hypot(px - ax, py - ay)
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / length2))
    return math.hypot(px - (ax + t * dx), py - (ay + t * dy))


def erase_hits(strokes: list[Stroke], x: float, y: float, radius: float) -> list[str]:
    """Ids of the strokes whose line (its segments, not only its points) passes within
    `radius` of (x, y); a dot is hit within `radius`. In stroke order."""
    hits = []
    for s in strokes:
        pts = s.points
        if len(pts) == 1:
            near = math.hypot(x - pts[0].x, y - pts[0].y) <= radius
        else:
            near = any(
                _segment_distance(x, y, a.x, a.y, b.x, b.y) <= radius
                for a, b in zip(pts, pts[1:], strict=False)
            )
        if near:
            hits.append(s.id)
    return hits


def polygon_area(polygon: list[tuple[float, float]]) -> float:
    """The absolute area (shoelace)."""
    total = 0.0
    for (ax, ay), (bx, by) in zip(polygon, polygon[1:] + polygon[:1], strict=True):
        total += ax * by - bx * ay
    return abs(total) / 2


def _inside(x: float, y: float, polygon: list[tuple[float, float]]) -> bool:
    inside = False
    for (ax, ay), (bx, by) in zip(polygon, polygon[1:] + polygon[:1], strict=True):
        if (ay > y) != (by > y) and x < (bx - ax) * (y - ay) / (by - ay) + ax:
            inside = not inside
    return inside


def lasso_select(strokes: list[Stroke], polygon: list[tuple[float, float]]) -> list[str]:
    """Ids of the strokes with at least `LASSO_SHARE` of their points inside the loop; nothing
    for a loop of fewer than 3 vertices or one too small to mean it."""
    if len(polygon) < 3 or polygon_area(polygon) < MIN_LASSO_AREA:
        return []
    chosen = []
    for s in strokes:
        inside = sum(1 for p in s.points if _inside(p.x, p.y, polygon))
        if inside >= LASSO_SHARE * len(s.points):
            chosen.append(s.id)
    return chosen
