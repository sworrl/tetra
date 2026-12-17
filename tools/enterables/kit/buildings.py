"""The four Tetra Walk-In Kit buildings (authored layouts + dressing).

Coordinates: export/Godot space, metres, +Y up, +Z is the front (door) side.
Every building is a single-storey, genuinely hollow shell around a walkable
interior: front door + ramp, thick perimeter walls with real window/door
openings, panelled ceiling with exposed beams, gabled roof, and a ``Door_*``
node for every hinged leaf.
"""
from __future__ import annotations

import math

from . import furniture as f
from .arch import Build
from .mesh import Geo, xf


# ---------------------------------------------------------------------------
# shared helpers
# ---------------------------------------------------------------------------
def partition(B, axis, fixed, start, end, openings=(), mat=None, thickness=0.12,
              y0=None, y_top=None, trim=None, frame=True, cap=False, cap_mat=None):
    """Interior partition wall with real door openings (axis 'x' -> wall runs along X)."""
    g = B.g["Structure"]
    F = B.F
    trim = trim or B.trim
    mat = mat or B.wall_int
    y0 = F if y0 is None else y0
    y_top = B.C if y_top is None else y_top
    ops = sorted(openings, key=lambda o: o["a"])
    panels = []
    cur = start
    for op in ops:
        a, b = op["a"], op["b"]
        if a > cur + 1e-6:
            panels.append((cur, a, y0, y_top))
        if op["bottom"] > y0 + 1e-6:
            panels.append((a, b, y0, op["bottom"]))
        if op["top"] < y_top - 1e-6:
            panels.append((a, b, op["top"], y_top))
        cur = b
    if cur < end - 1e-6:
        panels.append((cur, end, y0, y_top))
    for (a, b, ya, yb) in panels:
        if axis == "x":
            c = ((a + b) / 2, (ya + yb) / 2, fixed)
            s = (b - a, yb - ya, thickness)
            mats = {"+z": mat, "-z": mat, "+x": trim, "-x": trim, "+y": trim, "-y": trim}
        else:
            c = (fixed, (ya + yb) / 2, (a + b) / 2)
            s = (thickness, yb - ya, b - a)
            mats = {"+x": mat, "-x": mat, "+z": trim, "-z": trim, "+y": trim, "-y": trim}
        g.box_multi(c, s, mats)
    if frame:
        fw = 0.08
        for op in ops:
            a, b, bottom, top = op["a"], op["b"], op["bottom"], op["top"]
            for jc in (a - fw / 2, b + fw / 2):
                if axis == "x":
                    g.box((jc, (bottom + top) / 2, fixed), (fw, top - bottom, thickness + 0.07), trim, bevel=0.008)
                else:
                    g.box((fixed, (bottom + top) / 2, jc), (thickness + 0.07, top - bottom, fw), trim, bevel=0.008)
            if axis == "x":
                g.box(((a + b) / 2, top + fw / 2, fixed), ((b - a) + 2 * fw, fw, thickness + 0.07), trim, bevel=0.008)
                if op.get("kind") == "door":
                    g.box(((a + b) / 2, top + fw + 0.025, fixed), ((b - a) + 2 * fw + 0.14, 0.05, thickness + 0.11), trim, bevel=0.008)
            else:
                g.box((fixed, top + fw / 2, (a + b) / 2), (thickness + 0.07, fw, (b - a) + 2 * fw), trim, bevel=0.008)
                if op.get("kind") == "door":
                    g.box((fixed, top + fw + 0.025, (a + b) / 2), (thickness + 0.11, 0.05, (b - a) + 2 * fw + 0.14), trim, bevel=0.008)
    if cap:
        cm = cap_mat or trim
        if axis == "x":
            g.box(((start + end) / 2, y_top + 0.028, fixed), (end - start + 0.06, 0.056, thickness + 0.07), cm, bevel=0.01)
        else:
            g.box((fixed, y_top + 0.028, (start + end) / 2), (thickness + 0.07, 0.056, end - start + 0.06), cm, bevel=0.01)


def porch(B, xc, width, z_wall, z_out, y_wall, y_out, posts_x=None, thick=0.085,
          roof_mat=None, post_mat=None, post_size=0.115, fascia=True, beams=True):
    """Small gabled-looking shed canopy over the front door on two timber posts."""
    g = B.g["Structure"]
    roof_mat = roof_mat or B.roof_mat
    post_mat = post_mat or B.trim
    xL, xR = xc - width / 2, xc + width / 2
    # sloped roof slab
    g.quad((xL, y_wall, z_wall), (xR, y_wall, z_wall), (xR, y_out, z_out), (xL, y_out, z_out), roof_mat, out=(0, 1, 0))
    g.quad((xL, y_wall - thick, z_wall), (xR, y_wall - thick, z_wall), (xR, y_out - thick, z_out), (xL, y_out - thick, z_out), B.trim, out=(0, -1, 0))
    g.quad((xL, y_out, z_out), (xR, y_out, z_out), (xR, y_out - thick, z_out), (xL, y_out - thick, z_out), roof_mat, out=(0, 0, 1))
    g.quad((xL, y_wall, z_wall), (xL, y_out, z_out), (xL, y_out - thick, z_out), (xL, y_wall - thick, z_wall), roof_mat, out=(-1, 0, 0))
    g.quad((xR, y_wall, z_wall), (xR, y_out, z_out), (xR, y_out - thick, z_out), (xR, y_wall - thick, z_wall), roof_mat, out=(1, 0, 0))
    # ridge flashing strip
    g.box((xc, y_wall + 0.02, z_wall + 0.055), (width + 0.06, 0.055, 0.11), B.trim, bevel=0.01)
    if fascia:
        g.box((xc, y_out - thick / 2 - 0.01, z_out - 0.02), (width, 0.13, 0.05), B.trim, bevel=0.01)
    if posts_x is None:
        posts_x = [xc - width / 2 + 0.19, xc + width / 2 - 0.19]
    z_post = z_out - 0.13
    # roof underside height at the post line
    t = (z_post - z_wall) / max(1e-6, (z_out - z_wall))
    y_under = (y_wall - thick) + ((y_out - thick) - (y_wall - thick)) * t
    post_top = y_under - 0.12
    for px in posts_x:
        g.box((px, 0.11, z_post), (post_size + 0.10, 0.22, post_size + 0.10), "Stone_Foundation", bevel=0.016)
        g.box((px, 0.22 + (post_top - 0.22) / 2, z_post), (post_size, post_top - 0.22, post_size), post_mat, bevel=0.015)
        # curved-look knee braces
        for sx in (-1, 1):
            g.box((px + sx * 0.16, post_top - 0.12, z_post), (0.30, 0.075, 0.075), post_mat, roll=sx * 0.72)
    if beams:
        g.box((xc, post_top + 0.035, z_post), (R_span(posts_x) + 0.24, 0.10, 0.125), post_mat, bevel=0.014)
        for px in posts_x:
            g.box((px, post_top + 0.085, z_post), (0.13, 0.085, 0.15), post_mat, bevel=0.01)
    return {"post_xs": list(posts_x), "post_z": round(z_post, 3), "post_top_y": round(post_top, 3), "beam_top_y": round(post_top + 0.085, 3)}


def R_span(posts_x):
    return max(posts_x) - min(posts_x)


def chandelier(g, x, z, y_hang, drop=0.95, r=0.44, candles=5, y_base=0.10):
    """Wrought-iron wagon-wheel chandelier with candles (tavern)."""
    y_ring = y_hang - drop
    g.cylinder((x, y_ring + 0.08, z), 0.014, drop - 0.08, "Metal_Iron", seg=5)
    g.cylinder((x, y_hang - 0.04, z), 0.065, 0.045, "Metal_Iron", seg=7)
    g.cylinder((x, y_ring - 0.06, z), 0.07, 0.20, "Metal_Iron", seg=7, r_top=0.03)
    # open wagon-wheel ring: ten tangential rim blocks + four radial spokes
    for i in range(10):
        a = 2 * math.pi * i / 10
        g.box((x + math.cos(a) * r, y_ring, z + math.sin(a) * r), (0.31, 0.045, 0.05), "Metal_Iron", yaw=-(a + math.pi / 2))
    for i in range(4):
        a = math.pi / 4 + i * math.pi / 2
        g.box((x + math.cos(a) * r * 0.52, y_ring - 0.004, z + math.sin(a) * r * 0.52), (r * 0.98, 0.032, 0.04), "Metal_Iron", yaw=-a)
    for i in range(candles):
        a = 2 * math.pi * i / candles
        cx_, cz_ = x + math.cos(a) * r * 0.80, z + math.sin(a) * r * 0.80
        g.cylinder((cx_, y_ring + 0.052, cz_), 0.05, 0.045, "Metal_Brass", seg=6, r_top=0.03)
        g.cylinder((cx_, y_ring + 0.097, cz_), 0.017, 0.15, "Candle_Wax", seg=6, cap_bottom=False)
        g.lathe((cx_, y_ring + 0.247, cz_), [(0.009, 0.0), (0.012, 0.016), (0.0, 0.05)], "Flame", seg=5)


# ===========================================================================
# 1. WILLOW COTTAGE
# ===========================================================================
def build_cottage():
    B = Build("walkin-cottage", "Willow Cottage", W=6.5, D=5.5, T=0.22, F=0.10, H=3.20, R=4.80, C=3.04,
              wall_ext="Plaster_Cream", wall_int="Plaster_Interior", roof_mat="Roof_Terracotta",
              trim="Timber_Dark", roof_overhang=(0.36, 0.42))
    F = B.F
    G, Dg = B.g["Furniture"], B.g["Decor"]

    # ---- openings -------------------------------------------------------
    DOOR_A, DOOR_B = -0.62, 0.62
    door_top = F + 2.24
    front_wins = [{"a": 1.45, "b": 2.55, "bottom": F + 1.02, "top": F + 2.22, "kind": "window"}]
    B.add_wall("front", front_wins + [{"a": DOOR_A, "b": DOOR_B, "bottom": F, "top": door_top, "kind": "door"}])
    B.add_wall("back", [{"a": -2.475, "b": -1.525, "bottom": F + 1.15, "top": F + 2.15, "kind": "window"}])
    B.add_wall("left", [{"a": 1.075, "b": 2.025, "bottom": F + 1.55, "top": F + 2.22, "kind": "window"}])
    B.add_wall("right", [{"a": -0.175, "b": 0.875, "bottom": F + 1.02, "top": F + 2.22, "kind": "window"}])

    B.add_foundation()
    B.add_skirt(sill=True)
    B.add_corner_posts(size=0.18)
    B.add_top_plate()
    B.add_roof()
    B.add_ceiling(trim_rail=True)
    B.add_chimney(-2.65, 0.15, extra=0.85, w=0.60)
    ramp = B.add_step_ramp("front", DOOR_A, DOOR_B, out=0.95, pad=0.30)
    B.add_door("Door_Front", "front", DOOR_A, DOOR_B, door_top, hinge="left", open_angle=84.0, rest_angle=24.0)

    # ---- porch, sign, exterior lanterns, window box ---------------------
    PD = B.D / 2
    porch_info = porch(B, 0.0, 2.52, PD - 0.02, PD + 1.0, 3.20, 2.80, posts_x=[-1.06, 1.06], roof_mat=B.roof_mat)
    _pz = porch_info["post_z"]
    B.add_hanging_sign(0.0, _pz + 0.105, porch_info["beam_top_y"] - 0.02, 1.50, 0.515, "Sign_Cottage")
    f.lantern_wall(B, Dg, "front", -1.14, 2.24, s=0.82)
    f.lantern_wall(B, Dg, "front", 1.14, 2.24, s=0.82)
    f.window_box(B, Dg, "front", 1.45, 2.55, sill_y=F + 1.02, style="flowers")
    B.add_curtain("front", 1.45, 2.55, top=F + 2.22, drop=0.46, mat="Fabric_Linen")
    B.add_curtain("right", -0.175, 0.875, top=F + 2.22, drop=0.48, mat="Fabric_Linen")
    B.add_curtain("back", -2.475, -1.525, top=F + 2.15, drop=0.50, mat="Fabric_Linen")

    # ---- sleeping alcove (back room, z in [-2.53, -0.66]) ----------------
    partition(B, "x", -0.60, -B.in_x, B.in_x,
              openings=[{"a": 0.58, "b": 1.64, "bottom": F, "top": F + 2.16, "kind": "door"}],
              thickness=0.12, mat="Plaster_Interior")
    f.bed(G, -1.92, -2.00, w=0.95, l=1.94, yaw=90.0, base=F, pillows=1, blanket="Fabric_Blanket")
    f.wardrobe(G, 2.45, -2.235, w=1.05, d=0.55, h=1.96, yaw=0.0, base=F)
    f.crate(G, 0.48, -2.22, w=0.50, h=0.48, d=0.50, yaw=0.0, base=F)
    f.barrel(G, 1.24, -2.20, r=0.26, h=0.80, base=F)
    f.chest(G, -0.55, -2.27, w=0.52, d=0.42, h=0.48, yaw=0.0, base=F)
    f.lantern_table(G, -0.55, F + 0.48, -2.27, s=0.72)
    f.ledger_stack(G, -0.72, F + 0.48, -2.19, n=2, yaw=8.0)
    f.rug(G, 0.10, -1.28, w=1.55, d=0.88, mat="Fabric_Rug_Blue", yaw=0.0, base=F)
    f.wall_image(Dg, B, "left", -1.95, 1.92, 0.74, 0.56, "WallArt_Harbor", frame_mat="Timber_Dark", frame=0.05, depth=0.055)
    # coat hooks on the alcove side of the partition
    f.coat_hooks(B, Dg, ("z", -0.66, -1), along=-2.45, y=1.72, length=0.85)

    # ---- main room (z in [-0.54, 2.53]) ----------------------------------
    # cast-iron stove + brick chimney on the left wall, facing +X
    f.stove(G, -2.56, 0.12, yaw=90.0, base=F, pipe_top=B.C, kettle=True)
    # kitchen run on the left wall
    f.kitchen_counter(B, G, "left", 0.97, 2.47, depth=0.60, height=0.94, sink_at=None, base=F, seed=4)
    # open kitchen shelves on the front wall left of the door
    f.wall_shelf(B, G, "front", -2.86, -1.34, y=1.66, depth=0.25, levels=2, items=True, seed=6)
    # table + two chairs by the right wall window
    f.table(G, 1.95, 0.55, w=1.20, d=0.76, h=0.76, yaw=0.0, base=F)
    f.chair(G, 1.95, -0.10, yaw=0.0, base=F, cushion="Cloth_Red")
    f.chair(G, 1.95, 1.20, yaw=180.0, base=F, cushion="Cloth_Red")
    f.rug(G, 1.85, 0.55, w=2.30, d=1.70, mat="Fabric_Rug_Red", yaw=0.0, base=F)
    # tabletop: supper for two
    top = F + 0.76
    f.cutting_board(G, 1.52, top, 0.40, w=0.34, d=0.24, yaw=12.0)
    f.loaf(G, 1.50, top + 0.02, 0.40, yaw=10.0)
    f.cheese(G, 1.74, top + 0.012, 0.62, yaw=20.0)
    f.plate_stack(G, 2.24, top + 0.012, 0.42, r=0.10, n=2)
    f.mug(G, 2.15, top, 0.72, "Ceramic_Cream")
    f.mug(G, 1.38, top, 0.78, "Ceramic_Blue")
    f.bottle(G, 2.33, top, 0.68, "Glass_Bottle_Amber", s=0.9)
    f.lantern_table(G, 1.82, top, 0.84, s=0.68)
    # coat hooks with coat & hat on the partition (main-room side)
    f.coat_hooks(B, Dg, ("z", -0.54, 1), along=2.30, y=1.72, length=0.92)
    # pictures
    f.wall_image(Dg, B, "right", 1.78, 1.88, 0.76, 0.57, "WallArt_Meadow", frame_mat="Timber_Dark", frame=0.05, depth=0.055)
    f.wall_image(Dg, B, ("z", -0.54, 1), -1.15, 1.95, 0.64, 0.50, "WallArt_Harbor", frame_mat="Timber_Dark", frame=0.045, depth=0.05)
    # crates + barrel in the front-right corner
    f.barrel(G, 2.72, 2.16, r=0.265, h=0.82, base=F)
    f.crate(G, 2.62, 1.55, w=0.52, h=0.48, d=0.52, yaw=6.0, base=F)
    # pendant lantern under the main beam
    f.lantern_pendant(G, 0.10, 1.55, y_hang=B.C, drop=0.50, s=0.85)
    # a little potted herb on the counter end
    f.potted_plant(G, -2.62, F + 0.94, 2.26, s=0.62, flowers=True)
    # log basket beside the stove
    f.log_stack(G, -2.58, -0.48, w=0.6, depth=0.42, n=3, base=F)

    B.rooms = [{"name": "Living & Kitchen", "kind": "living_kitchen", "clear_size_m": [round(2 * B.in_x, 2), round(2.53 + 0.54, 2)]},
               {"name": "Sleeping Alcove", "kind": "bedroom", "clear_size_m": [round(2 * B.in_x, 2), round(2.53 - 0.66, 2)]}]
    B.contents = [
        "bed with linen, pillow and plaid blanket", "two-door wardrobe", "covered storage chest with bedside lantern",
        "cast-iron cooker stove with kettle, flue pipe and brick chimney", "kitchen counter with cutting board, bread and cheese",
        "two-tier kitchen wall shelves with jars, bottles, plates and bowls", "farmhouse table with two cushioned chairs",
        "table setting with plates, mugs, bottle and table lantern", "two woven rugs (red front room, blue alcove)",
        "coat hooks with blue coat, scarf and hat (on partition, main-room side)", "brass wall lanterns flanking the front door",
        "framed harbour and meadow paintings", "pendant iron lantern under the ceiling beam", "crates, barrel, firewood stack",
        "window boxes with flowers", "linen curtains", "painted hanging sign 'WILLOW COTTAGE'",
    ]
    B.waypoints = [
        ("entry_outside_ramp", 0.0, 3.55, "outside"),
        ("living_room_centre", 0.20, 1.55, "living"),
        ("in_front_of_stove", -1.35, 0.15, "living"),
        ("in_front_of_kitchen_counter", -1.85, 1.50, "living"),
        ("table_west_side", 0.72, 0.55, "living"),
        ("alcove_doorway", 1.11, -0.60, "alcove"),
        ("alcove_centre", 0.25, -1.30, "alcove"),
        ("alcove_walkway_mid", 1.25, -1.25, "alcove"),
    ]
    info = {
        "id": "walkin-cottage", "name": "Willow Cottage",
        "tagline": "Cozy two-space worker's cottage with a back sleeping alcove.",
        "description": ("A 6.5 x 5.5 m single-storey worker cottage: warm cream plaster over stone, terracotta gable roof, "
                        "timber porch and hanging sign. The front door opens into a living-kitchen with a lit cast-iron cooker "
                        "and brick chimney, fitted kitchen counter and open shelves, a laid supper table with two chairs, rugs, "
                        "paintings and lanterns. A cased doorway in a full-height partition leads behind the table to a small "
                        "sleeping alcove with a made bed, wardrobe, storage chest and crates. Both spaces are fully walk-in for a "
                        "0.7 m player capsule."),
        "human_rework": [
            "Replace the procedural plaster/brick/roof textures with hand-painted or higher-resolution material sets; keep the same material names if possible.",
            "Rebuild the bed, stove and kitchen run with custom hero silhouettes (softer bedding, proper cast-iron detailing, crockery and utensils) instead of primitives.",
            "Add a human-authored ceiling/roof underside (exposed rafters, plaster between joists) and a shaped stone hearth rather than the flat chimney breast.",
            "Rework the front porch and sign into a more distinctive 'Willow Cottage' facade story (shutters, door knocker, house number, climbing vine, tailor-made sign).",
            "Interior lighting pass: the baked warm emissives are placeholders; add Godot OmniLights / GI probes, window light shafts and a fire flicker.",
            "Curate collision: anything a player should loot/use (crates, chest, chairs, stove, bed) should become dynamic or interactable instead of static concave collision; add a loot table for the kitchen shelves, chest and wardrobe.",
            "LOD / backface review at distance; the kit is single LOD only.",
        ],
        "tags": ["cottage", "dwelling", "worker", "kitchen", "bedroom", "alcove", "fireplace", "cozy"],
        "entrance": {"side": "front", "opening_from": DOOR_A, "opening_to": DOOR_B, "clear_width_m": round(DOOR_B - DOOR_A, 3),
                     "clear_height_m": round(door_top - F, 3), "floor_y": F, "ramp": ramp, "porch": porch_info},
        "walkable_radius_m": 0.35,
    }
    return B, info


# ===========================================================================
# 2. HARBOR ROW TENEMENT
# ===========================================================================
def build_tenement():
    B = Build("walkin-tenement", "Harbor Row No. 12", W=8.5, D=6.5, T=0.24, F=0.10, H=3.24, R=4.86, C=3.06,
              wall_ext="Brick_Red", wall_int="Plaster_Interior", roof_mat="Roof_Slate",
              trim="Timber_Dark", roof_overhang=(0.30, 0.40))
    F = B.F
    G, Dg = B.g["Furniture"], B.g["Decor"]

    DOOR_A, DOOR_B = -1.45, -0.20
    door_top = F + 2.24
    # front is ochre plaster; sides/back stay brick
    B.add_wall("front", [
        {"a": -3.55, "b": -2.45, "bottom": F + 1.05, "top": F + 2.25, "kind": "window"},
        {"a": 0.50, "b": 1.90, "bottom": F + 0.95, "top": F + 2.25, "kind": "window"},
        {"a": DOOR_A, "b": DOOR_B, "bottom": F, "top": door_top, "kind": "door"},
    ], mat_ext="Plaster_Ochre")
    B.add_wall("back", [{"a": -2.90, "b": -1.70, "bottom": F + 1.05, "top": F + 2.25, "kind": "window"}])
    B.add_wall("left", [{"a": 1.575, "b": 2.525, "bottom": F + 1.52, "top": F + 2.26, "kind": "window"}],
               mat_int="Wallpaper_Stripe")
    B.add_wall("right", [
        {"a": 1.025, "b": 2.175, "bottom": F + 1.05, "top": F + 2.25, "kind": "window"},
        {"a": -2.45, "b": -1.35, "bottom": F + 1.10, "top": F + 2.20, "kind": "window"},
    ])
    # wallpaper on the living-room side of the front wall
    B.g["Structure"]  # (wall int material override done below for front: rebuilt interior face)

    B.add_foundation()
    B.add_skirt(sill=True)
    B.add_corner_posts(mat="Stone_Foundation", size=0.24)
    B.add_top_plate()
    B.add_roof()
    B.add_ceiling(trim_rail=True)
    B.add_chimney(3.76, 0.04, extra=0.80, w=0.62)
    ramp = B.add_step_ramp("front", DOOR_A, DOOR_B, out=0.95, pad=0.30)
    B.add_door("Door_Front", "front", DOOR_A, DOOR_B, door_top, hinge="left", open_angle=84.0, rest_angle=25.0)

    # front sign + lighting + window boxes + curtains
    B.add_sign("front", -0.825, 2.71, 2.00, 0.688, "Sign_Tenement")
    f.lantern_wall(B, Dg, "front", -1.80, 2.24, s=0.82)
    f.lantern_wall(B, Dg, "front", 0.14, 2.24, s=0.82)
    f.window_box(B, Dg, "front", 0.50, 1.90, sill_y=F + 0.95, style="flowers")
    f.window_box(B, Dg, "front", -3.55, -2.45, sill_y=F + 1.05, style="flowers")
    B.add_curtain("front", 0.50, 1.90, top=F + 2.25, drop=0.52, mat="Fabric_Blanket")
    B.add_curtain("right", 1.025, 2.175, top=F + 2.25, drop=0.50, mat="Fabric_Linen")
    B.add_curtain("back", -2.90, -1.70, top=F + 2.25, drop=0.52, mat="Fabric_Linen")
    B.add_curtain("right", -2.45, -1.35, top=F + 2.20, drop=0.46, mat="Fabric_Linen")

    # ---- partition between living-kitchen and bedroom --------------------
    PZ = -0.55
    partition(B, "x", PZ, -B.in_x, B.in_x,
              openings=[{"a": 1.65, "b": 2.75, "bottom": F, "top": F + 2.24, "kind": "door"}],
              thickness=0.12, mat="Plaster_Interior")
    B.add_door_at("Door_Interior", (2.73, F, PZ), 180.0, -86.0, -40.0, 1.06, 2.18,
                  "inward (leaf swings toward -Z into the bedroom), hinged on the right jamb",
                  clear_opening={"width": 1.10, "height": 2.24, "from": 1.65, "to": 2.75,
                                 "bottom_y": F, "top_y": F + 2.24}, hinge_side="right")

    # ---- living-kitchen (z in [-0.49, 3.01]) ----------------------------
    # kitchen run along the left wall, with sink under the high window
    f.kitchen_counter(B, G, "left", 1.00, 2.96, depth=0.60, height=0.94, sink_at=1.95, base=F, seed=7)
    f.wall_shelf(B, G, "left", 0.12, 0.96, y=1.70, depth=0.25, levels=2, items=True, seed=11)
    # stove in the back-right corner of the living room, facing -X
    f.stove(G, 3.70, 0.04, yaw=-90.0, base=F, pipe_top=B.C, kettle=True)
    # table + chairs + rug
    f.table(G, 1.35, 0.95, w=1.25, d=0.80, h=0.76, yaw=0.0, base=F)
    f.chair(G, 1.35, 0.37, yaw=0.0, base=F, cushion="Cloth_Blue")
    f.chair(G, 1.35, 1.53, yaw=180.0, base=F, cushion="Cloth_Blue")
    f.rug(G, 1.35, 0.95, w=2.40, d=1.90, mat="Fabric_Rug_Blue", yaw=0.0, base=F)
    top = F + 0.76
    f.plate_stack(G, 1.14, top + 0.012, 0.92, r=0.10, n=3)
    f.bowl(G, 1.78, top, 0.96, r=0.10, fruit=3)
    f.mug(G, 1.02, top, 1.20, "Ceramic_Blue")
    f.mug(G, 1.66, top, 1.24, "Ceramic_Cream")
    f.bottle(G, 1.80, top, 1.08, "Glass_Bottle", s=0.9)
    f.lantern_table(G, 1.15, top, 0.70, s=0.72)
    f.candle(G, 1.48, top, 1.10, h=0.15, holder=True)
    # wardrobe on the front wall right of the window, facing -Z
    f.wardrobe(G, 3.22, 2.70, w=1.15, d=0.56, h=2.05, yaw=180.0, base=F)
    # crates + barrel front-left, coat hooks on the partition
    f.barrel(G, -3.70, 0.24, r=0.27, h=0.84, base=F)
    f.crate(G, -3.66, 0.79, w=0.42, h=0.44, d=0.42, yaw=5.0, base=F)
    f.coat_hooks(B, Dg, ("z", -0.49, 1), along=-2.38, y=1.72, length=0.92)
    f.wall_image(Dg, B, ("z", -0.49, 1), -0.32, 1.76, 0.44, 0.59, "Poster_Rail", frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.wall_image(Dg, B, "right", 2.74, 1.70, 0.42, 0.56, "Poster_Morker", frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.lantern_wall(B, Dg, "right", 2.28, 2.24, s=0.78)
    f.potted_plant(G, 0.12, F, 2.48, s=0.9, flowers=True)
    f.lantern_pendant(G, 1.35, 0.95, y_hang=B.C, drop=0.46, s=0.88)

    # ---- bedroom (z in [-3.01, -0.61]) -----------------------------------
    f.bed(G, -2.45, -1.93, w=1.38, l=1.98, yaw=0.0, base=F, pillows=2, blanket="Fabric_Blanket")
    f.chest(G, -0.42, -2.72, w=0.92, d=0.48, h=0.48, yaw=0.0, base=F)
    f.wardrobe(G, 3.06, -2.705, w=1.15, d=0.56, h=2.05, yaw=0.0, base=F)
    # small writing table + stool under the right-wall window
    f.table(G, 3.72, -1.72, w=0.96, d=0.48, h=0.74, yaw=90.0, base=F, apron=True)
    f.stool(G, 3.18, -1.72, h=0.48, base=F)
    dtop = F + 0.74
    f.ledger_stack(G, 3.73, dtop, -1.94, n=3, yaw=4.0)
    f.bottle(G, 3.80, dtop, -1.52, "Glass_Bottle_Amber", s=0.8)
    f.candle(G, 3.60, dtop, -1.50, h=0.14)
    f.rug(G, 0.15, -1.60, w=1.70, d=1.10, mat="Fabric_Rug_Red", yaw=0.0, base=F)
    f.wall_image(Dg, B, ("z", -0.61, -1), 0.85, 1.92, 0.74, 0.56, "WallArt_Harbor", frame_mat="Timber_Dark", frame=0.05, depth=0.05)
    f.wall_image(Dg, B, "back", 0.90, 1.72, 0.44, 0.59, "Poster_Harvest", frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.lantern_pendant(G, 2.20, -1.80, y_hang=B.C, drop=0.48, s=0.82)
    f.potted_plant(G, 0.55, F, -2.55, s=0.82, flowers=True)
    f.sack(G, 1.30, -2.62, base=F, s=0.82)
    f.crate(G, 2.08, -2.70, w=0.50, h=0.46, d=0.48, yaw=-5.0, base=F)

    B.rooms = [{"name": "Living-Kitchen", "kind": "living_kitchen", "clear_size_m": [round(2 * B.in_x, 2), 3.50]},
               {"name": "Bedroom", "kind": "bedroom", "clear_size_m": [round(2 * B.in_x, 2), 2.40]}]
    B.contents = [
        "double bed with linen, two pillows and plaid blanket", "two-door wardrobe (living room)", "second wardrobe (bedroom)",
        "iron-bound blanket chest", "kitchen counter with inset metal sink, brass tap and tiled backsplash",
        "two-tier kitchen wall shelves with crockery and preserves", "wall cabinet/wardrobe, coat hooks with coat, scarf and hat",
        "cast-iron stove with kettle and flue", "dining table with two cushioned chairs", "table setting: plates, bowl of fruit, mugs, bottle, candle, lantern",
        "small writing table with stool, ledgers, ink bottle and candle", "two woven rugs (blue living room, red bedroom)",
        "framed paintings and printed lore posters (VEGAB Rail, Mörker Watch, Harvest Fair)", "pendant lanterns in both rooms, wall lantern, table lantern",
        "linen and plaid curtains", "flower window boxes", "crates, barrel, sack and potted plants",
        "painted hanging sign 'HARBOR ROW · NO. 12'", "interior hinged door between the two rooms",
    ]
    B.waypoints = [
        ("entry_outside_ramp", -0.825, 3.55, "outside"),
        ("living_kitchen_centre", 0.25, 1.75, "living"),
        ("in_front_of_counter", -2.15, 1.95, "living"),
        ("in_front_of_sink", -2.25, 1.50, "living"),
        ("in_front_of_stove", 2.72, 0.10, "living"),
        ("table_west_side", 0.28, 0.95, "living"),
        ("bedroom_door_living_side", 2.20, -0.08, "living"),
        ("bedroom_door_bedroom_side", 2.20, -0.95, "bedroom"),
        ("bedroom_centre", 1.20, -1.80, "bedroom"),
        ("beside_bed", -1.20, -1.60, "bedroom"),
        ("writing_table_side", 2.65, -1.72, "bedroom"),
    ]
    info = {
        "id": "walkin-tenement", "name": "Harbor Row No. 12",
        "tagline": "Two-room harbour tenement flat: living-kitchen + bedroom.",
        "description": ("An 8.5 x 6.5 m two-room tenement flat: ochre-plaster front with brick sides and slate roof, stone quoins, "
                        "flower boxes and a 'HARBOR ROW · NO. 12' sign. The living-kitchen has a fitted counter with an inset metal "
                        "sink and brass tap under a high tiled-backed window, open shelves, a table for two, a lit stove and a "
                        "wardrobe; the bedroom lies behind a full-height partition with its own hinged interior door, and holds a "
                        "double bed, wardrobes, a blanket chest, a writing table with stool and a red rug. Both rooms are walk-in; "
                        "the interior door is exported ajar."),
        "human_rework": [
            "Upgrade the wallpaper, brick and ochre plaster to authored hand-painted textures; the generated stripe wallpaper is deliberately generic.",
            "Replace primitives with bespoke tenement furniture: proper iron bedstead, dresser with crockery, cast-iron range, mottled oilcloth, patterned linoleum.",
            "Give the two rooms a lived-in narrative difference (tenant's belongings, washing line, hanging pots, mended upholstery) rather than a kit arrangement.",
            "Add a real stairwell/landing and door-number plaque for the 'Harbor Row' block; the facade is intentionally a single self-contained flat.",
            "Interior lighting and mood: add lights for the two pendants and wall lantern, light from windows, dust/volumetric shafts; tune the emissive strength.",
            "Split dynamic props (table, chairs, chest, crates, writing desk) from static collision and give the kitchen shelves, wardrobe and chest loot tables.",
            "Review the interior door swing envelope against the wardrobe after any furniture rework; the exported rest pose is 40 degrees ajar.",
            "LOD / backface / collision review at distance.",
        ],
        "tags": ["tenement", "flat", "dwelling", "two-room", "brick", "urban", "kitchen", "bedroom", "interior door"],
        "entrance": {"side": "front", "opening_from": DOOR_A, "opening_to": DOOR_B, "clear_width_m": round(DOOR_B - DOOR_A, 3),
                     "clear_height_m": round(door_top - F, 3), "floor_y": F, "ramp": ramp,
                     "interior_door_clear_width_m": 1.10, "interior_door_clear_height_m": 2.24},
        "walkable_radius_m": 0.35,
    }
    return B, info


# ===========================================================================
# 3. TINKER & SONS WORKSHOP
# ===========================================================================
def build_workshop():
    B = Build("walkin-workshop", "Tinker & Sons Workshop", W=8.0, D=6.0, T=0.22, F=0.10, H=3.24, R=4.66, C=3.06,
              wall_ext="Wood_Siding", wall_int="Wood_Siding", roof_mat="Roof_Metal",
              trim="Timber_Dark", roof_overhang=(0.34, 0.42))
    F = B.F
    G, Dg = B.g["Furniture"], B.g["Decor"]
    DOOR_A, DOOR_B = -2.65, -1.40
    door_top = F + 2.24

    B.add_wall("front", [
        {"a": -0.20, "b": 1.30, "bottom": F + 1.00, "top": F + 2.26, "kind": "window"},
        {"a": 2.225, "b": 3.175, "bottom": F + 1.10, "top": F + 2.22, "kind": "window"},
        {"a": DOOR_A, "b": DOOR_B, "bottom": F, "top": door_top, "kind": "door"},
    ])
    B.add_wall("back", [{"a": 2.72, "b": 3.50, "bottom": F + 1.45, "top": F + 2.25, "kind": "window"}])
    B.add_wall("left", [{"a": -2.525, "b": -1.575, "bottom": F + 1.15, "top": F + 2.20, "kind": "window"}])
    B.add_wall("right", [{"a": -1.05, "b": -0.05, "bottom": F + 1.20, "top": F + 2.20, "kind": "window"}])

    B.add_foundation()
    B.add_skirt(sill=True)
    B.add_corner_posts(size=0.20)
    B.add_top_plate()
    B.add_roof()
    B.add_ceiling(trim_rail=True)
    ramp = B.add_step_ramp("front", DOOR_A, DOOR_B, out=0.95, pad=0.30)
    B.add_door("Door_Front", "front", DOOR_A, DOOR_B, door_top, hinge="left", open_angle=84.0, rest_angle=22.0)
    # diagonal timber braces on the gables for a carpenter-built look
    for sx in (-1, 1):
        gx = sx * (B.W / 2 + 0.028)
        g = B.g["Structure"]
        g.box((gx, B.H + 0.20, 0.0), (0.07, 1.55, 0.15), B.trim, pitch=sx * 0.66, bevel=0.01)
        g.box((gx, B.H + 0.20, 0.0), (0.07, 1.55, 0.15), B.trim, pitch=-sx * 0.66, bevel=0.01)

    PD = B.D / 2
    porch_info = porch(B, -2.025, 2.56, PD - 0.02, PD + 1.0, 3.20, 2.82,
                       posts_x=[-3.18, -0.87], roof_mat=B.roof_mat, beams=True)
    _pz = porch_info["post_z"]
    B.add_hanging_sign(-2.025, _pz + 0.105, porch_info["beam_top_y"] - 0.02, 1.90, 0.652, "Sign_Workshop")
    f.lantern_wall(B, Dg, "front", -2.94, 2.24, s=0.80)
    f.lantern_wall(B, Dg, "front", -1.11, 2.24, s=0.80)
    B.add_curtain("left", -2.525, -1.575, top=F + 2.20, drop=0.42, mat="Fabric_Linen")

    # ---- office nook: half-wall at z=-1.25, x from -3.78 to -0.95 --------
    NW_Z = -1.25
    partition(B, "x", NW_Z, -B.in_x, -0.95,
              openings=[], mat="Wood_Siding", thickness=0.12, y_top=F + 1.28, cap=True, cap_mat="Timber_Dark")
    # corner post of the half wall
    B.g["Structure"].box((-0.95, F + 0.70, NW_Z), (0.16, 1.40, 0.16), "Timber_Dark", bevel=0.014)
    B.g["Structure"].box((-3.78 + 0.06, F + 0.70, NW_Z), (0.12, 1.40, 0.16), "Timber_Dark", bevel=0.012)

    # office desk + chair + clutter
    f.table(G, -2.42, -2.44, w=1.44, d=0.60, h=0.78, yaw=0.0, base=F)
    f.chair(G, -2.42, -1.82, yaw=180.0, base=F, cushion="Cloth_Dark")
    dtop = F + 0.78
    f.ledger_stack(G, -2.85, dtop, -2.44, n=3, yaw=4.0)
    f.ledger_stack(G, -2.42, dtop, -2.40, n=2, yaw=-6.0)
    f.bottle(G, -1.88, dtop, -2.36, "Glass_Bottle_Amber", s=0.85)
    f.mug(G, -1.78, dtop, -2.56, "Ceramic_Cream")
    f.lantern_table(G, -2.02, dtop, -2.42, s=0.78)
    f.wall_shelf(B, G, "back", -3.14, -1.68, y=1.62, depth=0.24, levels=2, items=True, seed=17)
    f.coat_hooks(B, Dg, ("z", NW_Z + 0.06, 1), along=-2.74, y=1.08, length=0.86)
    f.wall_image(Dg, B, ("z", NW_Z + 0.06, 1), -1.38, 0.86, 0.40, 0.54, "Poster_Hardware",
                 frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.crate(G, -3.42, -1.70, w=0.46, h=0.42, d=0.44, yaw=10.0, base=F)

    # ---- main workshop ----------------------------------------------------
    # right-wall workbench + tool rack above it
    f.workbench(G, 3.39, 1.30, w=2.30, d=0.74, h=0.90, yaw=90.0, base=F)
    f.tool_rack(B, G, "right", 0.08, 2.40, y=1.92, seed=5)
    # back workbench under shelves
    f.workbench(G, 1.05, -2.44, w=2.55, d=0.64, h=0.90, yaw=0.0, base=F)
    f.wall_shelf(B, G, "back", -0.12, 2.40, y=1.78, depth=0.26, levels=2, items=True, seed=23)
    # central assembly bench
    f.workbench(G, 0.72, 0.35, w=1.68, d=0.84, h=0.90, yaw=0.0, base=F)
    # lockers on the left wall
    f.locker(G, -3.52, 0.34, w=0.50, d=0.50, h=1.90, yaw=90.0, base=F, number=1)
    f.locker(G, -3.52, 0.87, w=0.50, d=0.50, h=1.90, yaw=90.0, base=F, number=2)
    # stove with tall flue through the roof (rain cap) by the front-left corner
    f.stove(G, -3.30, 2.18, yaw=90.0, base=F, pipe_top=4.86, kettle=True, pipe_cap=True)
    # crates / barrels / sacks in the back-right corner
    f.crate(G, 3.36, -2.38, w=0.64, h=0.58, d=0.60, yaw=0.0, base=F)
    f.crate(G, 3.34, -2.36, w=0.48, h=0.44, d=0.46, yaw=8.0, base=F)
    f.barrel(G, 2.72, -2.35, r=0.27, h=0.82, base=F)
    f.plank_stack(G, 2.66, 2.42, w=0.86, d=0.30, n=5, base=F, yaw=4.0)
    # workbench top dressing: right bench
    btop = F + 0.90
    # right bench (x ~ 3.35, z 0.3..2.25)
    g = G
    # a wood plane + chisels
    g.box((3.36, btop + 0.035, 1.02), (0.26, 0.07, 0.10), "Wood_Furniture", yaw=0.06, bevel=0.02)
    g.box((3.36, btop + 0.08, 1.02), (0.11, 0.035, 0.05), "Metal_Iron", yaw=0.06, bevel=0.008)
    for k in range(3):
        g.box((3.30 + k * 0.06, btop + 0.02, 0.72), (0.028, 0.03, 0.22), "Timber_Dark", yaw=0.15 * k, bevel=0.006)
        g.box((3.30 + k * 0.06, btop + 0.03, 0.60), (0.03, 0.04, 0.09), "Metal_Brass", yaw=0.15 * k, bevel=0.006)
    f.jar(g, 3.55, btop, 1.72, "Ceramic_Cream", s=0.95)
    f.jar(g, 3.45, btop, 1.95, "Ceramic_Blue", s=0.78)
    f.lantern_table(g, 3.28, btop, 1.55, s=0.72)
    g.box((3.30, btop + 0.045, 2.10), (0.36, 0.09, 0.28), "Wood_Siding", yaw=0.1, bevel=0.012)
    g.box((3.28, btop + 0.10, 2.10), (0.26, 0.035, 0.20), "Wood_Furniture", yaw=0.1, bevel=0.008)
    # back bench (z ~ -2.44, x -0.25..2.32)
    f.plank_stack(G, 0.42, -2.42, w=1.05, d=0.30, n=4, base=btop - 0.02, yaw=2.0)
    f.jar(G, 1.30, btop, -2.45, "Ceramic_Cream", s=0.95)
    f.bottle(G, 1.48, btop, -2.54, "Glass_Bottle_Amber", s=0.85)
    g.box((1.80, btop + 0.07, -2.44), (0.34, 0.14, 0.26), "Wood_Furniture", yaw=-0.08, bevel=0.018)
    g.box((1.80, btop + 0.155, -2.44), (0.10, 0.03, 0.08), "Metal_Iron", yaw=-0.08, bevel=0.006)
    f.lantern_table(g, 2.12, btop, -2.34, s=0.74)
    g.box((0.98, btop + 0.025, -2.32), (0.44, 0.05, 0.26), "Wood_Furniture", yaw=-0.12, bevel=0.01)
    # central bench (x -0.12..1.56, z -0.07..0.77): a half-built stool, mallet, lantern
    g.cylinder((0.40, btop, 0.30), 0.17, 0.04, "Wood_Furniture", seg=10, top_mat="Wood_Furniture")
    for i in range(3):
        a = i * 2.1 + 0.5
        g.box((0.40 + 0.10 * math.cos(a), btop + 0.12, 0.30 + 0.10 * math.sin(a)), (0.04, 0.24, 0.04),
              "Timber_Dark", yaw=a, bevel=0.008)
    g.box((0.92, btop + 0.04, 0.36), (0.24, 0.08, 0.12), "Metal_Iron", yaw=0.2, bevel=0.022)
    g.box((0.92, btop + 0.22, 0.36), (0.055, 0.36, 0.055), "Wood_Furniture", yaw=0.2, bevel=0.012)
    f.jar(g, 1.18, btop, 0.24, "Ceramic_Cream", s=0.9)
    g.box((1.34, btop + 0.03, 0.44), (0.30, 0.07, 0.16), "Wood_Siding", yaw=-0.12, bevel=0.01)
    f.lantern_pendant(G, 0.72, 0.35, y_hang=B.C, drop=0.52, s=0.90)
    f.lantern_pendant(G, 1.05, -2.05, y_hang=B.C, drop=0.50, s=0.80)
    # wall dressing
    f.wall_image(Dg, B, "front", 1.78, 1.72, 0.42, 0.56, "Poster_Hardware", frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.coat_hooks(B, Dg, "front", -0.76, y=1.74, length=0.88)
    # wood offcuts on the floor by the right bench
    G.box((2.94, F + 0.045, 2.24), (0.52, 0.09, 0.12), "Wood_Furniture", yaw=0.5, bevel=0.018)
    G.box((2.86, F + 0.045, 2.42), (0.44, 0.09, 0.11), "Wood_Siding", yaw=-0.35, bevel=0.018)

    B.rooms = [{"name": "Open Workshop", "kind": "workshop", "clear_size_m": [round(2 * B.in_x, 2), round(2 * B.in_z, 2)]},
               {"name": "Office Nook (half-wall)", "kind": "office", "clear_size_m": [2.83, 1.47]}]
    B.contents = [
        "right-wall workbench with vice, plane, chisels, jars, lantern and timber offcuts",
        "back workbench with plank stack, toolbox, bottles and lantern",
        "central assembly bench with a half-built stool, mallet and jar of nails",
        "wall tool rack with hammer, handsaw, spanners, tongs and a supply shelf of tins, jars and oil",
        "two steel worker's lockers on the left wall", "two-tier back shelves with jars, bottles, bowls and plates",
        "cast-iron stove with kettle and tall flue pipe exiting through the roof with a rain cap",
        "semi-enclosed office nook behind a timber half-wall: writing desk, chair, ledgers, ink bottle, lantern, shelves and coat hooks with coat & hat",
        "crates, barrel, plank stack, timber offcuts and a framed hardware poster",
        "interior/exterior wall lanterns, two pendant work lamps",
        "painted hanging sign 'TINKER & SONS — REPAIRS · HARDWARE · FITTINGS'",
        "flowerless exterior: corrugated metal roof, timber corner posts and gable braces, stone plinth",
    ]
    B.waypoints = [
        ("entry_outside_ramp", -2.025, 3.55, "outside"),
        ("main_aisle_west", -1.55, 1.80, "workshop"),
        ("main_aisle_west_mid", -1.35, 0.45, "workshop"),
        ("right_bench_front", 2.25, 1.30, "workshop"),
        ("back_bench_front", 1.05, -1.60, "workshop"),
        ("central_bench_west", -0.55, 0.35, "workshop"),
        ("nook_entry", -0.45, -1.60, "office"),
        ("nook_inside", -1.30, -2.20, "office"),
        ("nook_east", -1.30, -1.78, "office"),
        ("stove_front", -2.40, 2.05, "workshop"),
        ("lockers_front", -2.50, 0.60, "workshop"),
    ]
    info = {
        "id": "walkin-workshop", "name": "Tinker & Sons Workshop",
        "tagline": "Open carpenter-metalworker's shop with benches, tool wall and half-walled office nook.",
        "description": ("An 8.0 x 6.0 m open workshop clad in weathered timber siding under a corrugated metal roof. The front "
                        "door (under a timber porch and 'TINKER & SONS' sign) opens into a wide aisle between a central assembly "
                        "bench, a right-wall workbench under a full tool rack and two back benches under supply shelves. A "
                        "cast-iron stove with a tall flue in the front-left corner heats the shop; lockers, crates, a barrel and "
                        "a plank stack dress the edges. The back-left corner is a semi-enclosed office nook behind a 1.28 m timber "
                        "half-wall with a writing desk, ledgers, the hardware poster and its own window."),
        "human_rework": [
            "Replace generated clapboard, corrugated metal and timber textures with authored PBR sets (dents, rust, sawdust, paint spills).",
            "Replace primitive tools with recognisable hero assets (hand-plane, saw, chisels, lathe, anvil, bench grinder); the tool rack currently uses blocky stand-ins.",
            "Deepen the architecture: add exposed roof trusses, a loft/mezzanine, a real forge or repair pit and a loading door; the current kit has no forge/pit.",
            "Add workshop storytelling: pinned work orders, blueprint rolls, sawdust piles, tool shadows, a half-finished chair or cabinet as the central hero prop.",
            "Interior lighting pass for the two pendants and the stove glow, plus cool daylight from the big front window; add smoke/fire particles for the stovepipe and forge.",
            "Separate dynamic/lootable props (crates, jars, tools, ledgers, lockers) from static collision; add a repair/storage interaction table.",
            "Review the stove flue penetration through the metal roof and the porch canopy junction after any roof rework.",
            "LOD / backface / collision review at distance.",
        ],
        "tags": ["workshop", "carpenter", "tinker", "industrial", "tools", "office nook", "half-wall", "metal roof", "stove"],
        "entrance": {"side": "front", "opening_from": DOOR_A, "opening_to": DOOR_B, "clear_width_m": round(DOOR_B - DOOR_A, 3),
                     "clear_height_m": round(door_top - F, 3), "floor_y": F, "ramp": ramp, "porch": porch_info},
        "walkable_radius_m": 0.35,
    }
    return B, info


# ===========================================================================
# 4. THE COPPER KETTLE TAVERN
# ===========================================================================
def bar_front(g, z0, z1, x=-2.60, top_y=1.12, base=0.10):
    """Bar counter on the left wall: heavy top, panelled front, brass foot rail."""
    length = z1 - z0
    mid = (z0 + z1) / 2
    # dark base + panelled front facing +X
    g.box((x - 0.27, base + 0.52, mid), (0.54, 1.04, length), "Timber_Dark", bevel=0.014)
    g.box((x - 0.22, top_y - 0.055, mid), (0.74, 0.075, length + 0.14), "Wood_Furniture", bevel=0.02)
    g.box((x - 0.24, top_y - 0.12, mid), (0.64, 0.08, length + 0.06), "Timber_Dark", bevel=0.012)
    n = 6
    seg = length / n
    for i in range(n):
        zc = z0 + (i + 0.5) * seg
        g.box((x + 0.012, base + 0.54, zc), (0.035, 0.74, seg - 0.10), "Wood_Furniture", bevel=0.012)
        for yy, hh in ((base + 0.24, 0.16), (base + 0.92, 0.14)):
            g.box((x + 0.035, yy, zc), (0.018, hh, seg - 0.18), "Timber_Dark", bevel=0.006)
        g.box((x + 0.035, base + 0.55, zc - seg * 0.36), (0.018, 0.74, 0.075), "Timber_Dark", bevel=0.006)
        g.box((x + 0.035, base + 0.55, zc + seg * 0.36), (0.018, 0.74, 0.075), "Timber_Dark", bevel=0.006)
    # toe kick + brass foot rail on brackets
    g.box((x + 0.02, base + 0.05, mid), (0.06, 0.10, length), "Dark_Interior")
    g.box((x + 0.17, base + 0.24, mid), (0.045, 0.045, length - 0.20), "Metal_Brass", bevel=0.012)
    for i in range(4):
        zc = z0 + 0.35 + i * (length - 0.7) / 3.0
        g.box((x + 0.10, base + 0.20, zc), (0.17, 0.045, 0.045), "Metal_Brass", bevel=0.008)
    # brass rail on top front edge
    g.box((x + 0.36, base + 0.14, mid), (0.04, 0.04, length - 0.16), "Metal_Brass", bevel=0.01)


def back_bar(B, g, z0, z1, y_base=0.10):
    """Back-bar cabinet + shelving hutch on the left wall with bottles, jars and tankards."""
    zc = (z0 + z1) / 2
    length = z1 - z0
    wall = "left"
    # base cabinet: 0.24 deep, 0.95 tall (leaves a 0.9 m service aisle behind the counter)
    f.wall_box(g, B, wall, zc, y_base + 0.46, 0.12, length, 0.92, 0.24, "Timber_Dark", bevel=0.012)
    f.wall_box(g, B, wall, zc, y_base + 0.95, 0.15, length + 0.06, 0.065, 0.30, "Wood_Furniture", bevel=0.014)
    n = 5
    seg = length / n
    for i in range(n):
        zz = z0 + (i + 0.5) * seg
        f.wall_box(g, B, wall, zz, y_base + 0.50, 0.245, seg - 0.10, 0.64, 0.025, "Wood_Furniture")
        (px, pz), _ = f.wall_point(B, wall, zz + seg * 0.28, 0.275)
        g.sphere((px, y_base + 0.62, pz), 0.021, "Metal_Brass", seg=7, rings=4)
    # hutch: back board, uprights, 3 shelves, cornice
    f.wall_box(g, B, wall, zc, y_base + 1.72, 0.02, length, 1.78, 0.04, "Wood_Siding", bevel=0.008)
    for zz in (z0 + 0.05, z0 + length * 0.36, z0 + length * 0.64, z1 - 0.05):
        f.wall_box(g, B, wall, zz, y_base + 1.72, 0.11, 0.085, 1.80, 0.22, "Timber_Dark")
    shelf_ys = [y_base + 1.30, y_base + 1.68, y_base + 2.06, y_base + 2.44]
    for sy in shelf_ys:
        f.wall_box(g, B, wall, zc, sy, 0.135, length, 0.045, 0.27, "Wood_Furniture", bevel=0.01)
    f.wall_box(g, B, wall, zc, y_base + 2.64, 0.13, length + 0.10, 0.09, 0.34, "Timber_Dark", bevel=0.016)
    f.wall_box(g, B, wall, zc, y_base + 2.555, 0.115, length + 0.04, 0.07, 0.26, "Timber_Dark", bevel=0.012)
    # bottles / jars / tankards on each shelf
    rng = f._Rng(31)
    for li, sy in enumerate(shelf_ys[:3]):
        top = sy + 0.024
        bay_z = [z0 + 0.08, z0 + 0.36 * length, z0 + 0.64 * length, z1 - 0.08]
        for bi in range(3):
            p = bay_z[bi] + 0.14
            while p < bay_z[bi + 1] - 0.10:
                (px, pz), _ = f.wall_point(B, wall, p, 0.15)
                kind = rng.int(5)
                if kind == 0:
                    f.bottle(g, px, top, pz, "Glass_Bottle", s=0.82 + 0.18 * rng.next())
                elif kind == 1:
                    f.bottle(g, px, top, pz, "Glass_Bottle_Amber", s=0.82 + 0.18 * rng.next())
                elif kind == 2:
                    f.jar(g, px, top, pz, "Ceramic_Cream" if (li + bi) % 2 else "Ceramic_Blue", s=0.66 + 0.2 * rng.next())
                elif kind == 3:
                    f.tankard(g, px, top, pz, s=0.9)
                else:
                    f.mug(g, px, top, pz, "Ceramic_Cream" if li % 2 else "Ceramic_Blue")
                p += rng.range(0.21, 0.32)
    # a couple of kegs on the base counter


def build_tavern():
    B = Build("walkin-tavern", "The Copper Kettle", W=9.0, D=7.0, T=0.24, F=0.10, H=3.30, R=5.00, C=3.08,
              wall_ext="Plaster_Sage", wall_int="Plaster_Interior", roof_mat="Roof_Terracotta",
              trim="Timber_Dark", roof_overhang=(0.38, 0.46))
    F = B.F
    G, Dg = B.g["Furniture"], B.g["Decor"]
    DOOR_A, DOOR_B = 1.35, 2.65
    door_top = F + 2.24

    B.add_wall("front", [
        {"a": -2.85, "b": -1.35, "bottom": F + 0.95, "top": F + 2.30, "kind": "window"},
        {"a": -0.50, "b": 0.50, "bottom": F + 1.10, "top": F + 2.25, "kind": "window"},
        {"a": DOOR_A, "b": DOOR_B, "bottom": F, "top": door_top, "kind": "door"},
    ])
    B.add_wall("back", [])
    B.add_wall("left", [])
    B.add_wall("right", [
        {"a": -0.425, "b": 0.825, "bottom": F + 1.05, "top": F + 2.30, "kind": "window"},
        {"a": -2.20, "b": -1.20, "bottom": F + 1.15, "top": F + 2.25, "kind": "window"},
    ])

    B.add_foundation()
    B.add_skirt(sill=True)
    B.add_corner_posts(size=0.22)
    B.add_top_plate()
    B.add_roof()
    B.add_ceiling(trim_rail=True)
    B.add_chimney(1.90, -2.45, extra=1.00, w=0.74)
    ramp = B.add_step_ramp("front", DOOR_A, DOOR_B, out=0.95, pad=0.30)
    B.add_door("Door_Front", "front", DOOR_A, DOOR_B, door_top, hinge="left", open_angle=86.0, rest_angle=24.0)

    # exterior dressing: porch, sign, lanterns, flower boxes
    PD = B.D / 2
    porch_info = porch(B, 2.0, 2.72, PD - 0.02, PD + 1.0, 3.22, 2.82,
                       posts_x=[0.76, 3.24], roof_mat=B.roof_mat, beams=True)
    _pz = porch_info["post_z"]
    B.add_hanging_sign(2.0, _pz + 0.105, porch_info["beam_top_y"] - 0.02, 2.04, 0.700, "Sign_Tavern")
    f.lantern_wall(B, Dg, "front", 1.05, 2.24, s=0.82)
    f.lantern_wall(B, Dg, "front", 2.95, 2.24, s=0.82)
    f.window_box(B, Dg, "front", -2.85, -1.35, sill_y=F + 0.95, style="flowers")
    f.window_box(B, Dg, "front", -0.50, 0.50, sill_y=F + 1.10, style="flowers")
    B.add_curtain("front", -2.85, -1.35, top=F + 2.30, drop=0.56, mat="Fabric_Blanket")
    B.add_curtain("front", -0.50, 0.50, top=F + 2.25, drop=0.50, mat="Fabric_Linen")
    B.add_curtain("right", -0.425, 0.825, top=F + 2.30, drop=0.52, mat="Fabric_Linen")
    B.add_curtain("right", -2.20, -1.20, top=F + 2.25, drop=0.50, mat="Fabric_Blanket")
    # timber wall posts under the eaves on the front for a framed look
    for px in (-4.35, -1.05, 0.82, 3.18, 4.35):
        B.g["Structure"].box((px, (F + B.H - 0.24) / 2, B.D / 2 + 0.035), (0.13, B.H - 0.24 - F, 0.07), "Timber_Dark", bevel=0.012)

    # ---- bar zone (left wall) --------------------------------------------
    bar_front(G, -2.30, 1.40, x=-2.48, top_y=F + 1.02, base=F)
    back_bar(B, G, -2.30, 1.40, y_base=F)
    for zz in (-1.88, -1.18, -0.48, 0.22, 0.92):
        f.stool(G, -1.94, zz, h=0.72, base=F, r=0.18)
    # bar top dressing
    btop = F + 1.02
    f.tankard(G, -2.74, btop, -1.62, s=1.0)
    f.tankard(G, -2.62, btop, -1.36, s=1.0)
    f.tankard(G, -2.80, btop, 0.26, s=1.0)
    f.mug(G, -2.70, btop, 0.52, "Ceramic_Cream")
    f.bottle(G, -2.85, btop, -0.62, "Glass_Bottle_Amber", s=0.95)
    f.bottle(G, -2.80, btop, -0.90, "Glass_Bottle", s=0.9)
    f.lantern_table(G, -2.70, btop, 0.06, s=0.74)
    f.bowl(G, -2.72, btop, -2.02, r=0.10, fruit=4)
    # barrels + crate at the front end of the bar
    f.barrel(G, -3.92, 2.12, r=0.30, h=0.86, base=F)
    f.barrel(G, -3.92, 2.82, r=0.30, h=0.86, base=F)
    f.crate(G, -3.22, 2.98, w=0.52, h=0.48, d=0.50, yaw=6.0, base=F)

    # ---- fireplace on the back wall --------------------------------------
    fz = -(B.D / 2 - B.T)
    mantel_y = f.fireplace(G, 1.90, fz, base=F, ceiling=B.C, w=2.30, lit=True)
    # mantel dressing
    f.candle(G, 1.16, mantel_y + 0.05, fz + 0.40, h=0.17)
    f.candle(G, 2.14, mantel_y + 0.05, fz + 0.40, h=0.14)
    f.tankard(G, 2.52, mantel_y + 0.05, fz + 0.42, s=1.0)
    f.jar(G, 1.62, mantel_y + 0.05, fz + 0.40, "Ceramic_Blue", s=0.9)
    f.wall_image(Dg, B, ("z", fz + 0.48, 1), 1.90, 2.48, 0.74, 0.56, "WallArt_Meadow",
                 frame_mat="Timber_Dark", frame=0.05, depth=0.05)

    # ---- tables ----------------------------------------------------------
    # T1 front-left by the big window and the bar
    f.table(G, -1.15, 1.82, w=1.15, d=1.15, h=0.76, yaw=0.0, base=F)
    f.chair(G, -2.21, 1.82, yaw=90.0, base=F, cushion="Cloth_Red")
    f.chair(G, -0.09, 1.82, yaw=-90.0, base=F, cushion="Cloth_Red")
    t1 = F + 0.76
    f.tankard(G, -1.36, t1, 1.58, s=1.0)
    f.mug(G, -0.94, t1, 2.04, "Ceramic_Cream")
    f.bowl(G, -1.16, t1, 2.02, r=0.10, fruit=2)
    f.candle(G, -1.36, t1, 2.10, h=0.13)
    f.loaf(G, -0.92, t1, 1.56, yaw=24.0, s=0.85)
    # T2 middle-right, between door and fireplace
    f.table(G, 0.55, -0.85, w=1.15, d=1.15, h=0.76, yaw=0.0, base=F)
    f.chair(G, 0.55, -1.70, yaw=0.0, base=F, cushion="Cloth_Blue")
    f.chair(G, 0.55, 0.02, yaw=180.0, base=F, cushion="Cloth_Blue")
    t2 = F + 0.76
    f.tankard(G, 0.30, t2, -0.74, s=1.0)
    f.mug(G, 0.86, t2, -0.66, "Ceramic_Cream")
    f.cutting_board(G, 0.58, t2, -0.94, w=0.36, d=0.25, yaw=-10.0)
    f.cheese(G, 0.50, t2 + 0.02, -0.94, yaw=15.0)
    f.loaf(G, 0.68, t2 + 0.02, -0.90, yaw=-8.0, s=0.82)
    f.lantern_table(G, 0.86, t2, -1.04, s=0.70)

    # settle bench + hooks on the right wall
    f.bench(G, 4.00, 1.95, w=1.45, d=0.40, h=0.46, yaw=90.0, base=F)
    G.box((3.98, F + 0.50, 1.50), (0.36, 0.08, 0.44), "Cloth_Red", bevel=0.03)
    G.box((3.98, F + 0.50, 2.38), (0.36, 0.08, 0.44), "Cloth_Blue", bevel=0.03)
    f.coat_hooks(B, Dg, "right", 2.48, y=1.74, length=0.86)

    # rugs
    f.rug(G, 2.05, -1.35, w=2.30, d=1.50, mat="Fabric_Rug_Red", yaw=0.0, base=F)
    f.rug(G, -1.15, 1.82, w=2.10, d=2.00, mat="Fabric_Rug_Blue", yaw=0.0, base=F)

    # chandelier + pendants + plants + wall dressing
    chandelier(G, 0.35, 0.55, y_hang=B.C, drop=0.92, r=0.46, candles=5, y_base=F)
    f.lantern_pendant(G, -2.60, 0.20, y_hang=B.C, drop=0.50, s=0.84)
    f.lantern_pendant(G, 0.55, -0.85, y_hang=B.C, drop=0.55, s=0.78)
    f.potted_plant(G, 3.82, F, 2.72, s=1.05, flowers=True)
    f.wall_image(Dg, B, "right", -2.88, 1.76, 0.42, 0.56, "Poster_Rail", frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.wall_image(Dg, B, "front", -0.90, 1.78, 0.43, 0.57, "Poster_Harvest", frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.wall_image(Dg, B, "left", 1.92, 1.80, 0.74, 0.56, "WallArt_Harbor", frame_mat="Timber_Dark", frame=0.05, depth=0.05)
    f.wall_image(Dg, B, "left", 2.72, 1.76, 0.42, 0.56, "Poster_Morker", frame_mat="Timber_Dark", depth=0.012, poster=True)
    f.lantern_wall(B, Dg, "left", 2.35, 2.24, s=0.80)
    f.lantern_wall(B, Dg, "right", -2.46, 2.24, s=0.78)

    B.rooms = [{"name": "Taproom", "kind": "tavern_hall", "clear_size_m": [round(2 * B.in_x, 2), round(2 * B.in_z, 2)]}]
    B.contents = [
        "L-shaped bar run along the left wall: six-bay panelled counter with brass foot rail and panelled front",
        "back-bar hutch with three bays, cornice and shelves of bottles, jars, tankards and mugs",
        "five tall brass-footed bar stools", "bar-top tankards, mugs, bottles, bowl of fruit and lantern",
        "masonry fireplace with stone hearth, brick piers and chimney breast, lit fire, iron grate and andirons",
        "mantel shelf with candles, tankard and jar; framed meadow painting above",
        "two square dining tables with four cushioned chairs, laid with tankards, mugs, bread, cheese and a candle/lantern",
        "settle bench with red/blue cushions against the right wall, coat hooks with coat, scarf and hat",
        "wrought-iron candle chandelier, pendant lanterns over bar and central table, wall lanterns",
        "two woven rugs (red by the hearth, blue by the front window)", "barrels of ale and a crate by the bar",
        "framed paintings and printed lore posters (VEGAB Rail, Harvest Fair, Mörker Watch)",
        "flower window boxes and curtains", "painted hanging sign 'THE COPPER KETTLE — ALES · STEW · ROOMS'",
        "potted plant by the settle",
    ]
    B.waypoints = [
        ("entry_outside_ramp", 2.0, 3.55, "outside"),
        ("entry_inside", 2.0, 2.35, "taproom"),
        ("centre_by_hearth", 2.0, -1.90, "taproom"),
        ("bar_front", -1.34, 0.45, "taproom"),
        ("bar_front_north", -1.34, -1.40, "taproom"),
        ("behind_bar_aisle", -3.55, 0.20, "taproom"),
        ("between_tables", 0.30, 0.65, "taproom"),
        ("table_1_west", -0.15, 1.10, "taproom"),
        ("table_2_east", 1.60, -0.85, "taproom"),
        ("settle_front", 3.25, 1.95, "taproom"),
        ("front_window_nook", -1.15, 2.82, "taproom"),
        ("hearth_left", 0.20, -2.35, "taproom"),
    ]
    info = {
        "id": "walkin-tavern", "name": "The Copper Kettle",
        "tagline": "Single-room village tavern: bar run, stone hearth, tables and chandelier.",
        "description": ("A 9.0 x 7.0 m single-storey village tavern in sage plaster with timber corner posts, stone plinth, "
                        "terracotta roof and a flower-boxed front porch under 'THE COPPER KETTLE' sign. Inside is one generous "
                        "taproom: a six-bay bar counter with brass foot rail and stocked back-bar hutch along the left wall, five "
                        "stools, two laid dining tables with chairs, a settle bench and coat hooks by the right wall, and a lit "
                        "masonry fireplace with a full-height brick chimney breast on the back wall. A wrought-iron candle "
                        "chandelier hangs from the beamed ceiling. The whole hall is open and walk-in."),
        "human_rework": [
            "Replace generated plaster, roof and timber textures with authored hero textures; give the bar a rich carved/panelled front and worn zinc or oak top.",
            "Replace bottle/tankard/plate primitives with hero props and add variety (barrels on tap, hanging tankards, bottles with custom labels, cutlery, food platters).",
            "Deepen the fireplace with a sculpted stone lintel, carved corbels, soot staining and a proper fire/particle setup; the current brick surround is blocky.",
            "Author distinctive tavern signage and interior lore: painted menu board, shipping/rail notices, local guild shield, name boards on the settle and bar.",
            "Add a kitchen service hatch or back pantry door, and a small musician's corner or dart board; the room currently has no service access behind the bar except the bar ends.",
            "Lighting pass: replace baked emissives with real Godot lights for the chandelier, pendants, hearth and lanterns, plus warm GI and window shafts; tune for readable night interiors.",
            "Separate dynamic props (stools, chairs, table dressing, tankards, barrels, crates) from static collision; add container/inventory hooks for the bar and barrels.",
            "Check the chandelier drop height (clearance above walking guests) and chimney/roof junction after any roof rework.",
            "LOD / backface / collision review at distance.",
        ],
        "tags": ["tavern", "inn", "bar", "hearth", "fireplace", "chandelier", "social", "hospitality", "village"],
        "entrance": {"side": "front", "opening_from": DOOR_A, "opening_to": DOOR_B, "clear_width_m": round(DOOR_B - DOOR_A, 3),
                     "clear_height_m": round(door_top - F, 3), "floor_y": F, "ramp": ramp, "porch": porch_info},
        "walkable_radius_m": 0.35,
    }
    return B, info


BUILDERS = {
    "walkin-cottage": build_cottage,
    "walkin-tenement": build_tenement,
    "walkin-workshop": build_workshop,
    "walkin-tavern": build_tavern,
}
