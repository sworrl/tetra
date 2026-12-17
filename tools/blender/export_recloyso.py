"""RecloySo submission pack -> curated runtime GLBs + manifest.

Run from the repository root (Blender 5.3.1, background):

  .tools/blender/blender-5.3.1-windows-x64/blender.exe --background --factory-startup \
      --python tools/blender/export_recloyso.py -- \
      --blend-dir assets/source/submissions/recloyso \
      --out-dir godot/assets/models/buildings/recloyso

What it does
------------
For every asset definition in ASSETS:
  * opens the original .blend, switches to the source scene and unhides the
    artist's collections (several building collections are eye-hidden in the
    submitted file);
  * selects the documented source objects (root object/groups, a collection
    assembly, or the whole scene for the arena);
  * drops cameras, lights, empties, curves, render-hidden control helpers
    (`CTRL_*`, `hidden_material`) and non-geometry;
  * evaluates modifiers (Array/Mirror/Solidify/Boolean/GeometryNodes/...),
    bakes world transforms, merges everything into ONE mesh with one material
    slot per surviving source material;
  * replaces the missing-texture materials with the documented palette
    fallback (tools/blender/recloyso_palette.py) - see docs/SUBMISSIONS.md;
  * recentres the footprint on the origin, puts the bottom on Z=0
    (-> Y=0 in glTF), then writes a binary glTF (.glb) with +Y up and the
    building's front facing +Z;
  * parses the written GLB back to record exact triangle/vertex counts and
    bounds for manifest.json.

All shapes, pivots and dimensions are the artist's; only the material colour
values are fallbacks because the external textures were not part of the
submission.

Use --only id1,id2 for a partial rebuild (manifest is written for the built
subset); omit it for the canonical full pack.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import struct
import sys
import time

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import recloyso_palette as palette  # noqa: E402

REPO_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
DEFAULT_BLEND_DIR = os.path.join(REPO_ROOT, "assets", "source", "submissions", "recloyso")
DEFAULT_OUT_DIR = os.path.join(REPO_ROOT, "godot", "assets", "models", "buildings", "recloyso")

# ---------------------------------------------------------------------------
# Asset catalogue.  Order is the manifest order (roughly civic -> homes ->
# landmarks). `file` is relative to the output/manifest directory.
# `select`:
#   {"kind": "roots", "names": [...]}         root object(s) + all descendants
#   {"kind": "collection", "name": "..."}     whole collection assembly
#   {"kind": "all"}                           every mesh in the scene (arena)
# ---------------------------------------------------------------------------
ASSETS = [
    {
        "id": "arcanum-church",
        "name": "Arcanum Church",
        "category": "landmark",
        "file": "arcanum-church.glb",
        "source_blend": "Arcanum Church.blend",
        "source_scene": "Scene",
        "select": {"kind": "roots", "names": ["Main church building obj"]},
        "tags": ["church", "civic", "gothic", "hero", "walk-up"],
        "description": (
            "The Arcanum Church: twin spired bell towers, central gable with clock tower/cross, "
            "stained-glass rose window, side dining hall and doorway arches. 22.9 x 26.2 m footprint, "
            "22.3 m tall; the hero landmark of the quarter, set on the square's north side."
        ),
    },
    {
        "id": "molstadt-library",
        "name": "Molstadt Library",
        "category": "civic",
        "file": "molstadt-library.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Library obj"]},
        "tags": ["library", "civic", "hero", "dome"],
        "description": (
            "Grand red-brick public library with central dome, corner spires, colonnaded entrance and "
            "tall arched window bays. 39.0 x 61.0 m footprint, 37.6 m to spire tips - the largest "
            "human-scale building in the pack."
        ),
    },
    {
        "id": "office-building-3",
        "name": "Office Building 3",
        "category": "civic",
        "file": "office-building-3.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Office Building 3 obj"]},
        "tags": ["office", "tower", "civic", "hero"],
        "description": (
            "Broad red-brick office block with corner turrets, central clock tower, steep roofs and "
            "curved-top window bays. 38.4 x 20.7 m footprint, 37.6 m tall."
        ),
    },
    {
        "id": "office-building-1",
        "name": "Office Building 1",
        "category": "civic",
        "file": "office-building-1.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Office Building obj"]},
        "tags": ["office", "dome", "civic"],
        "description": (
            "Public office hall with a white central dome, stepped entrance and pilastered red-brick "
            "facade. 14.6 x 24.1 m footprint, 30.0 m tall."
        ),
    },
    {
        "id": "office-building-2b",
        "name": "Office Building 2b",
        "category": "civic",
        "file": "office-building-2b.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Office Building 2b obj"]},
        "tags": ["office", "mid-rise", "civic"],
        "description": (
            "Narrow six-storey red-brick office with repeated curved-top window bays and a pair of "
            "ground-floor doors. 11.6 x 24.1 m footprint, 22.5 m tall."
        ),
    },
    {
        "id": "office-building-2",
        "name": "Office Building 2",
        "category": "civic",
        "file": "office-building-2.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Office Building 2 obj"]},
        "tags": ["office", "mid-rise", "civic"],
        "description": (
            "Compact three-storey office with curved-top window bays and a recessed entrance. "
            "11.6 x 24.1 m footprint, 15.2 m tall."
        ),
    },
    {
        "id": "european-house-1",
        "name": "European House 1",
        "category": "residential",
        "file": "european-house-1.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["European House 1 obj"]},
        "tags": ["house", "townhouse", "staircase"],
        "description": (
            "Tall narrow European townhouse with three storeys, steep roof, side staircase and an "
            "octagonal corner turret. 11.3 x 13.4 m footprint, 10.6 m tall."
        ),
    },
    {
        "id": "multi-house",
        "name": "Multi House (row of three)",
        "category": "residential",
        "file": "multi-house.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["MultiHouse LOW POLY obj"]},
        "tags": ["house", "rowhouse", "low-poly", "terrace"],
        "description": (
            "Long low-poly terrace of three joined two-storey homes with dormers and party walls. "
            "18.9 x 9.1 m footprint, 11.0 m tall."
        ),
    },
    {
        "id": "small-house-1",
        "name": "Small House 1",
        "category": "residential",
        "file": "small-house-1.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Small House 1 obj"]},
        "tags": ["house", "cottage", "low-poly"],
        "description": (
            "Single-storey pitched-roof cottage with front steps, porch and small-paned windows. "
            "11.6 x 10.4 m footprint, 7.6 m tall."
        ),
    },
    {
        "id": "small-house-2",
        "name": "Small House 2",
        "category": "residential",
        "file": "small-house-2.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Small House 2 obj"]},
        "tags": ["house", "cottage", "low-poly"],
        "description": (
            "Compact gabled cottage with side steps, chimney-like dormer and shuttered windows. "
            "8.1 x 6.4 m footprint, 6.6 m tall."
        ),
    },
    {
        "id": "dense-housing-a",
        "name": "Dense Housing 1A (narrow gable)",
        "category": "residential",
        "file": "dense-housing-a.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Dense Housing 1 obj"]},
        "tags": ["house", "rowhouse", "dense", "low-poly"],
        "description": (
            "Narrow three-storey gabled row house with shop-style ground floor and panelled windows. "
            "Used by the artist as the base 'Dense Housing 1' module. 4.3 x 9.6 m footprint, 11.6 m tall."
        ),
    },
    {
        "id": "dense-housing-b",
        "name": "Dense Housing 1B (tall gable)",
        "category": "residential",
        "file": "dense-housing-b.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Dense Housing 1 obj.001"]},
        "tags": ["house", "rowhouse", "dense", "low-poly"],
        "description": (
            "Taller four-storey dense row house variant (the artist's 'Dense Housing 2' collection). "
            "4.3 x 9.6 m footprint, 15.3 m tall."
        ),
    },
    {
        "id": "dense-housing-c",
        "name": "Dense Housing 1C (mid gable)",
        "category": "residential",
        "file": "dense-housing-c.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Dense Housing 1 obj.002"]},
        "tags": ["house", "rowhouse", "dense", "low-poly"],
        "description": (
            "Mid-height dense row house variant (the artist's 'Dense Housing 3' collection). "
            "4.3 x 9.6 m footprint, 13.2 m tall."
        ),
    },
    {
        "id": "dense-housing-d",
        "name": "Dense Housing 1D (wide gable)",
        "category": "residential",
        "file": "dense-housing-d.glb",
        "source_blend": "House models1.blend",
        "source_scene": "House Models Collections",
        "select": {"kind": "roots", "names": ["Dense Housing 1 obj.003"]},
        "tags": ["house", "rowhouse", "dense", "low-poly"],
        "description": (
            "Wide dense row house variant (the artist's 'Dense Housing 4' collection). "
            "6.1 x 9.6 m footprint, 11.6 m tall."
        ),
    },
    {
        "id": "george-house",
        "name": "George House",
        "category": "residential",
        "file": "george-house.glb",
        "source_blend": "Foreground scene.blend",
        "source_scene": "Scene",
        "select": {"kind": "roots", "names": ["House Exterior obj"]},
        "tags": ["house", "walk-in", "interior", "hero", "detailed"],
        "description": (
            "The fully detailed 'George House' from the Foreground scene / Dome Distant Test 3 set: "
            "brick two-storey home wrapping a walk-in interior (rooms, red carpet, wooden floors, "
            "hinged door leaves, window frames with handles and sills), garage, front porch with "
            "timber balustrade and a garden window. 144 source objects merged; hidden boolean/control "
            "helpers dropped. 16.2 x 14.0 m footprint, 8.3 m tall - the pack's showcase walk-up house."
        ),
    },
    {
        "id": "sport-arena",
        "name": "Sport Arena (Lower Third Hall)",
        "category": "landmark",
        "file": "sport-arena.glb",
        "source_blend": "Sport arena.blend",
        "source_scene": "Scene",
        "select": {"kind": "all"},
        "ground_ref_z": -4.0,
        "pivot_note": "Pivot sits on the arena's base/floor plane (source Z = -4 m), not on the tip of the "
                      "two sunken stair flights; those extend 5 m below Y=0 (buried when placed on terrain). "
                      "bounds.min.y is therefore -5.0 for this asset only.",
        "tags": ["arena", "hall", "sport", "landmark", "interior"],
        "description": (
            "Enclosed municipal sport arena: panelled timber/bronze shell, roof plant, internal "
            "bleachers, timber stairs, bronze hoops/handles, glass railings, target posts and sports "
            "field. 35 source objects merged; modelled with entry stairs descending below the main "
            "floor plane. 43.0 x 46.8 m footprint, ~27 m tall including the sunken stair flights."
        ),
    },
    {
        "id": "kuppel-dome",
        "name": "Kuppel City Dome",
        "category": "landmark",
        "file": "kuppel-dome.glb",
        "source_blend": "Dome Distant Test 3.blend",
        "source_scene": "Scene",
        "select": {"kind": "roots", "names": ["Kuppel Dome frame obj", "Dome Base obj"]},
        "object_material_overrides": {
            "Kuppel Dome frame obj": {0: "Black Windows Material", 1: "Copper Material"},
        },
        "default_material": "Dome Frame Material",
        "tags": ["dome", "kuppel", "skyline", "colossal", "landmark"],
        "description": (
            "The megalithic Kuppel city dome from the latest Dome Distant Test 3 scene: copper geodesic "
            "rib frame over dark glazed panels on a 371 m circular base drum with four entrance portals. "
            "225 m tall, 371 m across - a distant-skyline landmark, exported at true scale. NOT placed "
            "in the compact quarter layout (see docs/SUBMISSIONS.md); reserved for skyline/backdrop use."
        ),
    },
]

EXCLUDED = [
    {
        "file": "House models.blend",
        "reason": "Superseded snapshot: same building set laid out in a street row with older versions "
                  "of Office Building 2b / European House 1 and no awnings. House models1.blend is the "
                  "newer superset used for all house/office exports. Retained as source; not exported.",
        "triangles": 42101,
    },
    {
        "file": "Dome Distant.blend",
        "reason": "Full 5 km city diorama (2,136,048 tris; 2.06 M in the subdivided landscape, plus "
                  "cloned houses, trees and a 2.4 km sky dome). It is a completed composition, not a "
                  "usable reusable prefab; individual buildings and the dome come from the lighter files.",
        "triangles": 2136048,
    },
    {
        "file": "Dome test 2.blend",
        "reason": "Earlier close-up dome prototype (403,650 tris, 290 k-triangle skinned wireframe on a "
                  "465 m base). Same landmark idea as the latest Kuppel dome in Dome Distant Test 3, "
                  "which is 30x lighter and matches the final city set. Retained as source; not exported.",
        "triangles": 403650,
    },
    {
        "file": "Dome test Distance 2.blend",
        "reason": "Earlier distance-test diorama (37,785 tris incl. 4.9 km landscape master and a second "
                  "far-away dome instance) superseded by Dome Distant Test 3. Its geodesic frames are the "
                  "same generator as the exported Kuppel dome.",
        "triangles": 37785,
    },
    {
        "file": "Foreground scene.blend",
        "reason": "Exported as the George House only; its other contents (Rocky Hillside 12,024 tris, "
                  "Cliffside, mushroom-tree curves, road/path curves) are scene dressing, not buildings. "
                  "The file is byte-for-byte the same foreground as Dome Distant Test 3's house group.",
        "triangles": 45767,
    },
    {
        "file": "Sports Arena 2.blend",
        "reason": "Experimental mega-arena variant: 3,722,578 tris, 3.24 M of them in three procedural "
                  "bleacher arrays, on a ~190 m bowl with 50+ repeated 'Hoop obstacle' meshes. Not "
                  "practical for the Godot runtime without destructive LOD work; the finished 72.8 k-tri "
                  "Sport arena represents the arena submission. Retained as source; not exported.",
        "triangles": 3722578,
    },
    {
        "file": "House models1.blend (/Town landscape scene)",
        "reason": "The artist's own town layout (79 collection-instance empties of Dense Housing banks, "
                  "offices, small houses and walkway floors on a 5,000-tri landscape). Deliberately not "
                  "exported - the quarter is laid out from scratch in layouts/quarter.json from the "
                  "individual building prefabs.",
        "triangles": 1564,
    },
    {
        "file": "House models1.blend (/House Models Collections scene, 'Apartment building 1' collection)",
        "reason": "WIP walk-up shell, not a finished building: evaluating the whole collection (57 mesh "
                  "objects incl. 3 zero-poly Skin-modifier awning wires, 12,034 tris, 37.8 x 19.9 x 28.7 m) "
                  "gives a roof slab, two complete side facades, a low back wall, a row of ground-floor "
                  "shopfronts with awnings and a stair annex - but no upper front/back facades, floors or "
                  "interior. It reads as an open cut-away scaffold, so it is documented and excluded rather "
                  "than placed in the quarter. Its finished shopfront pieces ('Shops Facade obj' with "
                  "awnings) are part of that same assembly and are not standalone buildings.",
    },
    {
        "file": "House models1.blend (/House Models Collections scene, unused pieces)",
        "reason": "Modular sub-parts (standalone Shops Facade / Walkway floor / Walkway stairs / "
                  "Apartment corner / cube pieces, the 'Dense houses 1-3' row collections and the "
                  "'Buildings' layout collection) are ingredients of the WIP apartment shell or of the "
                  "rejected town layout; not exported as separate prefabs. The four Dense Housing "
                  "variants are exported individually from their root objects.",
    },
    {
        "file": "Arcanum Church.blend (non-church objects)",
        "reason": "Hills obj (646 tris), Tree obj (92 tris), two Person reference objs (12 tris each), "
                  "plus camera/light are diorama dressing or references, not part of the church.",
    },
    {
        "file": "Dome Distant Test 3.blend (non-dome objects)",
        "reason": "Rocky mountains / hillside, cliff, road & mushroom-tree curves, George House, church "
                  "clones and the second 1 km-away dome frame (Kuppel Dome frame obj.002) are diorama "
                  "dressing / duplicates not included in the Kuppel dome export.",
    },
    {
        "file": "*.blend1",
        "reason": "Blender autosave backups were intentionally not downloaded; old duplicates.",
    },
]


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------
def log(msg):
    print(f"[recloyso-export] {msg}", flush=True)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def descendants(obj):
    out = [obj]
    for c in obj.children:
        out.extend(descendants(c))
    return out


def collection_tree(coll, _seen=None):
    if _seen is None:
        _seen = set()
    if coll.name in _seen:
        return []
    _seen.add(coll.name)
    out = list(coll.objects)
    for ch in coll.children:
        out.extend(collection_tree(ch, _seen))
    return out


def unhide_for_export(sc):
    """Clear the eye/render toggles the artist used to declutter their files."""
    def walk(lc):
        try:
            lc.exclude = False
            lc.hide_viewport = False
            lc.collection.hide_viewport = False
            lc.collection.hide_render = False
        except Exception:
            pass
        for ch in lc.children:
            walk(ch)

    try:
        walk(sc.view_layers[0].layer_collection)
    except Exception as exc:  # pragma: no cover
        log(f"  (could not clear layer collection flags: {exc})")
    for c in bpy.data.collections:
        try:
            c.hide_render = False
            c.hide_viewport = False
        except Exception:
            pass
    # NOTE: object-level hide_render is intentionally kept as authored - the artist used
    # it to hide boolean/control helper objects (CTRL_*), which is_helper() drops.


def is_helper(obj):
    """True for objects that should never become runtime geometry."""
    if obj.type != "MESH":
        return True
    if obj.hide_render:
        return True
    if any(obj.name.startswith(p) for p in palette.CONTROL_PREFIXES):
        return True
    if obj.name.startswith("Person reference"):
        return True
    mats = [s.material.name for s in obj.material_slots if s.material is not None]
    if mats and all(m in palette.HIDDEN_MATERIALS for m in mats):
        return True
    if obj.data is None:
        return True
    # NOTE: deliberately do NOT skip on len(obj.data.polygons) == 0: the three
    # 'Awning wire obj' meshes are zero-polygon control cages that the Skin
    # modifier expands into 2,116 tris each.  Empty *evaluated* meshes are
    # dropped later in bake_asset().
    return False


def select_meshes(sc, select):
    scene_names = {o.name for o in sc.objects}
    if select["kind"] == "roots":
        chosen = []
        for name in select["names"]:
            obj = sc.objects.get(name)
            if obj is None:
                raise RuntimeError(f"source root object not found in scene {sc.name!r}: {name!r}")
            chosen.extend(descendants(obj))
    elif select["kind"] == "collection":
        coll = bpy.data.collections.get(select["name"])
        if coll is None:
            raise RuntimeError(f"source collection not found: {select['name']!r}")
        chosen = []
        for o in collection_tree(coll):
            if o.name in scene_names:
                chosen.extend(descendants(o))
    elif select["kind"] == "all":
        chosen = [o for o in sc.objects]
    else:
        raise RuntimeError(f"unknown select kind {select['kind']!r}")
    # de-dupe, keep deterministic order, filter helpers
    seen = set()
    out = []
    for o in sorted(chosen, key=lambda x: x.name):
        if o.name in seen or o.name not in scene_names:
            continue
        seen.add(o.name)
        if is_helper(o):
            continue
        out.append(o)
    return out


def make_material(source_name, resolved, cache):
    key = source_name.strip()
    if key in cache:
        return cache[key]
    mat = bpy.data.materials.new(key)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (-300, 0)
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    rgba = palette.hex_to_rgba(resolved["hex"], resolved["alpha"])
    bsdf.inputs["Base Color"].default_value = rgba
    bsdf.inputs["Roughness"].default_value = resolved["roughness"]
    bsdf.inputs["Metallic"].default_value = resolved["metallic"]
    if resolved["emission_strength"] > 0:
        bsdf.inputs["Emission Color"].default_value = palette.hex_to_rgba(resolved["emission_hex"])
        bsdf.inputs["Emission Strength"].default_value = resolved["emission_strength"]
    if resolved["alpha"] < 1.0:
        try:
            mat.surface_render_method = "DITHERED"
        except Exception:
            pass
    mat.diffuse_color = rgba
    mat.roughness = resolved["roughness"]
    mat.metallic = resolved["metallic"]
    cache[key] = mat
    return mat


def bake_asset(asset, blend_path, out_dir):
    """Open blend, merge selected geometry, export GLB. Returns metadata dict."""
    t0 = time.time()
    bpy.ops.wm.open_mainfile(filepath=blend_path, load_ui=False, use_scripts=False)
    sc = bpy.data.scenes.get(asset["source_scene"])
    if sc is None:
        raise RuntimeError(f"scene {asset['source_scene']!r} not found in {os.path.basename(blend_path)}")
    bpy.context.window.scene = sc
    unhide_for_export(sc)
    dg = bpy.context.evaluated_depsgraph_get()

    objs = select_meshes(sc, asset["select"])
    if not objs:
        raise RuntimeError("selection produced no mesh objects")
    selected_names = {o.name for o in objs}
    if asset["select"]["kind"] == "roots":
        root_names = sorted(set(asset["select"]["names"]))
    else:
        root_names = sorted({o.name for o in objs if o.parent is None or o.parent.name not in selected_names})
    source_object_count = len(objs)
    log(f"  selected {len(objs)} mesh objects from {os.path.basename(blend_path)} [{sc.name}]")
    overrides = asset.get("object_material_overrides", {})
    default_material = asset.get("default_material")

    # Material mapping / output slots (deterministic order of first use).
    out_mats = []            # bpy material list
    out_name_to_index = {}
    used_material_info = {}
    mat_cache = {}

    def mat_index_for(source_name, obj_name):
        key = source_name.strip()
        # special case: overrides for zero-slot / multi-index objects
        if key in ("", "__default__"):
            key = (default_material or "Default Material").strip()
        if key in palette.HIDDEN_MATERIALS:
            key = (default_material or "Default Material").strip()
        if key not in out_name_to_index:
            spec = palette.resolve(key)
            out_name_to_index[key] = len(out_mats)
            out_mats.append(make_material(key, spec, mat_cache))
            used_material_info[key] = {
                "name": key,
                "fallback_hex": spec["hex"],
                "roughness": spec["roughness"],
                "metallic": spec["metallic"],
                "emission_strength": spec["emission_strength"],
                "palette_source": spec["source"],
            }
        return out_name_to_index[key]

    verts = []
    faces = []
    face_mats = []
    face_smooth = []
    source_tris = 0
    skipped_helpers = 0

    for obj in objs:
        ev = obj.evaluated_get(dg)
        try:
            me = ev.to_mesh()
        except Exception as exc:
            log(f"  WARN could not evaluate {obj.name}: {exc}")
            continue
        if me is None or len(me.polygons) == 0:
            if me is not None:
                ev.to_mesh_clear()
            continue
        me.calc_loop_triangles()
        source_tris += len(me.loop_triangles)
        mw = ev.matrix_world
        base = len(verts)
        n_before = len(verts)
        for v in me.vertices:
            w = mw @ v.co
            verts.append((w.x, w.y, w.z))
        slot_names = [s.material.name if s.material else None for s in obj.material_slots]
        obj_override = overrides.get(obj.name, {})
        loops = me.loops
        for p in me.polygons:
            li0 = p.loop_start
            li1 = li0 + p.loop_total
            idxs = [base + loops[li].vertex_index for li in range(li0, li1)]
            faces.append(idxs)
            mi = int(p.material_index)
            if obj_override and mi in obj_override:
                src_name = obj_override[mi]
            elif 0 <= mi < len(slot_names) and slot_names[mi]:
                src_name = slot_names[mi]
            else:
                src_name = default_material or "Default Material"
            face_mats.append(mat_index_for(src_name, obj.name))
            face_smooth.append(bool(p.use_smooth))
        ev.to_mesh_clear()
        if len(verts) == n_before:
            log(f"  WARN {obj.name} produced no vertices")
    if not faces:
        raise RuntimeError("no geometry survived cleanup")

    # ----- recentre & drop to ground (Z=0 -> Y=0 in glTF) ----------------
    minx = min(v[0] for v in verts)
    maxx = max(v[0] for v in verts)
    miny = min(v[1] for v in verts)
    maxy = max(v[1] for v in verts)
    minz = min(v[2] for v in verts)
    maxz = max(v[2] for v in verts)
    cx = (minx + maxx) * 0.5
    cy = (miny + maxy) * 0.5
    ground_z = minz
    # asset-specific ground reference offset (e.g. arena: stairs continue below
    # the main floor; the placement plane is the arena floor, not the stair tip)
    ground_ref = asset.get("ground_ref_z")
    if ground_ref is not None:
        ground_z = float(ground_ref)
    verts = [(x - cx, y - cy, z - ground_z) for (x, y, z) in verts]
    bmin = [min(v[i] for v in verts) for i in range(3)]
    bmax = [max(v[i] for v in verts) for i in range(3)]

    # ----- build merged mesh datablock ----------------------------------
    me_out = bpy.data.meshes.new("recloyso_" + asset["id"])
    me_out.from_pydata(verts, [], faces)
    me_out.update(calc_edges=True)
    # materials in first-use order
    ordered_keys = sorted(out_name_to_index, key=lambda k: out_name_to_index[k])
    for k in ordered_keys:
        me_out.materials.append(mat_cache[k])
    for p in me_out.polygons:
        p.material_index = face_mats[p.index]
        p.use_smooth = face_smooth[p.index]
    changed = me_out.validate(verbose=False, clean_customdata=False) if hasattr(me_out, "validate") else False
    me_out.update()
    out_obj = bpy.data.objects.new("RecloySo_" + asset["id"], me_out)
    sc.collection.objects.link(out_obj)

    # ----- strip the scene to just this object, export -------------------
    for o in list(sc.objects):
        if o is not out_obj:
            try:
                bpy.data.objects.remove(o, do_unlink=True)
            except Exception:
                pass
    for s in list(bpy.data.scenes):
        if s is not sc:
            try:
                bpy.data.scenes.remove(s)
            except Exception:
                pass
    for o in list(sc.objects):
        o.select_set(True)
    bpy.context.view_layer.objects.active = out_obj
    sc.unit_settings.system = "METRIC"
    sc.unit_settings.scale_length = 1.0

    out_path = os.path.join(out_dir, asset["file"])
    os.makedirs(os.path.dirname(out_path), exist_ok=True)

    # final triangle count from the merged (un-triangulated) mesh
    final_tris = sum(max(0, p.loop_total - 2) for p in me_out.polygons)
    final_verts = len(me_out.vertices)

    kwargs = dict(
        filepath=out_path,
        export_format="GLB",
        use_selection=False,
        export_apply=True,
        export_yup=True,
        export_texcoords=False,
        export_normals=True,
        export_tangents=False,
        export_materials="EXPORT",
        export_image_format="NONE",
        export_cameras=False,
        export_lights=False,
        export_animations=False,
        export_skins=False,
        export_morph=False,
        export_extras=False,
        export_vertex_color="NONE",
        export_attributes=False,
        export_unused_images=False,
        export_unused_textures=False,
        export_draco_mesh_compression_enable=False,
        export_shared_accessors=False,
        export_copyright="RecloySo building submissions, curated for Tetra. Content CC BY-NC 4.0.",
    )
    bpy.ops.export_scene.gltf(**kwargs)
    if not os.path.isfile(out_path):
        raise RuntimeError(f"glTF export did not produce {out_path}")
    glb = inspect_glb(out_path)

    # ground note / bounds check for the manifest (glTF axis: +Y up, +Z front)
    log(f"  -> {asset['file']}: {final_tris} tris, {final_verts} verts, "
        f"{glb['bounds']['size']} m, {glb['bytes']/1024:.0f} KiB, {time.time()-t0:.1f}s")

    meta = {
        "id": asset["id"],
        "name": asset["name"],
        "file": asset["file"],
        "category": asset["category"],
        "source_blend": asset["source_blend"],
        "source_scene": asset["source_scene"],
        "source_objects": root_names,
        "source_object_count": source_object_count,
        "triangles": glb["triangles"],
        "vertices": glb["vertices"],
        "bounds": glb["bounds"],
        "description": asset["description"],
        "tags": asset.get("tags", []),
        "materials": [used_material_info[k] for k in ordered_keys],
        "glb_bytes": glb["bytes"],
        "glb_sha256": glb["sha256"],
        "textures_embedded": 0,
        "material_policy": "flat PBR fallback palette (external submitted textures unavailable)",
    }
    if asset.get("ground_ref_z") is not None:
        meta["pivot_note"] = asset.get("pivot_note", "")
        meta["below_ground_extent_m"] = round(max(0.0, -meta["bounds"]["min"][1]), 3)
    return meta


def inspect_glb(path):
    """Parse a .glb and return exact exported stats (Y-up glTF coordinates)."""
    with open(path, "rb") as fh:
        data = fh.read()
    magic, version, length = struct.unpack_from("<4sII", data, 0)
    if magic != b"glTF" or version != 2:
        raise RuntimeError(f"{path}: not a glTF 2.0 binary")
    off = 12
    js = None
    while off < len(data):
        clen, ctype = struct.unpack_from("<I4s", data, off)
        chunk = data[off + 8: off + 8 + clen]
        if ctype == b"JSON":
            js = json.loads(chunk.decode("utf-8"))
        off += 8 + clen + ((4 - clen % 4) % 4 if False else 0)
        # glb chunks are already 4-byte aligned by spec; recompute robustly:
        off = (off + 3) & ~3
    if js is None:
        raise RuntimeError(f"{path}: no JSON chunk")
    tris = 0
    verts = 0
    gmin = [1e30, 1e30, 1e30]
    gmax = [-1e30, -1e30, -1e30]
    accessors = js.get("accessors", [])
    for mesh in js.get("meshes", []):
        for prim in mesh.get("primitives", []):
            pos = prim.get("attributes", {}).get("POSITION")
            if pos is not None:
                acc = accessors[pos]
                verts += int(acc.get("count", 0))
                for i in range(3):
                    gmin[i] = min(gmin[i], float(acc["min"][i]))
                    gmax[i] = max(gmax[i], float(acc["max"][i]))
            if "indices" in prim:
                tris += int(accessors[prim["indices"]].get("count", 0)) // 3
            else:
                if pos is not None:
                    tris += int(accessors[pos].get("count", 0)) // 3
    # nodes have identity transforms for our single mesh; verify that assumption
    node_transforms = []
    for node in js.get("nodes", []):
        t = node.get("translation")
        r = node.get("rotation")
        s = node.get("scale")
        if t or r or s or node.get("matrix"):
            node_transforms.append(node.get("name"))
    if node_transforms:
        log(f"  NOTE glb has non-identity node transforms: {node_transforms}")
    size = [round(gmax[i] - gmin[i], 4) for i in range(3)]
    bmin = [round(x, 4) for x in gmin]
    bmax = [round(x, 4) for x in gmax]
    return {
        "triangles": tris,
        "vertices": verts,
        "bounds": {"size": size, "min": bmin, "max": bmax},
        "materials": [m.get("name", "?") for m in js.get("materials", [])],
        "nodes": len(js.get("nodes", [])),
        "images": len(js.get("images", [])),
        "meshes": len(js.get("meshes", [])),
        "bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }


def build_manifest(results, blend_dir, include_excluded=True):
    files = []
    if os.path.isdir(blend_dir):
        for name in sorted(os.listdir(blend_dir)):
            if name.lower().endswith(".blend"):
                p = os.path.join(blend_dir, name)
                files.append({
                    "file": name,
                    "bytes": os.path.getsize(p),
                    "sha256": sha256_file(p),
                })
    manifest = {
        "contributor": "RecloySo",
        "pack": "RecloySo building pack",
        "pack_name": "RecloySo Quarter",
        "version": 1,
        "generated_by": "tools/blender/export_recloyso.py",
        "generator": "Blender 5.3.1 glTF exporter (binary glTF 2.0)",
        "source_root": "assets/source/submissions/recloyso",
        "blend_dir": "assets/source/submissions/recloyso",
        "source_files": files,
        "layout": "layouts/quarter.json",
        "units": "meters",
        "coordinate_system": {
            "up": "+Y",
            "front": "+Z",
            "gltf_standard": True,
            "pivot": "bottom-center: X/Z footprint centred on the origin, bottom at Y=0",
            "yaw_deg": "rotation around +Y applied as rotation.y = deg_to_rad(yaw_deg); a building's front faces local +Z, so yaw = atan2(target_x - x, target_z - z)",
        },
        "triangle_total": sum(a["triangles"] for a in results),
        "asset_count": len(results),
        "contributor_credit": "RecloySo - low-poly Tetra buildings (Arcanum Church, Kuppel domes, town houses, offices, library, sport arenas, George House)",
        "license": "CC BY-NC 4.0 (project lore/content licence); submitted by RecloySo for Tetra. See CREDITS.md.",
        "texture_policy": {
            "summary": "No original texture images were included in the shared folders. Every external "
                       "image reference in the .blend files resolves to a missing 0x0 file. Runtime GLBs "
                       "therefore carry no textures and no embedded images; geometry, object names, pivots "
                       "and dimensions are the artist's, while materials are a curated flat PBR fallback "
                       "palette keyed by source material name (matte brick/plaster/timber/slate, glazed "
                       "blue-grey windows, bronze/dark metal).",
            "embedded_images": 0,
            "source_images_missing": True,
            "palette_file": "tools/blender/recloyso_palette.py",
            "details": "docs/SUBMISSIONS.md",
        },
        "notes": [
            "Every GLB in this folder is listed in `assets`; `file` is relative to this manifest.",
            "Each prefab is a single merged mesh node (multi-material primitives), with modifiers applied, "
            "world transforms baked and no lights/cameras/empties/animations.",
            "Building fronts face +Z in glTF/Godot space. Layout yaw is chosen so fronts face the square.",
            "Not placed in the compact quarter: kuppel-dome (371 m wide, 225 m tall colossal skyline landmark); "
            "it is exported separately at true scale and kept out of layouts/quarter.json.",
        ],
        "assets": results,
    }
    if include_excluded:
        manifest["excluded"] = EXCLUDED
    return manifest


def main():
    argv = sys.argv
    argv = argv[argv.index("--") + 1:] if "--" in argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--blend-dir", default=DEFAULT_BLEND_DIR)
    ap.add_argument("--out-dir", default=DEFAULT_OUT_DIR)
    ap.add_argument("--only", default=None, help="comma separated asset ids (partial run)")
    ap.add_argument("--no-manifest", action="store_true")
    ap.add_argument("--list", action="store_true")
    args = ap.parse_args(argv)

    if args.list:
        for a in ASSETS:
            print(f"{a['id']:22} {a['file']:28} {a['source_blend']} / {a['source_scene']}")
        return

    blend_dir = os.path.abspath(args.blend_dir)
    out_dir = os.path.abspath(args.out_dir)
    os.makedirs(out_dir, exist_ok=True)
    only = set(x.strip() for x in args.only.split(",")) if args.only else None
    assets = [a for a in ASSETS if only is None or a["id"] in only]
    missing = sorted(only - {a["id"] for a in ASSETS}) if only else []
    if missing:
        raise SystemExit(f"unknown asset id(s): {missing}")

    results = []
    for asset in assets:
        blend_path = os.path.join(blend_dir, asset["source_blend"])
        if not os.path.isfile(blend_path):
            raise SystemExit(f"missing source blend: {blend_path}")
        log(f"== {asset['id']}  ({asset['source_blend']})")
        meta = bake_asset(asset, blend_path, out_dir)
        results.append(meta)

    if not args.no_manifest:
        manifest = build_manifest(results, blend_dir)
        # When running a partial build keep the existing manifest's other assets intact? No:
        # partial builds are explicit and write the matching subset; full runs are canonical.
        mpath = os.path.join(out_dir, "manifest.json")
        with open(mpath, "w", encoding="utf-8") as fh:
            json.dump(manifest, fh, indent=2, ensure_ascii=False)
            fh.write("\n")
        log(f"wrote {mpath} ({len(results)} assets, {manifest['triangle_total']} tris)")
    log("DONE")


if __name__ == "__main__":
    main()
