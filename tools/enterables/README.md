# Tetra Walk-In Kit — generator & verification

Procedural generator for the **Tetra Walk-In Kit**: four genuinely walk-in, low-poly, CC0
buildings plus 25 standalone interior props, all original/generated for Tetra
(no downloaded or third-party art). Outputs live in
`godot/assets/models/buildings/enterables/`; the hand-off doc for artists and
integrators is [`docs/FREE-ASSETS.md`](../../docs/FREE-ASSETS.md).

```
tools/enterables/
├─ generate_assets.py      Blender entry point: textures → GLBs → manifest → previews → report
├─ verify_reimport.py      Blender headless re-import verification of every GLB
├─ verify_assets.py        manifest ↔ GLB cross-checks, live walkcheck, merges reports → verification_report.json
├─ run_godot_check.py      isolated Godot 4.8 import/load check runner
├─ godot_check/            tiny throwaway Godot project (project.godot, check.gd) used by the runner
├─ verification_report.json  machine-readable final verification evidence (all_ok: true)
├─ kit/
│  ├─ materials.py         material table (name → generated texture / flat PBR / emissive, tile size in metres)
│  ├─ texgen.py            pure-Pillow CC0 texture generator (run standalone with system/bundled Python)
│  ├─ mesh.py              tiny pure-Python mesh builder (Geo: boxes, bevelled boxes, prism, cylinder/lathe/sphere; world-space box UVs)
│  ├─ arch.py              Build class: thick walls with real openings + frames/glass, roof/gables/ceilings/beams/chimney, porch, entry ramp, hanging signs, curtains, door leaves
│  ├─ furniture.py         furniture + dressing library (wardrobes, beds, kitchen run, stove, fireplace, bar helpers live in buildings.py, lanterns, shelves, tools, coat hooks, plants…)
│  ├─ buildings.py         the four building definitions/layouts: build_cottage/tenement/workshop/tavern → BUILDERS
│  ├─ props.py             standalone prop prefabs (single-mesh) → PROPS
│  ├─ walkcheck.py         numeric 0.35 m-capsule flood-fill + exact doorway clear-width/height measurement
│  └─ blender_scene.py     bpy side: materials/nodes, GLB export, preview world/lights/cameras/Eevee
└─ textures/               generated CC0 source textures (33 files; JPG tiling + PNG signs/posters/art; embedded copies live in each GLB)
```

The checked-in runtime outputs are:

```
godot/assets/models/buildings/enterables/
├─ manifest.json                       pack metadata, door contract, assets[], clearance, human_rework, verification
└─ models/
   ├─ walkin-cottage.glb               (
   ├─ walkin-tenement.glb              ( 4 enterable buildings
   ├─ walkin-workshop.glb              (
   ├─ walkin-tavern.glb                (
   └─ props/prop-*.glb                 25 standalone interior props
```

Working previews go to `.tools/enterables-preview/` (git-ignored):
`walkin-<id>-exterior.png`, `-cutaway.png`, `-interior-*.png`, `textures-contact.png`,
`reimport_report.json`, `godot_report.json`, `walk_walkin-*.png` (optional debug maps).

---

## Requirements

- **Blender 5.3.1** (portable): `.tools/blender/blender-5.3.1-windows-x64/blender.exe`
- **Python 3 with Pillow + numpy** for `kit/texgen.py` and the pure-Python verifiers. The bundled DSH runtime Python works:
  `C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe`
  (The Blender-bundled Python has numpy but **not** Pillow, so texture generation is a separate step / subprocess.)
- **Godot 4.8** for the isolated import check: `.tools/godot/Godot_v4.8-stable_win64_console.exe`
- Windows fonts Georgia / Segoe UI / Consolas for sign, poster and poster-copy rasterisation (falls back to DejaVu on Linux; text is original placeholder copy).
- No network access, no additional packages.

---

## Reproduce everything

From the repo root (`E:\Dev\GitHub\Tetra`):

```powershell
# 1. (optional if textures/ already exists) regenerate all CC0 textures
& 'C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe' tools/enterables/kit/texgen.py

# 2. export all 4 buildings + 25 props, write manifest, render previews (Blender 5.3.1, headless)
& '.tools\blender\blender-5.3.1-windows-x64\blender.exe' --background --factory-startup `
    --python tools/enterables/generate_assets.py -- --skip-textures

# 3. verification (order matters: the reports feed verify_assets.py)
& '.tools\blender\blender-5.3.1-windows-x64\blender.exe' --background --factory-startup --python tools/enterables/verify_reimport.py
& 'C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe' tools/enterables/run_godot_check.py
& 'C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe' tools/enterables/verify_assets.py
```

`generate_assets.py` auto-runs `kit/texgen.py` when textures are missing (searches
`TETRA_PYTHON`, the bundled runtime Python, then `python`). On Linux/macOS substitute
`blender` and `python3`; the generator/verifiers are path-relative and portable.

Typical full run: ~25 s (export + 22 Eevee previews + 25 props) on this machine;
re-import check ~15 s; Godot check ~20 s; `verify_assets.py` ~5 s.

### `generate_assets.py` options (after `--`)

| option | effect |
|---|---|
| `--only ID[,ID…]` | build only the listed building/prop ids (manifest is merged with the existing one) |
| `--skip-props` | skip standalone prop GLBs |
| `--skip-render` | export + checks only, no preview PNGs (fast; good for manifest-only rebuilds) |
| `--skip-textures` | reuse existing `textures/` without regenerating |
| `--no-manifest` | don't touch `manifest.json` (quick visual iteration) |
| `--no-walkcheck` | skip the capsule flood-fill + doorway measurements |
| `--preview-dir PATH` | write previews elsewhere (default `<repo>/.tools/enterables-preview`) |

Examples:

```powershell
# fast rebuild of one building's GLB + previews (keeps the manifest as-is)
blender --background --factory-startup --python tools/enterables/generate_assets.py -- --only walkin-cottage --skip-textures --no-manifest --skip-props

# rebuild GLBs + manifest only, no previews (deterministic: identical GLB hashes on this machine)
blender --background --factory-startup --python tools/enterables/generate_assets.py -- --skip-textures --skip-render
```

> `generate_assets.py` rewrites `manifest.json` and resets `verified` flags / the top-level
> `verification` block. Always run the three verification commands afterwards (in the order
> above) so the manifest ends up with `fully_verified: true` again. `--skip-render` exports
> produce byte-identical GLBs to a full run, so existing reimport/godot reports stay valid.

---

## Authoring conventions (important when editing)

All layout code is written in **export space**, i.e. the coordinates Godot/glTF see:
metres, **+X right, +Y up, +Z front** (the front door side). `blender_scene.py` converts to
Blender when creating objects (`blender = (x, −z, y)`; front faces Blender −Y) and the glTF
exporter converts back, so nothing in the kit builders needs sign flipping. `mesh.Geo`
stores faces already oriented outward; Blender imports them without normals flipping.

- **Pivot:** footprint centred on X=Z=0, outer ground at y=0, bottom-centre. Front wall is
  at `z=+D/2`. Interior floor top is `F=0.10`; wall panels start at `F`; the stone skirt /
  plinth runs y 0 → 0.34 outside; the entry ramp wedge meets the floor at `z=D/2`.
- **Wall thickness / openings:** `Build.add_wall(side, openings)` builds thick two-material
  wall panels around rectangular openings (`a`/`b` along the wall, `bottom`/`top` absolute y)
  and dresses them: timber jambs/lintel/head casing, protruding window sill + interior sill
  board, transparent `Glass_Window` pane and cross muntins. Frames sit **outside** the
  opening span so the clear structural opening is not reduced. Wall panels split thickness
  into an exterior and interior material via `box_multi`; side walls span the full depth so
  corners interlock without coplanar duplicates. `Build.add_skirt()` then adds the stone
  plinth in segments, skipping exterior door spans (+0.11 m).
- **Roof / ceiling:** `add_roof()` builds two sloped slabs (top = roof material, underside
  = dark timber soffit), gable infill triangles flush with the walls, ridge cap, fascia,
  gable vents. `add_ceiling()` adds a wood-plank ceiling slab + exposed dark beams + wall-top
  trim rail. `add_chimney(cx, cz)` starts above the ceiling (`max(C+0.03, H−0.35)`) so it
  never pokes into the room, and rises above the roof at that z. Workshop's stove uses a
  metal flue cylinder up through the roof with a rain cap instead (`stove(pipe_top=…, pipe_cap=True)`).
- **Door leaves:** `Build.add_door(node, side, a, b, top, hinge="left"|"right", open_angle, rest_angle, …)`
  for perimeter walls, or `Build.add_door_at(node, hinge_pos, closed_yaw, open_angle, rest_angle, width, height, swing_direction, clear_opening=…)`
  for interior partition doors. `build_door_leaf()` authors the leaf in **door-local space**:
  origin = hinge edge at floor, **+X across the closed opening**, +Y up, thickness along ±Z;
  raised stiles/rails/panels on both faces, iron strap hinges, brass backplate + knob.
  `Door_*` objects get `location = hinge_pos` and `rotation.z = rest_yaw` (= closed yaw +
  rest angle) so doors are exported ajar. `closed_yaw = 0` for a left hinge, `180` for a right
  hinge. Manifest records `hinge_yaw_deg`, `open_angle_deg`, `rest_angle_deg`, `rest_yaw_deg`,
  `open_yaw_deg`, `hinge_position`, `hinge_axis`, `swing_direction`, `clear_opening_m`;
  open pose = `hinge_yaw_deg + open_angle_deg` (Godot `rotation.y`), translation constant.
- **Partition / half walls:** `buildings.partition(B, axis, fixed, start, end, openings, thickness, mat, y_top=…, cap=True)`
  builds an interior wall (two plaster faces, timber reveals/frames) with real door openings;
  for the workshop nook call it with `y_top=F+1.28, cap=True` for the timber-capped half wall.
  `porch(...)` builds the timber posts/beam/knee braces/shed roof and returns `post_z`,
  `post_top_y`, `beam_top_y`; signs on porch buildings are hung on the beam front via
  `Build.add_hanging_sign(along, z_center, y_top, w, h, mat)` (source image aspect 512:176 ≈
  2.9:1 — keep `w/h` near that or the sign text stretches). Use `B.add_sign(...)` only where
  the wall above the door is unobstructed (tenement).
- **Materials & UVs:** `kit/materials.py` is the single source of truth (name → texture file
  or flat colour, roughness/metallic, alpha, emission, `tile` = metres per repeat or `None`
  for full-UV images). Tiling faces get **world-space box-projected UVs**; full-UV textures
  (rugs, posters, paintings, signs) require explicit UVs (`Geo.face(..., uvs=[(0,0),(1,0),(1,1),(0,1)], out=…)`).
  Use Godot-friendly names; `make_material` builds Principled BSDF nodes, loads the texture,
  sets alpha/emission. Every material actually referenced by a selected object is embedded
  in that GLB; unused materials are not exported.
- **Flat-shaded low-poly:** every face owns its vertices (`Geo` duplicates them); no
  auto-smooth. Bevels are only worth their 44 tris on hero silhouettes; plain boxes are 12
  tris. Lathes/cylinders use 5–10 segments (small spheres auto-LOD to 6×3). `Geo.face` uses
  Newell normals and optional `out` hint to auto-orient outward; all primitives pass `out`.
- **`Geo` primitives:** `box(center, size, mat, yaw, pitch, roll, bevel, mats)`,
  `box_multi(center, size, mats)` (per-side materials), `face/quad/tri`, `cylinder`,
  `frustum`, `lathe(center, [(r,y)…], mat, seg)`, `sphere(center, r, mat, seg, rings, scale)`,
  `extrude_x(profile_zy, x0, x1, mat)` / `extrude_z(profile_xy, z0, z1, mat)` (convex
  profiles: gables, ramps, ridge caps), `translate`, `tri_count`, `bounds`, `materials`.
- **Furniture helpers:** mostly `(g, cx, cz, …, yaw=0, base=F)` with local +Z "front";
  `xf(cx, cz, yaw, lx, lz)` rotates a local offset; `base` lets the same builders be used for
  standalone props at `base=0`. Wall-relative helpers (`kitchen_counter`, `wall_shelf`,
  `tool_rack`, `coat_hooks`, `lantern_wall`, `window_box`, `wall_image`) take a wall token:
  `'left' | 'right' | 'back' | 'front'` for perimeter walls, or an explicit face tuple
  `('z', z_face, +1|-1)` / `('x', x_face, +1|-1)` for partitions, half-walls and furniture
  faces. `wall_yaw(wall)` is the yaw that turns a +Z-facing piece to face into the room.
- **Standalone props (`kit/props.py`):** each `build_*()` returns one `Geo`; `_norm(geo)` moves
  the pivot to bottom-centre at y=0 (floor pieces: x/z centred, y min = 0; wall pieces:
  `_norm(geo, wall_mounted=True)` keeps the wall plane at z=0 and puts y min = 0, x centred).
  Wall helpers use `_dummy()` — a minimal wall context whose `'back'` inner face is the plane
  z=0. `PROPS` maps `prop-id → {name, subtype, node_name, build, description, tags, …}`.
  `prop-pendant-lantern` is the one deliberate exception: its pivot is the ceiling rose at
  y=0 and it hangs in −Y.

---

## Adding or changing things

**Change a layout / add furniture to a building:** edit the relevant `build_*()` in
`kit/buildings.py` (use existing helpers from `kit/furniture.py`; respect the clear walk
corridor and the door swing envelopes). Keep `B.waypoints` meaningful — they are checked
by the flood fill — and update `info["description"]`, `contents`, `human_rework` and
`rooms` if the plan changes. Add `add_wall` openings for new windows/doors and matching
curtains/window boxes if desired. Keep the door clear opening ≥ 1.10 m wide and 2.20 m tall
(use `top = F + 2.24` ⇒ 2.24 m clear for a 2.18 m leaf, as in the current buildings).

**Add a new prop:** add a `_my_prop()` builder in `kit/props.py` using the furniture
helpers with `base=0`, normalise the pivot, then add a `PROPS["prop-my-prop"]` entry with
name/subtype/node_name/description/tags/pivot if wall- or ceiling-mounted. Re-run the
generator; `verify_assets.py` will check size/triangles and the Godot/Blender checks will
pick it up automatically.

**Add a building:** add a `build_x()` + `BUILDERS["walkin-x"] = build_x` entry in
`kit/buildings.py` (subclass/duplicate the `Build(...)` shell parameters; add an entry in
`BUILDING_ORDER` in `generate_assets.py`, and a camera list in `PREVIEW_VIEWS` +
`PREVIEW_LIGHTS` for previews). A new building needs: `add_wall` × 4 (with the front door
opening), `add_foundation`, `add_skirt`, `add_roof`, `add_ceiling`, `add_step_ramp`,
`add_door("Door_Front", …)`, its own contents, `B.rooms`, `B.contents`, `B.waypoints`, and
the `info` dict (description, human_rework, entrance, tags). Verify with `walkcheck`.

**Add a texture/material:** add a generator function in `kit/texgen.py` and call it from
`generate_all()`; add the material entry in `kit/materials.py` (with `tile` in metres, or
`tile: None` for full-UV images); use it in a builder. `verify_assets.py` checks that every
material referenced by an asset is in the manifest and that all images are embedded.
Keep total GLB sizes in check (posters/signs are PNG for crisp text; tiling textures are
512² JPEG).

**Triangle budget tips:** prefer `bevel=0` for trim strips, shelves, small boxes and
spheres/lathes for tiny items; `Geo.sphere` auto-LODs radii ≤ 0.055 / ≤ 0.10; use 6–7
segments for bottles/jars/mugs, 8–10 for barrels/stools; reduce filler items per shelf
(`wall_shelf` count = `max(2, length/0.62)`); keep the per-building totals documented in
`docs/FREE-ASSETS.md`. `Geo.tri_count()` is exactly what the GLB exporter writes
(n-gons are triangulated as `n−2`); `verify_assets.py` recomputes triangles from the GLB
accessors.

Current totals: cottage 10,601 · tenement 11,566 · workshop 10,763 · tavern 14,897 (bonus
4th, flagged over the soft 12k aim); 25 props total 8,299; pack total 56,026 tris.

---

## Verification scripts

### 1. `verify_reimport.py` (Blender)
```
blender --background --factory-startup --python tools/enterables/verify_reimport.py [-- --out PATH]
```
For every manifest asset: clean factory scene → `bpy.ops.import_scene.gltf(path)` → checks
mesh objects, node names (`Structure`/`Roof`/`Furniture`/`Decor`, `Door_*` count), triangle
count vs manifest, material-name subset, embedded images decoded, world-space bounds vs
`bounds` (±0.02 m), for buildings each door's world hinge position, exported rest yaw,
local leaf X extent (`0.012 … width−0.012`) and height extent, and for props the single
mesh + size vs manifest. Writes `.tools/enterables-preview/reimport_report.json` and exits
non-zero on failure. Current: **29/29 ok**.

### 2. `run_godot_check.py` (Godot 4.8)
```
python tools/enterables/run_godot_check.py [--godot PATH] [--keep]
```
Copies the exported `enterables/` folder into `.tools/enterables-preview/godotcheck/`
alongside `godot_check/project.godot` + `check.gd`, runs
`godot --headless --path … --import`, then `godot --headless --path … --script res://check.gd`.
`check.gd` loads every GLB through the real glTF importer (`load` + `instantiate`), counts
mesh nodes / triangles / material names, verifies static node names, and — for buildings —
that every manifest `Door_*` node exists as a `MeshInstance3D` with position ==
`hinge_position` (±0.008 m) and `rotation.y` == `rest_yaw_deg` (±0.3°). Writes
`.tools/enterables-preview/godot_report.json` and exit code 0 only when all 29 pass.
It is deliberately an **isolated throwaway project** so it never touches `godot/.godot` or
the real client. Current: **29/29 ok**.

### 3. `verify_assets.py` (pure Python + numpy via kit.walkcheck)
```
python tools/enterables/verify_assets.py
```
Cross-checks manifest ↔ files: existence, bytes, SHA-256, GLB magic/version/length, single
scene root, root Empty with children, static node names & identity transforms, `Door_*`
nodes as direct children with no children, door translation/yaw, triangle counts from
accessors, material names & counts, every image embedded via bufferView and texture count,
static bounds vs manifest, floor y = 0.10, prop single-node/size/bounds, door specs in the
manifest. It then imports the kit, rebuilds all four buildings and **re-runs the walkcheck +
doorway measurements**, comparing them with the manifest's `clearance`; merges the Blender
and Godot reports; writes `tools/enterables/verification_report.json`; updates each asset's
`verified` flags and the manifest top-level `verification` block. Exit code 0 only if
everything passes. Current: **ALL OK = True** (29/29 GLB checks, walkcheck all OK, 29/29
Blender, 29/29 Godot).

`kit/walkcheck.py` (also usable standalone) details: the grid bounds cover the building
plus a margin; obstacles are all triangles from `Structure + Furniture + Decor` with
`floor+0.075 < y < floor+1.86` (floor/ramp/rugs/hearth pads are ignored, as are ceilings,
beams, pendants and high wall decor; `Door_*` leaves are excluded because they move);
each triangle's XZ AABB is expanded by the 0.35 m capsule radius and rasterised on a 5 cm
grid; a 4-neighbour flood fill starts on the entry ramp outside the front door. Waypoints
(x, z, room) are checked for reachability (with nearest reachable point reported on
failure). `measure_clear_width` / `measure_clear_height` compute the exact structural
opening at the wall mid-plane from triangle intervals (frames sit outside the opening, so
these equal the clear span; see the table in `docs/FREE-ASSETS.md`). The raster is
conservative (AABB expansion) — treat the reachable-area fraction as a *minimum-clearance*
pass, not usable floor area.

Debug helper: `.tools/enterables-preview/walk_<id>.png` style maps can be generated from
the `walkcheck.walk_check` boolean grid if you need to see why a waypoint fails (they are
not produced by the main generator; adapt `dev_map.py` from git history or write a few
lines using the returned grid cells).

---

## Manifest schema (v1.0) in brief

Top-level: `schema_version`, `pack`, `pack_id`, `version`, `contributor`, `source`,
`generator` (blender/exporter/script/texture_generator/godot_target/reproduce),
`license`, `license_note`, `contributor_credit`, `units`, `coordinate_system`,
`door_convention`, `clearance_convention`, `asset_count`, `building_count`,
`prop_count`, `triangle_total`, `texture_files_generated`, `texture_file_count`,
`texture_policy`, `human_rework_queue`, `replacement_policy`, `assets`, `verification`.

Building asset fields: `id`, `name`, `file` (relative to the enterables dir), `category`
`"enterable_building"`, `type` `"building"`, `tagline`, `description`, `footprint`
{width, depth, center, note}, `walls_clear_width/depth`, `height`, `eave_height`,
`ridge_height`, `overall_height(+_note)`, `floor_y`, `ceiling_y`, `clear_height_m`,
`clear_height_under_beams_m`, `bounds` {min,max,size,includes}, `pivot` {position,
description}, `front` "+Z", `rooms` [{name, kind, clear_size_m}], `contents` [str],
`doors` [{node, width_m, height_m, leaf_thickness_m, hinge_position, hinge_axis,
hinge_side, hinge_yaw_deg, rest_angle_deg, rest_yaw_deg, open_angle_deg, open_yaw_deg,
swing_direction, clear_opening_m{width,height,from,to,bottom_y,top_y}, closed_pose,
open_pose, exported_pose}], `nodes` {root, static_mesh_nodes, door_nodes, node_notes,
triangles_by_node, max_hierarchy_depth}, `triangles`, `materials`, `material_count`,
`textures`, `texture_count`, `windows`[{side,from,to,width_m,sill_y,top_y,height_m,glass}],
`window_count`, `entrance` {side, opening_from/to, clear_width_m, clear_height_m, floor_y,
ramp{type,width_m,run_m,rise_m,slope_deg,top_meets_floor_at}, porch{post_xs,post_z,
post_top_y,beam_top_y}, door_node, hilite, …}, `clearance` {method, capsule_diameter_m,
grid_step_m, start, reachable_interior_area_m2, interior_clear_rect_area_m2,
reachable_interior_fraction, triangles_tested, waypoints[{name,x,z,room,reachable,
nearest_reachable}], unreachable_waypoints, all_waypoints_reachable, door_measurements
[{node, measured_clear_width_m, measured_clear_height_m, required_width_m,
required_height_m, passes_spec}]}, `collision_hint`, `source`, `license`, `tags`,
`human_rework` [str], `glb_bytes`, `glb_sha256`, `previews` [paths], `verified`
{exported_in_blender, walkcheck, glb_checked, reimported_in_blender, loaded_in_godot_4_8}.

Prop asset fields: `id`, `name`, `file` (`models/props/prop-*.glb`), `category`
`"interior_prop"`, `type` `"prop"`, `subtype`, `description`, `size` {width,height,depth},
`bounds`, `triangles`, `pivot`, `front` "+Z", `wall_mounted`, `placement`, `materials`,
`material_count`, `textures`, `texture_count`, `tags`, `human_rework`, `source`,
`license`, `glb_bytes`, `glb_sha256`, `verified`.

> `previews` paths are relative to the repo root and point into git-ignored `.tools/`;
> they are working evidence, not committed runtime dependencies. `verified` flags are set
> by `verify_assets.py`.

---

## Notes, gotchas & troubleshooting

- **Blender version:** written/tested against portable 5.3.1 (Eevee is `BLENDER_EEVEE`,
  sky texture type `MULTIPLE_SCATTERING`, Principled sockets `Emission Color`/
  `Emission Strength`; `export_scene.gltf` with `export_format="GLB"`,
  `export_image_format="AUTO"`, `export_yup=True`, `export_apply=True`,
  `export_animations=False`). Older/newer Blender may rename Eevee/sky/export options —
  the relevant spots are wrapped or isolated in `kit/blender_scene.py` and
  `generate_assets.export_glb`/`_export_single`.
- **`Error: Shadow buffer full` during previews** is a harmless Blender Eevee warning when
  many preview lights exist; preview lights set only the first two areas to cast shadows
  and points cast none, to keep the buffer mostly quiet. It does not affect exported GLBs.
  (Exported GLBs contain **no** cameras/lights/preview ground; those are added only after
  export for the stills.)
- **Textures missing / texgen fails:** run `kit/texgen.py` with a Python that has PIL +
  numpy and inspect the error; the Blender Python lacks Pillow. `generate_assets.py`
  tries `TETRA_PYTHON`, the bundled DSH runtime path, then `python`/`python3`.
- **Sign text looks stretched:** `add_hanging_sign`/`add_sign` use the full 512:176 image
  aspect (≈2.91:1); use widths/heights in that ratio.
- **Waypoint fails after moving furniture:** run `verify_assets.py` or a quick
  `kit.walkcheck.walk_check(B, [Structure, Furniture, Decor], waypoints=B.waypoints,
  start=(door_center, D/2+1.15))` and read `unreachable_waypoints[*].nearest_reachable` —
  nudge the waypoint or open the furniture gap. Remember the 0.35 m expansion: furniture
  fronts effectively need ≈0.35 m extra clearance. Floors/rugs don't block; anything
  taller than `floor+1.86` is ignored by the check (so keep low-hanging pendants above
  ≈2.0 m — current drops are tuned for that: `drop` 0.46–0.55 m, wall lanterns at y≈2.24).
- **Door/Hinge rotation sign:** the manifest's `hinge_yaw_deg`/`open_angle_deg` describe
  Godot `rotation.y` (radians = `deg_to_rad(deg)`). In Blender the equivalent is
  `rotation_euler.z`; the exporter's Y-up conversion preserves the sign (`rotation.z` →
  glTF/Godot `rotation.y`). Don't mirror the leaf: local +X from the hinge is the closed
  span direction; a right hinge uses closed yaw 180°.
- **Re-exporting with `--skip-render`** is byte-identical for GLBs on this machine
  (verified); previews must be regenerated with a normal run if changed.
- **Scope / ownership:** this pack owns only `tools/enterables/**`,
  `godot/assets/models/buildings/enterables/**`, `docs/FREE-ASSETS.md` and working
  previews in `.tools/enterables-preview/**`. It does not touch Godot scripts/project
  files, `recloyso/**`, `layouts/`, `README.md`, crates or web. Human artists: replace the
  generated GLBs **in place** keeping manifest ids, node names and the `Door_*` hinge
  convention — see the Human rerender/rework queue in `docs/FREE-ASSETS.md`.
- **Documentation of generated vs sourced art:** everything here is generated CC0
  (geometry + textures); no external downloads were used. If you later source CC0 textures
  (e.g. ambientCG/Poly Haven), record URL, author and licence in `docs/FREE-ASSETS.md`
  under the textures section and keep them reproducible under `tools/enterables/textures/`.
