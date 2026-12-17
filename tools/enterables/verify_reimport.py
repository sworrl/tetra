"""Blender re-import verification for the Tetra Walk-In Kit.

    blender --background --factory-startup --python tools/enterables/verify_reimport.py -- [--out PATH]

Re-imports every GLB listed in the enterables manifest into a clean Blender
scene and checks: node names (root / Structure / Roof / Furniture / Decor /
Door_*), triangle counts, world-space bounds vs the manifest footprint, door
hinge origins + exported rest yaw, material names and embedded images.
Writes a JSON report (default .tools/enterables-preview/reimport_report.json).
"""
from __future__ import annotations

import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

TOOL_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOL_DIR.parents[1]
BASE = REPO_ROOT / "godot" / "assets" / "models" / "buildings" / "enterables"
MANIFEST = BASE / "manifest.json"


def authoring(p):
    """Blender Z-up -> authoring/Godot (+Y up, +Z front)."""
    return (p[0], p[2], -p[1])


def main():
    argv = sys.argv
    argv = argv[argv.index("--") + 1:] if "--" in argv else []
    out = REPO_ROOT / ".tools" / "enterables-preview" / "reimport_report.json"
    if "--out" in argv:
        out = Path(argv[argv.index("--out") + 1])
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    report = {"tool": "Blender %s glTF importer (bpy.ops.import_scene.gltf)" % bpy.app.version_string,
              "assets": [], "all_ok": True}

    for asset in manifest["assets"]:
        path = BASE / asset["file"]
        bpy.ops.wm.read_factory_settings(use_empty=True)
        bpy.ops.import_scene.gltf(filepath=str(path))
        objs = list(bpy.context.scene.objects)
        meshes = [o for o in objs if o.type == "MESH"]
        names = {o.name: o for o in objs}

        tris = 0
        mins = [1e9, 1e9, 1e9]
        maxs = [-1e9, -1e9, -1e9]
        for o in meshes:
            me = o.data
            me.calc_loop_triangles()
            tris += len(me.loop_triangles)
            for v in me.vertices:
                w = o.matrix_world @ v.co
                a = authoring(w)
                for i in range(3):
                    mins[i] = min(mins[i], a[i])
                    maxs[i] = max(maxs[i], a[i])
        mats = sorted({m.name for o in meshes for m in o.data.materials if m})
        images = sorted({i.name for i in bpy.data.images if i.type == "IMAGE" and i.size[0] > 0})

        rec = {
            "id": asset["id"],
            "file": asset["file"],
            "kind": "building" if asset["category"] == "enterable_building" else "prop",
            "mesh_objects": sorted(o.name for o in meshes),
            "node_names": sorted(o.name for o in objs),
            "triangles_manifest": asset["triangles"],
            "triangles_reimported": tris,
            "triangles_match": tris == asset["triangles"],
            "bounds_reimported": {"min": [round(v, 3) for v in mins], "max": [round(v, 3) for v in maxs]},
            "material_count": len(mats),
            "materials_subset_of_manifest": set(mats).issubset(set(asset.get("materials", [])) | set(manifest.get("textures", [])) | set(asset.get("materials", []))),
            "materials_unexpected": sorted(set(mats) - set(asset.get("materials", []))),
            "embedded_images_decoded": len(images),
            "checks": {},
        }
        checks = rec["checks"]
        ok = True

        def chk(name, cond):
            nonlocal ok
            checks[name] = bool(cond)
            if not cond:
                ok = False

        chk("triangles_match", tris == asset["triangles"])
        chk("has_mesh_objects", len(meshes) > 0)
        chk("materials_loaded", len(mats) == asset.get("material_count", len(mats)) and set(mats).issubset(set(asset.get("materials", []))))
        chk("embedded_images_decoded", len(images) >= asset.get("texture_count", 0) and (asset.get("texture_count", 0) == 0 or len(images) > 0))

        if asset["category"] == "enterable_building":
            for n in ["Structure", "Roof", "Furniture", "Decor"]:
                chk("node_%s_present" % n, n in names and names[n].type == "MESH")
            chk("door_count", sum(1 for o in objs if o.name.startswith("Door_")) == len(asset["doors"]))
            bmin = asset["bounds"]["min"]
            bmax = asset["bounds"]["max"]
            tol = 0.02
            chk("bounds_match_manifest", all(abs(mins[i] - bmin[i]) <= tol and abs(maxs[i] - bmax[i]) <= tol for i in range(3)))
            # door hinge + rest pose + local leaf extents
            door_results = []
            for d in asset["doors"]:
                o = names.get(d["node"])
                if o is None or o.type != "MESH":
                    chk("door_%s_present" % d["node"], False)
                    continue
                mw = o.matrix_world
                loc = authoring(mw.translation)
                yaw = math.degrees(math.atan2(mw[1][0], mw[0][0]))
                if yaw > 180:
                    yaw -= 360
                if yaw < -180:
                    yaw += 360
                xs = [v.co.x for v in o.data.vertices]
                ys = [v.co.y for v in o.data.vertices]
                hinge_ok = all(abs(loc[i] - d["hinge_position"][i]) <= 0.006 for i in range(3))
                yaw_ok = abs((yaw - d["rest_yaw_deg"] + 180) % 360 - 180) <= 0.2
                # Blender local Z is the leaf height (authoring +Y); local Y is thickness.
                leaf_ok = abs(min(xs) - 0.012) <= 0.01 and abs(max(xs) - (d["width_m"] - 0.012)) <= 0.02
                zs_bl = [v.co.z for v in o.data.vertices]
                leaf_ok = leaf_ok and abs(min(zs_bl) - 0.0) <= 0.02 and abs(max(zs_bl) - d["height_m"]) <= 0.06
                door_results.append({"node": d["node"], "reimported_hinge_position": [round(v, 3) for v in loc],
                                     "expected_hinge_position": d["hinge_position"],
                                     "reimported_rest_yaw_deg": round(yaw, 2), "expected_rest_yaw_deg": d["rest_yaw_deg"],
                                     "local_leaf_x_range": [round(min(xs), 3), round(max(xs), 3)],
                                     "local_leaf_height_range": [round(min(zs_bl), 3), round(max(zs_bl), 3)],
                                     "hinge_origin_ok": hinge_ok, "rest_yaw_ok": yaw_ok, "leaf_extent_ok": leaf_ok})
                chk("door_%s_hinge_and_pose" % d["node"], hinge_ok and yaw_ok and leaf_ok)
            rec["doors"] = door_results
        else:
            chk("single_mesh_object", len(meshes) == 1)
            size = [round(maxs[i] - mins[i], 2) for i in range(3)]
            msize = asset["size"]
            chk("size_match_manifest (<=0.03m)", all(abs(size[i] - [msize["width"], msize["height"], msize["depth"]][i]) <= 0.03 for i in range(3)))
            rec["size_reimported"] = {"width": size[0], "height": size[1], "depth": size[2]}
        rec["ok"] = ok
        rec["checks"] = checks
        if not ok:
            report["all_ok"] = False
        report["assets"].append(rec)
        print("[reimport] %-26s tris %5d/%5d  ok=%s" % (asset["id"], tris, asset["triangles"], ok))
        if not ok:
            print("   failed checks:", [k for k, v in checks.items() if not v])

    report["assets_total"] = len(report["assets"])
    report["assets_ok"] = sum(1 for a in report["assets"] if a["ok"])
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("reimport report:", out, "| all_ok =", report["all_ok"])
    sys.exit(0 if report["all_ok"] else 1)


if __name__ == "__main__":
    main()
