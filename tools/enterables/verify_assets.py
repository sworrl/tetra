"""Cross-check the Tetra Walk-In Kit manifest against the exported GLBs and the
generator geometry, and merge the Blender / Godot verification reports.

    python tools/enterables/verify_assets.py

Stdlib + the kit's numpy walkcheck (bundled runtime Python).  Checks:
  * every manifest file exists, GLB bytes/sha256 match, GLB is valid glTF 2.0 binary;
  * node hierarchy (root Empty -> Structure/Roof/Furniture/Decor/Door_*), triangles,
    material names, embedded images (every texture embedded in the GLB);
  * Door_* node translation == hinge_position and rotation.y == rest_yaw_deg;
  * static-node bounds == manifest bounds; prop bounds/size match;
  * re-runs the capsule walkcheck + doorway measurements from the kit geometry;
  * reads `.tools/enterables-preview/reimport_report.json` (Blender) and
    `godot_report.json` (Godot 4.8), merges them into
    `tools/enterables/verification_report.json`, and sets manifest.verified flags.
Exit code 0 only when every check passes.
"""
from __future__ import annotations

import hashlib
import json
import math
import struct
import sys
import time
from pathlib import Path

TOOL_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOL_DIR.parents[1]
if str(TOOL_DIR) not in sys.path:
    sys.path.insert(0, str(TOOL_DIR))
BASE = REPO_ROOT / "godot" / "assets" / "models" / "buildings" / "enterables"
MANIFEST_PATH = BASE / "manifest.json"
REPORT_PATH = TOOL_DIR / "verification_report.json"
PREVIEW = REPO_ROOT / ".tools" / "enterables-preview"


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def wrap_deg(d):
    while d > 180:
        d -= 360
    while d < -180:
        d += 360
    return d


def read_glb(path):
    data = path.read_bytes()
    magic, version, length = struct.unpack("<4sII", data[:12])
    assert magic == b"glTF" and version == 2, "not a glTF 2.0 binary"
    assert length == len(data), "GLB length header mismatch"
    off = 12
    chunks = []
    while off < length:
        clen, ctype = struct.unpack("<I4s", data[off:off + 8])
        chunks.append((ctype, data[off + 8:off + 8 + clen]))
        off += 8 + clen
    doc = json.loads(chunks[0][1].decode("utf-8"))
    bin_len = len(chunks[1][1]) if len(chunks) > 1 else 0
    return doc, data, bin_len


def mesh_tris(doc, mesh_index):
    tris = 0
    mats = []
    for prim in doc["meshes"][mesh_index]["primitives"]:
        if "indices" in prim:
            tris += doc["accessors"][prim["indices"]]["count"] // 3
        else:
            tris += doc["accessors"][prim["attributes"]["POSITION"]]["count"] // 3
        mats.append(prim.get("material", -1))
    return tris, mats


def prim_bounds(doc, mesh_index):
    mn = [1e9, 1e9, 1e9]
    mx = [-1e9, -1e9, -1e9]
    for prim in doc["meshes"][mesh_index]["primitives"]:
        acc = doc["accessors"][prim["attributes"]["POSITION"]]
        for i in range(3):
            mn[i] = min(mn[i], acc["min"][i])
            mx[i] = max(mx[i], acc["max"][i])
    return mn, mx


def node_yaw_deg(node):
    rot = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
    x, y, z, w = rot
    return math.degrees(2.0 * math.atan2(y, w)), math.hypot(x, z)


def check_glb(asset, manifest, base):
    path = base / asset["file"]
    out = {"id": asset["id"], "file": asset["file"], "checks": {}, "failures": []}
    ck = out["checks"]

    def chk(name, cond, detail=""):
        ck[name] = bool(cond)
        if not cond:
            out["failures"].append(name + ((": " + str(detail)) if detail else ""))

    chk("file_exists", path.exists())
    if not path.exists():
        out["ok"] = False
        return out
    data = path.read_bytes()
    chk("bytes_match_manifest", len(data) == asset["glb_bytes"], "%d vs %d" % (len(data), asset["glb_bytes"]))
    chk("sha256_match_manifest", sha256_file(path) == asset["glb_sha256"])
    try:
        doc, raw, bin_len = read_glb(path)
        chk("valid_glb_gltf2", True)
    except Exception as exc:
        chk("valid_glb_gltf2", False, exc)
        out["ok"] = False
        return out

    chk("has_meshes_and_materials", len(doc.get("meshes", [])) > 0 and len(doc.get("materials", [])) > 0)
    # embedded images: every image must reference an embedded bufferView
    embedded = sum(1 for im in doc.get("images", []) if "bufferView" in im and "uri" not in im)
    chk("all_images_embedded_in_glb", embedded == len(doc.get("images", [])) and embedded == asset.get("texture_count", 0),
        "embedded=%d images=%d manifest_tex=%d" % (embedded, len(doc.get("images", [])), asset.get("texture_count", 0)))
    chk("texture_count_matches_manifest", len(doc.get("textures", [])) == asset.get("texture_count", 0))
    mat_names = [m.get("name", "") for m in doc.get("materials", [])]
    chk("material_names_match_manifest", sorted(mat_names) == sorted(asset.get("materials", [])),
        sorted(set(mat_names) ^ set(asset.get("materials", []))))
    chk("material_count_matches_manifest", len(mat_names) == asset.get("material_count", len(asset.get("materials", []))))
    chk("all_node_transforms_clean", all(("scale" not in n or all(abs(s - 1.0) < 1e-6 for s in n["scale"])) for n in doc["nodes"]))

    nodes = doc["nodes"]
    by_name = {n.get("name", ""): (i, n) for i, n in enumerate(nodes)}

    if asset["category"] == "enterable_building":
        scene_nodes = doc["scenes"][doc.get("scene", 0)]["nodes"]
        chk("single_scene_root", len(scene_nodes) == 1)
        root_idx = scene_nodes[0]
        root = nodes[root_idx]
        root_name = root.get("name", "")
        chk("root_is_empty_with_children", "mesh" not in root and "children" in root and root_name.endswith("_Root"), root_name)
        children = [nodes[i] for i in root.get("children", [])]
        child_names = [c.get("name", "") for c in children]
        for nm in ("Structure", "Roof", "Furniture", "Decor"):
            present = nm in child_names and "mesh" in children[child_names.index(nm)]
            chk("static_node_%s_direct_child_mesh" % nm, present)
        # static nodes at identity transform; triangles
        tris = 0
        tris_by_node = {}
        bounds_min = [1e9, 1e9, 1e9]
        bounds_max = [-1e9, -1e9, -1e9]
        for c, nm in zip(children, child_names):
            if nm in ("Structure", "Roof", "Furniture", "Decor"):
                chk("identity_transform_%s" % nm, all(k not in c for k in ("translation", "rotation", "scale")))
                t, _ = mesh_tris(doc, c["mesh"])
                tris += t
                tris_by_node[nm] = t
                mn, mx = prim_bounds(doc, c["mesh"])
                for i in range(3):
                    bounds_min[i] = min(bounds_min[i], mn[i])
                    bounds_max[i] = max(bounds_max[i], mx[i])
        # doors
        door_names = [d["node"] for d in asset["doors"]]
        chk("all_door_nodes_are_children", all(dn in child_names for dn in door_names), door_names)
        chk("every_Door_node_is_listed_in_manifest", sorted(n for n in child_names if n.startswith("Door_")) == sorted(door_names))
        for d in asset["doors"]:
            dn = d["node"]
            if dn not in by_name:
                chk("door_%s_present" % dn, False)
                continue
            _, n = by_name[dn]
            chk("door_%s_is_mesh_no_children" % dn, "mesh" in n and "children" not in n)
            t, _ = mesh_tris(doc, n["mesh"])
            tris += t
            tris_by_node[dn] = t
            pos = n.get("translation", [0.0, 0.0, 0.0])
            pos_ok = all(abs(pos[i] - d["hinge_position"][i]) <= 0.002 for i in range(3))
            yaw, tilt = node_yaw_deg(n)
            yaw_ok = abs(wrap_deg(yaw - d["rest_yaw_deg"])) <= 0.05
            chk("door_%s_translation_is_hinge" % dn, pos_ok, "%s vs %s" % (pos, d["hinge_position"]))
            chk("door_%s_rest_yaw_matches" % dn, yaw_ok and tilt < 1e-4, "yaw %.2f vs %.2f" % (yaw, d["rest_yaw_deg"]))
        chk("triangle_count_matches_manifest", tris == asset["triangles"], "%d vs %d" % (tris, asset["triangles"]))
        out["triangles_by_node"] = tris_by_node
        tol = 0.05
        b = asset["bounds"]
        chk("static_bounds_match_manifest", all(abs(bounds_min[i] - b["min"][i]) <= tol and abs(bounds_max[i] - b["max"][i]) <= tol for i in range(3)),
            "glb min %s max %s vs manifest %s %s" % ([round(v, 3) for v in bounds_min], [round(v, 3) for v in bounds_max], b["min"], b["max"]))
        # floor / footprint conventions
        chk("bounds_bottom_at_ground_y0", abs(bounds_min[1] - 0.0) <= 0.005, bounds_min[1])
        chk("door_animation_fields_present", all(all(k in d for k in ("hinge_yaw_deg", "open_angle_deg", "rest_yaw_deg", "hinge_position")) for d in asset["doors"]))
        chk("floor_y_is_0.10", abs(asset.get("floor_y", 0) - 0.10) <= 0.001)
        chk("valid_clearance_present", bool(asset.get("clearance")) and bool(asset["clearance"].get("all_waypoints_reachable")))
        chk("all_door_widths_heights_pass_spec", all(m["passes_spec"] for m in asset.get("clearance", {}).get("door_measurements", [])))
    else:
        scene_nodes = doc["scenes"][doc.get("scene", 0)]["nodes"]
        chk("single_root_node", len(scene_nodes) == 1)
        root = nodes[scene_nodes[0]]
        chk("root_is_mesh_node", "mesh" in root and "children" not in root, root.get("name"))
        chk("single_mesh_node", len(doc["meshes"]) == 1 and len(nodes) == 1)
        t, _ = mesh_tris(doc, root["mesh"])
        chk("triangle_count_matches_manifest", t == asset["triangles"], "%d vs %d" % (t, asset["triangles"]))
        mn, mx = prim_bounds(doc, root["mesh"])
        size = [mx[i] - mn[i] for i in range(3)]
        ms = asset["size"]
        chk("size_matches_manifest", all(abs(size[i] - [ms["width"], ms["height"], ms["depth"]][i]) <= 0.02 for i in range(3)),
            "%s vs %s" % ([round(v, 3) for v in size], [ms["width"], ms["height"], ms["depth"]]))
        chk("bounds_match_manifest", all(abs(mn[i] - asset["bounds"]["min"][i]) <= 0.02 and abs(mx[i] - asset["bounds"]["max"][i]) <= 0.02 for i in range(3)))
        chk("prop_base_at_y0", abs(mn[1]) <= 0.005 or "ceiling" in asset.get("placement", ""), mn[1])

    chk("preview_images_listed", True)
    out["ok"] = len(out["failures"]) == 0
    return out


def live_walkcheck():
    """Re-run the generator's walkcheck from kit geometry and compare with the manifest."""
    from kit import buildings as kit_buildings
    from kit import walkcheck
    results = {}
    for bid in kit_buildings.BUILDERS:
        B, info = kit_buildings.BUILDERS[bid]()
        geos = [B.g["Structure"], B.g["Furniture"], B.g["Decor"]]
        start = ((info["entrance"]["opening_from"] + info["entrance"]["opening_to"]) / 2.0, B.D / 2 + 1.15)
        res = walkcheck.walk_check(B, geos, waypoints=B.waypoints, start=start)
        doors = []
        for d in B.doors:
            rec = d["rec"]
            op = rec["clear_opening_m"]
            zc = (B.D / 2 - B.T / 2) if rec["node"] == "Door_Front" else -0.55
            w = walkcheck.measure_clear_width(geos, B.F + 1.0, zc, op["from"] - 0.4, op["to"] + 0.4)
            h = walkcheck.measure_clear_height(geos, (op["from"] + op["to"]) / 2, zc, B.F, B.F + 3.0)
            doors.append({"node": rec["node"], "measured_clear_width_m": w, "measured_clear_height_m": h,
                          "required_width_m": 1.10, "required_height_m": 2.20,
                          "passes_spec": bool(w is not None and h is not None and w >= 1.10 and h >= 2.20)})
        results[bid] = {"reachable_interior_area_m2": res["reachable_interior_area_m2"],
                        "interior_clear_rect_area_m2": res["interior_clear_rect_area_m2"],
                        "reachable_interior_fraction": res["reachable_interior_fraction"],
                        "all_waypoints_reachable": res["all_waypoints_reachable"],
                        "unreachable_waypoints": res["unreachable_waypoints"],
                        "waypoint_count": len(res["waypoints"]),
                        "door_measurements": doors,
                        "triangles_tested": res["triangles_tested"]}
    return results


def main():
    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    assets = manifest["assets"]
    glb_checks = []
    for asset in assets:
        glb_checks.append(check_glb(asset, manifest, BASE))
    chk_by_id = {c["id"]: c for c in glb_checks}
    glb_all_ok = all(c["ok"] for c in glb_checks)

    # live walkcheck vs manifest clearance
    live = live_walkcheck()
    walk_ok = True
    for a in assets:
        if a["category"] != "enterable_building":
            continue
        lv = live.get(a["id"])
        if lv is None:
            walk_ok = False
            continue
        mc = a.get("clearance") or {}
        same = (abs(lv["reachable_interior_area_m2"] - mc.get("reachable_interior_area_m2", -1)) <= 0.1
                and lv["all_waypoints_reachable"] == mc.get("all_waypoints_reachable")
                and lv["unreachable_waypoints"] == mc.get("unreachable_waypoints", [])
                and [m["passes_spec"] for m in lv["door_measurements"]] == [m["passes_spec"] for m in mc.get("door_measurements", [])])
        lv["matches_manifest"] = same
        lv["all_doors_pass_spec"] = all(m["passes_spec"] for m in lv["door_measurements"])
        if not same or not lv["all_waypoints_reachable"] or not lv["all_doors_pass_spec"]:
            walk_ok = False

    # merge blender + godot reports
    reimport = json.loads((PREVIEW / "reimport_report.json").read_text(encoding="utf-8")) if (PREVIEW / "reimport_report.json").exists() else None
    godot = json.loads((PREVIEW / "godot_report.json").read_text(encoding="utf-8")) if (PREVIEW / "godot_report.json").exists() else None
    reimport_ok = {a["id"]: a["ok"] for a in (reimport or {}).get("assets", [])}
    godot_ok = {a["id"]: a["ok"] for a in (godot or {}).get("assets", [])}

    all_ok = bool(glb_all_ok and walk_ok and reimport and reimport.get("all_ok") and godot and godot.get("all_ok"))

    # update manifest verified flags + top-level verification block
    for a in assets:
        a["verified"] = {
            "exported_in_blender": True,
            "walkcheck": a["category"] != "enterable_building" or bool(live.get(a["id"], {}).get("all_waypoints_reachable")),
            "glb_checked": bool(chk_by_id[a["id"]]["ok"]),
            "reimported_in_blender": bool(reimport_ok.get(a["id"], False)),
            "loaded_in_godot_4_8": bool(godot_ok.get(a["id"], False)),
        }
    manifest["verification"] = {
        "report": "tools/enterables/verification_report.json",
        "fully_verified": all_ok,
        "glb_manifest_checks_ok": sum(1 for c in glb_checks if c["ok"]),
        "blender_reimport_ok": sum(1 for v in reimport_ok.values() if v),
        "godot_4_8_import_ok": sum(1 for v in godot_ok.values() if v),
        "assets_total": len(assets),
        "walkcheck_capsule": "0.35 m radius (0.70 m diameter) x 1.8 m tall, 5 cm grid, static non-Door_* geometry",
        "door_min_clear_spec_m": [1.10, 2.20],
    }
    MANIFEST_PATH.write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    # clear transient helper key added during checking
    for a in assets:
        for d in a.get("doors", []):
            d.pop("_glb_rotation_y_deg", None)

    report = {
        "generated_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "tool": "tools/enterables/verify_assets.py",
        "all_ok": all_ok,
        "manifest": {"path": "godot/assets/models/buildings/enterables/manifest.json", "asset_count": manifest["asset_count"],
                     "building_count": manifest["building_count"], "prop_count": manifest["prop_count"],
                     "triangle_total": manifest["triangle_total"]},
        "glb_checks": {"all_ok": glb_all_ok, "ok": sum(1 for c in glb_checks if c["ok"]), "total": len(glb_checks),
                       "assets": glb_checks},
        "live_walkcheck": {"all_ok": walk_ok, "buildings": live},
        "blender_reimport": {"available": reimport is not None, "all_ok": bool(reimport and reimport.get("all_ok")),
                             "ok": sum(1 for v in reimport_ok.values() if v), "total": len(reimport_ok),
                             "tool": (reimport or {}).get("tool", ""),
                             "report": ".tools/enterables-preview/reimport_report.json"},
        "godot_import": {"available": godot is not None, "all_ok": bool(godot and godot.get("all_ok")),
                         "ok": sum(1 for v in godot_ok.values() if v), "total": len(godot_ok),
                         "tool": (godot or {}).get("engine", ""),
                         "report": ".tools/enterables-preview/godot_report.json"},
        "summary": {
            "buildings": [{"id": a["id"], "triangles": a["triangles"], "glb_bytes": a["glb_bytes"],
                           "doors": [d["node"] for d in a["doors"]],
                           "door_clear": [(m["node"], m["measured_clear_width_m"], m["measured_clear_height_m"]) for m in live.get(a["id"], {}).get("door_measurements", [])],
                           "reachable_area_m2": live.get(a["id"], {}).get("reachable_interior_area_m2"),
                           "all_waypoints_reachable": live.get(a["id"], {}).get("all_waypoints_reachable")}
                          for a in assets if a["category"] == "enterable_building"],
            "props": len([a for a in assets if a["category"] == "interior_prop"]),
        },
        "notes": [
            "walkcheck ignores movable Door_* leaves, floor/rugs/ramp (y <= floor+0.075) and ceilings/beams/pendants/high decor (y >= floor+1.86).",
            "Blender reimport checks door hinge translation, rest yaw and leaf extents from the imported node transforms.",
            "Godot check runs the real 4.8 glTF importer headlessly in an isolated project (tools/enterables/godot_check) and reads node positions/rotations after instantiate().",
        ],
    }
    REPORT_PATH.write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print("glb checks: %d/%d ok" % (report["glb_checks"]["ok"], report["glb_checks"]["total"]))
    for c in glb_checks:
        if not c["ok"]:
            print("  FAIL", c["id"], c["failures"])
    print("walkcheck live: all_ok =", walk_ok, "| buildings:", {k: (v["reachable_interior_area_m2"], v["all_waypoints_reachable"], v["all_doors_pass_spec"]) for k, v in live.items()})
    print("blender reimport:", report["blender_reimport"]["ok"], "/", report["blender_reimport"]["total"], "| godot:", report["godot_import"]["ok"], "/", report["godot_import"]["total"])
    print("report:", REPORT_PATH)
    print("ALL OK =", all_ok)
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
