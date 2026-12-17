"""Re-import every exported GLB into a clean Blender scene and compare with manifest.

Run (Blender background):

  blender --background --factory-startup --python tools/blender/verify_glb_import.py

For each manifest asset: import the .glb, count mesh objects / materials /
triangles, measure the world-space bounds and compare against the manifest
(glTF Y-up -> Blender Z-up mapping: blender (x,y,z) = gltf (x,-z,y)).
Catches corrupt files, wrong axis conversion, lost geometry or bad pivots
independent of the exporter.  Writes `.tools/recloyso-preview/reimport-report.json`.
"""
from __future__ import annotations

import json
import os
import struct

import bpy
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
MDIR = os.path.join(REPO_ROOT, "godot", "assets", "models", "buildings", "recloyso")
OUT = os.path.join(REPO_ROOT, ".tools", "recloyso-preview", "reimport-report.json")

# pivot exceptions: asset id -> expected min Y in glTF space
BOTTOM_OVERRIDES = {"sport-arena": -5.0}


def main():
    manifest = json.load(open(os.path.join(MDIR, "manifest.json"), encoding="utf-8"))
    report = {"blender": bpy.app.version_string, "assets": [], "failures": []}
    for a in manifest["assets"]:
        aid = a["id"]
        path = os.path.join(MDIR, a["file"])
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=path)
        sc = bpy.context.scene
        meshes = [o for o in sc.objects if o.type == "MESH"]
        others = [o.type for o in sc.objects if o.type != "MESH"]
        tris = 0
        mn = Vector((1e30, 1e30, 1e30))
        mx = Vector((-1e30, -1e30, -1e30))
        mats = set()
        for o in meshes:
            me = o.data
            me.calc_loop_triangles()
            tris += len(me.loop_triangles)
            for m in me.materials:
                if m is not None:
                    mats.add(m.name)
            mw = o.matrix_world
            for v in me.vertices:
                w = mw @ v.co
                for i in range(3):
                    mn[i] = min(mn[i], w[i])
                    mx[i] = max(mx[i], w[i])
        size = mx - mn
        # expected blender bbox from glTF manifest bounds: (x, -z, y)
        gs = a["bounds"]["size"]
        exp_size = [gs[0], gs[2], gs[1]]
        exp_min_z = BOTTOM_OVERRIDES.get(aid, 0.0)
        errs = []
        if len(meshes) != 1:
            errs.append(f"mesh objects {len(meshes)} != 1")
        if others:
            errs.append(f"unexpected imported non-mesh objects: {others}")
        if tris != a["triangles"]:
            errs.append(f"triangles {tris} != manifest {a['triangles']}")
        if len(mats) != len(a["materials"]):
            errs.append(f"materials {len(mats)} != manifest {len(a['materials'])}")
        for i in range(3):
            if abs(size[i] - exp_size[i]) > 0.01:
                errs.append(f"bbox size[{i}] {size[i]:.3f} != expected {exp_size[i]:.3f}")
        if abs(mn.z - exp_min_z) > 0.01:
            errs.append(f"min Z (Blender up) {mn.z:.3f} != expected {exp_min_z}")
        if abs(mx.z - (BOTTOM_OVERRIDES.get(aid, 0.0) + gs[1])) > 0.01:
            errs.append(f"max Z {mx.z:.3f} != expected {BOTTOM_OVERRIDES.get(aid,0)+gs[1]:.3f}")
        if abs(mn.x + mx.x) > 0.02 or abs(mn.y + mx.y) > 0.02:
            errs.append(f"not XY-centred in Blender: x[{mn.x:.2f},{mx.x:.2f}] y[{mn.y:.2f},{mx.y:.2f}]")
        entry = {
            "id": aid, "file": a["file"], "mesh_objects": len(meshes), "other_objects": others,
            "triangles": tris, "expected_triangles": a["triangles"],
            "materials": len(mats), "expected_materials": len(a["materials"]),
            "blender_size": [round(v, 3) for v in size],
            "blender_min": [round(v, 3) for v in mn], "blender_max": [round(v, 3) for v in mx],
            "manifest_gltf_size": gs, "ok": not errs, "errors": errs,
        }
        report["assets"].append(entry)
        if errs:
            report["failures"].append(f"{aid}: " + "; ".join(errs))
            print(f"  FAIL {aid}: {errs}")
        else:
            print(f"  ok {aid:20} tris={tris:6d} mats={len(mats):2d} blender_size={entry['blender_size']} z=[{mn.z:.2f},{mx.z:.2f}]")
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(report, fh, indent=1)
    print(f"\nREIMPORT {'OK' if not report['failures'] else 'FAILED'}: {len(report['assets'])} GLBs re-imported, "
          f"{len(report['failures'])} failure(s) -> {OUT}")
    if report["failures"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
