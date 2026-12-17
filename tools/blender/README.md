# Blender tooling — RecloySo submission pipeline

Reproducible curation/export/validation pipeline for the RecloySo `.blend` submissions →
Godot-ready binary glTF, the `manifest.json` catalogue and the `layouts/quarter.json` town quarter.
Built and verified with the portable **Blender 5.3.1** and **Godot 4.8** under `.tools/`
(`.tools/blender/blender-5.3.1-windows-x64/blender.exe`, `.tools/godot/Godot_v4.8-stable_win64_console.exe`).

All scripts are run from the repository root. Full provenance, per-asset notes and caveats live in
[`docs/SUBMISSIONS.md`](../../docs/SUBMISSIONS.md).

## TL;DR — regenerate and validate

```powershell
$blender = ".tools/blender/blender-5.3.1-windows-x64/blender.exe"
$python  = "python"   # any Python 3.10+; the bundled runtime works too

# 1. Export all 17 GLBs + manifest.json from assets/source/submissions/recloyso -> godot/.../recloyso
& $blender --background --factory-startup --python tools/blender/export_recloyso.py

# 2. (optional) refresh the dev terrain cache from a running Rust gateway
& $python tools/blender/fetch_terrain_cache.py

# 3. Rebuild + validate layouts/quarter.json (hand-authored plan lives in build_quarter_layout.py)
& $python tools/blender/build_quarter_layout.py

# 4. Validate manifest <-> GLB bytes <-> layout (pure Python, also checks source sha256)
& $python tools/blender/validate_recloyso.py

# 5. Independent checks: Blender re-import, and Godot 4.8 import/load
& $blender --background --factory-startup --python tools/blender/verify_glb_import.py
# Godot: copy the GLBs + manifest to an isolated project and run --import, then a load script; see docs section 6.
```

Expected: `17 assets / 170803 tris / 16 placements / 0 overlaps / 0 spawn violations`; 5 accepted
warnings (3 kept props hidden deep inside buildings, 2 terrain-relief notes).

## Files

| Script | Runs in | Purpose |
|---|---|---|
| `export_recloyso.py` | Blender 5.3.1 background | **Main exporter.** Asset catalogue (`ASSETS`) + exclusions (`EXCLUDED`); opens each source `.blend`, selects objects (root groups / collection / whole scene), unhides the artist's hidden collections, strips non-mesh/helper objects, evaluates modifiers, bakes world transforms, merges to one mesh, substitutes the fallback palette, recentres to bottom-centre, exports `.glb`, parses the GLB back for exact stats and writes `manifest.json`. `--only id1,id2` for a partial rebuild, `--list`, `--no-manifest`, `--blend-dir`, `--out-dir`. |
| `recloyso_palette.py` | either | Curated material-name → flat PBR fallback palette (sRGB hex → linear, roughness/metallic/emission), plus `HIDDEN_MATERIALS` / `CONTROL_PREFIXES`. **Required because the submitted `.blend` files reference external textures that were not supplied** — see docs. |
| `build_quarter_layout.py` | pure Python | Hand-authored placement plan (`PLAN`) → yaw computation, OBB footprint packing (SAT, 0.8 m gap), spawn clearance for `(-40,-140)` and `(-55,-124.65)`, kept-prop clearance, terrain sampling, reports and writes `layouts/quarter.json`. `--dry-run` validates only; `--scan <asset-id>` finds flat spots for a footprint; `--terrain-cache` path. |
| `validate_recloyso.py` | pure Python | Independent pack validation: manifest schema/hashes/sizes, GLB structure (single node/mesh, POSITION+NORMAL+indices, no images/textures/animations/cameras, identity transform, accessor bounds vs manifest, triangle/vertex/material counts), Y-up + bottom-centre pivots, source sha256, every GLB listed, layout schema + full re-validation of overlaps/spawn/props/terrain, recommended-yaw sanity. Exit code 1 on failure. |
| `verify_glb_import.py` | Blender 5.3.1 background | Re-imports every GLB into a clean scene and compares mesh/material/triangle counts + world bounds with the manifest (Blender Z-up mapping); writes `.tools/recloyso-preview/reimport-report.json`. |
| `inspect_recloyso.py` | Blender 5.3.1 background | Read-only inventory of every `.blend`: scenes, objects (type, parents, collections, dimensions, world bounds, evaluated triangles, modifiers, materials), images (packed/size), materials, orphans → `.tools/recloyso-inspect/*.json`. |
| `analyze_recloyso.py` | Blender 5.3.1 background | Deeper hierarchy: top-level root groups (descendant count, triangles, bbox, world-space geometry fingerprint to spot duplicates), EMPTY collection-instance targets, per-material node/link analysis → `*.groups.json`. |
| `summarize_recloyso_inspect.py` | pure Python | Compact text summary of `inspect_recloyso.py` JSON output. |
| `render_preview.py` | Blender 5.3.1 background | Quick EEVEE previews (for curation/QA, output to `.tools/`, never committed). Renders a source scene (`--blend`, `--scene`, optional `--roots` / `--collection`, or `--camera auto`) or an exported GLB (`--glb`), with optional fallback-palette application and ground plane. |
| `fetch_terrain_cache.py` | pure Python | Fetches `/api/godot/chunks/Innangaard/{cx}/{cy}` over a box around the quarter and writes the dev-only `.tools/recloyso-terrain.json` cache used for relief reporting/validation. |

Outputs are written to `godot/assets/models/buildings/recloyso/` (GLBs, `manifest.json`,
`layouts/quarter.json`). Intermediate/preview evidence goes to `.tools/` (git-ignored).

## Conventions

- **Units/orientation:** 1 Blender unit = 1 m. Standard glTF export with `export_yup=True`:
  glTF/Godot **+Y up**. The artist's buildings face **−Y in Blender**, which maps to **+Z** in
  glTF — so every prefab's **front is local +Z**. Layout yaw is Godot `rotation.y` in degrees
  (`0 = +Z, 90 = +X, 180 = −Z, −90 = −X`; the client applies `root.rotation.y = deg_to_rad(yaw_deg)`).
- **Pivot:** bottom-centre — footprint centred on X/Z, lowest point at **Y = 0** (the client sinks
  placements 0.12 m). Single documented exception: `sport-arena`, whose pivot is its main
  floor/base ring (source Z = −4 m) because two stair flights continue 5 m lower; `bounds.min.y =
  −5.0`. Both the exporter (`ground_ref_z` in the asset def) and validator know about it.
- **One merged mesh per prefab:** multi-material primitives, modifiers applied, transforms baked.
  No lights/cameras/empties/animations/textures. Node identity transform.
- **Helpers dropped:** non-mesh objects, render-hidden objects, `CTRL_*` names, objects whose
  materials are all `hidden_material`, and empty evaluated meshes. Note: zero-*original*-polygon
  meshes are **not** dropped if a modifier (e.g. Skin on the awning wires) generates geometry.
- **Source collections hidden by the artist** (the whole house/office set in `House models1.blend`
  is eye-hidden) are un-hidden in memory before selection; the `.blend` is never saved.
- **Materials:** the submissions reference external images that were not included. Source material
  names are preserved, but each becomes a fresh Principled material from `recloyso_palette.py`
  (base colour, roughness, metallic, optional emission). No UVs are exported (no textures). See
  `manifest.json → texture_policy`, `assets[].materials` and docs §2.

## Adding / changing an asset

1. Add an entry to `ASSETS` in `export_recloyso.py`:
   ```python
   {
     "id": "my-new-building",            # stable lowercase slug
     "name": "My New Building",
     "category": "residential",          # landmark | civic | residential | ...
     "file": "my-new-building.glb",      # relative to the manifest/pack directory
     "source_blend": "House models1.blend",
     "source_scene": "House Models Collections",
     "select": {"kind": "roots", "names": ["Some Root obj"]},   # or collection / all
     "tags": [...],
     "description": "...",
     # optional: "object_material_overrides": {"Obj": {0: "Material Name"}},
     #           "default_material": "Dome Frame Material",
     #           "ground_ref_z": -4.0, "pivot_note": "..."
   }
   ```
   `select` kinds: `roots` (root object(s) + all descendants), `collection` (whole collection tree
   + descendants), `all` (every mesh in the scene).
2. Add any new material names to `PALETTE` in `recloyso_palette.py` (unknown names fall back to a
   name heuristic; the validator warns about heuristic use).
3. Re-run the export, then update `PLAN` in `build_quarter_layout.py` for placement (or add the
   asset id to `quarter.json → not_placed` via `write_layout` if catalog-only) and re-run
   `build_quarter_layout.py` + `validate_recloyso.py`.
4. Update `EXPECTED_ASSET_COUNT` / `EXPECTED_TRIANGLES` / `EXPECTED_PLACEMENTS` at the top of
   `validate_recloyso.py` and `docs/SUBMISSIONS.md`.

If the artist supplies the original textures: load/resolve the images before export (pack them or
point to the supplied files), keep UVs (`export_texcoords=True`), skip the palette substitution for
resolved materials, and set `export_image_format="AUTO"`/`"WEBP"`; the rest of the pipeline
(selection, pivots, manifest GLB stats, layout, validation) is unchanged.

## Layout plan & checks (`build_quarter_layout.py`)

- `PLAN` is the single source of truth for placements: `{asset_id, x, z, yaw_deg | facing, role}`.
  The checked-in plan uses explicit yaw values so footprints are axis-aligned rectangles; the
  `facing` form computes `yaw = atan2(fx-x, fz-z)` from a target point.
- `SPAWN_POINTS = [(-40,-140), (-55,-124.65), (-55,-123.23)]`, `SPAWN_CLEAR_RADIUS = 8.0` (exact OBB
  distance). `-40,-140` is the gateway anchor (what the Godot client's default `--spawn=auto` uses);
  the other two are rolled-character ("welcome") spawn samples observed in-client. The recommended
  hero-vista yaw (−110°) is composed for the anchor; a rolled spawn sits behind the west lane row and
  sees mostly European House 1, so the client uses `--spawn=welcome` for the rolled position.
- `KEPT_PROPS` = water pumps / street lamps / cypress trees near the quarter that the Godot client
  keeps when it hides worldgen houses inside the clear radius. `PROP_CLEAR_RADIUS = 1.2 m`; props
  deeper than 1 m inside a footprint are reported as warnings (hidden by geometry), props on an
  edge are errors.
- Overlap = yaw-rotated OBB SAT with a **0.8 m gap margin** (`--gap`). Overlaps, spawn and prop-edge
  violations are hard errors (exit 1, no JSON written).
- Writes `layouts/quarter.json` with `name`, `description`, `anchor`, `units`,
  `coordinate_system`, `terrain` (samples + anchor height), `placements` (`asset_id, x, z, yaw_deg,
  scale, role, terrain_y, terrain_relief_m`), `not_placed`, `spawn`, `view`
  (`recommended_spawn_yaw_deg` = −110°), `layout_report` (client clear radius, warnings, checks).
  `terrain_y` / `terrain_relief_m` are gateway samples for QA only; the client snaps Y at runtime.
- The plan and its rationale are documented in `docs/SUBMISSIONS.md` §4. If the client or worldgen
  changes (spawn, kept props, terrain seed), rerun `--dry-run` and adjust `PLAN` / `KEPT_PROPS`.

## Verification notes

- `validate_recloyso.py` verifies **sha256** of every GLB against the manifest and re-derives triangle
  counts + bounds from the GLB accessors, so a manifest edited out of sync with the files fails.
- `verify_glb_import.py` is the independent Blender round-trip (catches axis/pivot/exporter issues).
- Godot check recipe (isolated project, safe to delete): copy `*.glb` + `manifest.json` to
  `.tools/recloyso-godot-check/` with a minimal `project.godot`; run
  `Godot_v4.8-stable_win64_console.exe --headless --path .tools/recloyso-godot-check --import`;
  then load each `res://models/<file>` with `ResourceLoader.load` as a `PackedScene`, instantiate
  and compare triangle count / material count / AABB against the manifest (see docs §6 for the
  observed results).
- Renders in `.tools/recloyso-preview/` are QA artefacts only and are not committed.

## Determinism

`export_recloyso.py` produces byte-stable GLBs for the same Blender version and sources (no
timestamps, no random IDs); the manifest contains no build time. Re-running the export and then
`validate_recloyso.py` re-checks all hashes; a second run was verified to reproduce identical GLB
hashes (see docs §6). Terrain values in `quarter.json` depend on the live Rust gateway seed
(`4207374`); cache the heightfield for offline reproducibility.
