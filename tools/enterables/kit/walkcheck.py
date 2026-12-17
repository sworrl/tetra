"""Numeric walk-in / doorway-clearance checks for the Tetra Walk-In Kit.

Pure Python + numpy (no bpy) so it can run from the Blender generator or a
standalone verifier.  Checks are deliberately conservative:

* A 0.35 m radius capsule (0.7 m diameter, matching docs/ASSET-SPEC.md) is
  rasterised on a 5 cm grid against every static triangle between 0.075 m and
  1.86 m above the interior floor (floor/rugs/ramp and ceilings/beams/pendants
  are ignored, as are the movable ``Door_*`` leaves).
* A flood fill starts on the entry ramp outside the front door and reports the
  reachable interior area and whether every room waypoint is reachable.
* Exact doorway clear width/height are measured from triangle intervals at the
  door mid-plane (independent of the raster).
"""
from __future__ import annotations

import math
from collections import deque

import numpy as np


def _tri_iter(geo):
    v = geo.verts
    for f in geo.faces:
        pts = [v[i] for i in f]
        yield pts


def _merge(intervals, gap=0.001):
    if not intervals:
        return []
    intervals = sorted(intervals)
    out = [list(intervals[0])]
    for a, b in intervals[1:]:
        if a <= out[-1][1] + gap:
            out[-1][1] = max(out[-1][1], b)
        else:
            out.append([a, b])
    return out


def measure_clear_width(geos, y, z_probe, x_lo, x_hi, tri_filter=None):
    """Largest free X gap at height y on the plane z=z_probe (wall mid-plane)."""
    ints = []
    for geo in geos:
        for pts in _tri_iter(geo):
            if tri_filter and not tri_filter(pts):
                continue
            ys = [p[1] for p in pts]
            if min(ys) > y or max(ys) < y:
                continue
            zs = [p[2] for p in pts]
            if min(zs) - 0.012 > z_probe or max(zs) + 0.012 < z_probe:
                continue
            xs = [p[0] for p in pts]
            lo, hi = min(xs), max(xs)
            if hi < x_lo or lo > x_hi:
                continue
            ints.append([max(lo, x_lo - 0.5), min(hi, x_hi + 0.5)])
    merged = _merge(ints)
    free = []
    cur = x_lo - 0.5
    for a, b in merged:
        if a > cur:
            free.append((cur, a))
        cur = max(cur, b)
    if cur < x_hi + 0.5:
        free.append((cur, x_hi + 0.5))
    if not free:
        return None
    f = max(free, key=lambda t: t[1] - t[0])
    return round(f[1] - f[0], 3)


def measure_clear_height(geos, x_probe, z_probe, y_lo, y_hi):
    """Free vertical gap starting at the floor y_lo at (x_probe, z_probe)."""
    ints = []
    for geo in geos:
        for pts in _tri_iter(geo):
            xs = [p[0] for p in pts]
            if min(xs) - 0.012 > x_probe or max(xs) + 0.012 < x_probe:
                continue
            zs = [p[2] for p in pts]
            if min(zs) - 0.012 > z_probe or max(zs) + 0.012 < z_probe:
                continue
            ys = [p[1] for p in pts]
            lo, hi = min(ys), max(ys)
            if hi < y_lo - 0.01 or lo > y_hi + 0.01:
                continue
            ints.append([max(lo, y_lo - 0.5), min(hi, y_hi + 0.5)])
    merged = _merge(ints)
    cur = y_lo
    for a, b in merged:
        if b <= cur + 0.03:
            continue            # flat floor / rug / ramp at or below floor tolerance
        if a <= cur + 0.03:
            cur = max(cur, b)   # directly touching the floor: keep climbing
            continue
        return round(a - y_lo, 3)   # first real obstruction above the floor (header, lintel, beam)
    return round(y_hi - y_lo, 3)


def walk_check(B, geos, radius=0.35, step=0.05, start=None, waypoints=(), extra_pad=2.2):
    """Flood-fill walkability check for a 0.35 m capsule.  Returns a JSON-friendly dict."""
    F = B.F
    xmin = -B.W / 2 - extra_pad
    xmax = B.W / 2 + extra_pad
    zmin = -B.D / 2 - 1.9
    zmax = B.D / 2 + extra_pad
    nx = int(round((xmax - xmin) / step)) + 1
    nz = int(round((zmax - zmin) / step)) + 1
    blocked = np.zeros((nx, nz), dtype=bool)
    y_lo = F + 0.075       # floor, ramp, rugs, low hearth pads are walkable
    y_hi = F + 1.86        # ceiling, beams, pendants, high wall decor are above the capsule
    tri_considered = 0
    for geo in geos:
        for pts in _tri_iter(geo):
            ys = [p[1] for p in pts]
            if max(ys) <= y_lo or min(ys) >= y_hi:
                continue
            tri_considered += 1
            xs = [p[0] for p in pts]
            zs = [p[2] for p in pts]
            x0, x1 = min(xs) - radius, max(xs) + radius
            z0, z1 = min(zs) - radius, max(zs) + radius
            i0 = max(0, int(math.ceil((x0 - xmin) / step)))
            i1 = min(nx - 1, int(math.floor((x1 - xmin) / step)))
            j0 = max(0, int(math.ceil((z0 - zmin) / step)))
            j1 = min(nz - 1, int(math.floor((z1 - zmin) / step)))
            if i0 <= i1 and j0 <= j1:
                blocked[i0:i1 + 1, j0:j1 + 1] = True

    def cell_of(x, z):
        return int(round((x - xmin) / step)), int(round((z - zmin) / step))

    if start is None:
        start = (0.0, B.D / 2 + 1.15)
    si, sj = cell_of(*start)
    if not (0 <= si < nx and 0 <= sj < nz):
        raise ValueError("start outside grid")
    if blocked[si, sj]:
        # nudge to nearest free cell within 0.4 m
        for r in range(1, 9):
            found = None
            for di in range(-r, r + 1):
                for dj in range(-r, r + 1):
                    ii, jj = si + di, sj + dj
                    if 0 <= ii < nx and 0 <= jj < nz and not blocked[ii, jj]:
                        found = (ii, jj)
                        break
                if found:
                    break
            if found:
                si, sj = found
                break
    seen = np.zeros((nx, nz), dtype=bool)
    dq = deque([(si, sj)])
    seen[si, sj] = True
    while dq:
        i, j = dq.popleft()
        for di, dj in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            ii, jj = i + di, j + dj
            if 0 <= ii < nx and 0 <= jj < nz and not seen[ii, jj] and not blocked[ii, jj]:
                seen[ii, jj] = True
                dq.append((ii, jj))

    xs = xmin + np.arange(nx) * step
    zs = zmin + np.arange(nz) * step
    ix, iz = np.meshgrid(np.arange(nx), np.arange(nz), indexing="ij")
    inside = (np.abs(xs[ix]) <= B.W / 2 - B.T) & (np.abs(zs[iz]) <= B.D / 2 - B.T)
    reach_inside = seen & inside
    interior_area = float(reach_inside.sum()) * step * step
    clear_rect_area = (2 * B.in_x) * (2 * B.in_z)

    wp_out = []
    unreachable = []
    for item in waypoints:
        name, x, z = item[0], item[1], item[2]
        room = item[3] if len(item) > 3 else ""
        ci, cj = cell_of(x, z)
        ok = bool(0 <= ci < nx and 0 <= cj < nz and seen[ci, cj])
        nearest = None
        if not ok:
            free_idx = np.argwhere(seen)
            if len(free_idx):
                d2 = ((xs[free_idx[:, 0]] - x) ** 2 + (zs[free_idx[:, 1]] - z) ** 2)
                k = int(np.argmin(d2))
                nearest = [round(float(xs[free_idx[k, 0]]), 2), round(float(zs[free_idx[k, 1]]), 2),
                           round(float(math.sqrt(d2[k])), 2)]
        wp_out.append({"name": name, "x": x, "z": z, "room": room, "reachable": ok, "nearest_reachable": nearest})
        if not ok:
            unreachable.append(name)

    return {
        "method": "2D capsule flood-fill on 5 cm grid; static non-Door_* triangles with y in (floor+0.075, floor+1.86); radius 0.35 m",
        "capsule_diameter_m": 0.70,
        "grid_step_m": step,
        "start": [round(start[0], 3), round(start[1], 3)],
        "reachable_interior_area_m2": round(interior_area, 2),
        "interior_clear_rect_area_m2": round(clear_rect_area, 2),
        "reachable_interior_fraction": round(interior_area / clear_rect_area, 3),
        "triangles_tested": tri_considered,
        "waypoints": wp_out,
        "unreachable_waypoints": unreachable,
        "all_waypoints_reachable": len(unreachable) == 0,
    }
