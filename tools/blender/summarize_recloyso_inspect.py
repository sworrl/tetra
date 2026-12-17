"""Summarise the JSON reports produced by inspect_recloyso.py.

Usage: python tools/blender/summarize_recloyso_inspect.py .tools/recloyso-inspect
"""
import glob
import json
import os
import sys

d = sys.argv[1] if len(sys.argv) > 1 else ".tools/recloyso-inspect"
for path in sorted(glob.glob(os.path.join(d, "*.json"))):
    r = json.load(open(path, encoding="utf-8"))
    print("=" * 100)
    print(r["file"], f"({r['size_bytes']/1024:.0f} KiB)")
    for sc in r["scenes"]:
        objs = sc["objects"]
        meshes = [o for o in objs if o["type"] == "MESH"]
        print(f"-- scene {sc['name']!r}: {len(objs)} objs / {len(meshes)} meshes / {sc['evaluated_triangles_total']} tris; root objs: {len(sc['root_objects'])}")
        print("   object types:", {t: sum(1 for o in objs if o["type"] == t) for t in sorted(set(o["type"] for o in objs))})
        # group meshes by top-level ancestor
        byparent = {}
        for o in meshes:
            top = o["name"]
            pp = o["parent"]
            byparent.setdefault(pp, []).append(o)
        # print meshes sorted by tri desc
        for o in sorted(meshes, key=lambda x: -(x.get("evaluated_triangles") or 0))[:80]:
            print(f"   {o.get('evaluated_triangles', 0):>8} tris  {o['name']!r} parent={o['parent']!r} "
                  f"size={o.get('world_size')} min={o.get('world_min')} mats={len(o.get('materials', []))} mods={o.get('modifiers')}")
        if len(meshes) > 80:
            print(f"   ... +{len(meshes)-80} more meshes")
        nonmesh = [o for o in objs if o["type"] not in ("MESH",)]
        if nonmesh:
            print("   non-mesh:", [(o["type"], o["name"]) for o in nonmesh[:20]])
    print("   materials linked base color:", [(m["name"], m.get("base_color"), m.get("metallic"), m.get("roughness")) for m in r["materials"]][:6])
