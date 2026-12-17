"""Inventory RecloySo .blend submissions for curation.

Run with:
  blender --background --factory-startup --python tools/blender/inspect_recloyso.py -- \
      --out .tools/recloyso-inspect assets/source/submissions/recloyso/*.blend

Writes one JSON report per .blend (scene/collection/object/material/image data,
world-space bounds, evaluated triangle counts and mesh fingerprints) and prints
a compact per-scene summary. Read-only: never saves the .blend.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys

import bpy
from mathutils import Vector


def parse_args():
    argv = sys.argv
    argv = argv[argv.index("--") + 1:] if "--" in argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=".tools/recloyso-inspect")
    ap.add_argument("files", nargs="+")
    return ap.parse_args(argv)


def fmt(v, n=3):
    return [round(float(x), n) for x in v]


def mesh_fingerprint(mesh, depsgraph, obj):
    """Stable fingerprint of the evaluated world-space geometry."""
    ev = obj.evaluated_get(depsgraph)
    try:
        me = ev.to_mesh()
    except Exception:
        return None, 0, 0, None, None
    try:
        me.calc_loop_triangles()
        tris = len(me.loop_triangles)
        verts = len(me.vertices)
        mw = ev.matrix_world
        # coarse hash tolerant of float jitter: 1 cm grid + counts
        pts = [tuple(round(c * 100.0) for c in (mw @ v.co)) for v in me.vertices]
        pts.sort()
        h = hashlib.sha1(repr((verts, tris, len(me.polygons), pts)).encode()).hexdigest()[:16]
        return h, verts, tris, len(me.polygons), None
    finally:
        ev.to_mesh_clear()


def object_info(obj, scene, depsgraph):
    info = {
        "name": obj.name,
        "type": obj.type,
        "parent": obj.parent.name if obj.parent else None,
        "collections": [c.name for c in obj.users_collection],
        "location": fmt(obj.location),
        "rotation_euler_deg": fmt([a * 57.29577951308232 for a in obj.rotation_euler], 2),
        "scale": fmt(obj.scale),
        "dimensions": fmt(obj.dimensions),
        "hidden_viewport": bool(obj.hide_viewport),
        "hidden_render": bool(obj.hide_render),
        "visible_get": bool(obj.visible_get()) if scene else None,
        "materials": [],
        "modifiers": [(m.name, m.type) for m in obj.modifiers],
    }
    if obj.type == "MESH":
        info["mesh_data"] = obj.data.name
        info["vertices_raw"] = len(obj.data.vertices)
        info["polygons_raw"] = len(obj.data.polygons)
        info["uv_layers"] = [u.name for u in obj.data.uv_layers]
        info["material_slots"] = [s.material.name if s.material else None for s in obj.material_slots]
        info["materials"] = [s.material.name if s.material else None for s in obj.material_slots]
        try:
            h, nv, nt, np, _ = mesh_fingerprint(obj.data, depsgraph, obj)
            info["world_fingerprint"] = h
            info["evaluated_vertices"] = nv
            info["evaluated_triangles"] = nt
            info["evaluated_polygons"] = np
            mw = obj.matrix_world
            mn = Vector((1e30, 1e30, 1e30))
            mx = Vector((-1e30, -1e30, -1e30))
            for corner in obj.bound_box:
                w = mw @ Vector(corner)
                for i in range(3):
                    mn[i] = min(mn[i], w[i])
                    mx[i] = max(mx[i], w[i])
            info["world_min"] = fmt(mn)
            info["world_max"] = fmt(mx)
            info["world_size"] = fmt(mx - mn)
            info["world_center"] = fmt((mn + mx) * 0.5)
        except Exception as exc:  # pragma: no cover - diagnostics
            info["eval_error"] = repr(exc)
    elif obj.type in {"CURVE", "SURFACE", "FONT", "META"}:
        info["data_name"] = getattr(obj.data, "name", None)
    elif obj.type == "CAMERA":
        info["camera_type"] = obj.data.type
        info["lens"] = round(obj.data.lens, 1)
    elif obj.type == "LIGHT":
        info["light_type"] = obj.data.type
        info["energy"] = round(obj.data.energy, 2)
    elif obj.type == "EMPTY":
        info["empty_display"] = obj.empty_display_type
    return info


def material_info(mat):
    info = {"name": mat.name, "use_nodes": None, "nodes": [], "base_color": None,
            "metallic": None, "roughness": None, "alpha_mode": None}
    try:
        info["use_nodes"] = bool(mat.use_nodes)
        info["surface_render_method"] = getattr(mat, "surface_render_method", None)
        info["diffuse_color"] = fmt(mat.diffuse_color)
        if mat.use_nodes and mat.node_tree:
            for n in mat.node_tree.nodes:
                entry = {"type": n.type, "name": n.name}
                if n.type == "TEX_IMAGE" and n.image:
                    entry["image"] = n.image.name
                if n.type == "BSDF_PRINCIPLED":
                    try:
                        bc = n.inputs["Base Color"]
                        entry["base_color"] = fmt(bc.default_value)
                        entry["base_color_linked"] = bool(bc.is_linked)
                        entry["metallic"] = round(float(n.inputs["Metallic"].default_value), 3)
                        entry["roughness"] = round(float(n.inputs["Roughness"].default_value), 3)
                        entry["alpha"] = round(float(n.inputs["Alpha"].default_value), 3)
                        if not info["base_color"]:
                            info["base_color"] = entry["base_color"]
                        info["metallic"] = entry["metallic"]
                        info["roughness"] = entry["roughness"]
                    except Exception:
                        pass
                info["nodes"].append(entry)
    except Exception as exc:
        info["error"] = repr(exc)
    return info


def inspect_file(path, out_dir):
    bpy.ops.wm.open_mainfile(filepath=os.path.abspath(path), load_ui=False, use_scripts=False)
    rep = {
        "file": os.path.basename(path),
        "size_bytes": os.path.getsize(path),
        "blender": bpy.app.version_string,
        "scenes": [],
        "materials": [],
        "images": [],
        "collections": [],
        "orphans": {},
    }
    for sc in bpy.data.scenes:
        unit = sc.unit_settings
        sc_info = {
            "name": sc.name,
            "unit_system": unit.system,
            "unit_scale": unit.scale_length,
            "camera": sc.camera.name if sc.camera else None,
            "frame_current": sc.frame_current,
            "frame_range": [sc.frame_start, sc.frame_end],
            "world": sc.world.name if sc.world else None,
            "objects": [],
            "root_objects": [o.name for o in sc.objects if o.parent is None],
        }
        # evaluate this scene specifically
        try:
            bpy.context.window.scene = sc
        except Exception:
            pass
        depsgraph = bpy.context.evaluated_depsgraph_get()
        for obj in sorted(sc.objects, key=lambda o: o.name):
            sc_info["objects"].append(object_info(obj, sc, depsgraph))
        tri_by_type = {}
        for o in sc_info["objects"]:
            tri_by_type[o["type"]] = tri_by_type.get(o["type"], 0) + o.get("evaluated_triangles", 0)
        sc_info["evaluated_triangles_by_type"] = tri_by_type
        sc_info["evaluated_triangles_total"] = sum(v for k, v in tri_by_type.items() if k == "MESH")
        rep["scenes"].append(sc_info)

    for m in bpy.data.materials:
        rep["materials"].append(material_info(m))
    for im in bpy.data.images:
        if im.type == "RENDER_RESULT":
            continue
        ent = {"name": im.name, "filepath": im.filepath, "size": list(im.size),
               "packed": bool(im.packed_file), "source": im.source,
               "colorspace": im.colorspace_settings.name}
        if im.packed_file:
            ent["packed_bytes"] = im.packed_file.size
        rep["images"].append(ent)
    for c in bpy.data.collections:
        rep["collections"].append({"name": c.name, "objects": [o.name for o in c.objects],
                                   "children": [x.name for x in c.children]})
    rep["orphans"] = {
        "objects": [o.name for o in bpy.data.objects if o.users_scene == [] or len(o.users_scene) == 0],
        "meshes": [m.name for m in bpy.data.meshes if m.users == 0],
        "materials": [m.name for m in bpy.data.materials if m.users == 0],
        "images": [i.name for i in bpy.data.images if i.users == 0 and i.type != "RENDER_RESULT"],
        "node_groups": len(bpy.data.node_groups),
        "actions": len(bpy.data.actions),
    }
    return rep


def main():
    args = parse_args()
    out_dir = os.path.abspath(args.out)
    os.makedirs(out_dir, exist_ok=True)
    for path in args.files:
        try:
            rep = inspect_file(path, out_dir)
        except Exception as exc:
            print(f"!! FAILED {path}: {exc!r}")
            import traceback
            traceback.print_exc()
            continue
        out_path = os.path.join(out_dir, os.path.splitext(os.path.basename(path))[0] + ".json")
        with open(out_path, "w", encoding="utf-8") as fh:
            json.dump(rep, fh, indent=1)
        print(f"\n=== {rep['file']} ({rep['size_bytes']/1024:.0f} KiB) -> {out_path}")
        for sc in rep["scenes"]:
            meshes = [o for o in sc["objects"] if o["type"] == "MESH"]
            print(f"  scene '{sc['name']}': {len(sc['objects'])} objs, {len(meshes)} meshes, "
                  f"{sc['evaluated_triangles_total']} tris, unit_scale={sc['unit_scale']}, cam={sc['camera']}")
            for o in sc["objects"]:
                flag = ""
                if o["type"] == "MESH":
                    flag = (f" tris={o.get('evaluated_triangles')} dims={o.get('world_size')} "
                            f"min={o.get('world_min')} mats={o.get('materials')}")
                print(f"    [{o['type']:6}] {o['name']}{flag}")
        print(f"  images: {[(i['name'], i['size'], i['packed']) for i in rep['images']]}")
        print(f"  materials: {[m['name'] for m in rep['materials']]}")
        bpy.ops.wm.read_factory_settings(use_empty=True)


if __name__ == "__main__":
    main()
