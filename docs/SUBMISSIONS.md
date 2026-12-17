# Community Submissions — RecloySo Building Pack

The first integrated community 3D submission for Tetra: a curated Blender → glTF pack from
**RecloySo**, exported and laid out as the **RecloySo Quarter** (`Kuppelplatz`) around the
LowerThird spawn on Innangaard.

| | |
|---|---|
| **Contributor** | **RecloySo** (low-poly Tetra housing, Kuppel domes, Arcanum Church, town set) |
| **Original sources** | 10 `.blend` files, 16.6 MB, archived byte-for-byte in [`assets/source/submissions/recloyso/`](../assets/source/submissions/recloyso) |
| **Runtime assets** | **17** binary glTF `.glb` files, **170,803 triangles**, **5.61 MiB** total |
| **Manifest** | [`godot/assets/models/buildings/recloyso/manifest.json`](../godot/assets/models/buildings/recloyso/manifest.json) |
| **Quarter layout** | [`godot/assets/models/buildings/recloyso/layouts/quarter.json`](../godot/assets/models/buildings/recloyso/layouts/quarter.json) — **16 placements**, 0 overlaps |
| **Catalog-only landmark** | `kuppel-dome` (exported at true scale, not placed in the compact square) |
| **Tooling** | [`tools/blender/`](../tools/blender) — reproducible inspection, export, layout and validation scripts |
| **Licence / credit** | Tetra world lore and content: **CC BY-NC 4.0**. Submitted by RecloySo for the project. Credit entry handled in [`CREDITS.md`](../CREDITS.md). |

---

## 1. Provenance

RecloySo offered to model full Tetra houses and shared ten `.blend` files through two Google Drive
folders (plus an Arcanum subfolder linked from the second). The staged copies under
`.tools/submissions-raw/` were copied into the repository; the raw staging folder is not committed.

| Source folder | Original Google Drive URL | Files |
|---|---|---|
| Folder 1 — *Tetra shared* | <https://drive.google.com/drive/folders/1-fuKMpmbUDqZOFpVk9SKYnevC60X9o8t?usp=sharing> | `Dome Distant Test 3.blend`, `Dome Distant.blend`, `Dome test 2.blend`, `Dome test Distance 2.blend`, `Foreground scene.blend`, `House models.blend`, `House models1.blend` |
| Folder 2 — *Blender files* | <https://drive.google.com/drive/folders/1sOufkiDLzNt7nqcCMXyUp_kZL5pzE3au?usp=sharing> | `Sport arena.blend`, `Sports Arena 2.blend` |
| Linked subfolder — *Arcanum* (inside folder 2) | <https://drive.google.com/drive/folders/1elwdhSizcZCttqmbxlTAL9txGw84-y0I?usp=sharing> | `Arcanum Church.blend` |

Only `.blend` files were present in those listings. `.blend1` autosave backups were intentionally not
downloaded. `Arcanum Church.blend` also exists in the *Tetra shared* folder listing; the Arcanum copy
was used. No file was re-downloaded or modified; the raw sources are the exact archived copies.

### Source file inventory

SHA-256 prefixes below are for orientation — full hashes are recorded in
`manifest.json → source_files` and re-checked by the validator.

| File | Bytes | SHA-256 | What is inside | Used for |
|---|---:|---|---|---|
| `Arcanum Church.blend` | 688,919 | `ed4cbfa61b9fa0de…` | 1 scene, 35 meshes, 14,054 tris: church group (30 meshes, 13,292 tris) + hills/tree/person-reference dressing | `arcanum-church` |
| `House models1.blend` | 1,131,234 | `756c65622c7f275e…` | **2 scenes.** `House Models Collections`: each building separately at/near the origin (44 roots, 545 meshes, 50,115 tris) + modular kits. `Town landscape`: the artist's own town layout (79 collection-instance empties on 3 landscape meshes, 1,564 tris) | 13 house/office/library GLBs; town layout rejected |
| `House models.blend` | 718,166 | `460aac5359b33c75…` | Older single-scene street row of the same buildings (22 roots, 506 meshes, 42,101 tris) | superseded duplicate → not exported |
| `Foreground scene.blend` | 4,819,467 | `ee699bea532e5974…` | George House with full interior (144-object `House Exterior obj` group), Rocky Hillside, Cliffside, mushroom-tree & street curves, 1 camera/light | `george-house` (interior + exterior) |
| `Sport arena.blend` | 467,699 | `c14d73d2ad815231…` | One enclosed municipal sport arena, 35 top-level meshes, 72,840 tris (bleachers, timber stairs, bronze hoops, glass railings, target posts, roof plant) | `sport-arena` |
| `Sports Arena 2.blend` | 920,494 | `8f80eab4ef3816a0…` | Experimental mega-arena, 222 objects, **3,722,578 tris** (3.24 M in three procedural bleacher arrays; 50+ 4 k-tri hoop obstacles) | not usable at runtime → not exported |
| `Dome Distant Test 3.blend` | 5,253,761 | `da6e383e52ffd6ce…` | Latest dome-integration scene: Kuppel dome frame + Dome Base, George House, church clone, Rocky mountains/hillside, cliff, curves; 26 roots, 101,985 tris | `kuppel-dome` (frame + base) |
| `Dome test 2.blend` | 625,171 | `47d298cbb2ad6352…` | Earlier close-up dome prototype: 41 meshes, 403,650 tris incl. a 290 k-tri skinned wireframe on a 465 m base | iteration, too heavy → not exported |
| `Dome Distant.blend` | 1,464,372 | `a446ab06479bc1b4…` | Full 5 km city diorama: 265 objects, **2,136,048 tris** (2.06 M in a subdivided landscape), cloned houses/church/trees, two sky spheres | complete composition, not a prefab → not exported |
| `Dome test Distance 2.blend` | 484,166 | `56cd791e3de286b5…` | Earlier distance-test diorama: 37,785 tris incl. 4.9 km landscape master and a far duplicate dome frame | iteration → not exported |

All ten files were opened in **Blender 5.3.1** in background mode with the supplied
`tools/blender/inspect_recloyso.py` and `analyze_recloyso.py`; JSON inventories and hierarchy reports
are under `.tools/recloyso-inspect/` (not committed). Unit scale is 1.0 (metres) in every file.

---

## 2. Texture caveat — external images were not part of the submission

**None of the image files referenced by the `.blend` files were included in the shared folders.**
Every image datablock in the submissions resolves to a missing file (`size 0 × 0`, nothing packed):
`Grauel_brick_texture_*.png`, `Grauel_painted_texture_*.png`, `Building detail.png`,
`Uneven brick texture bumpmap.png`, `Concrete044B_4K-JPG_Color.jpg`, `Tiles138_4K-JPG_Color.jpg`,
`Low Poly House big/small window.png`, `Curved Window texture.png`, `Sporting Room lines.png`,
flag PNGs, EXR skies/terrain textures, etc.

Exporting the raw Principled BSDFs would therefore produce white/grey or broken materials — and
embedding nothing. Instead `tools/blender/recloyso_palette.py` defines a curated, **material-name
keyed PBR fallback palette** (sRGB hex values converted to linear): matte brick / plaster /
concrete / timber / slate roofs, glazed blue-grey windows, dark bronze metal, warm emissive lamps,
copper dome ribs. Geometry, object names, proportions, pivots and dimensions are the artist's;
**material colours and roughness are approximations, not the original texture artwork**. The GLBs
embed **zero images and zero textures** (documented per material in `manifest.json → assets[].materials`
with the fallback hex). Every material used by the exported assets has an explicit palette entry
(no heuristic fallbacks were triggered; the validator checks this).

If RecloySo later supplies the texture pack, the exporter can be extended to re-attach and embed
them; nothing in the pipeline strips UVs from the source, but exported GLBs drop UV sets since no
textures are embedded.

---

## 3. What was exported

Every runtime asset is a **single merged mesh node** (one mesh, multi-material primitives, no
lights/cameras/empties/curves/animations):
modifiers applied (Array / Mirror / Solidify / Boolean / Skin / Geometry Nodes / multires…), world
transforms baked, helper/occluder geometry dropped (`CTRL_*`, `hidden_material`, render-hidden
objects), footprint centred on the origin, **bottom at Y = 0**, **+Y up**, **front faces +Z** in
glTF/Godot space (the artist's buildings face −Y in Blender, which the glTF exporter maps to +Z).
`source_objects` in the manifest lists the selected source root object(s); the group's descendants
were merged (`source_object_count` = meshes merged).

| Asset id | Name | Category | Tris | Size W×H×D (m) | GLB | Source root(s) / meshes | Source |
|---|---|---|---:|---|---:|---|---|
| `arcanum-church` | Arcanum Church | landmark | 13,292 | 22.9 × 22.3 × 26.2 | 414 KiB | `Main church building obj` / 31 | Arcanum Church |
| `molstadt-library` | Molstadt Library | civic | 9,424 | 39.0 × 37.6 × 61.0 | 348 KiB | `Library obj` / 166 | House models1 |
| `office-building-3` | Office Building 3 | civic | 8,456 | 38.4 × 37.6 × 20.7 | 291 KiB | `Office Building 3 obj` / 61 | House models1 |
| `office-building-1` | Office Building 1 | civic | 2,716 | 14.6 × 30.0 × 24.1 | 113 KiB | `Office Building obj` / 31 | House models1 |
| `office-building-2b` | Office Building 2b | civic | 6,270 | 11.6 × 22.5 × 24.1 | 227 KiB | `Office Building 2b obj` / 32 | House models1 |
| `office-building-2` | Office Building 2 | civic | 3,822 | 11.6 × 15.2 × 24.1 | 141 KiB | `Office Building 2 obj` / 20 | House models1 |
| `european-house-1` | European House 1 | residential | 2,565 | 11.3 × 10.6 × 13.4 | 110 KiB | `European House 1 obj` / 34 | House models1 |
| `multi-house` | Multi House (row of three) | residential | 610 | 18.9 × 11.0 × 9.1 | 33 KiB | `MultiHouse LOW POLY obj` / 16 | House models1 |
| `small-house-1` | Small House 1 | residential | 764 | 11.6 × 7.6 × 10.4 | 39 KiB | `Small House 1 obj` / 24 | House models1 |
| `small-house-2` | Small House 2 | residential | 762 | 8.1 × 6.6 × 6.4 | 41 KiB | `Small House 2 obj` / 14 | House models1 |
| `dense-housing-a` | Dense Housing 1A (narrow gable) | residential | 646 | 4.3 × 11.6 × 9.6 | 36 KiB | `Dense Housing 1 obj` / 21 | House models1 |
| `dense-housing-b` | Dense Housing 1B (tall gable) | residential | 754 | 4.3 × 15.3 × 9.6 | 40 KiB | `Dense Housing 1 obj.001` / 27 | House models1 |
| `dense-housing-c` | Dense Housing 1C (mid gable) | residential | 646 | 4.3 × 13.2 × 9.6 | 36 KiB | `Dense Housing 1 obj.002` / 21 | House models1 |
| `dense-housing-d` | Dense Housing 1D (wide gable) | residential | 646 | 6.1 × 11.6 × 9.6 | 36 KiB | `Dense Housing 1 obj.003` / 21 | House models1 |
| `george-house` | George House | residential | 33,165 | 16.2 × 8.3 × 14.0 | 1,275 KiB | `House Exterior obj` / 113 | Foreground scene |
| `sport-arena` | Sport Arena (Lower Third Hall) | landmark | 72,840 | 43.0 × 27.0 × 46.8 | 2,057 KiB | all 35 scene meshes | Sport arena |
| `kuppel-dome` | Kuppel City Dome | landmark (catalog-only) | 13,425 | 370.9 × 224.7 × 370.9 | 507 KiB | `Kuppel Dome frame obj`, `Dome Base obj` / 2 | Dome Distant Test 3 |

Size is reported as **width (X) × height (Y) × depth (Z)** in glTF/Godot space. Full per-material
fallback colours, exact bounds `{size,min,max}`, `glb_sha256`, `glb_bytes`, descriptions and tags are
in `manifest.json`. Min Y is `0.0` for every asset except `sport-arena` (see below).

### Notable asset details / non-ideal models

- **`george-house`** — 144 source objects, of which 113 exported: 16 render-hidden `CTRL_*`
  boolean/control helpers and 15 empties were dropped. Retains the walk-in interior (rooms, timber
  floors, red carpet, hinged door leaves, window frames/handles/sills), garage, porch with timber
  balustrade, garden window and roofs. It is the heaviest *house* (33 k tris, 1.28 MiB) because of
  detailed window hardware; kept as the pack's showcase walk-up house. Interior is enterable in
  geometry terms; the Godot client uses an AABB blocker for static colliders, so it is exterior-only
  in the current slice.
- **`sport-arena`** — the one asset whose pivot is **not** its lowest vertex. The main floor / base
  ring is at source Z = −4 m; two internal stair flights and supports continue to Z = −9 m. The
  pivot is placed on the main floor plane (source Z = −4 → Y = 0) and the stair flights extend to
  **Y = −5.0** (buried on placement); `bounds.min.y = −5.0`, `bounds.max.y = 22.0`. Putting the pivot
  on the stair tip would float the 43 × 47 m hall 5 m in the air. `pivot_note` in the manifest
  records this. Exterior is a plain enclosed hall (panelled shell + roof plant) — the detailed
  bleachers/field are interior; the client's AABB collider prevents entering.
- **`arcanum-church`** — the church group only: 30 meshes + root, 9 materials. Flags included (their
  original PNGs are missing; fallback is plain linen/green cloth). Hills, tree and person-reference
  objects excluded. One source window mesh is mirrored/arrayed correctly through modifiers.
- **`kuppel-dome`** — 2 meshes, 13,425 tris: the GeometryNodes-generated geodesic frame (11,913
  tris) + dome base drum (1,512 tris). The frame object has **no material slots** in the source;
  GeometryNodes emits polygons with material indices 0/1, mapped to `Black Windows Material` (dark
  glazed panels, fallback #2C3B47) and `Copper Material` (ribs, fallback #6E2D1E) — the pairing the
  detailed `Dome test 2` prototype uses. The 1 km-away duplicate frame (`Kuppel Dome frame obj.002`) is
  excluded. The dome base bottom is source Z ≈ 16.7 m (sits on a hill in the diorama); exported with
  its base ring at Y = 0.
- **Row-facade buildings** — `office-building-1`, `office-building-2`, `office-building-2b` (and to a
  lesser extent the small houses) are designed as street-row modules: their front facades are
  detailed while side/back walls are mostly blank plaster. The quarter's layout places them facing
  the square/lane and packs them against neighbours to hide blank sides. Not a defect, but worth
  knowing if reusing them free-standing.
- **`office-building-1`** is a 30 m tall hall with a domed/pilastered front and blank sides; do not
  confuse it with the domed `molstadt-library` (the building that reads as the big dome in the
  artist's own street row is the Library).

---

## 4. The RecloySo Quarter (`Kuppelplatz`)

`layouts/quarter.json` is generated by `tools/blender/build_quarter_layout.py` from a hand-authored
placement plan and validated against the manifest footprints, the two known spawn points, the kept
worldgen street props and the live Rust terrain heightfield. **16 of the 17 assets are placed** at
`scale: 1.0`; the dome is catalog-only.

- **Anchor:** `Innangaard (-40, -140)` — LowerThird spawn, bootstrap ground height **7.529 m**.
- **Design:** the spawn sits on the ridge at the south-west corner. A residential lane runs north
  from the spawn along the ridge (fronts facing east); a ravine lane with the Rust street-lamp row
  separates the ridge from the terrace. On the terrace, the **Arcanum Church + Office Building 3**
  form the square's north front, **Office Building 2b, Office Building 2 and George House** line the
  east side facing the plaza, and the **Molstadt Library** closes the south side with **Office
  Building 1** on the lane behind it. The old **Sport Arena** is set into the hillside at the lane's
  north end; **Multi House + Dense Housing 1C/1D** form a back row behind the church. All buildings
  are rotated to face the square/lane (yaw 90 = front +X, 270 = −X, 0 = +Z, 180 = −Z).
- **Hero vista (gateway anchor spawn):** from the **gateway anchor `(-40, -140)`** look **east /
  east-south-east**; camera yaw **−110°** gives forward `(+0.94, +0.34)` (Godot forward =
  `(-sin yaw, -cos yaw)`), looking across the square at the church + Office Building 3 spires,
  library dome, office fronts and the lane houses. Recorded as `view.recommended_spawn_yaw_deg`
  in `quarter.json`. **This vista is composed for the anchor spawn, not for rolled characters**:
  a rolled spawn sits within ±24 m behind the west lane row (e.g. `-55, -123.23`), where −110°
  mostly frames European House 1's wall and the plaza/church are only partly visible. The Godot
  client therefore defaults to `--spawn=auto` on Lower Third (start at the gateway anchor and use
  `view.recommended_spawn_yaw_deg`) and keeps `--spawn=welcome` for the rolled position. Both
  spawn positions remain clear of footprints; see `quarter.json → view.rolled_spawn_note`.

### Placements (world x/z, metres, yaw = Godot `rotation.y` degrees)

| # | Asset | x | z | yaw | Terrain Y (sampled) | Footprint relief | Role |
|---:|---|---:|---:|---:|---:|---:|---|
| 1 | `european-house-1` | −36.0 | −124.0 | 90 | 7.36 | 1.50 | west lane — first house across from the spawn forecourt |
| 2 | `small-house-1` | −34.6 | −109.5 | 90 | 7.90 | 1.10 | west lane — cottage facing lane & library |
| 3 | `small-house-2` | −34.3 | −97.5 | 90 | 7.94 | 0.57 | west lane — small cottage |
| 4 | `dense-housing-a` | −33.5 | −90.5 | 90 | 7.84 | 0.29 | west lane — dense terrace start |
| 5 | `dense-housing-b` | −33.5 | −85.4 | 90 | 7.85 | 0.35 | west lane — tall dense row house |
| 6 | `sport-arena` | −53.0 | −59.0 | 90 | 5.61 | 2.79 | north-west landmark, set into hillside, facing east down the lane |
| 7 | `office-building-2b` | 44.0 | −131.0 | −90 | 9.31 | 0.57 | east side of square — six-storey office facade |
| 8 | `office-building-2` | 44.0 | −117.0 | −90 | 9.72 | 1.50 | east side of square — three-storey office facade |
| 9 | `george-house` | 50.0 | −102.0 | −90 | 9.25 | 1.53 | south-east corner — showcase walk-up house |
| 10 | `arcanum-church` | −2.0 | −148.0 | 0 | 8.02 | 0.91 | **hero** — closes the north side of the square, spires facing the plaza |
| 11 | `office-building-3` | 32.0 | −150.0 | 0 | 9.50 | 1.03 | north side — red-brick clock-tower office block |
| 12 | `molstadt-library` | 19.0 | −72.0 | 180 | 9.30 | 2.61 | **hero** — closes the south side, dome/portico facing the plaza |
| 13 | `office-building-1` | 48.0 | −79.0 | 180 | 9.32 | 0.74 | south-east side lane behind the library |
| 14 | `multi-house` | 0.0 | −168.0 | 0 | 8.62 | 2.01 | north back-street row behind the church |
| 15 | `dense-housing-c` | 13.0 | −168.0 | 0 | 8.55 | 1.51 | north back-street row |
| 16 | `dense-housing-d` | 20.0 | −168.0 | 0 | 8.79 | 1.94 | north back-street row — wide gable |

`terrain_y` and `terrain_relief_m` in `quarter.json` are **reference samples** from
`GET http://127.0.0.1:8080/api/godot/chunks/Innangaard/{cx}/{cy}` (world seed 4207374, 32 m chunks,
2 m tiles, bilinear on the 17×17 height grid); the client snaps each placement at runtime using the
same Rust heights and sinks it 0.12 m.

### Validation results (`python tools/blender/validate_recloyso.py`)

- 16 placements, all asset ids valid, all `scale = 1.0`, none duplicated; every manifest asset is
  either placed or declared catalog-only (`kuppel-dome`).
- **0 footprint overlaps** at a **0.8 m gap margin** using yaw-rotated OBB SAT tests on manifest bounds.
- **Spawn safety:** the bootstrap anchor `(-40, -140)` and the observed rolled-character spawn
  samples `(-55, -124.65)` and `(-55, -123.23)` are all **≥ 8.0 m** from every rotated footprint
  (exact OBB distance). The spawn forecourt, ravine lane and plaza square are free of buildings.
  Rolled spawns vary per character/seed within ±24 m of the anchor; the client keeps the rolled
  position when it is not inside/against a footprint and relocates to an approach point otherwise.
- **Kept props:** no kept prop lies within 1.2 m of or inside a footprint edge. Three kept props are
  **deep inside** footprints and therefore hidden by geometry: water pump `(-6, -156)` inside
  `arcanum-church`, cypress `(40.2, -150.2)` inside `office-building-3`, water pump `(14, -96)` inside
  `molstadt-library`. The client keeps trees/lamps/pumps when clearing worldgen houses; these three
  are >5 m inside solid buildings and invisible. Street lamps at `x = −22` and pumps at
  `(-36, -146)` / `(-46, -126)` stay clear as street furniture.
- **Client-derived clear radius:** `max(anchor distance of placement centres) + 7 = 107.1 + 7 =
  114.07 m` (client hides worldgen *building* props within that radius; trees, lamps, pumps, rail
  and signs remain).
- **Terrain:** the ridge + terrace rolls between ~5.6 m and ~10.4 m. With the client's centre snap
  and 0.12 m sink, sampled footprint relief is 0.3–2.8 m. Largest cases: `sport-arena` 2.79 m
  (centre 5.61; front edge only ~0.64 m proud — mostly cut into the hillside), `molstadt-library`
  2.61 m (2.01 m at its back-left/SW corner away from the square; front corners ~0.9 m proud),
  `multi-house` 2.01 m and `dense-housing-d` 1.94 m on the back row. All other placed assets are
  ≤ 1.53 m. These are reported in `quarter.json` (`terrain_relief_m`) so QA knows where a corner may
  sit slightly proud or buried; no terrain flattening was applied (the client snaps only Y).

### Catalog-only landmark

**`kuppel-dome`** is exported at true scale (370.9 m across, 224.7 m tall) but **not placed**. A
single placement would give the client a 371 × 225 m AABB collider, balloon the quarter clear radius
and put the quarter title marker 225 m into the sky; at true scale it cannot fit a compact square.
It is kept in the manifest (with description/tags) for a future distant-skyline pass. Also listed in
`quarter.json → not_placed` with this reason.

### Why `apartment-block` is not in the final pack

`House models1.blend → "Apartment building 1"` collection (57 mesh objects incl. three zero-poly
Skin-modifier awning wires, 12,034 tris, 37.8 × 19.9 × 28.7 m) was evaluated as a whole assembly and
inspected from four sides. It is an **unfinished walk-up shell**, not a finished building: only a
roof slab, the two side facades, a low back wall, a ground-floor row of shopfronts with awnings and
a stair entrance annex exist — the upper front/back facades, floor slabs and interiors are absent
and the structure reads as an open cut-away scaffold. It was therefore **excluded from the runtime
pack** (no `apartment-block.glb`; entry under `manifest.json → excluded`) rather than placed in
the quarter. The finished 3.7 m shopfront pieces (`Shops Facade obj` with awnings, 6,422 tris) are
part of that same WIP assembly and are not standalone buildings. Original source is retained.

---

## 5. Exclusions (all retained as source, none deleted)

`manifest.json → excluded` carries the same list. In summary:

| Source | Triangles | Why not exported |
|---|---:|---|
| `House models.blend` | 42,101 | Older snapshot of the same building set arranged as a street row; older `Office Building 2b` / `European House 1` geometry, no shop awnings. `House models1.blend` is the newer superset used for all house/office exports. |
| `Dome Distant.blend` | 2,136,048 | Full 5 km city diorama (2.06 M in a subdivided landscape, cloned houses/trees/church, sky spheres). A finished composition, not a reusable prefab. |
| `Dome test 2.blend` | 403,650 | Earlier close-up dome prototype (290 k-tri skinned wireframe on a 465 m base); same landmark idea as the latest Kuppel dome, 30× heavier. |
| `Dome test Distance 2.blend` | 37,785 | Earlier distance-test diorama (4.9 km landscape + duplicate far dome frame), superseded by Dome Distant Test 3. |
| `Sports Arena 2.blend` | 3,722,578 | Experimental mega-arena: 3.24 M tris in three procedural bleacher arrays, ~190 m bowl, 50+ repeated hoop obstacles. Not practical for the Godot runtime without destructive LOD work; the finished 72.8 k-tri Sport arena represents the arena submission. |
| `House models1.blend → Town landscape` | 1,564 (+ instances) | The artist's own 79-empty collection-instance town layout on landscape meshes. Deliberately not exported — the quarter is laid out from scratch from individual prefabs. |
| `House models1.blend → "Apartment building 1"` collection | 12,034 | Unfinished WIP cut-away shell (see above). |
| `House models1.blend → other modular pieces` | — | Standalone Shops Facade / Walkway floor / stairs / Apartment corner & cube pieces, `Dense houses 1–3` row collections and the `Buildings` layout collection are ingredients of the WIP shell or the rejected town layout; the four Dense Housing variants are exported individually from their root objects. |
| `Arcanum Church.blend` non-church | 646 + 92 + 2×12 | Hills obj, Tree obj, two Person reference objs, camera/light are diorama/reference dressing. |
| `Dome Distant Test 3.blend` non-dome | — | Rocky mountains/hillside, cliff, road & mushroom-tree curves, George House, church clone and the second 1 km-away dome frame (`Kuppel Dome frame obj.002`) are dressing/duplicates. |
| `*.blend1` | — | Autosave backups intentionally not downloaded. |

Nothing from the submitted files that is a complete, usable, unique building/landmark was left
out: 17 runtime assets cover the church, library, all four offices, all four Dense Housing variants,
the European townhouse, Multi House, Small Houses 1–2, George House, the finished Sport Arena and
the latest Kuppel dome.

---

## 6. Verification evidence

All commands run from the repository root on 2026-12-17 with the portable tools:
Blender **5.3.1** (`.tools/blender/blender-5.3.1-windows-x64/blender.exe`) and Godot **4.8**
(`.tools/godot/Godot_v4.8-stable_win64_console.exe`). Previews/reports are written to `.tools/`
(git-ignored, not committed).

1. **Manifest ↔ GLB ↔ layout validator** — `python tools/blender/validate_recloyso.py` →
   `VALIDATION OK: 17 assets / 170803 tris / 16 placements / 0 overlaps / 0 spawn violations (5 warnings)`.
   Checks SHA-256/bytes, exact accessor bounds, triangle & vertex counts, single identity node/mesh,
   no images/textures/animations/cameras, Y-up + bottom-centre pivots, 10 source hashes, layout
   schema, OBB overlaps, spawn clearances, kept-prop clearance and sampled terrain values.
2. **Blender re-import** — `blender --background --factory-startup --python tools/blender/verify_glb_import.py`
   → `REIMPORT OK: 17 GLBs re-imported, 0 failure(s)`. Each GLB imports as exactly one mesh object
   with the manifest's triangle count, material count and bounds; Blender Z-up sizes equal the
   manifest glTF sizes with Y/Z swapped, min Z = 0 (Sport Arena −5.0).
3. **Godot 4.8 import + load** — in an isolated temp project (`.tools/recloyso-godot-check/`: a copy
   of the 17 GLBs + minimal `project.godot` + `check.gd`):
   `Godot_v4.8-stable_win64_console.exe --headless --path .tools/recloyso-godot-check --import` then
   `--script res://check.gd` → `GODOT_CHECK_RESULT {"assets":17,"failures":[],"ok":true,"total_triangles":170803}`.
   Every GLB loads as a `PackedScene`, instantiates, and reports mesh/material counts and AABBs
   matching the manifest (e.g. `george-house` 33,165 tris, 21 mats, AABB 16.24 × 8.32 × 13.99;
   `sport-arena` 72,840 tris, AABB 43.0 × 27.0 × 46.84 with min Y −5.0; `kuppel-dome` 370.92 ×
   224.69 × 370.92). No import errors/warnings for the assets.
4. **Visual QA previews** — `.tools/recloyso-preview/glb_*.png`: all 17 exported GLBs rendered from
   the re-imported GLB with the fallback palette (iso view + extra front/back renders for the
   apartment shell / office-1 review). Source-scene previews and renders of candidate layouts were
   used for curation; the preview renderer is `tools/blender/render_preview.py`. Aerial site-plan
   renders of the final 16 placements (real GLBs at their layout x/z/yaw on a flat reference plane)
   were produced as a sanity check: `.tools/recloyso-preview/layout_top.png` (orthographic plan,
   orange dot = spawn) and `layout_spawnview.png` (aerial from the spawn side) — no overlaps, clear
   spawn forecourt, readable square; in-game terrain-follows are covered by the client's own run.
5. **Export determinism** — a second full `export_recloyso.py` run reproduced **identical SHA-256 hashes
   for all 17 GLBs** (`DETERMINISTIC: all 17 GLB hashes identical after re-export`); no timestamps or
   random IDs are written, and the validator re-checks all manifest hashes.
6. **In-client validation (reported by godot-client, 2026-12-17)** — the Godot client loaded this
   manifest + `layouts/quarter.json` against the live Rust gateway: **16/16 placements instantiated**,
   **157,378 triangles placed** (= 170,803 pack total minus the 13,425-tri catalog-only dome),
   `missing_asset_ids=[]`, `failed_files=[]`, `no_terrain=0`, `other_face=0`; 17 assets / 16
   placements parsed. Terrain snapping at the placement centre with the −0.12 m sink looked grounded
   at the hero vista (church / offices / library / west lane; no obvious floaters); kept trees,
   lamps and pumps remained visible; **158 worldgen building props were hidden inside the derived
   clear radius of 114.07 m** — matching the builder's report exactly. Collision works: sprinting
   from the anchor across the square stopped on the ground against Office Building 2's west front
   at `(31.61, 10.53, -111.10)` with `on_floor=true`. The HUD lists the 6 largest assets +
   "+10 more in catalog", and the landmark label/beacon sit at the square centroid.
   The client defaults to `--spawn=auto` on Lower Third (gateway anchor `(-40,-140)` +
   `view.recommended_spawn_yaw_deg` −110°); `--spawn=welcome` keeps the rolled position, from which
   the square is only partly visible (behind the west lane row). No placement, prop or terrain
   changes were required after this validation. See the Godot README / verification notes for the
   end-to-end screenshot evidence.

Known warnings (accepted, not failures): the three deep-inside kept props listed in §4, and the
terrain relief of `sport-arena` (2.79 m) and `molstadt-library` (2.61 m).

---

## 7. Regenerating everything

From the repository root (`E:\Dev\GitHub\Tetra` on Windows; use `python` or the bundled runtime):

```powershell
# 0. Inspect sources (optional; writes .tools/recloyso-inspect/*.json)
.tools/blender/blender-5.3.1-windows-x64/blender.exe --background --factory-startup `
  --python tools/blender/inspect_recloyso.py -- --out .tools/recloyso-inspect assets/source/submissions/recloyso/*.blend
.tools/blender/blender-5.3.1-windows-x64/blender.exe --background --factory-startup `
  --python tools/blender/analyze_recloyso.py -- --out .tools/recloyso-inspect assets/source/submissions/recloyso/*.blend

# 1. Export all 17 GLBs + manifest.json (reads assets/source/submissions/recloyso, writes the Godot pack)
.tools/blender/blender-5.3.1-windows-x64/blender.exe --background --factory-startup `
  --python tools/blender/export_recloyso.py

# 2. Rebuild layouts/quarter.json (terrain cache optional; without it geometry is still validated)
#    Cache: python tools/blender/fetch_terrain_cache.py  (or reuse .tools/recloyso-terrain.json)
python tools/blender/build_quarter_layout.py --terrain-cache .tools/recloyso-terrain.json

# 3. Validate manifest + GLBs + layout (pure Python, no Blender needed)
python tools/blender/validate_recloyso.py --terrain-cache .tools/recloyso-terrain.json

# 4. Blender re-import + Godot 4.8 import/load checks
.tools/blender/blender-5.3.1-windows-x64/blender.exe --background --factory-startup `
  --python tools/blender/verify_glb_import.py
.tools/godot/Godot_v4.8-stable_win64_console.exe --headless --path .tools/recloyso-godot-check --import
.tools/godot/Godot_v4.8-stable_win64_console.exe --headless --path .tools/recloyso-godot-check --script res://check.gd
```

`export_recloyso.py` supports `--only id1,id2` for partial rebuilds and `--list` to print the
catalogue; `render_preview.py` renders any source scene or GLB to a PNG; `build_quarter_layout.py
--dry-run` validates the plan and `--scan <asset>` finds flat spots. Everything is deterministic:
the manifest records `generated_at`-free, hash-stable GLBs; the only non-deterministic inputs are
the order of dictionary iteration in future Blender versions and the live Rust terrain (cache it).

The terrain cache `.tools/recloyso-terrain.json` is `{ "cx,cy": [289 bilinear heights] }` sampled from
`/api/godot/chunks/Innangaard/{cx}/{cy}`; it is a dev aid, not committed. Runtime placement always
uses the client's own live gateway sampling.

### Files in the runtime pack

```
godot/assets/models/buildings/recloyso/
  manifest.json                 17 assets + provenance + exclusions + palette policy
  layouts/quarter.json          16 placements + anchor + view + terrain report
  arcanum-church.glb            ... 17 GLBs total (see table in §3)
```

---

## 8. Attribution, licence & contact

- **RecloySo** — original `.blend` models, low-poly Tetra pedestrian-town housing, offices, library,
  Kuppel domes, Arcanum Church, George House, Sport Arenas; submitted to the Tetra project for
  integration into the Godot client.
- Tetra world lore and content are licensed **CC BY-NC 4.0**
  (<https://creativecommons.org/licenses/by-nc/4.0/deed.en>); see [`LICENSE-CONTENT`](../LICENSE-CONTENT).
  These models are contributed under that project content licence; the code of the export tooling is
  covered by the repository's AGPLv3 code licence.
- Credit is recorded in [`CREDITS.md`](../CREDITS.md) (maintained by the project owner); the
  manifest also carries a `contributor_credit` field. RecloySo's lore contributions (houses, Kuppel
  domes, *The Femasbok*, calendar notes, "Shrag", Nocturna/Gatuu) are listed there and in
  [`docs/LORE-COMPENDIUM.md`](LORE-COMPENDIUM.md).
- If you want your handle, link or credit adjusted or removed, open an issue on `sworrl/tetra` or
  contact the project via the Discord / contact in `CREDITS.md`.
- Texture note: the fallback colours in `tools/blender/recloyso_palette.py` are project-authored
  approximations for the missing external images, not claims to RecloySo's original texture art.
  Re-submitting the original image files would allow a texture-faithful re-export through the same
  script.

*Last updated: 2026-12-17.*
