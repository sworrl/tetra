"""Deeper hierarchy / instancing / material analysis for RecloySo .blend files.

Run:
  blender --background --factory-startup --python tools/blender/analyze_recloyso.py -- \
      --out .tools/recloyso-inspect assets/source/submissions/recloyso/*.blend

Outputs <name>.groups.json with:
  - per scene: top-level groups (root object + all descendants), evaluated tris,
    combined world bbox, world-space fingerprint of the group
  - empties with instance_type / instance_collection / instance_object
  - per material: node summary + whether base color is driven by an image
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


def r3(v):
    return [round(float(x), 3) for x in v]


def collect_descendants(obj):
    out = [obj]
    for c in obj.children:
        out.extend(collect_descendants(c))
    return out


def bbox_of(objs, dg):
    mn = Vector((1e30, 1e30, 1e30))
    mx = Vector((-1e30, -1e30, -1e30))
    ok = False
    for o in objs:
        if o.type != "MESH":
            continue
        ev = o.evaluated_get(dg)
        try:
            me = ev.to_mesh()
        except Exception:
            continue
        if me is None:
            continue
        mw = ev.matrix_world
        for v in me.vertices:
            w = mw @ v.co
            for i in range(3):
                mn[i] = min(mn[i], w[i])
                mx[i] = max(mx[i], w[i])
            ok = True
        ev.to_mesh_clear()
    if not ok:
        return None, None
    return mn, mx


def group_fp(objs, dg):
    """Fingerprint of the combined group geometry in world space (1 cm grid,
    translated by bbox min so it is placement independent)."""
    mn, mx = bbox_of(objs, dg)
    if mn is None:
        return None, 0, 0, None, None
    pts = []
    tris = 0
    for o in objs:
        if o.type != "MESH":
            continue
        ev = o.evaluated_get(dg)
        try:
            me = ev.to_mesh()
            if me is None:
                continue
            me.calc_loop_triangles()
            tris += len(me.loop_triangles)
            mw = ev.matrix_world
            for v in me.vertices:
                w = mw @ v.co - mn
                pts.append(tuple(round(c * 100.0) for c in w))
        finally:
            ev.to_mesh_clear()
    pts.sort()
    h = hashlib.sha1(repr((len(pts), tris, pts)).encode()).hexdigest()[:16]
    return h, len(pts), tris, mn, mx


def mat_detail(m):
    d = {"name": m.name}
    if not m.use_nodes or not m.node_tree:
        d["flat"] = r3(m.diffuse_color)
        return d
    nodes = m.node_tree.nodes
    links = m.node_tree.links
    for n in nodes:
        if n.type == "BSDF_PRINCIPLED":
            bc = n.inputs.get("Base Color")
            d["base"] = r3(bc.default_value)
            d["base_linked"] = bool(bc and bc.is_linked)
            if bc and bc.is_linked:
                src = bc.links[0].from_node
                d["base_from"] = src.type
                if src.type == "TEX_IMAGE":
                    img = src.image
                    d["base_image"] = img.name if img else None
                    d["image_present"] = bool(img and img.size[0] > 0)
                elif src.type in ("MIX", "MIX_RGB"):
                    d["base_mix"] = "mix"
            d["metal"] = round(float(n.inputs["Metallic"].default_value), 3)
            d["rough"] = round(float(n.inputs["Roughness"].default_value), 3)
            d["alpha"] = round(float(n.inputs["Alpha"].default_value), 3)
            d["alpha_linked"] = bool(n.inputs["Alpha"].is_linked)
            if n.inputs["Alpha"].is_linked:
                d["alpha_from"] = n.inputs["Alpha"].links[0].from_node.type
            d["emission"] = round(float(n.inputs["Emission Strength"].default_value), 3) if "Emission Strength" in n.inputs else None
    d["node_types"] = sorted(set(n.type for n in nodes))
    d["image_nodes"] = [n.image.name for n in nodes if n.type == "TEX_IMAGE" and n.image]
    return d


def main():
    args = parse_args()
    out_dir = os.path.abspath(args.out)
    os.makedirs(out_dir, exist_ok=True)
    for path in args.files:
        bpy.ops.wm.open_mainfile(filepath=os.path.abspath(path), load_ui=False, use_scripts=False)
        rep = {"file": os.path.basename(path), "scenes": [], "materials": [], "objects_all": []}
        for sc in bpy.data.scenes:
            try:
                bpy.context.window.scene = sc
            except Exception:
                pass
            dg = bpy.context.evaluated_depsgraph_get()
            roots = [o for o in sc.objects if o.parent is None]
            groups = []
            covered = set()
            for r in sorted(roots, key=lambda o: o.name):
                desc = collect_descendants(r)
                covered.update(o.name for o in desc)
                fp, nv, nt, mn, mx = group_fp(desc, dg)
                groups.append({
                    "root": r.name, "root_type": r.type,
                    "n_objects": len(desc),
                    "mesh_objects": [o.name for o in desc if o.type == "MESH"],
                    "triangles": nt, "vertices": nv, "fingerprint": fp,
                    "bbox_min": r3(mn) if mn is not None else None,
                    "bbox_max": r3(mx) if mx is not None else None,
                    "size": r3(mx - mn) if mn is not None else None,
                    "instance_type": getattr(r, "instance_type", None),
                    "instance_collection": getattr(r.instance_collection, "name", None) if getattr(r, "instance_type", None) == "COLLECTION" else None,
                    "instance_object": getattr(r, "instance_object", None).name if getattr(r, "instance_type", None) == "OBJECT" and getattr(r, "instance_object", None) else None,
                    "location": r3(r.matrix_world.translation),
                    "rotation_deg": r3([a * 57.29577951308232 for a in r.matrix_world.to_euler()]),
                    "scale": r3(r.matrix_world.to_scale()),
                    "hidden_viewport": bool(r.hide_viewport),
                })
            # non-root objects not covered by roots (shouldn't happen in Blender)
            missing = [o.name for o in sc.objects if o.name not in covered and o.type == "MESH"]
            rep["scenes"].append({
                "name": sc.name, "groups": groups, "uncovered_meshes": missing,
                "camera": {"name": sc.camera.name, "location": r3(sc.camera.matrix_world.translation),
                           "rotation_deg": r3([a * 57.29577951308232 for a in sc.camera.matrix_world.to_euler()]),
                           "lens": sc.camera.data.lens} if sc.camera else None,
                "collections": [{"name": c.name, "objects": [o.name for o in c.objects][:25],
                                 "n_objects": len(c.objects), "children": [x.name for x in c.children]} for c in bpy.data.collections],
            })
        for m in bpy.data.materials:
            rep["materials"].append(mat_detail(m))
        rep["objects_all"] = [{"name": o.name, "type": o.type, "data": getattr(o.data, "name", None),
                               "instance_type": getattr(o, "instance_type", None)} for o in bpy.data.objects]
        out = os.path.join(out_dir, os.path.splitext(os.path.basename(path))[0] + ".groups.json")
        with open(out, "w", encoding="utf-8") as fh:
            json.dump(rep, fh, indent=1)
        print(f"\n=== {rep['file']}")
        for sc in rep["scenes"]:
            print(f"  scene {sc['name']!r}: {len(sc['groups'])} root groups, cam={sc['camera']}")
            for g in sorted(sc["groups"], key=lambda g: -(g["triangles"] or 0)):
                if g["root_type"] == "EMPTY" and g["triangles"] == 0:
                    print(f"    EMPTY {g['root']!r} inst={g['instance_type']} coll={g['instance_collection']} obj={g['instance_object']} loc={g['location']} rot={g['rotation_deg']} scale={g['scale']}")
                else:
                    print(f"    {g['root_type']:5} {g['root']!r}: {g['n_objects']} objs, {g['triangles']} tris, size={g['size']} min={g['bbox_min']} fp={g['fingerprint']}")
            names = [c["name"] for c in sc["collections"]]
            print(f"    collections ({len(names)}): {names}")
        bpy.ops.wm.read_factory_settings(use_empty=True)


if __name__ == "__main__":
    main()
