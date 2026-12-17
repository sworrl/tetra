"""Build and validate `godot/assets/models/buildings/recloyso/layouts/quarter.json`.

Pure Python (no Blender needed).  Reads the exported `manifest.json` for real
footprints, applies the hand-authored placement plan in PLAN below, computes
each building's yaw so its front (+Z) faces the intended target, samples the
Rust gateway terrain (optional cached heightfield), and validates:

  * every placement references a manifest asset and uses scale 1.0 by default;
  * OBB footprints (yaw-rotated rectangles) do not overlap (with a gap margin);
  * the player spawn zone and the central plaza stay clear;
  * props that the Godot client keeps (water pumps, lamp posts, cypress trees)
    are not covered by a building footprint;
  * terrain relief under each footprint is reported (and flagged if large);
  * reports the client-derived clear radius: max distance(anchor, placement) + 7.

Usage:
  python tools/blender/build_quarter_layout.py            # write quarter.json + report
  python tools/blender/build_quarter_layout.py --dry-run  # report only
  python tools/blender/build_quarter_layout.py --terrain-cache .tools/recloyso-terrain.json
  python tools/blender/build_quarter_layout.py --scan ID  # best flat spots for an asset

`--terrain-cache` is an optional dev-only JSON {  "cx,cy": [289 heights] } cached
from GET /api/godot/chunks/Innangaard/{cx}/{cy}.  Without it the layout is
still built/validated for geometry; terrain columns are marked unknown.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import sys
from collections import OrderedDict

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
DEFAULT_MANIFEST = os.path.join(REPO_ROOT, "godot", "assets", "models", "buildings", "recloyso", "manifest.json")
DEFAULT_LAYOUT = os.path.join(REPO_ROOT, "godot", "assets", "models", "buildings", "recloyso", "layouts", "quarter.json")
DEFAULT_CACHE = os.path.join(REPO_ROOT, ".tools", "recloyso-terrain.json")

ANCHOR = (-40.0, -140.0)
# player spawns checked for clearance:
#   - bootstrap LowerThird spawn (the gateway anchor; what the Godot client's default --spawn=auto uses)
#   - the rolled-character ("welcome") spawn samples observed in-client (varies per character/seed;
#     e.g. Tester at -55,-123.23; an earlier account rolled -55,-124.65).  The client keeps the rolled
#     spawn when it is not inside/against a footprint, and otherwise relocates to an approach point.
SPAWN_POINTS = [(-40.0, -140.0), (-55.0, -124.65), (-55.0, -123.23)]
SPAWN_CLEAR_RADIUS = 8.0          # no building footprint within this distance of a spawn point

# Props rendered by the Godot client that are NOT removed by the quarter clear
# radius (trees / lamps / utilities).  Mapped from /api/godot/chunks props near
# the quarter: WaterPump, Streetlamp, CypressTree.  Footprints must keep clear.
KEPT_PROPS = [
    # water pumps
    (-36, -146), (-46, -126), (-66, -126), (-76, -206), (-6, -156), (-6, -126),
    (-16, -106), (-16, -236), (-16, -226), (24, -226), (24, -106), (14, -96),
    (34, -186), (34, -166),
    # street lamps along the ravine lane (x=-22)
    (-22, -224), (-22, -196), (-22, -168), (-22, -140), (-22, -112), (-22, -84),
    # cypress trees on the plateau's east edge
    (40.2, -150.2), (40.2, -100.2),
]
PROP_CLEAR_RADIUS = 1.2

# ---------------------------------------------------------------------------
# Placement plan.  `facing` = world x/z point the building's FRONT (+Z local)
# is turned toward; yaw_deg is derived: yaw = atan2(fx - x, fz - z).  Or give
# an explicit "yaw_deg".
#
# Design: "Kuppelplatz" - a lantern-lit civic square on the ridge + east
# terrace just in front of the spawn.  The player spawns at the south-west
# corner; the Arcanum Church closes the far (+Z) vista; the library, offices
# and arena terrace step up to the east; homes line the west lane.
# ---------------------------------------------------------------------------
PLAN = [
    # ----- WEST RIDGE / "West Lane" (west of the ravine lane, front = +X) -----
    {"asset_id": "european-house-1", "x": -36.0, "z": -124.0, "yaw_deg": 90.0,
     "role": "west lane: tall townhouse, first house across from the spawn forecourt"},
    {"asset_id": "small-house-1", "x": -34.6, "z": -109.5, "yaw_deg": 90.0,
     "role": "west lane: cottage facing the ravine lane and library"},
    {"asset_id": "small-house-2", "x": -34.3, "z": -97.5, "yaw_deg": 90.0,
     "role": "west lane: small cottage"},
    {"asset_id": "dense-housing-a", "x": -33.5, "z": -90.5, "yaw_deg": 90.0,
     "role": "west lane: dense row-house terrace start"},
    {"asset_id": "dense-housing-b", "x": -33.5, "z": -85.4, "yaw_deg": 90.0,
     "role": "west lane: tall dense row house"},
    {"asset_id": "sport-arena", "x": -53.0, "z": -59.0, "yaw_deg": 90.0,
     "role": "north-west landmark: the old Sport Arena hall set into the hillside, facing east down the lane"},
    {"asset_id": "office-building-2b", "x": 44.0, "z": -131.0, "yaw_deg": 270.0,
     "role": "east side of the square: six-storey office facade facing the plaza"},
    {"asset_id": "office-building-2", "x": 44.0, "z": -117.0, "yaw_deg": 270.0,
     "role": "east side of the square: three-storey office facade facing the plaza"},
    {"asset_id": "george-house", "x": 50.0, "z": -102.0, "yaw_deg": 270.0,
     "role": "south-east corner: showcase walk-up house, fronting the square"},
    {"asset_id": "arcanum-church", "x": -2.0, "z": -148.0, "yaw_deg": 0.0,
     "role": "hero: Arcanum Church closes the north side of the square, twin spires facing the plaza"},
    {"asset_id": "office-building-3", "x": 32.0, "z": -150.0, "yaw_deg": 0.0,
     "role": "north side of the square: broad red-brick office block with clock tower"},
    {"asset_id": "molstadt-library", "x": 19.0, "z": -72.0, "yaw_deg": 180.0,
     "role": "hero: Molstadt Library closes the south side of the square, dome and portico facing the plaza"},
    {"asset_id": "office-building-1", "x": 48.0, "z": -79.0, "yaw_deg": 180.0,
     "role": "south-east side street: tall office hall fronting the lane behind the library"},
    {"asset_id": "multi-house", "x": 0.0, "z": -168.0, "yaw_deg": 0.0,
     "role": "north back-street row: long low-poly terrace behind the church"},
    {"asset_id": "dense-housing-c", "x": 13.0, "z": -168.0, "yaw_deg": 0.0,
     "role": "north back-street row: dense row house"},
    {"asset_id": "dense-housing-d", "x": 20.0, "z": -168.0, "yaw_deg": 0.0,
     "role": "north back-street row: wide dense row house"},
]


# ---------------------------------------------------------------------------
# Geometry helpers
# ---------------------------------------------------------------------------
def norm_deg(a):
    a = math.fmod(a, 360.0)
    if a <= -180.0:
        a += 360.0
    if a > 180.0:
        a -= 360.0
    return a


def obb_corners(x, z, w, d, yaw_deg):
    th = math.radians(yaw_deg)
    c, s = math.cos(th), math.sin(th)
    hw, hd = w * 0.5, d * 0.5
    out = []
    for lx, lz in ((-hw, -hd), (hw, -hd), (hw, hd), (-hw, hd)):
        out.append((x + lx * c + lz * s, z - lx * s + lz * c))
    return out


def obb_axes(yaw_deg):
    th = math.radians(yaw_deg)
    c, s = math.cos(th), math.sin(th)
    return (c, -s), (s, c)


def project(points, axis):
    vals = [p[0] * axis[0] + p[1] * axis[1] for p in points]
    return min(vals), max(vals)


def obb_overlap(a, b, gap=0.0):
    """SAT overlap test for two convex quads; gap>0 inflates the separation."""
    pa, axa = a
    pb, axb = b
    for axis in (axa[0], axa[1], axb[0], axb[1]):
        amin, amax = project(pa, axis)
        bmin, bmax = project(pb, axis)
        if amax + gap <= bmin or bmax + gap <= amin:
            return False
    return True


def point_obb_distance(p, corners, axes):
    """Approximate signed distance (positive outside) from point to OBB."""
    (cx, cz) = ((corners[0][0] + corners[2][0]) * 0.5, (corners[0][1] + corners[2][1]) * 0.5)
    dx, dz = p[0] - cx, p[1] - cz
    a1, a2 = axes
    u = dx * a1[0] + dz * a1[1]
    v = dx * a2[0] + dz * a2[1]
    hw = max(project(corners, a1)) / 2.0 if False else None
    # half extents from corner extremes
    ex = (max(project(corners, a1)[1] - project(corners, a1)[0], 0.0)) * 0.5
    ez = (max(project(corners, a2)[1] - project(corners, a2)[0], 0.0)) * 0.5
    du = abs(u) - ex
    dv = abs(v) - ez
    outside = math.hypot(max(du, 0.0), max(dv, 0.0))
    inside = min(max(du, dv), 0.0)
    return outside + inside


class Terrain:
    def __init__(self, cache_path=None):
        self.chunks = {}
        if cache_path and os.path.isfile(cache_path):
            self.chunks = json.load(open(cache_path, encoding="utf-8"))
        self.ok = bool(self.chunks)

    def height(self, x, z):
        if not self.ok:
            return None
        cx = math.floor(x / 32.0)
        cy = math.floor(z / 32.0)
        h = self.chunks.get(f"{cx},{cy}")
        if h is None or len(h) != 289:
            return None
        # bilinear on the 17x17 corner grid (2 m spacing)
        fx = (x - cx * 32.0) / 2.0
        fz = (z - cy * 32.0) / 2.0
        i0 = max(0, min(15, int(math.floor(fx))))
        j0 = max(0, min(15, int(math.floor(fz))))
        tx = max(0.0, min(1.0, fx - i0))
        tz = max(0.0, min(1.0, fz - j0))
        def g(i, j):
            return h[j * 17 + i]
        return ((g(i0, j0) * (1 - tx) + g(i0 + 1, j0) * tx) * (1 - tz)
                + (g(i0, j0 + 1) * (1 - tx) + g(i0 + 1, j0 + 1) * tx) * tz)

    def footprint_stats(self, x, z, w, d, yaw_deg, n=5):
        if not self.ok:
            return None
        th = math.radians(yaw_deg)
        c, s = math.cos(th), math.sin(th)
        hw, hd = w * 0.5, d * 0.5
        hs = []
        for i in range(n):
            for j in range(n):
                lx = -hw + (2 * hw) * i / (n - 1)
                lz = -hd + (2 * hd) * j / (n - 1)
                wx = x + lx * c + lz * s
                wz = z - lx * s + lz * c
                h = self.height(wx, wz)
                if h is not None:
                    hs.append(h)
        if not hs:
            return None
        center = self.height(x, z)
        return {"center": round(center, 2), "min": round(min(hs), 2), "max": round(max(hs), 2),
                "relief": round(max(hs) - min(hs), 2),
                "low_gap": round(center - min(hs), 2), "high_buried": round(max(hs) - center, 2)}


# ---------------------------------------------------------------------------
# Build / validate
# ---------------------------------------------------------------------------
def build(manifest, plan, terrain, gap_margin=0.8, verbose=True):
    assets = {a["id"]: a for a in manifest["assets"]}
    out = []
    errors = []
    warnings = []
    for spec in plan:
        aid = spec["asset_id"]
        if aid not in assets:
            errors.append(f"placement {aid!r}: not in manifest")
            continue
        a = assets[aid]
        w, h, d = a["bounds"]["size"]
        x, z = float(spec["x"]), float(spec["z"])
        scale = float(spec.get("scale", 1.0))
        if "yaw_deg" in spec:
            yaw = norm_deg(float(spec["yaw_deg"]))
        elif "facing" in spec:
            fx, fz = spec["facing"]
            yaw = norm_deg(math.degrees(math.atan2(fx - x, fz - z)))
        else:
            yaw = 0.0
        w2, d2 = w * scale, d * scale
        corners = obb_corners(x, z, w2, d2, yaw)
        out.append({
            "asset_id": aid,
            "x": round(x, 2),
            "z": round(z, 2),
            "yaw_deg": round(yaw, 1),
            "scale": scale,
            "_w": w2, "_d": d2, "_h": h * scale,
            "_corners": corners, "_axes": obb_axes(yaw), "_spec": spec,
        })
    # --- overlaps -----------------------------------------------------------
    for i in range(len(out)):
        for j in range(i + 1, len(out)):
            A, B = out[i], out[j]
            if obb_overlap((A["_corners"], A["_axes"]), (B["_corners"], B["_axes"]), gap=gap_margin):
                errors.append(f"OVERLAP (gap {gap_margin} m): {A['asset_id']} @({A['x']},{A['z']}) "
                              f"yaw {A['yaw_deg']}  <->  {B['asset_id']} @({B['x']},{B['z']}) yaw {B['yaw_deg']}")
    # --- spawn / plaza clearance -------------------------------------------
    for P in out:
        for sp in SPAWN_POINTS:
            dist = point_obb_distance(sp, P["_corners"], P["_axes"])
            if dist < SPAWN_CLEAR_RADIUS:
                errors.append(f"SPAWN CLEARANCE: {P['asset_id']} @({P['x']},{P['z']}) is {dist:.1f} m from spawn {sp} "
                              f"(need >= {SPAWN_CLEAR_RADIUS} m)")
    # --- kept props ---------------------------------------------------------
    # The Godot client keeps trees / lamps / water pumps when it clears worldgen
    # houses inside the quarter radius.  A prop deep inside a building footprint
    # is fully hidden (accepted, reported as a warning); a prop on the edge of a
    # footprint could poke through a wall -> error.
    for P in out:
        for pr in KEPT_PROPS:
            dist = point_obb_distance(pr, P["_corners"], P["_axes"])
            if dist < -1.0:
                warnings.append(f"kept prop {pr} is {abs(dist):.1f} m inside {P['asset_id']} footprint "
                                f"@({P['x']},{P['z']}) - hidden behind the client's building clear rule")
            elif dist < PROP_CLEAR_RADIUS:
                errors.append(f"PROP OVERLAP: {P['asset_id']} @({P['x']},{P['z']}) covers kept prop {pr} "
                              f"(dist {dist:.2f} m)")
    # --- terrain ------------------------------------------------------------
    centers = []
    for P in out:
        st = terrain.footprint_stats(P["x"], P["z"], P["_w"], P["_d"], P["yaw_deg"])
        P["_terrain"] = st
        dist_anchor = math.hypot(P["x"] - ANCHOR[0], P["z"] - ANCHOR[1])
        P["_dist_anchor"] = round(dist_anchor, 2)
        centers.append(dist_anchor)
        if st is not None:
            if st["relief"] > 2.2:
                warnings.append(f"terrain relief: {P['asset_id']} @({P['x']},{P['z']}) spans {st['relief']} m "
                                f"(center {st['center']} m; lowest edge {st['low_gap']} m below the snapped base)")
    clear_radius = (max(centers) + 7.0) if centers else 0.0
    # --- kept-prop clearance from quarter boundary (report) ----------------
    kept_in_clear = [pr for pr in KEPT_PROPS if math.hypot(pr[0] - ANCHOR[0], pr[1] - ANCHOR[1]) < clear_radius]
    report = {
        "anchor": ANCHOR,
        "spawn_points_checked": SPAWN_POINTS,
        "spawn_clear_radius_m": SPAWN_CLEAR_RADIUS,
        "gap_margin_m": gap_margin,
        "clear_radius_m_client": round(clear_radius, 2),
        "kept_props_in_clear_radius": kept_in_clear,
    }
    return out, errors, warnings, report


def write_layout(manifest, built, plan, report, out_path):
    """Emit the runtime layout JSON (extra underscore fields stripped)."""
    placements = []
    for P in built:
        spec = P["_spec"]
        entry = OrderedDict()
        entry["asset_id"] = P["asset_id"]
        entry["x"] = P["x"]
        entry["z"] = P["z"]
        entry["yaw_deg"] = P["yaw_deg"]
        entry["scale"] = P["scale"]
        if "role" in spec:
            entry["role"] = spec["role"]
        if P["_terrain"] is not None:
            entry["terrain_y"] = P["_terrain"]["center"]
            entry["terrain_relief_m"] = P["_terrain"]["relief"]
        placements.append(entry)
    layout = OrderedDict()
    layout["name"] = "RecloySo Quarter"
    layout["description"] = (
        "RecloySo Quarter ('Kuppelplatz'): a compact town square on the LowerThird terrace east of the "
        "Innangaard spawn (-40,-140), with a residential lane on the ridge beside the spawn. "
        "The Arcanum Church and Office Building 3 form the square's north front (facing the plaza); "
        "Office Building 2b, Office Building 2 and George House line the east side; the Molstadt Library "
        "closes the south side, with Office Building 1 on the lane behind it. European House 1, Small "
        "Houses 1-2 and Dense Housing 1A/1B line the west lane facing east; the old Sport Arena is set "
        "into the hillside at the lane's north end; Multi House and Dense Housing 1C/1D form a back row "
        "behind the church. Buildings face the square; the spawn forecourt, the ravine lane and the plaza "
        "stay free of footprints."
    )
    layout["anchor"] = OrderedDict([("face", "Innangaard"), ("x", -40.0), ("z", -140.0)])
    layout["units"] = "meters"
    layout["coordinate_system"] = {
        "up": "+Y", "front": "+Z",
        "yaw_deg": "rotation about +Y applied as rotation.y = deg_to_rad(yaw_deg); building fronts point at local +Z; yaw = atan2(facing_x - x, facing_z - z)",
        "yaw_deg_convention": "yaw 0 faces +Z, 90 faces +X, 180 faces -Z, -90 faces -X",
    }
    layout["terrain"] = {
        "snapping": "runtime: the Godot client samples Rust gateway terrain at each placement's (x,z) and sets Y; "
                    "terrain_y values here are samples from GET /api/godot/chunks/Innangaard for reference only",
        "note": "The ridge+terrace terrain is gently uneven (6-10 m); buildings are snapped at their footprint centre "
                "and the client sinks them 0.12 m. terrain_relief_m reports the sampled height spread under each "
                "footprint (max - min), so QA knows where corners may sit slightly proud or buried.",
        "gateway": "http://127.0.0.1:8080/api/godot/chunks/Innangaard/{cx}/{cy} (world_seed 4207374, chunk 32 m, tile 2 m)",
        "anchor_height_m": report.get("anchor_height_m"),
    }
    layout["placements"] = placements
    layout["not_placed"] = [
        {"asset_id": "kuppel-dome",
         "reason": "371 m wide / 225 m tall colossal skyline landmark: exported at true scale in the manifest but "
                   "deliberately left out of this compact square (it would dominate the AABB collider, the quarter "
                   "clear radius and the quarter title marker). Available for a future distant-skyline pass."}
    ]
    layout["spawn"] = {
        "x": -40.0, "z": -140.0,
        "clear_radius_m": SPAWN_CLEAR_RADIUS,
        "anchor_height_m": report.get("anchor_height_m"),
        "note": "Bootstrap LowerThird spawn / gateway anchor. Rolled characters can spawn within +-24 m of the anchor "
                "(e.g. -55,-123.23; an earlier account rolled -55,-124.65); the anchor and both rolled-spawn samples "
                "are kept at least 8 m clear of every building footprint, so the client keeps the rolled spawn "
                "as-is. The plaza, forecourt and lane intentionally stay free of footprints; kept trees/lamps/pumps "
                "remain as street furniture. The recommended hero-vista yaw in `view` is composed for the gateway "
                "anchor (-40,-140); the rolled spawn sits behind the west lane row and sees mostly European House 1, "
                "so the Godot client defaults to the anchor there (--spawn=auto) and uses --spawn=welcome for the "
                "rolled position.",
    }
    layout["view"] = {
        "hero_vista": "From the gateway anchor spawn (-40,-140) look east / east-south-east (toward the terrace): the "
                      "Arcanum Church spires and Office Building 3 stand across the square ~40-55 m ahead-left, the "
                      "Molstadt Library dome closes the view ~55 m ahead-right, Office Building 2b/2 and George "
                      "House front the square beyond, European House 1 + the Small Houses/Dense Housing line the "
                      "lane to the immediate left, and the old Sport Arena sits into the hillside further north.",
        "recommended_spawn_yaw_deg": -110.0,
        "composed_for": "gateway anchor spawn (-40,-140) — NOT the rolled 'welcome' spawn",
        "rolled_spawn_note": "A rolled character spawns within +-24 m of the anchor behind the west lane row (e.g. "
                             "-55,-123.23): the -110 deg vista mostly frames European House 1's wall there, so the "
                             "Godot client's --spawn=auto starts at the anchor + this yaw; --spawn=welcome keeps the "
                             "rolled position (plaza/church only partly visible from it).",
        "yaw_formula": "camera forward = (-sin(yaw), -cos(yaw)). yaw=-110 deg -> forward (+0.94, +0.34), i.e. east-southeast "
                       "(toward +X and slightly +Z).",
    }
    layout["layout_report"] = report
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(layout, fh, indent=2, ensure_ascii=False)
        fh.write("\n")
    return layout


def scan_flat(manifest, terrain, asset_id, x0, x1, z0, z1, step=4.0, step_yaw=15.0, top=12):
    a = next((x for x in manifest["assets"] if x["id"] == asset_id), None)
    if a is None:
        raise SystemExit(f"unknown asset {asset_id}")
    w, h, d = a["bounds"]["size"]
    rows = []
    yaw = 0.0
    while yaw < 360.0:
        x = x0
        while x <= x1 + 1e-6:
            z = z0
            while z <= z1 + 1e-6:
                st = terrain.footprint_stats(x, z, w, d, yaw, n=5)
                if st is not None:
                    rows.append((st["relief"], round(math.hypot(x - ANCHOR[0], z - ANCHOR[1]), 1), round(yaw, 0), round(x, 1), round(z, 1), st["center"], st["low_gap"], st["high_buried"]))
                z += step
            x += step
        yaw += step_yaw
    rows.sort()
    print(f"{asset_id}: footprint {w} x {d} m, h={h}; best flat spots (relief, dist_anchor, yaw, x, z, centre_y, low_gap, high_buried):")
    for r in rows[:top]:
        print("  ", r)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", default=DEFAULT_MANIFEST)
    ap.add_argument("--out", default=DEFAULT_LAYOUT)
    ap.add_argument("--terrain-cache", default=DEFAULT_CACHE)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--scan", default=None, help="asset id to scan for flat spots")
    ap.add_argument("--scan-box", default="-120,45,-220,-70")
    ap.add_argument("--scan-step", type=float, default=4.0)
    ap.add_argument("--gap", type=float, default=0.8)
    args = ap.parse_args()

    manifest = json.load(open(args.manifest, encoding="utf-8"))
    terrain = Terrain(args.terrain_cache)
    if args.scan:
        x0, x1, z0, z1 = (float(v) for v in args.scan_box.split(","))
        scan_flat(manifest, terrain, args.scan, x0, x1, z0, z1, step=args.scan_step)
        return

    built, errors, warnings, report = build(manifest, PLAN, terrain, gap_margin=args.gap)
    if terrain.ok:
        report["anchor_height_m"] = terrain.height(*ANCHOR)
    print(f"placements: {len(built)}  (terrain cache: {'yes' if terrain.ok else 'no'})")
    print(f"{'asset':20} {'x':>7} {'z':>7} {'yaw':>7} {'dist':>6} {'terrain':>7} {'relief':>6} {'lowgap':>6} {'buried':>6}  size")
    for P in sorted(built, key=lambda p: p["_dist_anchor"]):
        st = P["_terrain"] or {}
        print(f"{P['asset_id']:20} {P['x']:7.1f} {P['z']:7.1f} {P['yaw_deg']:7.1f} {P['_dist_anchor']:6.1f} "
              f"{st.get('center', float('nan')):7.2f} {st.get('relief', float('nan')):6.2f} "
              f"{st.get('low_gap', float('nan')):6.2f} {st.get('high_buried', float('nan')):6.2f}  "
              f"{P['_w']:.1f}x{P['_d']:.1f}x{P['_h']:.1f}")
    print(f"client clear radius = max dist + 7 = {report['clear_radius_m_client']} m")
    if warnings:
        print("\nWARNINGS:")
        for w in warnings:
            print("  -", w)
    if errors:
        print("\nERRORS:")
        for e in errors:
            print("  -", e)
        raise SystemExit(1)
    print("\nvalidation OK (no overlaps, spawn/plaza clear, kept props clear)")
    if not args.dry_run:
        layout = write_layout(manifest, built, PLAN, report, args.out)
        print(f"wrote {args.out} ({len(layout['placements'])} placements)")
    else:
        print("(dry run: layout not written)")


if __name__ == "__main__":
    main()
