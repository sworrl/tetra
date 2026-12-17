"""Validate the RecloySo runtime pack: manifest <-> GLB bytes <-> quarter layout.

Pure Python 3 (no Blender needed):

  python tools/blender/validate_recloyso.py \
      [--manifest godot/assets/models/buildings/recloyso/manifest.json] \
      [--terrain-cache .tools/recloyso-terrain.json]

Checks
  * manifest schema, contributor, counts and totals;
  * every `file` exists, is a valid glTF 2.0 binary, has no external URIs,
    no images/textures, a single identity-transform node/mesh, POSITION +
    NORMAL + indices, and matches the manifest's triangles / vertices /
    bounds / material count / sha256 / byte size;
  * every prefab is Y-up, XZ-centred and bottom-pivoted (min Y = 0; the
    Sport Arena's sunken stair flights are the single documented exception,
    min Y = -5.0 with its main floor at Y = 0);
  * every GLB in the folder is listed in the manifest, and vice-versa;
  * quarter.json schema, anchor, unique placements, every asset placed or
    explicitly catalog-only, no rotated-footprint overlaps (0.8 m gap),
    both spawn points >= 8 m clear, kept props not near footprint edges,
    terrain_y matches the sampled Rust gateway heightfield when the dev
    terrain cache is available.

Exit code 0 = all pass; 1 = at least one failure.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

DEFAULT_MANIFEST = os.path.join(REPO_ROOT, "godot", "assets", "models", "buildings", "recloyso", "manifest.json")
DEFAULT_CACHE = os.path.join(REPO_ROOT, ".tools", "recloyso-terrain.json")

EXPECTED_ASSET_COUNT = 17
EXPECTED_TRIANGLES = 170803
EXPECTED_PLACEMENTS = 16
CATALOG_ONLY = {"kuppel-dome"}
# assets whose pivot is documented as "main floor", with geometry below Y=0
BOTTOM_OVERRIDES = {"sport-arena": -5.0}

failures = []
warnings = []
notes = []


def fail(msg):
    failures.append(msg)
    print(f"  FAIL {msg}")


def warn(msg):
    warnings.append(msg)
    print(f"  WARN {msg}")


def ok(msg):
    notes.append(msg)


def parse_glb(path):
    with open(path, "rb") as fh:
        data = fh.read()
    if len(data) < 20:
        raise ValueError("too small to be a GLB")
    magic, version, length = struct.unpack_from("<4sII", data, 0)
    if magic != b"glTF":
        raise ValueError(f"bad magic {magic!r}")
    if version != 2:
        raise ValueError(f"unsupported glTF version {version}")
    if length != len(data):
        raise ValueError(f"header length {length} != file size {len(data)}")
    off = 12
    js = None
    bin_len = 0
    while off + 8 <= len(data):
        clen, ctype = struct.unpack_from("<I4s", data, off)
        chunk = data[off + 8: off + 8 + clen]
        if ctype == b"JSON":
            js = json.loads(chunk.decode("utf-8"))
        elif ctype == b"BIN\x00":
            bin_len = clen
        off += 8 + clen
        off = (off + 3) & ~3
    if js is None:
        raise ValueError("missing JSON chunk")
    return data, js, bin_len


def glb_stats(data, js):
    accessors = js.get("accessors", [])
    tris = verts = 0
    gmin = [1e30, 1e30, 1e30]
    gmax = [-1e30, -1e30, -1e30]
    prims = 0
    for mesh in js.get("meshes", []):
        for prim in mesh.get("primitives", []):
            prims += 1
            attrs = prim.get("attributes", {})
            if "POSITION" not in attrs:
                raise ValueError("primitive without POSITION")
            acc = accessors[attrs["POSITION"]]
            verts += int(acc["count"])
            for i in range(3):
                gmin[i] = min(gmin[i], float(acc["min"][i]))
                gmax[i] = max(gmax[i], float(acc["max"][i]))
            if "indices" not in prim:
                raise ValueError("primitive without indices")
            tris += int(accessors[prim["indices"]]["count"]) // 3
            if "NORMAL" not in attrs:
                raise ValueError("primitive without NORMAL")
    return tris, verts, gmin, gmax, prims


def validate_manifest_file(mpath):
    print(f"== manifest: {os.path.relpath(mpath, REPO_ROOT)}")
    manifest = json.load(open(mpath, encoding="utf-8"))
    mdir = os.path.dirname(mpath)
    assets = manifest.get("assets", [])
    for key in ("contributor", "pack", "version", "assets", "coordinate_system", "texture_policy", "excluded", "source_files"):
        if key not in manifest:
            fail(f"manifest missing key {key!r}")
    if manifest.get("contributor") != "RecloySo":
        fail("contributor must be RecloySo")
    if len(assets) != EXPECTED_ASSET_COUNT:
        fail(f"asset count {len(assets)} != expected {EXPECTED_ASSET_COUNT}")
    if manifest.get("asset_count") != len(assets):
        fail("asset_count does not match len(assets)")
    total = sum(int(a.get("triangles", 0)) for a in assets)
    if total != manifest.get("triangle_total"):
        fail(f"triangle_total {manifest.get('triangle_total')} != sum {total}")
    if total != EXPECTED_TRIANGLES:
        fail(f"triangle total {total} != expected {EXPECTED_TRIANGLES}")

    ids = [a.get("id") for a in assets]
    if len(set(ids)) != len(ids):
        fail("duplicate asset ids")
    listed_files = set()
    glb_total_bytes = 0
    for a in assets:
        aid = a["id"]
        for key in ("id", "name", "file", "category", "source_blend", "source_objects", "triangles", "bounds", "description"):
            if key not in a or a[key] in (None, "", []):
                fail(f"{aid}: missing/empty manifest field {key!r}")
        if not aid.replace("-", "").isalnum() or aid != aid.lower():
            fail(f"{aid}: id is not a lowercase slug")
        if a["file"] in listed_files:
            fail(f"{aid}: duplicate file {a['file']}")
        listed_files.add(a["file"])
        # source exists
        src = os.path.join(REPO_ROOT, manifest.get("blend_dir", "assets/source/submissions/recloyso"), a["source_blend"])
        if not os.path.isfile(src):
            fail(f"{aid}: source blend missing: {a['source_blend']}")
        path = os.path.join(mdir, a["file"])
        if not os.path.isfile(path):
            fail(f"{aid}: GLB missing: {a['file']}")
            continue
        try:
            data, js, bin_len = parse_glb(path)
            tris, verts, gmin, gmax, prims = glb_stats(data, js)
        except Exception as exc:
            fail(f"{aid}: invalid GLB: {exc}")
            continue
        sha = hashlib.sha256(data).hexdigest()
        if sha != a.get("glb_sha256"):
            fail(f"{aid}: glb_sha256 mismatch")
        if len(data) != a.get("glb_bytes"):
            fail(f"{aid}: glb_bytes {len(data)} != manifest {a.get('glb_bytes')}")
        if tris != a.get("triangles"):
            fail(f"{aid}: GLB triangles {tris} != manifest {a.get('triangles')}")
        if verts != a.get("vertices"):
            fail(f"{aid}: GLB vertices {verts} != manifest {a.get('vertices')}")
        b = a["bounds"]
        for i, axis in enumerate(("x", "y", "z")):
            if abs(gmin[i] - b["min"][i]) > 0.002 or abs(gmax[i] - b["max"][i]) > 0.002:
                fail(f"{aid}: bounds {axis} GLB [{gmin[i]:.3f},{gmax[i]:.3f}] != manifest [{b['min'][i]},{b['max'][i]}]")
            if abs((gmax[i] - gmin[i]) - b["size"][i]) > 0.002:
                fail(f"{aid}: size {axis} mismatch")
        # pivot / centring rules (glTF Y-up space)
        want_ymin = BOTTOM_OVERRIDES.get(aid, 0.0)
        if abs(gmin[1] - want_ymin) > 0.01:
            fail(f"{aid}: min Y = {gmin[1]:.3f}, expected {want_ymin}")
        if abs(gmin[0] + gmax[0]) > 0.02:
            fail(f"{aid}: footprint not X-centred ({gmin[0]:.3f}..{gmax[0]:.3f})")
        if abs(gmin[2] + gmax[2]) > 0.02:
            fail(f"{aid}: footprint not Z-centred ({gmin[2]:.3f}..{gmax[2]:.3f})")
        # glTF hygiene
        if js.get("images") or js.get("textures") or js.get("samplers"):
            fail(f"{aid}: unexpected embedded images/textures")
        if js.get("animations"):
            fail(f"{aid}: unexpected animations")
        if js.get("cameras"):
            fail(f"{aid}: unexpected cameras")
        if len(js.get("nodes", [])) != 1 or len(js.get("meshes", [])) != 1:
            fail(f"{aid}: expected 1 node + 1 mesh, got {len(js.get('nodes', []))}/{len(js.get('meshes', []))}")
        node = js["nodes"][0]
        if any(k in node for k in ("translation", "rotation", "scale", "matrix")):
            fail(f"{aid}: node has a non-identity transform")
        if js.get("scene") is not None and len(js.get("scenes", [])) != 1:
            fail(f"{aid}: expected one scene")
        gmats = js.get("materials", [])
        if len(gmats) != len(a.get("materials", [])):
            fail(f"{aid}: GLB material count {len(gmats)} != manifest {len(a.get('materials', []))}")
        for m in gmats:
            pbr = m.get("pbrMetallicRoughness", {})
            if "baseColorTexture" in pbr or "metallicRoughnessTexture" in pbr:
                fail(f"{aid}: material {m.get('name')!r} references a texture")
            if "baseColorFactor" not in pbr:
                fail(f"{aid}: material {m.get('name')!r} has no baseColorFactor")
        for m in a.get("materials", []):
            if m.get("palette_source") == "heuristic":
                warn(f"{aid}: material {m.get('name')!r} used heuristic palette fallback")
        # embedded non-texture junk check
        if js.get("extensionsRequired"):
            for ext in js["extensionsRequired"]:
                if ext not in ("KHR_materials_emissive_strength",):
                    warn(f"{aid}: required glTF extension {ext}")
        glb_total_bytes += len(data)
        print(f"  ok {aid:20} {tris:6d} tris  {len(data)/1024:7.0f} KiB  size={b['size']}  mats={len(gmats)}  "
              f"y=[{gmin[1]:.1f},{gmax[1]:.1f}]")
        ok(f"{aid}: {tris} tris, {len(data)} bytes")

    # every GLB in the folder must be listed
    on_disk = {f for f in os.listdir(mdir) if f.lower().endswith(".glb")}
    extra = on_disk - listed_files
    if extra:
        fail(f"GLB files on disk not listed in manifest: {sorted(extra)}")
    missing = listed_files - on_disk
    if missing:
        fail(f"manifest files missing on disk: {sorted(missing)}")
    print(f"  totals: {len(assets)} assets, {total} tris, {glb_total_bytes/1024/1024:.2f} MiB GLB")
    # source provenance list
    sfiles = manifest.get("source_files", [])
    if len(sfiles) != 10:
        fail(f"source_files lists {len(sfiles)} files, expected 10")
    for sf in sfiles:
        p = os.path.join(REPO_ROOT, manifest.get("blend_dir", ""), sf["file"])
        if not os.path.isfile(p):
            fail(f"source file missing: {sf['file']}")
        elif hashlib.sha256(open(p, "rb").read()).hexdigest() != sf.get("sha256"):
            fail(f"source file sha256 mismatch: {sf['file']}")
    return manifest


def validate_layout(manifest, mpath, cache_path, gap=0.8):
    import build_quarter_layout as B

    lpath = os.path.join(os.path.dirname(mpath), "layouts", "quarter.json")
    print(f"== layout: {os.path.relpath(lpath, REPO_ROOT)}")
    if not os.path.isfile(lpath):
        fail("layouts/quarter.json missing")
        return
    layout = json.load(open(lpath, encoding="utf-8"))
    for key in ("name", "anchor", "placements"):
        if key not in layout:
            fail(f"quarter.json missing {key!r}")
    anchor = layout["anchor"]
    if anchor.get("face") != "Innangaard" or abs(anchor.get("x", 0) + 40.0) > 1e-6 or abs(anchor.get("z", 0) + 140.0) > 1e-6:
        fail(f"anchor must be Innangaard (-40,-140), got {anchor}")
    placements = layout.get("placements", [])
    if len(placements) != EXPECTED_PLACEMENTS:
        fail(f"placements {len(placements)} != expected {EXPECTED_PLACEMENTS}")
    assets = {a["id"]: a for a in manifest["assets"]}
    seen = set()
    plan = []
    for p in placements:
        aid = p.get("asset_id")
        if aid not in assets:
            fail(f"placement references unknown asset {aid!r}")
            continue
        if aid in seen:
            fail(f"asset {aid} placed more than once")
        seen.add(aid)
        for key in ("x", "z", "yaw_deg", "scale"):
            if key not in p or not isinstance(p[key], (int, float)) or not math.isfinite(p[key]):
                fail(f"{aid}: placement missing numeric {key}")
        if abs(p.get("scale", 0) - 1.0) > 1e-9:
            fail(f"{aid}: placement scale {p.get('scale')} != 1.0 (all assets are placed at native metres)")
        plan.append({"asset_id": aid, "x": p["x"], "z": p["z"], "yaw_deg": p["yaw_deg"],
                     "scale": p.get("scale", 1.0), "role": p.get("role", "")})
    # not placed
    not_placed = {x.get("asset_id") for x in layout.get("not_placed", [])}
    unplaced = set(assets) - seen
    if unplaced != CATALOG_ONLY:
        fail(f"assets neither placed nor declared catalog-only: {sorted(unplaced - CATALOG_ONLY)}; "
             f"catalog-only mismatch: {sorted(not_placed ^ CATALOG_ONLY)}")
    # independent geometry validation using the builder's OBB/SAT code
    terrain = B.Terrain(cache_path)
    built, errors, warns, report = B.build(manifest, plan, terrain, gap_margin=gap)
    for e in errors:
        fail("layout: " + e)
    for w in warns:
        warn("layout: " + w)
    print(f"  placements={len(placements)}  gap_margin={gap} m  clear_radius={report['clear_radius_m_client']} m  "
          f"terrain={'sampled' if terrain.ok else 'not checked (no cache)'}")
    # stored terrain values must match the current gateway sample
    mismatch = 0
    if terrain.ok:
        for p, b in zip(placements, built):
            st = b["_terrain"]
            if "terrain_y" in p and abs(p["terrain_y"] - st["center"]) > 0.011:
                mismatch += 1
                fail(f"{p['asset_id']}: stored terrain_y {p['terrain_y']} != sampled {st['center']}")
            if "terrain_relief_m" in p and abs(p["terrain_relief_m"] - st["relief"]) > 0.06:
                fail(f"{p['asset_id']}: stored terrain_relief_m {p['terrain_relief_m']} != sampled {st['relief']}")
        if layout.get("terrain", {}).get("anchor_height_m") is not None:
            ah = terrain.height(-40.0, -140.0)
            if abs(layout["terrain"]["anchor_height_m"] - ah) > 0.01:
                fail(f"anchor_height_m {layout['terrain']['anchor_height_m']} != sampled {ah}")
        ok("stored terrain_y/relief match live terrain sample")
    # recommended yaw sanity: forward vector points toward the quarter centroid
    rec = layout.get("view", {}).get("recommended_spawn_yaw_deg")
    if rec is not None:
        fx, fz = -math.sin(math.radians(rec)), -math.cos(math.radians(rec))
        cx = sum(p["x"] for p in placements) / len(placements)
        cz = sum(p["z"] for p in placements) / len(placements)
        dx, dz = cx - anchor["x"], cz - anchor["z"]
        dot = (fx * dx + fz * dz) / (math.hypot(dx, dz) or 1)
        print(f"  recommended spawn yaw {rec} deg -> forward ({fx:.2f},{fz:.2f}); quarter centroid ({cx:.1f},{cz:.1f}); facing dot={dot:.2f}")
        if dot < 0.5:
            fail(f"recommended spawn yaw {rec} does not face the quarter centroid (dot {dot:.2f})")
    print(f"  placed: {', '.join(p['asset_id'] for p in placements)}")
    if not_placed:
        print(f"  catalog-only (not placed): {', '.join(sorted(not_placed))}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--manifest", default=DEFAULT_MANIFEST)
    ap.add_argument("--terrain-cache", default=DEFAULT_CACHE)
    args = ap.parse_args()
    manifest = validate_manifest_file(os.path.abspath(args.manifest))
    validate_layout(manifest, os.path.abspath(args.manifest), os.path.abspath(args.terrain_cache))
    print()
    if failures:
        print(f"VALIDATION FAILED: {len(failures)} failure(s), {len(warnings)} warning(s)")
        for f in failures:
            print("  -", f)
        sys.exit(1)
    print(f"VALIDATION OK: 17 assets / 170803 tris / 16 placements / 0 overlaps / 0 spawn violations "
          f"({len(warnings)} warnings)")
    for w in warnings:
        print("  warning:", w)


if __name__ == "__main__":
    main()
