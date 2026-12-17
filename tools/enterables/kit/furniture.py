"""Furniture, fittings and interior dressing for the Tetra Walk-In Kit.

All pieces are built from simple bevelled boxes / lathes so they stay low-poly
but read as real objects (legs, aprons, raised panels, knobs, handles, hinges).
Authoring coordinates are export coordinates: +Y up, +Z front, metres.
"""
from __future__ import annotations

import math

from .mesh import Geo, xf


# ---------------------------------------------------------------------------
# wall helpers
# ---------------------------------------------------------------------------
def wall_point(B, wall, along, inset=0.0):
    """Point on a wall's inner face moved ``inset`` metres into the room.
    Returns ((x, z), (nx, nz)) where (nx, nz) is the inward normal.

    ``wall`` is a perimeter side name ('left'/'right'/'back'/'front') or an
    explicit face: ('z', z_face, +1|-1) or ('x', x_face, +1|-1), which lets the
    same helpers dress partitions and half-walls.
    """
    if isinstance(wall, (tuple, list)):
        kind, face, sign = wall
        if kind == "z":
            return (along, face + sign * inset), (0.0, float(sign))
        return (face + sign * inset, along), (float(sign), 0.0)
    if wall == "left":
        return (-(B.W / 2 - B.T) + inset, along), (1.0, 0.0)
    if wall == "right":
        return ((B.W / 2 - B.T) - inset, along), (-1.0, 0.0)
    if wall == "back":
        return (along, -(B.D / 2 - B.T) + inset), (0.0, 1.0)
    if wall == "front":
        return (along, (B.D / 2 - B.T) - inset), (0.0, -1.0)
    raise ValueError(wall)


def wall_normal(B, wall):
    if isinstance(wall, (tuple, list)):
        kind, face, sign = wall
        return (0.0, float(sign)) if kind == "z" else (float(sign), 0.0)
    return {"left": (1.0, 0.0), "right": (-1.0, 0.0), "back": (0.0, 1.0), "front": (0.0, -1.0)}[wall]


def wall_yaw(wall):
    """Yaw that turns a +Z-facing furniture piece to face into the room from ``wall``."""
    key = wall if not isinstance(wall, (tuple, list)) else (wall[2] if wall[0] == "z" else None)
    if isinstance(wall, (tuple, list)):
        return 0.0 if wall[2] > 0 and wall[0] == "z" else (180.0 if wall[0] == "z" else (90.0 if wall[2] > 0 else -90.0))
    return {"left": 90.0, "right": -90.0, "back": 0.0, "front": 180.0}[wall]


def wall_box(g, B, wall, along, y, inset, along_len, y_len, depth_len, mat, **kw):
    """Axis-aligned box located relative to a wall's inner face."""
    (x, z), _ = wall_point(B, wall, along, inset)
    if isinstance(wall, (tuple, list)):
        along_x = wall[0] == "z"
    else:
        along_x = wall in ("front", "back")
    if along_x:
        size = (along_len, y_len, depth_len)
    else:
        size = (depth_len, y_len, along_len)
    g.box((x, y, z), size, mat, **kw)


def wall_image(g, B, wall, along, y, w, h, mat, frame_mat="Timber_Dark", frame=0.055,
               depth=0.06, poster=False, matte=False):
    """Framed painting (or paper poster) flush on a wall, with an upright full-UV face."""
    (x, z), (nx, nz) = wall_point(B, wall, along, 0.0)
    rx, rz = nz, -nx

    def place(u_off, v_off, n_off, l_r, l_n, hgt, m, **kw):
        cx = x + nx * n_off + rx * u_off
        cz = z + nz * n_off + rz * u_off
        cy = y + v_off
        sx = abs(rx) * l_r + abs(nx) * l_n
        sz = abs(rz) * l_r + abs(nz) * l_n
        g.box((cx, cy, cz), (sx, hgt, sz), m, **kw)

    if poster:
        place(0.0, 0.0, 0.012, w, 0.016, h, frame_mat)
        nf = 0.024
    else:
        # backing board
        place(0.0, 0.0, depth * 0.5, w + 0.01, depth, h + 0.01, frame_mat)
        if not matte:
            # four half-lapped frame mouldings, slightly proud of the backing
            place(0.0, h / 2 + frame / 2, depth + 0.012, w + 2 * frame, 0.045, frame, frame_mat, bevel=0.012)
            place(0.0, -(h / 2 + frame / 2), depth + 0.012, w + 2 * frame, 0.045, frame, frame_mat, bevel=0.012)
            place(w / 2 + frame / 2, 0.0, depth + 0.012, frame, 0.045, h, frame_mat, bevel=0.012)
            place(-(w / 2 + frame / 2), 0.0, depth + 0.012, frame, 0.045, h, frame_mat, bevel=0.012)
        nf = depth + 0.004
    cx = x + nx * nf
    cz = z + nz * nf
    bl = (cx - rx * w / 2, y - h / 2, cz - rz * w / 2)
    br = (cx + rx * w / 2, y - h / 2, cz + rz * w / 2)
    tr = (cx + rx * w / 2, y + h / 2, cz + rz * w / 2)
    tl = (cx - rx * w / 2, y + h / 2, cz - rz * w / 2)
    g.face([bl, br, tr, tl], mat, uvs=[(0, 0), (1, 0), (1, 1), (0, 1)], out=(nx, 0.0, nz))


def window_box(B, g, side, a, b, sill_y, base=None, style="flowers"):
    """Timber window box under an exterior window with foliage / blooms."""
    base = B.F if base is None else base
    xc = (a + b) / 2
    w = (b - a) + 0.12
    if side == "front":
        zf = B.D / 2 + 0.16
        g.box((xc, sill_y - 0.24, zf), (w, 0.20, 0.24), "Wood_Furniture", bevel=0.012)
        g.box((xc, sill_y - 0.135, zf), (w - 0.04, 0.03, 0.18), "Dark_Interior")
        zc = zf
    elif side == "left":
        xf = -(B.W / 2 + 0.16)
        g.box((xf, sill_y - 0.24, xc), (0.24, 0.20, w), "Wood_Furniture", bevel=0.012)
        g.box((xf, sill_y - 0.135, xc), (0.18, 0.03, w - 0.04), "Dark_Interior")
        zc = xf
    else:
        return
    n = max(2, int(w / 0.46))
    for i in range(n):
        t = (i + 0.5) / n
        if side == "front":
            px, pz = a + t * (b - a), zc
        else:
            px, pz = zc, a + t * (b - a)
        yy = sill_y - 0.11
        g.sphere((px, yy + 0.05, pz), 0.11, "Leaf_Green", seg=7, rings=3, scale=(1.0, 0.85, 1.0))
        if style == "flowers":
            g.sphere((px - 0.04, yy + 0.15, pz + (0.04 if side == "front" else 0.0)), 0.045,
                     "Flower_Red" if i % 3 == 0 else ("Flower_Yellow" if i % 3 == 1 else "Flower_Red"))


# ---------------------------------------------------------------------------
# small table-top / shelf items
# ---------------------------------------------------------------------------
def mug(g, x, y, z, mat="Ceramic_Cream", r=0.05, h=0.115):
    g.cylinder((x, y, z), r, h, mat, seg=7)
    g.box((x + r + 0.018, y + h * 0.52, z), (0.032, 0.05, 0.025), mat)


def tankard(g, x, y, z, s=1.0):
    g.cylinder((x, y, z), 0.052 * s, 0.15 * s, "Metal_Iron", seg=6, top_mat="Dark_Interior")
    g.cylinder((x, y + 0.15 * s, z), 0.056 * s, 0.022 * s, "Metal_Brass", seg=6, cap_bottom=False)
    g.box((x + 0.075 * s, y + 0.085 * s, z), (0.04 * s, 0.09 * s, 0.028 * s), "Metal_Iron")


def bottle(g, x, y, z, mat="Glass_Bottle", s=1.0, cork=True):
    prof = [(0.036 * s, 0.0), (0.036 * s, 0.15 * s), (0.014 * s, 0.30 * s)]
    g.lathe((x, y, z), prof, mat, seg=6)
    if cork:
        g.cylinder((x, y + 0.30 * s, z), 0.014 * s, 0.028 * s, "Timber_Dark", seg=5, cap_bottom=False)


def jar(g, x, y, z, mat="Ceramic_Cream", s=1.0, lid="Timber_Dark"):
    g.lathe((x, y, z), [(0.052 * s, 0.0), (0.062 * s, 0.03 * s), (0.05 * s, 0.155 * s)], mat, seg=6)
    g.cylinder((x, y + 0.155 * s, z), 0.052 * s, 0.03 * s, lid, seg=6, cap_bottom=False)


def plate_stack(g, x, y, z, r=0.105, n=3, mat="Ceramic_Cream"):
    for i in range(min(n, 4)):
        g.cylinder((x, y + i * 0.014, z), r, 0.012, mat, seg=6)
    g.cylinder((x, y + min(n, 4) * 0.014, z), r * 0.86, 0.006, "Ceramic_Blue", seg=6)


def bowl(g, x, y, z, r=0.10, mat="Ceramic_Cream", fruit=None):
    g.lathe((x, y, z), [(0.045 * r / 0.1, 0.0), (0.075 * r / 0.1, 0.012), (r, 0.06), (r * 0.94, 0.075)], mat, seg=8, uv_scale=1.0)
    g.cylinder((x, y + 0.055, z), r * 0.85, 0.01, "Dark_Interior", seg=10) if False else None
    if fruit:
        for i in range(fruit):
            a = i * 2.1
            g.sphere((x + 0.035 * math.cos(a), y + 0.085, z + 0.035 * math.sin(a)), 0.038,
                     "Flower_Red" if i % 2 == 0 else "Cheese", seg=6, rings=4)


def candle(g, x, y, z, h=0.16, holder=True):
    if holder:
        g.lathe((x, y, z), [(0.05, 0.0), (0.055, 0.012), (0.028, 0.03), (0.024, 0.045)], "Metal_Brass", seg=8)
        yb = y + 0.045
    else:
        yb = y
    g.cylinder((x, yb, z), 0.017, h, "Candle_Wax", seg=6)
    g.lathe((x, yb + h, z), [(0.008, 0.0), (0.011, 0.012), (0.006, 0.03), (0.0, 0.046)], "Flame", seg=5)


def loaf(g, x, y, z, yaw=0.0, s=1.0):
    g.box((x, y + 0.045 * s, z), (0.26 * s, 0.09 * s, 0.14 * s), "Bread", yaw=math.radians(yaw), bevel=0.03 * s)


def cutting_board(g, x, y, z, w=0.36, d=0.24, yaw=0.0):
    g.box((x, y + 0.012, z), (w, 0.024, d), "Wood_Furniture", yaw=math.radians(yaw), bevel=0.008)
    g.box((x + w / 2 + 0.02, y + 0.014, z), (0.06, 0.02, 0.07), "Timber_Dark", yaw=math.radians(yaw), bevel=0.006)


def cheese(g, x, y, z, yaw=0.0):
    g.cylinder((x, y, z), 0.10, 0.07, "Cheese", seg=8, top_mat="Cheese")
    g.box((x - 0.07, y + 0.068, z + 0.02), (0.10, 0.008, 0.09), "Bread", yaw=math.radians(yaw))


def book_row(g, x0, x1, y, z, along="x", seed=1, lean=True):
    """Row of books sitting on a shelf; along = 'x' (spine in XZ line at z) or 'z' (line at x)."""
    rng = _Rng(seed)
    colors = ["Book_Red", "Book_Green", "Book_Blue", "Book_Tan", "Book_Brown", "Book_Cream"]
    p = x0
    i = 0
    while p < x1 - 0.03:
        th = rng.range(0.022, 0.052)
        h = rng.range(0.15, 0.27)
        d = rng.range(0.15, 0.2)
        mat = colors[rng.int(len(colors))]
        if p + th > x1:
            break
        if along == "x":
            g.box((p + th / 2, y + h / 2, z + rng.range(-0.012, 0.012)), (th, h, d), mat)
        else:
            g.box((z + rng.range(-0.012, 0.012), y + h / 2, p + th / 2), (d, h, th), mat)
        p += th + rng.range(0.002, 0.008)
        i += 1
    return p


class _Rng:
    """Tiny deterministic LCG so geometry is identical on every machine / Python."""
    def __init__(self, seed):
        self.s = (seed * 2654435761 + 1013904223) & 0x7FFFFFFF

    def next(self):
        self.s = (1103515245 * self.s + 12345) & 0x7FFFFFFF
        return self.s / 0x7FFFFFFF

    def range(self, a, b):
        return a + (b - a) * self.next()

    def int(self, n):
        return int(self.next() * n) % n


def ledger_stack(g, x, y, z, n=3, yaw=0.0):
    mats = ["Book_Brown", "Book_Red", "Book_Blue", "Book_Tan"]
    yy = y
    for i in range(n):
        th = 0.045 + (i % 2) * 0.012
        g.box((x + 0.01 * i, yy + th / 2, z + 0.008 * i), (0.30 - 0.02 * i, th, 0.22), mats[i % len(mats)],
              yaw=math.radians(yaw + (i - 1) * 5))
        yy += th


def potted_plant(g, x, y, z, s=1.0, flowers=False):
    g.lathe((x, y, z), [(0.105 * s, 0.0), (0.15 * s, 0.03 * s), (0.165 * s, 0.23 * s), (0.15 * s, 0.24 * s)], "Clay_Terracotta", seg=8)
    g.cylinder((x, y + 0.232 * s, z), 0.14 * s, 0.012, "Dark_Interior", seg=8, cap_bottom=False)
    for i, (dx, dz, dy, r) in enumerate([(0, 0, 0.45, 0.155), (0.11, 0.04, 0.37, 0.12), (-0.10, 0.05, 0.39, 0.12),
                                         (-0.04, -0.09, 0.47, 0.125)]):
        g.sphere((x + dx * s, y + dy * s, z + dz * s), r * s, "Leaf_Green" if i % 2 else "Leaf_Green_Dark", seg=7, rings=3)
    if flowers:
        for i in range(3):
            a = i * 2.1
            g.sphere((x + 0.11 * s * math.cos(a), y + (0.54 + 0.05 * (i % 2)) * s, z + 0.11 * s * math.sin(a)), 0.04 * s,
                     "Flower_Red" if i % 2 else "Flower_Yellow", seg=5, rings=3)


# ---------------------------------------------------------------------------
# big furniture
# ---------------------------------------------------------------------------
def table(g, cx, cz, w=1.25, d=0.78, h=0.76, yaw=0.0, top_mat="Wood_Furniture", leg_mat="Timber_Dark", base=0.10, apron=True):
    yw = math.radians(yaw)
    top_y = base + h
    g.box((cx, top_y - 0.035, cz), (w, 0.07, d), top_mat, yaw=yw, bevel=0.014)
    if apron:
        for lz in (-(d / 2 - 0.075), (d / 2 - 0.075)):
            px, pz = xf(cx, cz, yaw, 0.0, lz)
            g.box((px, top_y - 0.115, pz), (w - 0.18, 0.095, 0.042), leg_mat, yaw=yw)
        for lx in (-(w / 2 - 0.075), (w / 2 - 0.075)):
            px, pz = xf(cx, cz, yaw, lx, 0.0)
            g.box((px, top_y - 0.115, pz), (0.042, 0.095, d - 0.18), leg_mat, yaw=yw)
    for lx in (-(w / 2 - 0.085), (w / 2 - 0.085)):
        for lz in (-(d / 2 - 0.085), (d / 2 - 0.085)):
            px, pz = xf(cx, cz, yaw, lx, lz)
            g.box((px, base + (h - 0.07) / 2, pz), (0.075, h - 0.07, 0.075), leg_mat, yaw=yw)


def chair(g, cx, cz, yaw=0.0, base=0.10, seat_h=0.46, cushion=None, mat="Wood_Furniture", leg_mat="Timber_Dark"):
    """Chair facing its local +Z; ``yaw`` rotates it (0 faces +Z, 180 faces -Z, 90 faces +X)."""
    yw = math.radians(yaw)
    sw = 0.44
    # seat slab
    g.box((cx, base + seat_h - 0.025, cz), (sw, 0.05, sw), mat, yaw=yw, bevel=0.014)
    if cushion:
        g.box((cx, base + seat_h + 0.022, cz), (sw - 0.07, 0.045, sw - 0.07), cushion, yaw=yw)
    # four legs
    for lx in (-0.18, 0.18):
        for lz in (-0.18, 0.18):
            px, pz = xf(cx, cz, yaw, lx, lz)
            if lz < 0:
                # rear legs rise into the back posts
                g.box((px, base + (seat_h + 0.44) / 2, pz), (0.05, seat_h + 0.44, 0.05), leg_mat, yaw=yw)
            else:
                g.box((px, base + (seat_h - 0.05) / 2, pz), (0.048, seat_h - 0.05, 0.048), leg_mat, yaw=yw)
    # stretchers
    for lx in (-0.18, 0.18):
        px, pz = xf(cx, cz, yaw, lx, 0.0)
        g.box((px, base + 0.17, pz), (0.03, 0.035, 0.36), leg_mat, yaw=yw)
    px, pz = xf(cx, cz, yaw, 0.0, 0.18)
    g.box((px, base + 0.21, pz), (0.36, 0.032, 0.03), leg_mat, yaw=yw)
    # backrest: curved-look top rail + two slats
    for (ly, lh) in ((0.88, 0.12), (0.70, 0.075)):
        px, pz = xf(cx, cz, yaw, 0.0, -0.19)
        g.box((px, base + ly, pz), (0.42, lh, 0.04), mat, yaw=yw)
    for lx in (-0.11, 0.11):
        px, pz = xf(cx, cz, yaw, lx, -0.19)
        g.box((px, base + 0.74, pz), (0.035, 0.24, 0.028), leg_mat, yaw=yw)


def stool(g, cx, cz, h=0.50, base=0.10, seat_mat="Wood_Furniture", leg_mat="Timber_Dark", r=0.17):
    g.cylinder((cx, base + h - 0.04, cz), r, 0.04, seat_mat, seg=9, top_mat=seat_mat)
    for i in range(4):
        a = math.pi / 4 + i * math.pi / 2
        px, pz = cx + (r * 0.62) * math.cos(a), cz + (r * 0.62) * math.sin(a)
        g.box((px, base + (h - 0.04) / 2, pz), (0.04, h - 0.04, 0.04), leg_mat, yaw=a)
    # foot ring
    g.cylinder((cx, base + 0.17, cz), r * 0.72, 0.03, leg_mat, seg=8, top_mat=leg_mat, cap_top=False, cap_bottom=False)


def bench(g, cx, cz, w=1.6, d=0.36, h=0.46, yaw=0.0, base=0.10, mat="Wood_Furniture", leg_mat="Timber_Dark"):
    yw = math.radians(yaw)
    g.box((cx, base + h - 0.035, cz), (w, 0.07, d), mat, yaw=yw, bevel=0.014)
    for sx in (-1, 1):
        px, pz = xf(cx, cz, yaw, sx * (w / 2 - 0.14), 0.0)
        g.box((px, base + (h - 0.07) / 2, pz), (0.10, h - 0.07, d - 0.06), leg_mat, yaw=yw)
        px, pz = xf(cx, cz, yaw, sx * (w / 2 - 0.14), 0.0)
        g.box((px, base + 0.12, pz), (0.07, 0.07, d + 0.06), leg_mat, yaw=yw)


def bed(g, cx, cz, w=1.0, l=1.98, yaw=0.0, base=0.10, blanket="Fabric_Blanket", linen="Fabric_Linen", head="Wood_Furniture", frame="Timber_Dark", pillows=1):
    """Bed with head at local -Z.  w = mattress width (local X), l = total length (local Z)."""
    yw = math.radians(yaw)

    def P(lx, y, lz):
        px, pz = xf(cx, cz, yaw, lx, lz)
        return (px, base + y, pz)

    # side rails
    for lx in (-(w / 2 - 0.02), (w / 2 - 0.02)):
        g.box(P(lx, 0.27, 0.0), (0.07, 0.20, l - 0.16), frame, yaw=yw)
    # legs
    for sx in (-1, 1):
        for sz in (-1, 1):
            lx = sx * (w / 2 - 0.045)
            lz = sz * (l / 2 - 0.06)
            g.box(P(lx, 0.19, lz), (0.09, 0.38, 0.09), frame, yaw=yw)
    # headboard: two posts + panelled head
    for sx in (-1, 1):
        g.box(P(sx * (w / 2 + 0.01), 0.58, -(l / 2 - 0.02)), (0.09, 1.16, 0.09), frame, yaw=yw)
    g.box(P(0.0, 0.77, -(l / 2 - 0.02)), (w + 0.02, 0.62, 0.06), head, yaw=yw, bevel=0.018)
    g.box(P(0.0, 1.03, -(l / 2 - 0.02)), (w * 0.62, 0.13, 0.075), frame, yaw=yw)
    # footboard
    g.box(P(0.0, 0.40, (l / 2 - 0.03)), (w + 0.06, 0.52, 0.065), head, yaw=yw, bevel=0.018)
    g.box(P(0.0, 0.67, (l / 2 - 0.03)), (w + 0.12, 0.07, 0.09), frame, yaw=yw)
    # mattress
    g.box(P(0.0, 0.47, 0.02), (w - 0.08, 0.24, l - 0.20), linen, yaw=yw, bevel=0.045)
    # blanket over lower two thirds + side/foot drapes
    bl_len = l * 0.60
    bl_cz = (l / 2 - 0.09) - bl_len / 2
    g.box(P(0.0, 0.605, bl_cz), (w - 0.02, 0.09, bl_len), blanket, yaw=yw, bevel=0.035)
    for sx in (-1, 1):
        g.box(P(sx * (w / 2 - 0.005), 0.48, bl_cz), (0.05, 0.30, bl_len), blanket, yaw=yw)
    g.box(P(0.0, 0.47, l / 2 - 0.025), (w + 0.02, 0.33, 0.055), blanket, yaw=yw)
    # pillow(s)
    if pillows >= 1:
        g.box(P(-0.02 if pillows > 1 else 0.0, 0.655, -(l / 2 - 0.40)), (w * 0.68 if pillows == 1 else w * 0.42, 0.135, 0.42), linen, yaw=yw, bevel=0.05)
    if pillows >= 2:
        g.box(P(w * 0.25, 0.645, -(l / 2 - 0.44)), (w * 0.40, 0.13, 0.40), linen, yaw=yw, bevel=0.05)
    # folded blanket at the foot
    g.box(P(0.02, 0.72, l / 2 - 0.30), (w * 0.7, 0.07, 0.28), "Cloth_Red" if blanket != "Fabric_Blanket" else "Cloth_Blue", yaw=yw)


def wardrobe(g, cx, cz, w=1.15, d=0.56, h=2.05, yaw=0.0, base=0.10, mat="Wood_Furniture", trim="Timber_Dark", open_door=False):
    """Two-door panelled wardrobe facing local +Z."""
    yw = math.radians(yaw)

    def P(lx, y, lz):
        px, pz = xf(cx, cz, yaw, lx, lz)
        return (px, base + y, pz)

    # plinth + carcass
    g.box(P(0.0, 0.06, 0.0), (w + 0.05, 0.12, d + 0.02), trim, yaw=yw, bevel=0.012)
    g.box(P(0.0, 0.12 + (h - 0.12) / 2, 0.0), (w, h - 0.12, d), mat, yaw=yw, bevel=0.014)
    # cornice
    g.box(P(0.0, h - 0.015, 0.0), (w + 0.12, 0.09, d + 0.06), trim, yaw=yw, bevel=0.02)
    g.box(P(0.0, h - 0.075, 0.0), (w + 0.06, 0.06, d + 0.025), trim, yaw=yw)
    # two doors with raised frames
    dw = w / 2 - 0.035
    zf = d / 2
    for sx in (-1, 1):
        dx = sx * (w / 4)
        g.box(P(dx, 0.14 + (h - 0.26) / 2, zf + 0.012), (dw, h - 0.28, 0.035), mat, yaw=yw, bevel=0.01)
        # raised panel + rails
        for (py, ph) in ((0.32, 0.11), (h - 0.34, 0.11), (0.62, 0.08), (h - 0.68, 0.08)):
            g.box(P(dx, py, zf + 0.038), (dw - 0.12, ph, 0.018), mat, yaw=yw)
        g.box(P(dx - dw / 2 + 0.055, 0.14 + (h - 0.26) / 2, zf + 0.038), (0.075, h - 0.30, 0.018), mat, yaw=yw)
        g.box(P(dx + dw / 2 - 0.055, 0.14 + (h - 0.26) / 2, zf + 0.038), (0.075, h - 0.30, 0.018), mat, yaw=yw)
        # brass knob + escutcheon
        gx = sx * 0.065
        g.box(P(gx, 1.06, zf + 0.05), (0.045, 0.14, 0.02), "Metal_Brass", yaw=yw, bevel=0.006)
        kx, ky, kz = P(gx, 1.06, zf + 0.085)
        g.sphere((kx, ky, kz), 0.03, "Metal_Brass", seg=8, rings=5)
        g.box(P(gx, 1.06, zf + 0.06), (0.022, 0.022, 0.045), "Metal_Brass", yaw=yw)
    # top vents / small pediment detail
    g.box(P(0.0, h + 0.045, 0.0), (w * 0.5, 0.05, d * 0.55), trim, yaw=yw, bevel=0.012)


def locker(g, cx, cz, w=0.5, d=0.5, h=1.9, yaw=0.0, base=0.10, number=1):
    """Steel worker's locker facing local +Z."""
    yw = math.radians(yaw)

    def P(lx, y, lz):
        px, pz = xf(cx, cz, yaw, lx, lz)
        return (px, base + y, pz)

    g.box(P(0.0, 0.04, 0.0), (w + 0.02, 0.08, d + 0.02), "Metal_Iron", yaw=yw)
    g.box(P(0.0, 0.08 + (h - 0.08) / 2, 0.0), (w, h - 0.08, d), "Metal_Iron", yaw=yw, bevel=0.014)
    g.box(P(0.0, h - 0.02, 0.0), (w + 0.035, 0.055, d + 0.035), "Metal_Iron", yaw=yw)
    # door skin
    g.box(P(0.0, h * 0.52, d / 2 + 0.012), (w - 0.07, h - 0.22, 0.028), "Metal_Iron", yaw=yw, bevel=0.01)
    # louvre slits
    for i in range(5):
        g.box(P(0.0, h - 0.38 - i * 0.075, d / 2 + 0.03), (w * 0.46, 0.032, 0.014), "Dark_Interior", yaw=yw)
    # engraved number plate + handle + hinges
    g.box(P(0.0, h - 0.64, d / 2 + 0.03), (0.16, 0.09, 0.012), "Metal_Brass", yaw=yw)
    g.box(P(w * 0.30, h * 0.52, d / 2 + 0.035), (0.045, 0.19, 0.03), "Metal_Brass", yaw=yw)
    g.box(P(w * 0.30, h * 0.52, d / 2 + 0.06), (0.03, 0.12, 0.035), "Metal_Brass", yaw=yw)
    for yy in (0.30, h - 0.30):
        g.box(P(-w / 2 + 0.025, yy, d / 2 + 0.026), (0.045, 0.10, 0.022), "Metal_Iron", yaw=yw)


def bookcase(g, cx, cz, w=1.0, d=0.34, h=1.9, yaw=0.0, base=0.10, shelves=4, fill=True, seed=1, mat="Wood_Furniture", trim="Timber_Dark"):
    """Open bookcase facing local +Z with books + a few curios."""
    yw = math.radians(yaw)

    def P(lx, y, lz):
        px, pz = xf(cx, cz, yaw, lx, lz)
        return (px, base + y, pz)

    # carcass: sides, top, bottom, back
    for sx in (-1, 1):
        g.box(P(sx * (w / 2 - 0.025), (h - 0.08) / 2 + 0.04, 0.0), (0.05, h - 0.08, d), mat, yaw=yw)
    g.box(P(0.0, h - 0.03, 0.0), (w + 0.06, 0.06, d + 0.04), trim, yaw=yw, bevel=0.012)
    g.box(P(0.0, 0.045, 0.0), (w, 0.09, d), trim, yaw=yw)
    g.box(P(0.0, (h - 0.08) / 2 + 0.04, -(d / 2 - 0.015)), (w - 0.09, h - 0.12, 0.03), trim, yaw=yw)
    gap = (h - 0.18) / shelves
    rng = _Rng(seed)
    for i in range(shelves):
        sy = 0.09 + i * gap + gap
        if i < shelves - 1:
            g.box(P(0.0, sy, 0.0), (w - 0.095, 0.035, d - 0.03), mat, yaw=yw)
        if fill:
            top_y = sy + 0.02
            # books begin at left, leave a gap for an object on some shelves
            book_rows = [(w / 2 - 0.075), (-w / 2 + 0.075)]
            end = w / 2 - 0.055
            x0 = -w / 2 + 0.06
            if i % 2 == 0:
                stop = x0 + (w - 0.12) * (0.55 + 0.25 * rng.next())
                # books along local X at z front
                p = x0
                colors = ["Book_Red", "Book_Green", "Book_Blue", "Book_Tan", "Book_Brown", "Book_Cream"]
                while p < stop:
                    th = rng.range(0.026, 0.05)
                    bh = rng.range(0.17, 0.30)
                    if p + th > stop:
                        break
                    px, py, pz = P(p + th / 2, top_y + bh / 2, 0.03 + rng.range(-0.01, 0.01))
                    g.box((px, py, pz), (th, bh, 0.155), colors[rng.int(len(colors))], yaw=yw + rng.range(-0.03, 0.03))
                    p += th + 0.004
                # a curio on the right
                px, py, pz = P(w * 0.25, top_y, 0.045)
                if i // 2 % 2 == 0:
                    jar(g, px, py, pz, "Ceramic_Blue", s=0.85)
                else:
                    g.sphere((px, py + 0.09, pz), 0.075, "Ceramic_Cream", seg=8, rings=5)
                    g.cylinder((px, py + 0.15, pz), 0.03, 0.035, "Metal_Brass", seg=7)
            else:
                p = x0 + 0.02
                stop = x0 + (w - 0.12) * (0.45 + 0.2 * rng.next())
                colors = ["Book_Blue", "Book_Brown", "Book_Tan", "Book_Red", "Book_Cream"]
                while p < stop:
                    th = rng.range(0.024, 0.048)
                    bh = rng.range(0.16, 0.27)
                    if p + th > stop:
                        break
                    px, py, pz = P(p + th / 2, top_y + bh / 2, 0.03)
                    g.box((px, py, pz), (th, bh, 0.15), colors[rng.int(len(colors))], yaw=yw)
                    p += th + 0.004
                px, py, pz = P(w * 0.22, top_y, 0.03)
                jar(g, px, py, pz, "Ceramic_Cream", s=0.8)
                px, py, pz = P(w * 0.36, top_y, 0.04)
                bottle(g, px, py, pz, "Glass_Bottle", s=0.8)


def crate(g, cx, cz, w=0.58, h=0.52, d=0.58, yaw=0.0, base=0.10, mat="Wood_Furniture", trim="Timber_Dark", slats=True):
    """Slatted wooden crate with corner posts."""
    yw = math.radians(yaw)

    def P(lx, y, lz):
        px, pz = xf(cx, cz, yaw, lx, lz)
        return (px, base + y, pz)

    g.box(P(0.0, h * 0.5, 0.0), (w - 0.045, h - 0.05, d - 0.045), mat, yaw=yw)
    if slats:
        for sx in (-1, 1):
            for sz in (-1, 1):
                g.box(P(sx * (w / 2 - 0.032), h * 0.5, sz * (d / 2 - 0.032)), (0.058, h, 0.058), trim, yaw=yw)
        for yy in (0.065, h - 0.065):
            for sz in (-1, 1):
                g.box(P(0.0, yy, sz * (d / 2 - 0.012)), (w - 0.02, 0.075, 0.032), trim, yaw=yw)
        # diagonal brace across the front face
        g.box(P(0.0, h * 0.5, d / 2 + 0.004), (math.hypot(w - 0.13, h - 0.13), 0.062, 0.026), trim, yaw=yw, roll=0.66)
    g.box(P(0.0, h + 0.005, 0.0), (w - 0.045, 0.028, d - 0.045), mat, yaw=yw)


def barrel(g, cx, cz, r=0.29, h=0.86, base=0.10, yaw=0.0, mat="Wood_Furniture"):
    """Bulging staved barrel with iron hoops and a timber lid."""
    prof = [(r * 0.80, 0.0), (r * 0.94, 0.12), (r, h * 0.5), (r * 0.94, h - 0.12), (r * 0.80, h)]
    g.lathe((cx, base, cz), prof, mat, seg=10, yaw=math.radians(yaw))
    for yy, rr in ((0.13, 0.945), (h * 0.5, 1.006), (h - 0.13, 0.945)):
        g.lathe((cx, base + yy, cz), [(r * rr, 0.0), (r * rr * 1.015, 0.062)],
                "Metal_Iron", seg=10, yaw=math.radians(yaw))
        # close the thin band so no gap shows through
    g.cylinder((cx, base + h - 0.018, cz), r * 0.80, 0.035, mat, seg=10, top_mat="Timber_Dark")


def sack(g, cx, cz, base=0.10, s=1.0, yaw=0.0, mat="Bread"):
    yw = math.radians(yaw)
    g.lathe((cx, base, cz), [(0.17 * s, 0.0), (0.23 * s, 0.09 * s), (0.20 * s, 0.34 * s), (0.11 * s, 0.45 * s), (0.13 * s, 0.50 * s)], mat, seg=9, yaw=yw)
    g.box((cx, base + 0.50 * s, cz), (0.22 * s, 0.04 * s, 0.22 * s), "Timber_Dark", yaw=yw, bevel=0.015)


def log_stack(g, cx, cz, w=0.9, depth=0.5, n=4, base=0.10, yaw=0.0):
    """Small pile of split firewood."""
    yw = math.radians(yaw)
    r = 0.055
    for row in range(n):
        cols = max(1, 5 - row)
        for i in range(cols):
            lx = (i - (cols - 1) / 2) * 0.115
            ly = base + r + row * 0.095
            px, pz = xf(cx, cz, yaw, lx, 0.0)
            g.box((px, ly, pz), (0.105, 0.095, depth), "Timber_Dark" if (i + row) % 2 else "Wood_Furniture",
                  yaw=yw + 0.02 * ((i % 3) - 1), bevel=0.026)


def plank_stack(g, cx, cz, w=1.1, d=0.32, n=5, base=0.10, yaw=0.0):
    yw = math.radians(yaw)
    for i in range(n):
        px, pz = xf(cx, cz, yaw, 0.02 * ((i % 3) - 1), 0.012 * ((i % 2) * 2 - 1))
        g.box((px, base + 0.025 + i * 0.052, pz), (w - 0.03 * (i % 2), 0.048, d), "Wood_Siding" if i % 2 else "Wood_Furniture",
              yaw=yw + 0.04 * ((i % 2) * 2 - 1))


# ---------------------------------------------------------------------------
# stove / fireplace
# ---------------------------------------------------------------------------
def stove(g, cx, cz, yaw=0.0, base=0.10, pipe_top=3.04, pipe=True, kettle=True, rng=None, pipe_cap=False):
    """Cast-iron box stove on a brick hearth; faces local +Z; flue rises behind the body."""
    yw = math.radians(yaw)

    def P(lx, y, lz):
        px, pz = xf(cx, cz, yaw, lx, lz)
        return (px, base + y, pz)

    # brick hearth pad
    g.box(P(0.0, 0.025, 0.05), (1.04, 0.05, 1.00), "Brick_Red", yaw=yw)
    g.box(P(0.0, 0.053, 0.05), (0.98, 0.018, 0.94), "Stone_Foundation", yaw=yw)
    # feet
    for lx in (-0.26, 0.26):
        for lz in (-0.21, 0.21):
            g.box(P(lx, 0.13, lz), (0.075, 0.14, 0.075), "Metal_Iron", yaw=yw)
    # firebox body + top plate
    g.box(P(0.0, 0.50, 0.0), (0.64, 0.62, 0.54), "Metal_Iron", yaw=yw, bevel=0.03)
    g.box(P(0.0, 0.845, 0.0), (0.74, 0.065, 0.64), "Metal_Iron", yaw=yw, bevel=0.022)
    g.box(P(0.0, 0.80, 0.0), (0.68, 0.05, 0.58), "Metal_Iron", yaw=yw)
    # cast door on the front (+Z)
    g.box(P(0.0, 0.48, 0.285), (0.46, 0.40, 0.035), "Metal_Iron", yaw=yw, bevel=0.016)
    g.box(P(0.0, 0.50, 0.306), (0.32, 0.25, 0.018), "Dark_Interior", yaw=yw)
    for dy in (-0.06, 0.0, 0.06):
        g.box(P(0.0, 0.50 + dy, 0.318), (0.18, 0.022, 0.014), "Ember_Glow", yaw=yw)
    # door handle, hinges, latches
    for hx in (-0.24, 0.24):
        g.box(P(hx, 0.48, 0.29), (0.045, 0.09, 0.035), "Metal_Iron", yaw=yw)
    g.box(P(0.255, 0.48, 0.31), (0.035, 0.20, 0.03), "Metal_Brass", yaw=yw)
    g.box(P(0.255, 0.48, 0.335), (0.024, 0.12, 0.04), "Metal_Brass", yaw=yw)
    # ash lip
    g.box(P(0.0, 0.245, 0.32), (0.52, 0.04, 0.11), "Metal_Iron", yaw=yw)
    # flue collar + pipe through the ceiling/roof
    if pipe:
        ptop = pipe_top
        g.cylinder(P(0.0, 0.885, -0.12), 0.10, 0.10, "Metal_Iron", seg=10)
        g.cylinder(P(0.0, 0.96, -0.12), 0.07, ptop - 0.96, "Metal_Iron", seg=9)
        # pipe collars
        for yy in (1.6, 2.55):
            if yy < ptop:
                g.cylinder(P(0.0, yy, -0.12), 0.082, 0.055, "Metal_Iron", seg=9)
        if pipe_cap:
            # rain cap on the roof end
            g.cylinder(P(0.0, ptop, -0.12), 0.06, 0.14, "Metal_Iron", seg=8)
            g.lathe(P(0.0, ptop + 0.14, -0.12), [(0.24, 0.0), (0.24, 0.035), (0.0, 0.15)], "Metal_Iron", seg=10)
            for i in range(4):
                a = i * math.pi / 2 + 0.4
                g.box(P(0.16 * math.cos(a), ptop + 0.045, -0.12 + 0.16 * math.sin(a)), (0.03, 0.13, 0.03), "Metal_Iron", yaw=yw)
    if kettle:
        g.lathe(P(0.16, 0.88, 0.08), [(0.085, 0.0), (0.11, 0.04), (0.115, 0.13), (0.06, 0.165)], "Metal_Brass", seg=8)
        g.cylinder(P(0.16, 1.04, 0.08), 0.06, 0.025, "Metal_Iron", seg=6)
        g.sphere(P(0.16, 1.08, 0.08), 0.022, "Metal_Iron", seg=6, rings=4)
        g.box(P(0.28, 1.02, 0.08), (0.11, 0.035, 0.045), "Metal_Iron", yaw=yw + 0.35)


def fireplace(g, cx, wall_z, base=0.10, ceiling=3.04, w=2.3, lit=True):
    """Masonry fireplace built against a back wall whose inner face is at z=wall_z.
    Face +Z into the room.  Includes hearth, stone surround, brick breast, mantel, fire."""
    z0 = wall_z
    # hearth pad
    g.box((cx, base + 0.035, z0 + 0.52), (w + 0.55, 0.07, 1.04), "Stone_Foundation")
    g.box((cx, base + 0.075, z0 + 0.42), (w + 0.25, 0.02, 0.80), "Stone_Foundation")
    # side piers (brick with stone quoin edge)
    pier_w, pier_d, pier_h = 0.52, 0.56, 1.62
    for sx in (-1, 1):
        px = cx + sx * (w / 2 - pier_w / 2 + 0.02)
        g.box((px, base + 0.08 + pier_h / 2, z0 + pier_d / 2), (pier_w, pier_h, pier_d), "Brick_Red", bevel=0.02)
        # stone corner quoins on the room-facing corners
        for i in range(4):
            g.box((px + sx * (pier_w / 2 - 0.07), base + 0.26 + i * 0.38, z0 + pier_d - 0.05),
                  (0.17, 0.24, 0.13), "Stone_Foundation")
    # firebox back + sides (dark interior)
    g.box((cx, base + 0.82, z0 + 0.13), (w - 2 * pier_w + 0.06, 1.48, 0.22), "Dark_Interior")
    g.box((cx, base + 1.50, z0 + 0.36), (w - 2 * pier_w + 0.02, 0.22, 0.52), "Stone_Foundation")
    # firebox floor / grate
    g.box((cx, base + 0.115, z0 + 0.36), (w - 2 * pier_w - 0.04, 0.06, 0.48), "Metal_Iron")
    for i in range(3):
        g.box((cx, base + 0.16 + i * 0.03, z0 + 0.22 + i * 0.11), (w - 2 * pier_w - 0.12, 0.035, 0.035), "Metal_Iron")
    # logs + embers + flames
    log_mats = ("Timber_Dark", "Wood_Furniture")
    for i, (lx, ly, lz, yw_) in enumerate([(-0.05, 0.24, 0.38, 0.25), (0.06, 0.25, 0.42, -0.2), (0.0, 0.35, 0.36, 0.08)]):
        g.box((cx + lx, base + ly, z0 + lz), (0.56, 0.115, 0.115), log_mats[i % 2], yaw=yw_, bevel=0.035)
    for i, (lx, lz) in enumerate([(-0.24, 0.36), (0.04, 0.44), (0.26, 0.34)]):
        g.sphere((cx + lx, base + 0.20, z0 + lz), 0.05, "Ember_Glow", seg=6, rings=3)
    if lit:
        for i, (lx, lz, hh) in enumerate([(-0.15, 0.38, 0.24), (0.03, 0.44, 0.31), (0.18, 0.37, 0.20)]):
            g.lathe((cx + lx, base + 0.34, z0 + lz), [(0.08, 0.0), (0.085, 0.05), (0.0, hh)], "Flame", seg=6)
    # iron fireback + andiron posts + poker
    for sx in (-1, 1):
        g.box((cx + sx * 0.52, base + 0.30, z0 + 0.56), (0.055, 0.42, 0.055), "Metal_Iron")
        g.box((cx + sx * 0.52, base + 0.53, z0 + 0.56), (0.10, 0.07, 0.10), "Metal_Brass")
    # mantel shelf + corbels
    my = base + 1.76
    g.box((cx, my, z0 + 0.42), (w + 0.32, 0.10, 0.46), "Timber_Dark", bevel=0.02)
    g.box((cx, my - 0.075, z0 + 0.30), (w + 0.10, 0.10, 0.20), "Timber_Dark")
    for sx in (-1, 1):
        g.box((cx + sx * (w / 2 - 0.10), my - 0.15, z0 + 0.42), (0.14, 0.24, 0.30), "Timber_Dark")
    # chimney breast from mantel to ceiling
    g.box((cx, (my + 0.05 + ceiling) / 2, z0 + 0.24), (1.42, ceiling - my - 0.05, 0.48), "Brick_Red")
    g.box((cx, my + 0.09, z0 + 0.25), (1.56, 0.08, 0.54), "Stone_Foundation")
    return my


# ---------------------------------------------------------------------------
# kitchen run + wall shelves + counters
# ---------------------------------------------------------------------------
def kitchen_counter(B, g, wall, a0, a1, depth=0.60, height=0.93, sink_at=None, base=None,
                    top_mat="Wood_Furniture", items=True, backsplash=True, seed=1):
    base = B.F if base is None else base
    mid = (a0 + a1) / 2
    length = a1 - a0

    def wb(along, y, inset, alen, ylen, dlen, mat, **kw):
        wall_box(g, B, wall, along, y, inset, alen, ylen, dlen, mat, **kw)

    # toe kick + carcass
    wb(mid, base + 0.05, (depth - 0.10) / 2, length - 0.04, 0.10, depth - 0.10, "Dark_Interior")
    wb(mid, base + 0.10 + (height - 0.155) / 2, (depth - 0.03) / 2, length, height - 0.155, depth - 0.03, "Wood_Furniture", bevel=0.01)
    # countertop (overhangs front + ends)
    wb(mid, base + height - 0.028, depth / 2 + 0.018, length + 0.05, 0.056, depth + 0.055, top_mat, bevel=0.014)
    # doors + drawers
    n = max(1, int(round(length / 0.6)))
    seg = (length - 0.06) / n
    for i in range(n):
        along = a0 + 0.03 + (i + 0.5) * seg
        # drawer
        wb(along, base + height - 0.17, depth - 0.008, seg - 0.035, 0.15, 0.032, top_mat)
        (kx, kz), _ = wall_point(B, wall, along, depth + 0.018)
        g.sphere((kx, base + height - 0.17, kz), 0.022, "Metal_Brass", seg=7, rings=4)
        # door
        wb(along, base + 0.10 + (height - 0.36) / 2, depth - 0.008, seg - 0.035, height - 0.38, 0.032, top_mat)
        (px, pz), _ = wall_point(B, wall, along + seg * 0.30, depth + 0.018)
        g.sphere((px, base + height - 0.42, pz), 0.021, "Metal_Brass", seg=7, rings=4)
    # backsplash tiles
    if backsplash:
        wb(mid, base + height + 0.28, 0.012, length, 0.56, 0.028, "Tile_Kitchen")
    # sink
    if sink_at is not None:
        top = base + height
        rim = "Metal_Iron"
        wb(sink_at, top + 0.006, depth / 2 + 0.018, 0.62, 0.016, 0.48, rim, bevel=0.006)
        wb(sink_at, top + 0.02, depth / 2 + 0.018, 0.54, 0.014, 0.40, "Dark_Interior")
        wb(sink_at, top + 0.028, depth / 2 + 0.018, 0.46, 0.012, 0.32, "Metal_Iron")
        # tap
        (fx, fz), _ = wall_point(B, wall, sink_at, 0.13)
        g.cylinder((fx, top + 0.005, fz), 0.022, 0.30, "Metal_Brass", seg=8)
        wb(sink_at, top + 0.30, 0.21, 0.035, 0.035, 0.20, "Metal_Brass", bevel=0.008)
        g.cylinder((fx, top + 0.275, fz), 0.035, 0.035, "Metal_Brass", seg=8)
        for da in (-0.11, 0.11):
            (hx, hz), _ = wall_point(B, wall, sink_at + da, 0.13)
            g.cylinder((hx, top + 0.005, hz), 0.026, 0.06, "Metal_Brass", seg=8)
            g.box((hx, top + 0.07, hz), (0.09, 0.025, 0.028), "Metal_Brass", yaw=math.radians(wall_yaw(wall)))
        # dish towel draped over the front edge
        (tx, tz), _ = wall_point(B, wall, sink_at - 0.42, depth + 0.035)
        if wall in ("left", "right"):
            g.box((tx, base + height - 0.20, tz), (0.03, 0.42, 0.20), "Fabric_Linen", bevel=0.01)
        else:
            g.box((tx, base + height - 0.20, tz), (0.20, 0.42, 0.03), "Fabric_Linen", bevel=0.01)
    # a few counter items
    if items:
        top = base + height
        rng = _Rng(seed)
        spots = []
        for t in (0.17, 0.40, 0.63, 0.84):
            along = a0 + t * length
            if sink_at is not None and abs(along - sink_at) < 0.48:
                continue
            spots.append(along)
        for k, along in enumerate(spots):
            (ix, iz), (nx, nz) = wall_point(B, wall, along, depth * 0.55)
            kind = (k + seed) % 5
            if kind == 0:
                cutting_board(g, ix, top, iz, w=0.34, d=0.23, yaw=wall_yaw(wall) + 90)
                loaf(g, ix, top + 0.02, iz, yaw=wall_yaw(wall), s=0.9)
            elif kind == 1:
                bowl(g, ix, top, iz, r=0.10, fruit=3)
            elif kind == 2:
                bottle(g, ix - 0.06, top, iz, "Glass_Bottle_Amber", s=0.95)
                mug(g, ix + 0.08, top, iz + 0.02)
            elif kind == 3:
                jar(g, ix - 0.08, top, iz, "Ceramic_Cream", s=1.0)
                jar(g, ix + 0.06, top, iz + 0.02, "Ceramic_Blue", s=0.85)
            else:
                cheese(g, ix, top, iz, yaw=wall_yaw(wall))


def wall_shelf(B, g, wall, a0, a1, y=1.72, depth=0.25, levels=2, items=True, seed=3,
               mat="Wood_Furniture", trim="Timber_Dark", spacing=0.44):
    """Open wall shelves with brackets and kitchen / study clutter."""
    mid = (a0 + a1) / 2
    length = a1 - a0
    for lv in range(levels):
        sy = y + lv * spacing
        wall_box(g, B, wall, mid, sy, depth / 2, length, 0.042, depth, mat)
        # front lip rail
        wall_box(g, B, wall, mid, sy - 0.035, depth - 0.018, length, 0.065, 0.032, trim)
        for along in (a0 + 0.14, a1 - 0.14):
            wall_box(g, B, wall, along, sy - 0.115, depth * 0.42, 0.055, 0.19, depth * 0.82, trim)
        if not items:
            continue
        rng = _Rng(seed + lv * 11)
        n = max(2, int(length / 0.62))
        top = sy + 0.022
        for i in range(n):
            along = a0 + 0.16 + (length - 0.32) * (i + 0.5) / n
            (ix, iz), _ = wall_point(B, wall, along, depth * 0.52)
            kind = rng.int(6)
            if kind in (0, 1):
                jar(g, ix, top, iz, "Ceramic_Cream" if kind == 0 else "Ceramic_Blue", s=0.72 + 0.22 * rng.next())
            elif kind == 2:
                bottle(g, ix, top, iz, "Glass_Bottle" if i % 2 else "Glass_Bottle_Amber", s=0.85)
            elif kind == 3:
                plate_stack(g, ix, top, iz, r=0.095, n=3 + rng.int(3), mat="Ceramic_Cream")
            elif kind == 4:
                bowl(g, ix, top, iz, r=0.085)
            else:
                mug(g, ix, top, iz, mat="Ceramic_Cream" if i % 2 else "Ceramic_Blue")


def tool_rack(B, g, wall, a0, a1, y=1.95, seed=5, shelf=True):
    """Wall tool board with pegs, hammer, saw, spanners and a little supply shelf."""
    mid = (a0 + a1) / 2
    length = a1 - a0
    board_h = 0.92
    # back board (split into planks) + frame
    wall_box(g, B, wall, mid, y, 0.022, length, board_h, 0.044, "Wood_Siding")
    wall_box(g, B, wall, mid, y + board_h / 2 + 0.025, 0.03, length + 0.08, 0.07, 0.06, "Timber_Dark")
    wall_box(g, B, wall, mid, y - board_h / 2 - 0.025, 0.03, length + 0.08, 0.07, 0.06, "Timber_Dark")
    for along in (a0 + 0.03, a1 - 0.03):
        wall_box(g, B, wall, along, y, 0.03, 0.07, board_h + 0.14, 0.06, "Timber_Dark")
    # peg rail
    wall_box(g, B, wall, mid, y + board_h * 0.35, 0.06, length - 0.14, 0.075, 0.035, "Timber_Dark")
    for i in range(int(length / 0.42)):
        along = a0 + 0.16 + i * (length - 0.32) / max(1, int(length / 0.42) - 1) if int(length / 0.42) > 1 else mid
        (px, pz), _ = wall_point(B, wall, along, 0.12)
        g.box((px, y + board_h * 0.35, pz), (0.035, 0.035, 0.09), "Metal_Brass", yaw=math.radians(wall_yaw(wall)))

    yaw = math.radians(wall_yaw(wall))

    def P(u, yy, inset):
        """(x,z) at along offset u relative to mid, at given y and wall inset."""
        return wall_point(B, wall, mid + u, inset)[0]

    # hammer: handle + iron head, hanging on left
    hx, hz = P(-length * 0.34, y + 0.10, 0.085)
    g.box((hx, y + 0.05, hz), (0.038, 0.44, 0.038), "Wood_Furniture", yaw=yaw, bevel=0.01)
    g.box((hx, y + 0.27, hz), (0.19, 0.075, 0.065), "Metal_Iron", yaw=yaw + 0.06, bevel=0.014)
    g.box((hx + 0.085 * math.cos(yaw), y + 0.27, hz - 0.085 * math.sin(yaw)), (0.07, 0.085, 0.07), "Metal_Iron", yaw=yaw)
    # handsaw: blade + wooden grip
    sx, sz = P(-length * 0.12, y - 0.04, 0.075)
    bw = 0.46
    g.box((sx, y - 0.04, sz), (bw, 0.16, 0.014), "Metal_Brass", yaw=yaw + 0.0)
    g.box((sx, y - 0.06, sz), (bw * 0.94, 0.04, 0.018), "Metal_Iron", yaw=yaw)
    gx, gz = P(-length * 0.12 - bw / 2 - 0.05, y - 0.02, 0.085)
    g.box((gx, y - 0.02, gz), (0.075, 0.24, 0.06), "Wood_Furniture", yaw=yaw, bevel=0.022)
    g.box((gx, y + 0.02, gz), (0.05, 0.10, 0.07), "Timber_Dark", yaw=yaw)
    # spanner / wrench pair
    for k, u in enumerate((length * 0.10, length * 0.20)):
        wx, wz = P(u, y + 0.06 - k * 0.04, 0.08)
        g.box((wx, y + 0.03, wz), (0.042, 0.36 - k * 0.07, 0.032), "Metal_Iron", yaw=yaw + (0.04 if k else -0.04))
        g.box((wx, y + 0.235 - k * 0.035, wz), (0.12, 0.065, 0.045), "Metal_Iron", yaw=yaw)
        g.box((wx, y - 0.155 - k * 0.035, wz), (0.10, 0.06, 0.045), "Metal_Iron", yaw=yaw)
    # tongs / pliers
    tx, tz = P(length * 0.35, y + 0.04, 0.08)
    for s_ in (-1, 1):
        g.box((tx + s_ * 0.03 * math.cos(yaw), y + 0.03, tz - s_ * 0.03 * math.sin(yaw)), (0.034, 0.34, 0.028), "Metal_Iron", yaw=yaw + s_ * 0.06)

    if shelf:
        sy = y - board_h / 2 - 0.16
        wall_box(g, B, wall, mid, sy, 0.13, length - 0.06, 0.045, 0.26, "Wood_Furniture")
        for along in (a0 + 0.16, a1 - 0.16):
            wall_box(g, B, wall, along, sy - 0.11, 0.07, 0.055, 0.18, 0.15, "Timber_Dark")
        # cans, jars of nails, oil
        for k, u in enumerate((-length * 0.35, -length * 0.15, length * 0.12, length * 0.34)):
            (px, pz), _ = wall_point(B, wall, mid + u, 0.145)
            if k % 3 == 0:
                g.lathe((px, sy + 0.023, pz), [(0.075, 0.0), (0.08, 0.02), (0.08, 0.16), (0.07, 0.17)], "Metal_Iron", seg=7,
                        uv_scale=1.0)
                g.box((px, sy + 0.105, pz), (0.10, 0.07, 0.18), "Metal_Brass")
            elif k % 3 == 1:
                jar(g, px, sy + 0.023, pz, "Ceramic_Cream", s=0.95)
            else:
                bottle(g, px, sy + 0.023, pz, "Glass_Bottle_Amber", s=0.85)


def coat_hooks(B, g, wall, along, y=1.72, length=0.95, seed=7):
    """Timber peg rail with brass pegs, a hanging coat and a hat."""
    mid = along
    wall_box(g, B, wall, mid, y, 0.03, length, 0.14, 0.05, "Timber_Dark")
    wall_box(g, B, wall, mid, y + 0.085, 0.05, length + 0.05, 0.035, 0.085, "Timber_Dark")
    n = 5
    for i in range(n):
        a = mid - length / 2 + 0.11 + i * (length - 0.22) / (n - 1)
        (px, pz), _ = wall_point(B, wall, a, 0.085)
        g.box((px, y - 0.005, pz), (0.04, 0.04, 0.12), "Metal_Brass")
    yaw = math.radians(wall_yaw(wall))
    # coat hanging on the second peg
    (cx_, cz_), _ = wall_point(B, wall, mid - length * 0.22, 0.16)
    g.box((cx_, y - 0.36, cz_), (0.42, 0.68, 0.10), "Cloth_Blue", yaw=yaw, bevel=0.035)
    g.box((cx_, y - 0.03, cz_), (0.46, 0.12, 0.12), "Cloth_Blue", yaw=yaw)
    g.box((cx_, y - 0.45, cz_ + 0.0), (0.07, 0.58, 0.115), "Cloth_Dark", yaw=yaw)
    # hat on the fourth peg
    (hx_, hz_), _ = wall_point(B, wall, mid + length * 0.20, 0.19)
    g.cylinder((hx_, y - 0.075, hz_), 0.17, 0.03, "Cloth_Dark", seg=8)
    g.cylinder((hx_, y - 0.045, hz_), 0.105, 0.13, "Cloth_Dark", seg=8, r_top=0.095)
    g.cylinder((hx_, y + 0.085, hz_), 0.118, 0.03, "Cloth_Red", seg=8)
    # scarf on the fifth peg
    (sx_, sz_), _ = wall_point(B, wall, mid + length * 0.38, 0.14)
    g.box((sx_, y - 0.27, sz_), (0.13, 0.50, 0.055), "Cloth_Red", yaw=yaw)


def lantern_pendant(g, x, z, y_hang=3.04, drop=0.82, s=1.0, lit=True):
    """Hanging iron lantern on a chain, open glass cage with warm glow."""
    y_top = y_hang - drop
    g.cylinder((x, y_top + 0.10, z), 0.011 * s, drop - 0.10, "Metal_Iron", seg=5)
    # ceiling rose
    g.cylinder((x, y_hang - 0.035, z), 0.06 * s, 0.04, "Metal_Iron", seg=7)
    # ring + lid
    g.lathe((x, y_top, z), [(0.035 * s, 0.0), (0.05 * s, 0.035), (0.03 * s, 0.07)], "Metal_Iron", seg=7)
    g.cylinder((x, y_top - 0.04, z), 0.145 * s, 0.045, "Metal_Iron", seg=8, cap_bottom=False)
    g.lathe((x, y_top - 0.09, z), [(0.15 * s, 0.0), (0.10 * s, 0.05), (0.085 * s, 0.055)], "Metal_Iron", seg=7)
    y_glass_top = y_top - 0.09
    glass_h = 0.22 * s
    g.cylinder((x, y_glass_top - glass_h, z), 0.088 * s, glass_h, "Lantern_Glass", seg=7,
               top_mat="Lantern_Glass", bottom_mat="Lantern_Glass", cap_bottom=False) if lit else g.cylinder((x, y_glass_top - glass_h, z), 0.088 * s, glass_h, "Glass_Window", seg=7, cap_bottom=False)
    # four cage bars
    for i in range(4):
        a = math.pi / 4 + i * math.pi / 2
        g.box((x + 0.098 * s * math.cos(a), y_glass_top - glass_h / 2, z + 0.098 * s * math.sin(a)),
              (0.022 * s, glass_h + 0.04, 0.022 * s), "Metal_Iron", yaw=a)
    # base + finial
    g.cylinder((x, y_glass_top - glass_h - 0.04 * s, z), 0.105 * s, 0.04 * s, "Metal_Iron", seg=7)
    g.lathe((x, y_glass_top - glass_h - 0.06 * s, z), [(0.09 * s, 0.0), (0.06 * s, 0.035 * s), (0.02 * s, 0.075 * s)], "Metal_Iron", seg=7)
    g.sphere((x, y_glass_top - glass_h - 0.12 * s, z), 0.028 * s, "Metal_Brass", seg=6, rings=4)


def lantern_table(g, x, y, z, s=1.0, lit=True, yaw=0.0):
    """Small tabletop carriage lantern with brass frame and carry ring."""
    yw = math.radians(yaw)
    g.lathe((x, y, z), [(0.085 * s, 0.0), (0.10 * s, 0.02 * s), (0.09 * s, 0.04 * s)], "Metal_Brass", seg=7)
    glass_mat = "Lantern_Glass" if lit else "Glass_Window"
    g.cylinder((x, y + 0.04 * s, z), 0.068 * s, 0.17 * s, glass_mat, seg=7, top_mat=glass_mat, bottom_mat=glass_mat, cap_bottom=False)
    for i in range(4):
        a = math.pi / 4 + i * math.pi / 2
        g.box((x + 0.074 * s * math.cos(a), y + 0.125 * s, z + 0.074 * s * math.sin(a)), (0.018 * s, 0.185 * s, 0.018 * s), "Metal_Brass", yaw=a)
    g.lathe((x, y + 0.21 * s, z), [(0.085 * s, 0.0), (0.085 * s, 0.02 * s), (0.055 * s, 0.07 * s), (0.03 * s, 0.08 * s)], "Metal_Brass", seg=7)
    # carry ring: small arch of tiny bars
    for sx in (-1, 1):
        g.box((x + sx * 0.035 * s, y + 0.315 * s, z), (0.018 * s, 0.075 * s, 0.018 * s), "Metal_Brass", yaw=yw)
    g.box((x, y + 0.35 * s, z), (0.085 * s, 0.018 * s, 0.018 * s), "Metal_Brass", yaw=yw)


def lantern_wall(B, g, wall, along, y, s=1.0, lit=True):
    """Bracket-mounted exterior/interior wall lantern."""
    (px, pz), (nx, nz) = wall_point(B, wall, along, 0.0)
    # backplate + arm
    wall_box(g, B, wall, along, y + 0.12, 0.025, 0.14, 0.24, 0.05, "Metal_Iron")
    wall_box(g, B, wall, along, y + 0.19, 0.14, 0.04, 0.04, 0.24, "Metal_Iron")
    wall_box(g, B, wall, along, y + 0.10, 0.10, 0.035, 0.22, 0.035, "Metal_Iron")
    (lx, lz), _ = wall_point(B, wall, along, 0.23)
    # chain
    g.cylinder((lx, y + 0.04, lz), 0.011, 0.085, "Metal_Iron", seg=6)
    # lantern body (same vocabulary as pendant, smaller)
    yt = y + 0.04
    g.cylinder((lx, yt - 0.035, lz), 0.10 * s, 0.035, "Metal_Iron", seg=7)
    g.lathe((lx, yt - 0.07, lz), [(0.11 * s, 0.0), (0.075 * s, 0.04), (0.065 * s, 0.045)], "Metal_Iron", seg=7)
    gm = "Lantern_Glass" if lit else "Glass_Window"
    g.cylinder((lx, yt - 0.07 - 0.18 * s, lz), 0.066 * s, 0.18 * s, gm, seg=7, top_mat=gm, bottom_mat=gm, cap_bottom=False)
    for i in range(4):
        a = math.pi / 4 + i * math.pi / 2
        g.box((lx + 0.075 * s * math.cos(a), yt - 0.07 - 0.09 * s, lz + 0.075 * s * math.sin(a)),
              (0.02 * s, 0.2 * s, 0.02 * s), "Metal_Iron", yaw=a)
    g.cylinder((lx, yt - 0.07 - 0.18 * s - 0.035 * s, lz), 0.08 * s, 0.035 * s, "Metal_Iron", seg=7)
    g.sphere((lx, yt - 0.07 - 0.18 * s - 0.07 * s, lz), 0.022 * s, "Metal_Brass", seg=6, rings=4)


def rug(g, cx, cz, w=2.2, d=1.5, mat="Fabric_Rug_Red", yaw=0.0, base=0.10, fringe=True):
    yw = math.radians(yaw)
    edge = "Cloth_Red" if "Red" in mat else "Cloth_Blue"
    g.box((cx, base + 0.006, cz), (w, 0.012, d), edge, yaw=yw)
    ys = base + 0.014
    c = [(xf(cx, cz, yaw, -w / 2, -d / 2), (0, 0)), (xf(cx, cz, yaw, w / 2, -d / 2), (1, 0)),
         (xf(cx, cz, yaw, w / 2, d / 2), (1, 1)), (xf(cx, cz, yaw, -w / 2, d / 2), (0, 1))]
    pts = [(p[0], ys, p[1]) for p, _ in c]
    g.face(pts, mat, uvs=[uv for _, uv in c], out=(0, 1, 0))
    if fringe:
        for sx in (-1, 1):
            fx, fz = xf(cx, cz, yaw, sx * (w / 2 + 0.03), 0.0)
            g.box((fx, base + 0.007, fz), (0.07, 0.008, d * 0.94), "Fabric_Linen", yaw=yw)


def workbench(g, cx, cz, w=2.3, d=0.72, h=0.90, yaw=0.0, base=0.10, top_mat="Wood_Furniture",
              leg_mat="Timber_Dark", lower_shelf=True):
    """Heavy workshop bench: thick beveled top, square legs, stretchers, lower shelf."""
    yw = math.radians(yaw)
    top_y = base + h
    g.box((cx, top_y - 0.045, cz), (w, 0.09, d), top_mat, yaw=yw, bevel=0.016)
    # apron
    for lx in (-(w / 2 - 0.17), (w / 2 - 0.17)):
        px, pz = xf(cx, cz, yaw, lx, 0.0)
        g.box((px, top_y - 0.15, pz), (0.08, 0.13, d - 0.16), leg_mat, yaw=yw)
    for lz in (-(d / 2 - 0.09), (d / 2 - 0.09)):
        px, pz = xf(cx, cz, yaw, 0.0, lz)
        g.box((px, top_y - 0.15, pz), (w - 0.32, 0.13, 0.075), leg_mat, yaw=yw)
    # legs
    for lx in (-(w / 2 - 0.1), (w / 2 - 0.1)):
        for lz in (-(d / 2 - 0.1), (d / 2 - 0.1)):
            px, pz = xf(cx, cz, yaw, lx, lz)
            g.box((px, base + (h - 0.09) / 2, pz), (0.115, h - 0.09, 0.115), leg_mat, yaw=yw)
    # long stretchers + lower shelf
    for lz in (-(d / 2 - 0.1), (d / 2 - 0.1)):
        px, pz = xf(cx, cz, yaw, 0.0, lz)
        g.box((px, base + 0.22, pz), (w - 0.26, 0.075, 0.065), leg_mat, yaw=yw)
    for lx in (-(w / 2 - 0.1), (w / 2 - 0.1)):
        px, pz = xf(cx, cz, yaw, lx, 0.0)
        g.box((px, base + 0.22, pz), (0.065, 0.075, d - 0.26), leg_mat, yaw=yw)
    if lower_shelf:
        px, pz = xf(cx, cz, yaw, 0.0, 0.0)
        g.box((px, base + 0.275, pz), (w - 0.30, 0.04, d - 0.24), top_mat, yaw=yw)
    # heavy vice on one corner (local +X, front +Z)
    vx, vz = xf(cx, cz, yaw, w / 2 - 0.32, d / 2 - 0.04)
    g.box((vx, top_y + 0.055, vz), (0.20, 0.11, 0.16), "Metal_Iron", yaw=yw, bevel=0.014)
    g.box((vx, top_y + 0.10, vz + 0.06), (0.15, 0.08, 0.055), "Metal_Iron", yaw=yw)
    g.box((vx, top_y + 0.10, vz - 0.07), (0.15, 0.08, 0.055), "Metal_Iron", yaw=yw)
    sx_, sz_ = xf(cx, cz, yaw, w / 2 - 0.32, d / 2 + 0.09)
    g.box((sx_, top_y + 0.075, sz_), (0.05, 0.036, 0.24), "Metal_Iron", yaw=yw)
    g.box((sx_, top_y + 0.075, sz_), (0.03, 0.03, 0.30), "Metal_Brass", yaw=yw, roll=0.0)


def chest(g, cx, cz, w=0.95, d=0.5, h=0.48, yaw=0.0, base=0.10, mat="Wood_Furniture", trim="Timber_Dark"):
    """Iron-bound blanket / storage chest with a slightly domed lid."""
    yw = math.radians(yaw)

    def P(lx, y, lz):
        px, pz = xf(cx, cz, yaw, lx, lz)
        return (px, base + y, pz)

    g.box(P(0.0, h * 0.38, 0.0), (w, h * 0.76, d), mat, yaw=yw, bevel=0.014)
    g.box(P(0.0, h * 0.80, 0.0), (w + 0.035, h * 0.16, d + 0.035), trim, yaw=yw, bevel=0.014)
    g.box(P(0.0, h * 0.94, 0.0), (w + 0.02, h * 0.13, d - 0.03), mat, yaw=yw, bevel=0.035)
    # iron straps
    for lx in (-w * 0.34, w * 0.34):
        g.box(P(lx, h * 0.55, d / 2 + 0.008), (0.065, h * 0.86, 0.022), "Metal_Iron", yaw=yw)
        g.box(P(lx, h * 0.94, d / 2 - 0.02), (0.065, 0.065, 0.035), "Metal_Iron", yaw=yw, bevel=0.004)
    # brass lock + corner caps on the front
    g.box(P(0.0, h * 0.66, d / 2 + 0.016), (0.13, 0.15, 0.03), "Metal_Brass", yaw=yw, bevel=0.008)
    g.sphere(P(0.0, h * 0.70, d / 2 + 0.04), 0.022, "Metal_Brass", seg=6, rings=4)
    # side handles
    for sx in (-1, 1):
        g.box(P(sx * (w / 2 + 0.018), h * 0.58, 0.0), (0.04, 0.05, 0.22), "Metal_Iron", yaw=yw, bevel=0.01)
