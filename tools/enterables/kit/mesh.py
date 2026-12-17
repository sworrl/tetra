"""Tiny pure-Python mesh builder for the Tetra Walk-In Kit.

Authoring space is the *exported* (Godot / glTF) space: +X right, +Y up, +Z front,
metres.  ``blender_scene.py`` converts to Blender's Z-up space on import:
    blender = (x, -z, y)
so no sign flipping is needed in the builders.

Every face carries its own vertices and flat normal (low-poly faceted look,
cheap to export, no smoothing surprises).  Tiling materials get world-space
box-projected UVs aligned to the material's ``tile`` size; full-UV images
(rugs, posters, signs, paintings) must be given explicit 0..1 UVs.
"""
from __future__ import annotations

import math

from .materials import MATERIALS, mat_def


# ---------------------------------------------------------------------------
# vector helpers
# ---------------------------------------------------------------------------
def vadd(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def vsub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def vmul(a, s):
    return (a[0] * s, a[1] * s, a[2] * s)


def vdot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def vcross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def vlen(a):
    return math.sqrt(vdot(a, a))


def vnorm(a):
    l = vlen(a)
    if l < 1e-12:
        return (0.0, 1.0, 0.0)
    return (a[0] / l, a[1] / l, a[2] / l)


def rot_x(p, a):
    c, s = math.cos(a), math.sin(a)
    return (p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c)


def rot_y(p, a):
    c, s = math.cos(a), math.sin(a)
    return (p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c)


def rot_z(p, a):
    c, s = math.cos(a), math.sin(a)
    return (p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2])


def rot(p, yaw=0.0, pitch=0.0, roll=0.0):
    q = p
    if pitch:
        q = rot_x(q, pitch)
    if roll:
        q = rot_z(q, roll)
    if yaw:
        q = rot_y(q, yaw)
    return q


def newell(pts):
    nx = ny = nz = 0.0
    n = len(pts)
    for i in range(n):
        a = pts[i]
        b = pts[(i + 1) % n]
        nx += (a[1] - b[1]) * (a[2] + b[2])
        ny += (a[2] - b[2]) * (a[0] + b[0])
        nz += (a[0] - b[0]) * (a[1] + b[1])
    return vnorm((nx, ny, nz))


# ---------------------------------------------------------------------------
# box face geometry (local space, unit half extents supplied)
# ---------------------------------------------------------------------------
_BOX_FACES = [
    ("+x", [(1, -1, -1), (1, 1, -1), (1, 1, 1), (1, -1, 1)], (1, 0, 0)),
    ("-x", [(-1, -1, -1), (-1, -1, 1), (-1, 1, 1), (-1, 1, -1)], (-1, 0, 0)),
    ("+y", [(-1, 1, -1), (-1, 1, 1), (1, 1, 1), (1, 1, -1)], (0, 1, 0)),
    ("-y", [(-1, -1, -1), (1, -1, -1), (1, -1, 1), (-1, -1, 1)], (0, -1, 0)),
    ("+z", [(-1, -1, 1), (1, -1, 1), (1, 1, 1), (-1, 1, 1)], (0, 0, 1)),
    ("-z", [(-1, -1, -1), (-1, 1, -1), (1, 1, -1), (1, -1, -1)], (0, 0, -1)),
]


def _box_local_faces(sx, sy, sz, bevel=0.0):
    """Return list of (pts, mat_key, local_normal) for a box (optionally bevelled)."""
    hx, hy, hz = sx / 2.0, sy / 2.0, sz / 2.0
    if bevel <= 0.0:
        out = []
        for key, corners, nrm in _BOX_FACES:
            pts = [(c[0] * hx, c[1] * hy, c[2] * hz) for c in corners]
            out.append((pts, key, nrm))
        return out
    b = min(bevel, hx * 0.45, hy * 0.45, hz * 0.45)
    ax, ay, az = hx - b, hy - b, hz - b
    faces = []
    # six inset faces
    faces.append(([(-ax, -ay, hz), (ax, -ay, hz), (ax, ay, hz), (-ax, ay, hz)], "+z", (0, 0, 1)))
    faces.append(([(-ax, -ay, -hz), (-ax, ay, -hz), (ax, ay, -hz), (ax, -ay, -hz)], "-z", (0, 0, -1)))
    faces.append(([(hx, -ay, -az), (hx, ay, -az), (hx, ay, az), (hx, -ay, az)], "+x", (1, 0, 0)))
    faces.append(([(-hx, -ay, -az), (-hx, -ay, az), (-hx, ay, az), (-hx, ay, -az)], "-x", (-1, 0, 0)))
    faces.append(([(-ax, hy, -az), (-ax, hy, az), (ax, hy, az), (ax, hy, -az)], "+y", (0, 1, 0)))
    faces.append(([(-ax, -hy, -az), (ax, -hy, -az), (ax, -hy, az), (-ax, -hy, az)], "-y", (0, -1, 0)))
    # 12 edge chamfers
    for sy_ in (-1, 1):
        for sz_ in (-1, 1):
            # edges parallel to X
            faces.append(([
                (-ax, sy_ * hy, sz_ * az), (ax, sy_ * hy, sz_ * az),
                (ax, sy_ * ay, sz_ * hz), (-ax, sy_ * ay, sz_ * hz),
            ], "+y" if sy_ > 0 else "-y", (0, sy_, sz_)))
    for sx_ in (-1, 1):
        for sz_ in (-1, 1):
            # edges parallel to Y
            faces.append(([
                (sx_ * ax, -ay, sz_ * hz), (sx_ * ax, ay, sz_ * hz),
                (sx_ * hx, ay, sz_ * az), (sx_ * hx, -ay, sz_ * az),
            ], "+x" if sx_ > 0 else "-x", (sx_, 0, sz_)))
    for sx_ in (-1, 1):
        for sy_ in (-1, 1):
            # edges parallel to Z
            faces.append(([
                (sx_ * hx, sy_ * ay, -az), (sx_ * hx, sy_ * ay, az),
                (sx_ * ax, sy_ * hy, az), (sx_ * ax, sy_ * hy, -az),
            ], "+x" if sx_ > 0 else "-x", (sx_, sy_, 0)))
    # 8 corner triangles
    for sx_ in (-1, 1):
        for sy_ in (-1, 1):
            for sz_ in (-1, 1):
                faces.append(([
                    (sx_ * hx, sy_ * ay, sz_ * az),
                    (sx_ * ax, sy_ * hy, sz_ * az),
                    (sx_ * ax, sy_ * ay, sz_ * hz),
                ], ("+x" if sx_ > 0 else "-x"), (sx_, sy_, sz_)))
    return faces


class Geo:
    """Accumulates faces for one exported mesh node."""

    def __init__(self, name="Geo"):
        self.name = name
        self.verts = []
        self.faces = []
        self.uvs = []
        self.mats = []

    # -- low level ---------------------------------------------------------
    def face(self, pts, mat, uvs=None, out=None, uv_scale=1.0):
        pts = [(float(p[0]), float(p[1]), float(p[2])) for p in pts]
        if len(pts) < 3:
            return
        n = newell(pts)
        if out is not None and vdot(n, out) < 0:
            pts = list(reversed(pts))
            if uvs is not None:
                uvs = list(reversed(uvs))
            n = newell(pts)
        if vlen(n) == 0.0:
            return
        if uvs is None:
            defn = mat_def(mat)
            if defn.get("tile") is None and defn.get("tex"):
                raise ValueError("material %s is full-UV; explicit uvs required" % mat)
            tile = (defn.get("tile") or 1.0) * uv_scale
            ax, ay, az = abs(n[0]), abs(n[1]), abs(n[2])
            if ay >= ax and ay >= az:
                uvs = [(p[0] / tile, p[2] / tile) for p in pts]
            elif ax >= az:
                uvs = [(p[2] / tile, p[1] / tile) for p in pts]
            else:
                uvs = [(p[0] / tile, p[1] / tile) for p in pts]
        elif len(uvs) != len(pts):
            raise ValueError("uv count mismatch")
        base = len(self.verts)
        self.verts.extend(pts)
        self.faces.append(tuple(range(base, base + len(pts))))
        self.uvs.append([(float(u), float(v)) for u, v in uvs])
        self.mats.append(mat)

    def tri(self, a, b, c, mat, out=None, uvs=None):
        self.face([a, b, c], mat, uvs=uvs, out=out)

    def quad(self, a, b, c, d, mat, out=None, uvs=None):
        self.face([a, b, c, d], mat, uvs=uvs, out=out)

    # -- boxes -------------------------------------------------------------
    def box(self, center, size, mat, yaw=0.0, pitch=0.0, roll=0.0, bevel=0.0, mats=None):
        cx, cy, cz = center
        sx, sy, sz = size
        for pts, key, nrm in _box_local_faces(sx, sy, sz, bevel):
            wpts = []
            for p in pts:
                q = rot(p, yaw=yaw, pitch=pitch, roll=roll)
                wpts.append((cx + q[0], cy + q[1], cz + q[2]))
            wn = rot(nrm, yaw=yaw, pitch=pitch, roll=roll)
            use = mat
            if mats:
                use = mats.get(key, mat)
            self.face(wpts, use, out=wn)

    def box_multi(self, center, size, mats, yaw=0.0):
        """Box with a material per side ('+x','-x','+y','-y','+z','-z')."""
        self.box(center, size, mats.get("+x", next(iter(mats.values()))), yaw=yaw, mats=mats)

    # -- rounds ------------------------------------------------------------
    def cylinder(self, center, radius, height, mat, seg=8, r_top=None, cap_top=True,
                 cap_bottom=True, top_mat=None, bottom_mat=None, yaw=0.0, phase=0.0,
                 uv_scale=1.0):
        """Vertical cylinder; ``center`` is the bottom-centre."""
        return self.frustum(center, radius, radius if r_top is None else r_top, height, mat,
                            seg=seg, cap_top=cap_top, cap_bottom=cap_bottom,
                            top_mat=top_mat, bottom_mat=bottom_mat, yaw=yaw, phase=phase,
                            uv_scale=uv_scale)

    def frustum(self, center, r_bottom, r_top, height, mat, seg=10, cap_top=True,
                cap_bottom=True, top_mat=None, bottom_mat=None, yaw=0.0, phase=0.0,
                uv_scale=1.0):
        cx, cy, cz = center
        ang = [phase + 2 * math.pi * i / seg for i in range(seg)]
        bot, top = [], []
        for a in ang:
            p0 = rot_y((r_bottom * math.cos(a), 0.0, r_bottom * math.sin(a)), yaw)
            p1 = rot_y((r_top * math.cos(a), height, r_top * math.sin(a)), yaw)
            bot.append((cx + p0[0], cy + p0[1], cz + p0[2]))
            top.append((cx + p1[0], cy + p1[1], cz + p1[2]))
        for i in range(seg):
            j = (i + 1) % seg
            a = ang[i] + math.pi / seg
            radial = rot_y((math.cos(a), 0.0, math.sin(a)), yaw)
            self.face([bot[i], bot[j], top[j], top[i]], mat, out=radial, uv_scale=uv_scale)
        if cap_top and r_top > 1e-6:
            self.face(list(top), top_mat or mat, out=rot_y((0, 1, 0), yaw), uv_scale=uv_scale)
        if cap_bottom and r_bottom > 1e-6:
            self.face(list(bot), bottom_mat or mat, out=rot_y((0, -1, 0), yaw), uv_scale=uv_scale)

    def lathe(self, center, profile, mat, seg=10, yaw=0.0, phase=0.0, uv_scale=1.0):
        """Surface of revolution around a vertical axis through ``center``.
        profile = [(radius, y), ...] bottom to top; zero-radius ends are capped automatically."""
        cx, cy, cz = center
        ang = [phase + 2 * math.pi * i / seg for i in range(seg)]
        rings = []
        for (r, y) in profile:
            ring = []
            for a in ang:
                p = rot_y((r * math.cos(a), y, r * math.sin(a)), yaw)
                ring.append((cx + p[0], cy + p[1], cz + p[2]))
            rings.append(ring)
        for k in range(len(profile) - 1):
            r0, y0 = profile[k]
            r1, y1 = profile[k + 1]
            if r0 < 1e-6 and r1 < 1e-6:
                continue
            for i in range(seg):
                j = (i + 1) % seg
                a = ang[i] + math.pi / seg
                radial = rot_y((math.cos(a), 0.0, math.sin(a)), yaw)
                if r0 < 1e-6:
                    self.face([rings[k][i], rings[k + 1][j], rings[k + 1][i]], mat, out=radial, uv_scale=uv_scale)
                elif r1 < 1e-6:
                    self.face([rings[k][i], rings[k][j], rings[k + 1][i]], mat, out=radial, uv_scale=uv_scale)
                else:
                    self.face([rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]], mat, out=radial, uv_scale=uv_scale)
        if profile[0][0] > 1e-6:
            self.face(list(rings[0]), mat, out=rot_y((0, -1, 0), yaw), uv_scale=uv_scale)
        if profile[-1][0] > 1e-6:
            self.face(list(rings[-1]), mat, out=rot_y((0, 1, 0), yaw), uv_scale=uv_scale)

    def sphere(self, center, radius, mat, seg=10, rings=6, scale=(1.0, 1.0, 1.0), yaw=0.0):
        """Low-poly sphere centred on ``center``; scale = (x, y, z) ellipsoid factors."""
        cx, cy, cz = center
        # small props get an automatic low-poly sphere budget (knobs, fruit, blooms)
        if radius <= 0.055:
            seg, rings = min(seg, 6), min(rings, 3)
        elif radius <= 0.10:
            seg, rings = min(seg, 7), min(rings, 4)
        else:
            seg, rings = min(seg, 9), min(rings, 4)
        prof = []
        for i in range(rings + 1):
            a = -math.pi / 2 + math.pi * i / rings
            prof.append((radius * math.cos(a) * (scale[0] + scale[2]) * 0.5, radius * math.sin(a) * scale[1]))
        self.lathe((cx, cy, cz), prof, mat, seg=seg, yaw=yaw)

    # -- extruded convex profiles (gables, ramps, ridge caps) --------------
    def extrude_x(self, profile_zy, x0, x1, mat, mats=None):
        """Extrude convex (z, y) profile along X.  Profile counter-clockwise or clockwise both fine."""
        n = len(profile_zy)
        a = [(x0, y, z) for (z, y) in profile_zy]
        b = [(x1, y, z) for (z, y) in profile_zy]
        allpts = a + b
        gcx = sum(p[0] for p in allpts) / len(allpts)
        gcy = sum(p[1] for p in allpts) / len(allpts)
        gcz = sum(p[2] for p in allpts) / len(allpts)
        center = (gcx, gcy, gcz)

        def emit(pts, key):
            c = (sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts), sum(p[2] for p in pts) / len(pts))
            out = (c[0] - gcx, c[1] - gcy, c[2] - gcz)
            self.face(pts, (mats or {}).get(key, mat), out=out)

        # caps (fan)
        emit([a[0]] + a[1:], "-x")
        emit(list(reversed([b[0]] + b[1:])), "+x")
        for i in range(n):
            j = (i + 1) % n
            emit([a[i], a[j], b[j], b[i]], "side")

    def extrude_z(self, profile_xy, z0, z1, mat, mats=None):
        """Extrude convex (x, y) profile along Z."""
        n = len(profile_xy)
        a = [(x, y, z0) for (x, y) in profile_xy]
        b = [(x, y, z1) for (x, y) in profile_xy]
        allpts = a + b
        gcx = sum(p[0] for p in allpts) / len(allpts)
        gcy = sum(p[1] for p in allpts) / len(allpts)
        gcz = sum(p[2] for p in allpts) / len(allpts)

        def emit(pts, key):
            c = (sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts), sum(p[2] for p in pts) / len(pts))
            out = (c[0] - gcx, c[1] - gcy, c[2] - gcz)
            self.face(pts, (mats or {}).get(key, mat), out=out)

        emit([a[0]] + a[1:], "-z")
        emit(list(reversed([b[0]] + b[1:])), "+z")
        for i in range(n):
            j = (i + 1) % n
            emit([a[i], a[j], b[j], b[i]], "side")

    # -- transforms / diagnostics -----------------------------------------
    def translate(self, dx, dy, dz):
        self.verts = [(p[0] + dx, p[1] + dy, p[2] + dz) for p in self.verts]
        return self

    def tri_count(self):
        return sum(len(f) - 2 for f in self.faces)

    def bounds(self):
        if not self.verts:
            return {"min": [0, 0, 0], "max": [0, 0, 0]}
        xs = [p[0] for p in self.verts]
        ys = [p[1] for p in self.verts]
        zs = [p[2] for p in self.verts]
        return {"min": [min(xs), min(ys), min(zs)], "max": [max(xs), max(ys), max(zs)]}

    def materials(self):
        return sorted(set(self.mats))


def xf(cx, cz, yaw_deg, lx, lz):
    """Rotate a local (lx, lz) offset around (cx, cz) by yaw (Godot +Y rotation)."""
    a = math.radians(yaw_deg)
    c, s = math.cos(a), math.sin(a)
    return (cx + lx * c + lz * s, cz - lx * s + lz * c)
