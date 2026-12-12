"""Pure-Python scan correspondence and surface geometry fitting helpers."""

from __future__ import annotations

import math
from typing import Sequence

Point = tuple[float, float]


def polygon_area(points: Sequence[Sequence[float]]) -> float:
    """Signed shoelace area (positive for counter-clockwise winding in screen coordinates)."""
    n = len(points)
    if n < 3:
        return 0.0
    total = 0.0
    for i in range(n):
        x1, y1 = float(points[i][0]), float(points[i][1])
        x2, y2 = float(points[(i + 1) % n][0]), float(points[(i + 1) % n][1])
        total += x1 * y2 - x2 * y1
    return 0.5 * total


def ensure_ccw(points: Sequence[Sequence[float]]) -> list[list[float]]:
    """Return points ordered counter-clockwise."""
    pts = [[float(p[0]), float(p[1])] for p in points]
    if len(pts) >= 3 and polygon_area(pts) < 0.0:
        pts.reverse()
    return pts


def _point_line_distance(p: Point, a: Point, b: Point) -> float:
    dx, dy = b[0] - a[0], b[1] - a[1]
    denom = dx * dx + dy * dy
    if denom <= 1e-18:
        return math.hypot(p[0] - a[0], p[1] - a[1])
    t = max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / denom))
    proj_x, proj_y = a[0] + t * dx, a[1] + t * dy
    return math.hypot(p[0] - proj_x, p[1] - proj_y)


def snap_point_to_segment(
    point: Sequence[float], a: Sequence[float], b: Sequence[float]
) -> list[float]:
    """Clamp orthogonal projection of `point` onto segment `a..b`."""
    px, py = float(point[0]), float(point[1])
    ax, ay = float(a[0]), float(a[1])
    bx, by = float(b[0]), float(b[1])
    dx, dy = bx - ax, by - ay
    denom = dx * dx + dy * dy
    if denom <= 1e-18:
        return [ax, ay]
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / denom))
    return [ax + t * dx, ay + t * dy]


def fit_polygon(
    points: Sequence[Sequence[float]], epsilon: float = 0.01
) -> list[list[float]]:
    """Simplify a closed polygon contour with Ramer-Douglas-Peucker and normalize CCW."""
    pts: list[Point] = [(float(p[0]), float(p[1])) for p in points]
    if len(pts) <= 3:
        return ensure_ccw(pts)

    def rdp(seq: list[Point]) -> list[Point]:
        if len(seq) <= 2:
            return seq
        best_idx = -1
        best_dist = -1.0
        for i in range(1, len(seq) - 1):
            d = _point_line_distance(seq[i], seq[0], seq[-1])
            if d > best_dist:
                best_dist = d
                best_idx = i
        if best_dist <= epsilon or best_idx <= 0:
            return [seq[0], seq[-1]]
        left = rdp(seq[: best_idx + 1])
        right = rdp(seq[best_idx:])
        return left[:-1] + right

    mid = len(pts) // 2
    first_half = rdp(pts[: mid + 1])
    second_half = rdp(pts[mid:] + [pts[0]])
    simplified = first_half[:-1] + second_half[:-1]
    if len(simplified) < 3:
        simplified = pts[:3]
    return ensure_ccw(simplified)


def fit_quad(points: Sequence[Sequence[float]]) -> list[list[float]]:
    """Fit a minimal axis-aligned bounding quad `[tl, tr, br, bl]` in normalized coords."""
    if not points:
        raise ValueError("fit_quad requires at least one point")
    xs = [float(p[0]) for p in points]
    ys = [float(p[1]) for p in points]
    x0, x1 = min(xs), max(xs)
    y0, y1 = min(ys), max(ys)
    return [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]


def sample_correspondence(
    grid: Sequence[Sequence[Sequence[float] | None]], cam_xy: Sequence[float]
) -> list[float] | None:
    """Bilinearly sample a camera->projector normalized grid (`grid[row][col] -> [px, py]`)."""
    h = len(grid)
    if h == 0 or len(grid[0]) == 0:
        return None
    w = len(grid[0])
    u = max(0.0, min(1.0, float(cam_xy[0]))) * (w - 1)
    v = max(0.0, min(1.0, float(cam_xy[1]))) * (h - 1)
    x0 = min(w - 1, max(0, int(math.floor(u))))
    y0 = min(h - 1, max(0, int(math.floor(v))))
    x1 = min(w - 1, x0 + 1)
    y1 = min(h - 1, y0 + 1)
    fx, fy = u - x0, v - y0
    corners = [grid[y0][x0], grid[y0][x1], grid[y1][x0], grid[y1][x1]]
    if any(c is None for c in corners):
        nearest = grid[round(v)][round(u)]
        return [float(nearest[0]), float(nearest[1])] if nearest is not None else None
    c00, c10, c01, c11 = corners  # type: ignore[misc]
    px = (
        c00[0] * (1 - fx) * (1 - fy)
        + c10[0] * fx * (1 - fy)
        + c01[0] * (1 - fx) * fy
        + c11[0] * fx * fy
    )
    py = (
        c00[1] * (1 - fx) * (1 - fy)
        + c10[1] * fx * (1 - fy)
        + c01[1] * (1 - fx) * fy
        + c11[1] * fx * fy
    )
    return [float(px), float(py)]


def reprojection_error(
    src: Sequence[Sequence[float]], dst: Sequence[Sequence[float]]
) -> float:
    """Root-mean-square Euclidean distance between matched `[x, y]` pairs."""
    if len(src) != len(dst) or not src:
        raise ValueError("reprojection_error requires non-empty equal-length point lists")
    sq = 0.0
    for a, b in zip(src, dst):
        dx = float(a[0]) - float(b[0])
        dy = float(a[1]) - float(b[1])
        sq += dx * dx + dy * dy
    return math.sqrt(sq / len(src))
