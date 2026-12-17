"""Tetra Walk-In Kit — headless generator (run inside Blender 5.x).

    blender --background --factory-startup --python tools/enterables/generate_assets.py -- [options]

Options (after ``--``):
    --only ID[,ID...]   build only the listed buildings / props
    --skip-props        do not build standalone prop GLBs
    --skip-render       export + validate only, no preview PNGs
    --skip-textures     reuse existing generated textures without regenerating
    --no-manifest       do not rewrite manifest.json (useful for quick looks)
    --no-walkcheck      skip numeric walkability checks
    --preview-dir PATH  override preview folder (default <repo>/.tools/enterables-preview)

The script:
  1. ensures procedural CC0 textures exist (tools/enterables/textures/*.jpg|png);
  2. builds the four walk-in buildings, exports binary GLBs into
     godot/assets/models/buildings/enterables/models/;
  3. builds standalone furniture prop GLBs into models/props/;
  4. runs numeric doorway/walkability checks;
  5. renders exterior / cutaway / interior previews into .tools/enterables-preview/;
  6. writes manifest.json + tools/enterables/verification_report.json.
"""
from __future__ import annotations

import hashlib
import json
import math
import os
import subprocess
import sys
import time
from pathlib import Path

TOOL_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOL_DIR.parents[1]
if str(TOOL_DIR) not in sys.path:
    sys.path.insert(0, str(TOOL_DIR))

from kit import buildings as kit_buildings  # noqa: E402
from kit import props as kit_props  # noqa: E402
from kit import walkcheck  # noqa: E402
from kit.materials import MATERIALS  # noqa: E402
from kit import blender_scene as bs  # noqa: E402

TEX_DIR = TOOL_DIR / "textures"
OUT_DIR = REPO_ROOT / "godot" / "assets" / "models" / "buildings" / "enterables"
MODELS_DIR = OUT_DIR / "models"
PROPS_DIR = MODELS_DIR / "props"
MANIFEST_PATH = OUT_DIR / "manifest.json"
VERIFY_PATH = TOOL_DIR / "verification_report.json"
DEFAULT_PREVIEW_DIR = REPO_ROOT / ".tools" / "enterables-preview"


# ---------------------------------------------------------------------------
# preview camera rigs (authoring coords: +Y up, +Z front of the building)
# ---------------------------------------------------------------------------
PREVIEW_VIEWS = {
    "walkin-cottage": [
        {"suffix": "exterior", "pos": (8.7, 4.55, 10.4), "target": (0.0, 2.15, 0.35), "lens": 33, "res": (1200, 780)},
        {"suffix": "cutaway", "pos": (4.6, 11.8, 8.6), "target": (-0.05, 0.85, 0.15), "lens": 38, "res": (1200, 800), "hide": ["Roof"]},
        {"suffix": "interior-living", "pos": (0.85, 1.62, 2.30), "target": (-1.35, 1.02, -1.25), "lens": 17, "res": (1200, 780), "interior": True},
        {"suffix": "interior-alcove", "pos": (1.30, 1.60, -0.88), "target": (-1.85, 0.95, -2.30), "lens": 17, "res": (1200, 780), "interior": True},
    ],
    "walkin-tenement": [
        {"suffix": "exterior", "pos": (10.7, 4.7, 11.9), "target": (0.0, 2.15, 0.2), "lens": 33, "res": (1200, 780)},
        {"suffix": "cutaway", "pos": (4.3, 14.4, 8.5), "target": (0.0, 0.65, -0.25), "lens": 40, "res": (1200, 800), "hide": ["Roof"]},
        {"suffix": "interior-living", "pos": (1.85, 1.62, 2.50), "target": (-1.95, 1.02, -0.35), "lens": 16, "res": (1200, 780), "interior": True},
        {"suffix": "interior-bedroom", "pos": (1.50, 1.62, -1.00), "target": (-1.95, 0.86, -2.20), "lens": 16, "res": (1200, 780), "interior": True},
    ],
    "walkin-workshop": [
        {"suffix": "exterior", "pos": (10.2, 4.65, 11.4), "target": (0.0, 2.1, 0.15), "lens": 33, "res": (1200, 780)},
        {"suffix": "cutaway", "pos": (-5.4, 12.0, 9.3), "target": (-0.1, 0.85, -0.1), "lens": 38, "res": (1200, 800), "hide": ["Roof"]},
        {"suffix": "interior-main", "pos": (-2.05, 1.62, 1.70), "target": (2.45, 1.00, -0.55), "lens": 16, "res": (1200, 780), "interior": True},
        {"suffix": "interior-nook", "pos": (-0.30, 1.55, -1.60), "target": (-2.85, 0.92, -2.35), "lens": 16, "res": (1200, 780), "interior": True},
    ],
    "walkin-tavern": [
        {"suffix": "exterior", "pos": (10.8, 4.85, 12.6), "target": (0.15, 2.25, 0.35), "lens": 32, "res": (1200, 780)},
        {"suffix": "cutaway", "pos": (5.6, 13.2, 10.0), "target": (0.0, 0.85, -0.1), "lens": 38, "res": (1200, 820), "hide": ["Roof"]},
        {"suffix": "interior-hall", "pos": (2.55, 1.64, 2.72), "target": (-1.35, 1.08, -1.10), "lens": 15, "res": (1200, 780), "interior": True},
        {"suffix": "interior-bar", "pos": (-0.95, 1.62, 1.05), "target": (-2.75, 1.15, -1.25), "lens": 16, "res": (1200, 780), "interior": True},
        {"suffix": "interior-hearth", "pos": (-1.05, 1.60, -1.55), "target": (2.05, 1.10, -2.55), "lens": 16, "res": (1200, 780), "interior": True},
    ],
}

# warm local fill lights for the interior / cutaway previews only (never exported)
PREVIEW_LIGHTS = {
    "walkin-cottage": [
        ("area", (0.15, 2.78, 1.25), 150.0, 2.6),
        ("area", (0.0, 2.78, -1.55), 85.0, 1.9),
        ("point", (-2.35, 1.55, 0.25), 26.0, 0.2),
        ("point", (0.15, 2.05, 1.55), 20.0, 0.15),
    ],
    "walkin-tenement": [
        ("area", (0.2, 2.80, 1.35), 170.0, 2.8),
        ("area", (1.8, 2.80, -1.75), 150.0, 2.8),
        ("area", (-2.3, 2.80, -1.75), 110.0, 2.2),
        ("point", (-2.35, 1.55, 0.35), 26.0, 0.2),
    ],
    "walkin-workshop": [
        ("area", (-0.2, 2.80, 0.85), 175.0, 2.9),
        ("area", (1.55, 2.80, -1.55), 140.0, 2.4),
        ("area", (-2.35, 2.80, -2.10), 95.0, 1.8),
        ("point", (-2.55, 1.55, 2.15), 24.0, 0.2),
    ],
    "walkin-tavern": [
        ("area", (0.55, 2.80, 0.25), 200.0, 3.2),
        ("area", (2.05, 2.80, -1.55), 150.0, 2.6),
        ("area", (-2.45, 2.80, -0.45), 120.0, 2.2),
        ("area", (0.3, 2.80, 2.35), 100.0, 2.0),
        ("point", (1.90, 0.75, -2.35), 32.0, 0.35),
        ("point", (-2.55, 1.95, 0.20), 22.0, 0.15),
    ],
}

BUILDING_ORDER = ["walkin-cottage", "walkin-tenement", "walkin-workshop", "walkin-tavern"]


# ---------------------------------------------------------------------------
# helpers
# ---------------------------------------------------------------------------
def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def ensure_textures(force=False):
    existing = list(TEX_DIR.glob("*.jpg")) + list(TEX_DIR.glob("*.png"))
    if force or len(existing) < 25:
        print("[textures] generating procedural CC0 textures ...")
        cands = [os.environ.get("TETRA_PYTHON"), r"C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe", "python", "python3"]
        ok = False
        for cand in cands:
            if not cand:
                continue
            try:
                r = subprocess.run([cand, str(TOOL_DIR / "kit" / "texgen.py")], capture_output=True, text=True, timeout=600)
            except Exception as exc:
                print("  texgen candidate failed:", cand, exc)
                continue
            if r.returncode == 0:
                ok = True
                print("  textures generated with", cand)
                break
            print("  texgen candidate returned", r.returncode, (r.stderr or "")[-300:])
        if not ok:
            raise RuntimeError("could not generate textures; run `python tools/enterables/kit/texgen.py` with Pillow+numpy first")
    else:
        print("[textures] reusing", len(existing), "generated textures in", TEX_DIR)


def preview_rig(scene, B, info, view, preview_dir, tex_dir, mat_cache, smat, ground, sun,
                hide_objs=()):
    """Add preview-only lights/camera for one view and render to preview_dir/<id>-<suffix>.png."""
    for o in list(scene.collection.objects):
        if o.name.startswith("PreviewCam") or o.name.startswith("PreviewFill") or o.name.startswith("PreviewPoint"):
            bpy_remove(o)
    for name, obj in hide_objs:
        obj.hide_render = name in view.get("hide", [])
    interior = view.get("interior", False) or bool(view.get("hide"))
    area_i = 0
    for spec in PREVIEW_LIGHTS.get(info["id"], []):
        kind, pos, energy, extra = spec
        if kind == "area":
            bs.add_area_light(scene, "PreviewFill_%d" % len(scene.collection.objects), pos, energy=energy, size=extra,
                              target=(pos[0], 0.2, pos[2]), shadow=(area_i < 2))
            area_i += 1
        else:
            bs.add_point_light(scene, "PreviewPoint_%d" % len(scene.collection.objects), pos, energy=energy, radius=extra)
    cam = bs.add_camera(scene, "PreviewCam", view["pos"], view["target"], lens=view.get("lens", 32))
    out = str(Path(preview_dir) / ("%s-%s.png" % (info["id"], view["suffix"])))
    bs.render_still(scene, out, res=view.get("res", (1200, 780)))
    return out


def bpy_remove(obj):
    import bpy
    bpy.data.objects.remove(obj, do_unlink=True)


def configure_preview(scene, B, info, tex_dir, mat_cache):
    """Create preview-only world/ground/sun/path.  Returns (smat, ground, sun, preview_objs)."""
    bs.setup_preview_world(scene)
    ground, smat = bs.setup_preview_materials(tex_dir, mat_cache, scene)
    sun = bs.add_sun(scene, direction=(0.62, 0.78, -0.62), energy=3.8)
    ent = info["entrance"]
    xc = (ent["opening_from"] + ent["opening_to"]) / 2
    path = bs.add_path_strip(scene, smat, xc, B.D / 2 + 1.0, B.D / 2 + 4.6, width=1.9)
    bs.configure_eevee(scene, samples=40)
    return smat, ground, sun, [ground, sun, path]


# ---------------------------------------------------------------------------
# build one building
# ---------------------------------------------------------------------------
def build_building(bid, args, preview_dir):
    B, info = kit_buildings.BUILDERS[bid]()
    bs.reset_scene()
    import bpy
    scene = bpy.context.scene
    mat_cache = {}
    t0 = time.time()
    root, objs = bs.assemble_building(B, str(TEX_DIR), mat_cache)
    out_path = MODELS_DIR / ("%s.glb" % bid)
    bs.export_glb(root, objs, str(out_path))
    export_s = time.time() - t0
    size = out_path.stat().st_size
    print("[%s] exported %s (%.2f MB, %.1fs)" % (bid, out_path.name, size / 1048576.0, export_s))

    # ---- numeric checks (pure geometry, pre-export objects) --------------
    geos = [B.g["Structure"], B.g["Furniture"], B.g["Decor"]]
    doors_geo = [d["geo"] for d in B.doors]
    clearance = None
    if not args.get("no_walkcheck"):
        start = ((info["entrance"]["opening_from"] + info["entrance"]["opening_to"]) / 2.0, B.D / 2 + 1.15)
        clearance = walkcheck.walk_check(B, geos, waypoints=B.waypoints, start=start)
        dm = []
        for d in B.doors:
            rec = d["rec"]
            op = rec["clear_opening_m"]
            if rec["node"] == "Door_Front":
                zc = B.D / 2 - B.T / 2
                w = walkcheck.measure_clear_width(geos, B.F + 1.0, zc, op["from"] - 0.4, op["to"] + 0.4)
                h = walkcheck.measure_clear_height(geos, (op["from"] + op["to"]) / 2, zc, B.F, B.F + 3.0)
            else:
                zc = -0.55
                w = walkcheck.measure_clear_width(geos, B.F + 1.0, zc, op["from"] - 0.4, op["to"] + 0.4)
                h = walkcheck.measure_clear_height(geos, (op["from"] + op["to"]) / 2, zc, B.F, B.F + 3.0)
            dm.append({"node": rec["node"], "measured_clear_width_m": w, "measured_clear_height_m": h,
                       "required_width_m": 1.10, "required_height_m": 2.20,
                       "passes_spec": bool(w is not None and h is not None and w >= 1.10 and h >= 2.20)})
        clearance["door_measurements"] = dm
        print("  walkcheck: reachable %.1f/%.1f m2, waypoints %s, doors %s" % (
            clearance["reachable_interior_area_m2"], clearance["interior_clear_rect_area_m2"],
            "ALL OK" if clearance["all_waypoints_reachable"] else "UNREACHABLE " + str(clearance["unreachable_waypoints"]),
            [(m["node"], m["measured_clear_width_m"], m["measured_clear_height_m"]) for m in dm]))

    # ---- previews ---------------------------------------------------------
    rendered = []
    if not args.get("skip_render"):
        smat, ground, sun, preview_objs = configure_preview(scene, B, info, str(TEX_DIR), mat_cache)
        hide_objs = [(n, objs[n]) for n in ("Roof",) if n in objs]
        for view in PREVIEW_VIEWS[bid]:
            out = preview_rig(scene, B, info, view, preview_dir, str(TEX_DIR), mat_cache, smat, ground, sun, hide_objs=hide_objs)
            rendered.append(out)
        for name, obj in hide_objs:
            obj.hide_render = False

    tris_by_node = {k: g.tri_count() for k, g in B.g.items() if g.faces}
    for d in B.doors:
        tris_by_node[d["rec"]["node"]] = d["geo"].tri_count()
    tris_total = sum(tris_by_node.values())
    mats = set()
    for g in list(B.g.values()) + doors_geo:
        mats.update(g.materials())
    textures = sorted({MATERIALS[m]["tex"] for m in mats if MATERIALS.get(m, {}).get("tex")})
    all_geos = list(B.g.values()) + doors_geo
    mn = [min(g.bounds()["min"][i] for g in all_geos if g.verts) for i in range(3)]
    mx = [max(g.bounds()["max"][i] for g in all_geos if g.verts) for i in range(3)]
    windows = []
    for side, ops in B.openings_by_side.items():
        for op in ops:
            if op["kind"] == "window":
                windows.append({"side": side, "from": round(op["a"], 2), "to": round(op["b"], 2),
                                "width_m": round(op["b"] - op["a"], 2), "sill_y": round(op["bottom"], 2),
                                "top_y": round(op["top"], 2), "height_m": round(op["top"] - op["bottom"], 2),
                                "glass": "transparent Glass_Window pane, timber frame + cross muntins"})
    entry = dict(info["entrance"])
    entry["door_node"] = "Door_Front"
    entry["hilite"] = "interior floor top is y=%.2f m; a gentle stone ramp meets it at the front wall so a walking capsule can climb from y=0" % B.F
    rec = {
        "id": bid,
        "name": info["name"],
        "file": "models/%s.glb" % bid,
        "category": "enterable_building",
        "type": "building",
        "tagline": info["tagline"],
        "description": info["description"],
        "footprint": {"width": B.W, "depth": B.D, "center": [0.0, 0.0],
                      "note": "outer wall faces; roof overhangs, porch, entry ramp and chimney/flue extend beyond"},
        "walls_clear_width": round(2 * B.in_x, 2),
        "walls_clear_depth": round(2 * B.in_z, 2),
        "height": B.R,
        "eave_height": B.H,
        "ridge_height": B.R,
        "overall_height": round(mx[1], 2),
        "overall_height_note": "includes chimney / stovepipe; walls meet the eaves at %.2f m and the ridge at %.2f m" % (B.H, B.R),
        "floor_y": B.F,
        "ceiling_y": B.C,
        "clear_height_m": round(B.C - B.F, 2),
        "clear_height_under_beams_m": round(B.C - 0.17 - B.F, 2),
        "bounds": {"min": [round(v, 2) for v in mn], "max": [round(v, 2) for v in mx],
                   "size": [round(mx[i] - mn[i], 2) for i in range(3)],
                   "includes": "roof overhangs, porch, entry ramp, chimney/flue (use footprint for wall bounds)"},
        "pivot": {"position": [0.0, 0.0, 0.0],
                  "description": "bottom-center at outer ground level (y=0); wall footprint centred on X/Z=0; front door faces +Z"},
        "front": "+Z",
        "rooms": info.get("rooms") or [dict(r) for r in B.rooms],
        "contents": info.get("contents") or list(B.contents),
        "doors": [d["rec"] for d in B.doors],
        "nodes": {
            "root": "Empty node (building name without spaces + '_Root') at origin, children listed below",
            "static_mesh_nodes": [n for n in ("Structure", "Roof", "Furniture", "Decor") if n in tris_by_node],
            "door_nodes": [d["rec"]["node"] for d in B.doors],
            "node_notes": ("Structure = walls/floor/frames/trim; Roof = roof, gable infill, ceiling, beams, chimney/flue "
                           "(hide Roof for a dollhouse/cutaway view); Furniture = furniture + contents; Decor = signs, curtains, "
                           "wall art, lanterns, window boxes, rugs; Door_* = hinged leaves with origin at hinge edge on the floor."),
            "triangles_by_node": tris_by_node,
            "max_hierarchy_depth": 2,
        },
        "triangles": tris_total,
        "materials": sorted(mats),
        "material_count": len(mats),
        "textures": textures,
        "texture_count": len(textures),
        "windows": windows,
        "window_count": len(windows),
        "entrance": entry,
        "clearance": clearance,
        "collision_hint": ("Generate static trimesh/concave collision from Structure + Roof + Furniture + Decor only; keep Door_* leaves "
                           "out of static collision and swing them around their node origin (hinge). Interior floor top is y=%.2f." % B.F),
        "source": "Generated procedurally for Tetra by tools/enterables/generate_assets.py (original geometry; no third-party models).",
        "license": "CC0 1.0 Universal (generated pack dedication); Tetra world/room theme and poster/sign copy are project content (CC BY-NC 4.0 in repo context).",
        "tags": info.get("tags", []),
        "human_rework": info.get("human_rework", []),
        "glb_bytes": size,
        "glb_sha256": sha256_file(out_path),
        "previews": [str(Path(p).relative_to(REPO_ROOT)).replace("\\", "/") for p in rendered],
        "verified": {"exported_in_blender": True, "walkcheck": clearance is not None,
                     "reimported": False, "godot_checked": False},
    }
    return rec, rendered, objs


# ---------------------------------------------------------------------------
# props
# ---------------------------------------------------------------------------
def build_prop(pid, spec, args):
    from kit.mesh import Geo
    geo = spec["build"]()
    # remove preview-disallowed? (props use only exported materials)
    bs.reset_scene()
    import bpy
    mat_cache = {}
    tex_dir = str(TEX_DIR)
    obj = bs.create_mesh_object(geo, spec["node_name"], tex_dir, mat_cache)
    out_path = PROPS_DIR / ("%s.glb" % pid)
    bs.export_glb(obj, {}, str(out_path)) if False else _export_single(obj, out_path)
    size = out_path.stat().st_size
    b = geo.bounds()
    mn, mx = b["min"], b["max"]
    size_v = [round(mx[i] - mn[i], 3) for i in range(3)]
    mats = sorted(set(geo.mats))
    textures = sorted({MATERIALS[m]["tex"] for m in mats if MATERIALS.get(m, {}).get("tex")})
    rec = {
        "id": pid,
        "name": spec["name"],
        "file": "models/props/%s.glb" % pid,
        "category": "interior_prop",
        "type": "prop",
        "subtype": spec.get("subtype", "furniture"),
        "description": spec["description"],
        "size": {"width": size_v[0], "height": size_v[1], "depth": size_v[2]},
        "bounds": {"min": [round(v, 3) for v in mn], "max": [round(v, 3) for v in mx]},
        "triangles": geo.tri_count(),
        "pivot": spec.get("pivot", "bottom-center at y=0; front faces +Z"),
        "front": "+Z",
        "wall_mounted": bool(spec.get("wall_mounted", False)),
        "placement": spec.get("placement", "floor"),
        "materials": mats,
        "material_count": len(mats),
        "textures": textures,
        "texture_count": len(textures),
        "tags": spec.get("tags", []),
        "human_rework": spec.get("human_rework", ["Generated placeholder prop; author a bespoke hero version before final art lock."]),
        "source": "Generated procedurally for Tetra by tools/enterables/kit/props.py + generate_assets.py (original geometry).",
        "license": "CC0 1.0 Universal (generated pack dedication).",
        "glb_bytes": size,
        "glb_sha256": sha256_file(out_path),
        "verified": {"exported_in_blender": True, "reimported": False, "godot_checked": False},
    }
    print("[prop] %-20s %5d tris  %6.0f KB  size=%s" % (pid, geo.tri_count(), size / 1024.0, size_v))
    return rec


def _export_single(obj, out_path):
    import bpy
    os.makedirs(str(out_path.parent), exist_ok=True)
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.export_scene.gltf(
        filepath=str(out_path), export_format="GLB", use_selection=True, export_apply=True,
        export_yup=True, export_texcoords=True, export_normals=True, export_materials="EXPORT",
        export_image_format="AUTO", export_animations=False, export_skins=False, export_morph=False,
        export_cameras=False, export_lights=False, export_extras=True,
        export_copyright="Tetra Walk-In Kit — generated CC0 1.0 (tools/enterables)",
    )
    return out_path


# ---------------------------------------------------------------------------
# main
# ---------------------------------------------------------------------------
def parse_args():
    argv = sys.argv
    argv = argv[argv.index("--") + 1:] if "--" in argv else []
    args = {"only": None, "skip_props": False, "skip_render": False, "skip_textures": False,
            "no_manifest": False, "no_walkcheck": False, "preview_dir": str(DEFAULT_PREVIEW_DIR)}
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--only":
            args["only"] = argv[i + 1].split(",")
            i += 2
        elif a == "--skip-props":
            args["skip_props"] = True
            i += 1
        elif a == "--skip-render":
            args["skip_render"] = True
            i += 1
        elif a == "--skip-textures":
            args["skip_textures"] = True
            i += 1
        elif a == "--no-manifest":
            args["no_manifest"] = True
            i += 1
        elif a == "--no-walkcheck":
            args["no_walkcheck"] = True
            i += 1
        elif a == "--preview-dir":
            args["preview_dir"] = argv[i + 1]
            i += 2
        else:
            i += 1
    return args


def main():
    args = parse_args()
    t_start = time.time()
    preview_dir = Path(args["preview_dir"])
    preview_dir.mkdir(parents=True, exist_ok=True)
    MODELS_DIR.mkdir(parents=True, exist_ok=True)
    PROPS_DIR.mkdir(parents=True, exist_ok=True)
    ensure_textures(force=not args["skip_textures"])

    only = args["only"]
    buildings_out = []
    all_rendered = []
    for bid in BUILDING_ORDER:
        if only is not None and bid not in only:
            continue
        rec, rendered, objs = build_building(bid, args, preview_dir)
        buildings_out.append(rec)
        all_rendered.extend(rendered)

    props_out = []
    if not args["skip_props"]:
        for pid, spec in kit_props.PROPS.items():
            if only is not None and pid not in only and not any(o in BUILDING_ORDER for o in only):
                continue
            props_out.append(build_prop(pid, spec, args))

    # ---- manifest (merge with previous when --only / partial runs) --------
    if not args["no_manifest"]:
        prev_assets = {}
        if MANIFEST_PATH.exists():
            try:
                prev = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
                prev_assets = {a["id"]: a for a in prev.get("assets", [])}
            except Exception:
                prev_assets = {}
        for rec in buildings_out + props_out:
            prev_assets[rec["id"]] = rec
        order = [b for b in BUILDING_ORDER if b in prev_assets] + [p for p in kit_props.PROPS if p in prev_assets]
        # fix building file paths that may have been written relative already; keep order deterministic
        for extra in sorted(set(prev_assets) - set(order)):
            order.append(extra)
        assets = [prev_assets[k] for k in order]
        manifest = build_manifest(assets, args, preview_dir)
        MANIFEST_PATH.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        print("manifest:", MANIFEST_PATH, "assets:", len(assets))

    # ---- verification report ---------------------------------------------
    report = {
        "generated_by": "tools/enterables/generate_assets.py",
        "generator": "Blender 5.3.1 / bpy headless",
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "preview_dir": str(preview_dir),
        "buildings": [{
            "id": r["id"], "file": r["file"], "triangles": r["triangles"],
            "glb_bytes": r["glb_bytes"], "glb_sha256": r["glb_sha256"],
            "clearance": r["clearance"], "previews": r["previews"],
            "doors": [d["node"] for d in r["doors"]],
        } for r in buildings_out],
        "props": [{"id": r["id"], "file": r["file"], "triangles": r["triangles"], "glb_bytes": r["glb_bytes"]} for r in props_out],
        "total_triangles_built_this_run": sum(r["triangles"] for r in buildings_out + props_out),
    }
    if not args["no_manifest"] and MANIFEST_PATH.exists():
        try:
            m = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
            report["manifest_asset_count"] = m.get("asset_count")
            report["manifest_triangle_total"] = m.get("triangle_total")
        except Exception:
            pass
    if args["only"] is None:
        VERIFY_PATH.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("done in %.1fs" % (time.time() - t_start))


def build_manifest(assets, args, preview_dir):
    buildings = [a for a in assets if a.get("category") == "enterable_building"]
    props = [a for a in assets if a.get("category") == "interior_prop"]
    # re-normalise relative file paths (absolute paths are never stored)
    for a in assets:
        if a.get("file", "").startswith("models/"):
            continue
    tri_total = sum(a.get("triangles", 0) for a in assets)
    tex_set = set()
    for a in assets:
        tex_set.update(a.get("textures", []))
    return {
        "schema_version": "1.0",
        "pack": "Tetra Walk-In Kit",
        "pack_id": "tetra-walkin-kit",
        "version": "1.0.0",
        "contributor": "Tetra Walk-In Kit — generated placeholder asset pack (no external contributor art)",
        "source": "Generated procedurally for Tetra by tools/enterables/generate_assets.py (Blender 5.3.1 / bpy). Geometry authored in tools/enterables/kit/buildings.py + furniture.py; textures generated by tools/enterables/kit/texgen.py. No third-party models or textures.",
        "generator": {
            "blender": "5.3.1 (portable, headless)",
            "exporter": "io_scene_gltf2 binary glTF 2.0 (.glb)",
            "script": "tools/enterables/generate_assets.py",
            "texture_generator": "tools/enterables/kit/texgen.py",
            "godot_target": "4.8 (Forward+ / Compatibility)",
            "reproduce": [
                "python tools/enterables/kit/texgen.py",
                "blender --background --factory-startup --python tools/enterables/generate_assets.py",
            ],
        },
        "license": "CC0 1.0 Universal (public domain dedication) for this generated pack (geometry, generated textures, manifest). See docs/FREE-ASSETS.md.",
        "license_note": "The pack is dedicated CC0. In-world names, signage text and poster copy ('Tetra', 'Mörker', 'Vegab Rail', 'Harbor Row', 'Innanngaard', 'The Copper Kettle') are Tetra project content; used inside Tetra those surrounding project assets remain CC BY-NC 4.0. No external art, fonts-as-art or downloaded textures are included; type was rasterised from locally installed Georgia / Segoe UI.",
        "contributor_credit": "Generated CC0 pack assembled for Tetra by the enterable-assets workstream, 2026-12-17. Replace in place with handmade art while keeping asset ids and door node names.",
        "units": "meters",
        "coordinate_system": {
            "up": "+Y", "front": "+Z", "right": "+X",
            "gltf_standard": True,
            "blender_mapping": "blender = (x, -z, y); the front door faces Blender -Y",
            "pivot": "bottom-center: X/Z footprint centred on origin, outer ground at y=0",
            "yaw_deg": "rotation around +Y applied as rotation.y = deg_to_rad(yaw_deg); front faces local +Z",
        },
        "door_convention": {
            "node_prefix": "Door_",
            "hinge_axis": "+Y",
            "hinge_origin": "each Door_* mesh node's object origin is the hinge edge at interior-floor height on the wall mid-plane; the leaf extends across the opening from that origin",
            "exported_pose": "in the GLB each Door_* node is slightly ajar: translation = hinge_position, rotation.y = deg_to_rad(rest_yaw_deg) where rest_yaw_deg = hinge_yaw_deg + rest_angle_deg",
            "closed_pose": "rotation.y = deg_to_rad(hinge_yaw_deg)",
            "open_pose": "rotation.y = deg_to_rad(hinge_yaw_deg + open_angle_deg)",
            "animation": "lerp rotation.y between closed_pose and open_pose; translation stays at hinge_position; all other nodes are static",
            "hinge_yaw_deg": "rotation.y of the leaf when fully closed, relative to the building root (0 = leaf extends along local +X from the hinge; 180 = leaf extends along local -X)",
            "open_angle_deg": "signed delta added to hinge_yaw_deg when fully open (positive = counter-clockwise around +Y seen from above, i.e. +X swings toward -Z)",
            "swing_direction": "human-readable: where the free edge ends up when fully open",
            "clear_opening_m": "structural opening between static frames; door-frame trim sits outside this span so the clear opening is not reduced",
            "static_collision": "all non-Door_* mesh nodes; exclude Door_* leaves from static collision (or use a thin dynamic shape on the leaf)",
        },
        "clearance_convention": {
            "player_capsule": "0.7 m diameter x 1.8 m tall (docs/ASSET-SPEC.md); walkcheck uses 0.35 m radius",
            "requirements": "doorways >= 1.1 m clear width and >= 2.2 m clear height; interior floor at y=0.10 with a stone entry ramp from y=0",
            "node_roles": "Structure=walls/floor/frames/trim; Roof=roof+gables+ceiling+beams+chimney/flue; Furniture=furniture+contents; Decor=signs/curtains/art/lanterns/window boxes/rugs; Door_*=hinged leaves",
            "render_note": "hide Roof for cutaway previews; lanterns/pendants are above head height; rugs/hearth pads are low and walkable",
        },
        "asset_count": len(assets),
        "building_count": len(buildings),
        "prop_count": len(props),
        "triangle_total": tri_total,
        "texture_files_generated": sorted(tex_set),
        "texture_file_count": len(tex_set),
        "texture_policy": {
            "origin": "100% generated CC0 textures by tools/enterables/kit/texgen.py (Pillow) — no downloaded or third-party art.",
            "embedded": "every GLB embeds the materials/textures it uses (binary glTF images); unused materials are not exported",
            "files": "generated source images live in tools/enterables/textures/ (reproducible); embedded copies live inside each GLB",
            "sizes": "512x512 tiling JPEGs for plaster/brick/stone/wood/roof/metal/fabric/tile; 512x176 PNG signs; 384x512 PNG lore posters; 384x288 painted wall art; 512x384 woven rugs",
        },
        "human_rework_queue": "See docs/FREE-ASSETS.md (prominent 'Human rerender/rework queue' callout) and each asset's human_rework array.",
        "replacement_policy": "Replace generated art in place while keeping manifest ids, file paths, door node names, hinge origins and footprint/pivot conventions so existing Godot integration keeps working.",
        "assets": assets,
    }


if __name__ == "__main__":
    main()
