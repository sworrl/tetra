# Tetra Free Assets — Walk-In Kit (CC0 generated enterables & interiors)

> **Status:** interim generated placeholder art, landed 2026-12-17 and ready for Godot integration.
> **Pack:** *Tetra Walk-In Kit* — 4 genuinely walk-in buildings + 25 standalone interior props, 56,026 triangles total, 100 % generated for Tetra and dedicated **CC0 1.0**.
> **Manifest:** [`godot/assets/models/buildings/enterables/manifest.json`](../godot/assets/models/buildings/enterables/manifest.json) (`schema_version` 1.0; `asset_count` 29).
> **Generator source:** [`tools/enterables/`](../tools/enterables/) — see [the generator README](../tools/enterables/README.md) for exact reproduction commands.
> **Verification:** [`tools/enterables/verification_report.json`](../tools/enterables/verification_report.json) — all 29 GLBs pass manifest/GLB checks, Blender 5.3.1 re-import (29/29) and Godot 4.8 headless import/load (29/29); all four buildings pass the 0.70 m capsule walk-in check with every room waypoint reachable and every doorway ≥ 1.10 m × 2.20 m clear.

---

## ⚠️ Human rerender / rework queue (read this first)

**This kit exists so players can walk into buildings now, not because it is final art.** It is *interim, generated placeholder quality*: clean topology, real openings and logical, labelled contents, but assembled from procedural boxes, lathes and generated textures. A human artist should replace or refine it before an art lock. Everything below is tracked per asset in `human_rework` in the manifest.

**Priority queue for human artists (roughly in order):**

1. **RecloySo shells still need handmade interiors and doors.** The submitted RecloySo quarter buildings (`godot/assets/models/buildings/recloyso/`) are exterior/hero shells with limited or no enterable interiors and no working `Door_*` leaves. The Walk-In Kit does **not** modify or retrofit them. They remain hand-authored replacement work: hollow the hero buildings, cut real door/window openings, add hinged doors with hinge-edge origins, furnish interiors and add collision — do not treat this kit as covering them.
2. **Architecture variety & custom hero buildings.** The four walk-ins share one generated vernacular (plaster/brick/timber + gable roof + porch). Author distinct silhouettes, roof forms, wall framing, trims, dormers, signage, porches and district-specific architecture to replace these modules rather than adding more variants of the same kit. Make the tavern bar-front, fireplace surround and shopfronts bespoke.
3. **Replace generated textures with authored texture sets.** All 33 texture files in `tools/enterables/textures/` are procedural (Pillow): plaster, brick, stone, wood, terracotta/slate/corrugated roof, fabric, rug, wallpaper, kitchen tile, metals, signs, posters, paintings, grass. They tile and read well at distance but lack painted wear, bespoke motifs, normal/roughness maps and lore-accurate iconography. Swap in hand-painted PBR sets, keeping material **names** where practical. Update the "Textures" section below if external CC0 textures (with URLs/authors) are ever sourced.
4. **Better furniture silhouettes & props.** Beds, chairs, the stove, kitchen run, workbenches, tools, bottles/tankards, the bar and the fireplace are stylised primitives. Replace with hero assets (carved panelling, turned legs, proper cast-iron range, iron bedsteads, recognisable tools, labelled bottles, cutlery, food platters, rocking chairs, settles, rugs with real weave) and expand the prop library beyond the 25 prefabs.
5. **Signage & lore-prop pass.** Signs/posters are generated board/parchment mock-ups with original placeholder copy ("Willow Cottage", "Harbor Row No. 12", "Tinker & Sons", "The Copper Kettle", plus VEGAB Rail / Mörker Watch / Innanngaard Harvest Fair / Tenants' Notice / Tools Sharpened posters). Replace with lore-approved names, real heraldry, guild marks, ward notices, street numbers, maps and typography; the world/room theme is CC BY-NC project content. Verify names with the lore owners.
6. **Interior lighting & atmosphere.** Emissive `Lantern_Glass`, `Flame`, `Ember_Glow` materials are placeholders for real lights. Add Godot `OmniLight3D`/`SpotLight3D`, GI probes, window light shafts, fire flicker, candle/ember animation, dust/volumetrics, light depending on time-of-day/Mörker weather, and tune exposure. The preview renders use throwaway Blender lights (`PREVIEW_LIGHTS` in `generate_assets.py`), not baked lighting.
7. **Dynamic props, collision & interaction pass.** All static geometry is exported as render meshes only — the manifest gives a `collision_hint`; Godot builds collision from `Structure + Roof + Furniture + Decor`, excluding `Door_*`. Review trimesh cost, per-prop convex hulls and player snag points. Split lootable/usable props (crates, chests, barrels, wardrobes, shelves, tools, crockery) into dynamic or interactable nodes with loot tables/container UI; add a door interaction/animation pass, footstep/audio, and interior nav for NPCs.
8. **LOD, backface & performance review.** Single LOD only, flat-shaded geometry, no occlusion/lightmap data. Author LODs/decimation, merge/instance repeated props, verify backface culling (double-sided where needed), check window glass transparency ordering in Forward+ and mobile, and revisit the triangle budget (see caveats).
9. **Interior storytelling pass.** Add lived-in narrative detail: pinned work orders and blueprints, clothing, food, letters, wear on floors, soot, mending, tailor-made clutter; the current contents are logical but tidy and kit-like.
10. **Custom textures & surface breakup.** Replace flat emissive/`Cloth_*` colours with fabric/leather/iron textures; add roughness/normal maps; break up long wall runs with trims, paneling and plaster patches.

**Not in scope of this pass / known gaps:** there is no forge or repair pit in the workshop (the task listed them as optional; benches + stove are present), no upper floors/lofts, no basement, no quest/NPC scripting, no audio, no destructible/structural-collapse integration (see `docs/ASSET-SPEC.md` Tier 2), and all copy is placeholder lore. The kitchen counters have recess-style sinks/taps (no cut-out basin with drain plumbing).

---

## What is in the pack

Everything lives under [`godot/assets/models/buildings/enterables/`](../godot/assets/models/buildings/enterables/):

| | Count | Files |
|---|---:|---|
| Enterable buildings (`.glb`) | 4 | `models/walkin-cottage.glb`, `models/walkin-tenement.glb`, `models/walkin-workshop.glb`, `models/walkin-tavern.glb` |
| Standalone interior prop prefabs (`.glb`) | 25 | `models/props/prop-*.glb` |
| Manifest | 1 | `manifest.json` (all buildings + props, door contract, clearance data, human-rework notes) |
| Embedded textures | — | every GLB embeds only the materials/textures it uses (31 distinct generated texture files across the pack) |
| Generator / checks | — | `tools/enterables/**` |
| Working previews (not committed) | 22 | `.tools/enterables-preview/*.png` (exterior, cutaway, interior shots per building) + `textures-contact.png` |

All GLBs are **binary glTF 2.0**, metres, **+Y up / front +Z / +X right**, bottom-centre pivot at the outer ground plane `y = 0`, wall footprint centred on X/Z = 0. Yaw is Godot `rotation.y = deg_to_rad(yaw_deg)`. Blender authors in `(x, -z, y)`; the front door faces Blender −Y. Interior floor top is **y = 0.10 m**; each front door has a gentle stone entry ramp (≈ 0.95 m run, 0.10 m rise) that meets the floor at the wall line.

### Enterable buildings

| id | name | file | footprint (m) | clear interior (m) | eave / ridge / overall (m) | tris | GLB | mats / tex | rooms | doors | intended use / placement |
|---|---|---|---|---|---:|---:|---:|---|---|---|---|
| `walkin-cottage` | **Willow Cottage** | `models/walkin-cottage.glb` | 6.5 × 5.5 | 6.06 × 5.06 | 3.20 / 4.80 / 5.90 | 10,601 | 2.59 MB | 38 / 19 | Living & Kitchen + Sleeping Alcove | `Door_Front` | Lower Third / Innangaard worker housing, outskirts, roadside hamlet; hero walk-in for the quarter edge |
| `walkin-tenement` | **Harbor Row No. 12** | `models/walkin-tenement.glb` | 8.5 × 6.5 | 8.02 × 6.02 | 3.24 / 4.86 / 5.98 | 11,566 | 3.57 MB | 45 / 22 | Living-Kitchen + Bedroom (partition + interior door) | `Door_Front`, `Door_Interior` | Dense urban street row (Molstadt / Lower Third); two-room flat demonstrating linked interior rooms |
| `walkin-workshop` | **Tinker & Sons Workshop** | `models/walkin-workshop.glb` | 8.0 × 6.0 | 7.56 × 5.56 | 3.24 / 4.66 / 5.25 | 10,763 | 2.03 MB | 26 / 12 | Open Workshop + half-walled Office Nook | `Door_Front` | Industrial / artisan lot, rail-yard edge, back street; tool-wall showcase + semi-private desk nook |
| `walkin-tavern` | **The Copper Kettle** | `models/walkin-tavern.glb` | 9.0 × 7.0 | 8.52 × 6.52 | 3.30 / 5.00 / 5.15 | 14,897 | 3.86 MB | 41 / 21 | Taproom | `Door_Front` | Village square / roadhouse social hub; bar, hearth, tables, chandelier (bonus 4th building) |

> Overall height includes chimneys / stovepipe; eave = top of walls, ridge = roof ridge. `bounds` in the manifest includes roof overhangs, porch, entry ramp, hanging signs and chimney/flue — use `footprint` for wall extents. All four are **single-storey, genuinely hollow, walk-in** shells with 0.22–0.24 m thick perimeter walls, real door/window openings (frames, sills, muntins, glass panes) and panelled ceilings with exposed beams.
>
> **Triangle budget note:** the brief aimed at ~1.5k–12k tris per building. The three core walk-ins are within it (10.6k / 11.6k / 10.8k). The bonus fourth building, **The Copper Kettle, is 14,897 tris** — ~24 % over the soft budget because of its bar run, back-bar hutch, 5 stools, 2 laid tables + 4 chairs, settle, fireplace, chandelier and barrels. It is flagged here and in `human_rework` for a decimation/LOD pass; drop or merge back-bar bottles/tankards first.

**What is inside each building** (full `contents` lists in the manifest; preview shots in `.tools/enterables-preview/`):

- **Willow Cottage** — porch + hanging "WILLOW COTTAGE" sign, flower box, lanterns, 4 windows with curtains; living-kitchen with lit cast-iron cooker + kettle + flue + brick chimney, fitted kitchen counter with cutting board/loaf/cheese/bowl, two-tier open shelves with jars/bottles/plates, laid farmhouse table + 2 cushioned chairs + lantern/candle/mugs, coat hooks with coat/scarf/hat, red rug, paintings, crate + barrel + firewood; partitioned back **Sleeping Alcove** with made bed (pillow/blanket), two-door wardrobe, iron-bound chest (lantern + ledgers), crates, barrel, blue rug, harbour painting, curtains.
- **Harbor Row No. 12** — ochre plaster front, brick sides, stone quoins/skirt, slate roof, chimney; sign, lanterns, curtained windows, 2 flower boxes; **Living-Kitchen** with 1.9 m fitted counter, inset metal sink + brass tap + tiled backsplash, high window, two-tier shelves, table + 2 blue-cushioned chairs, blue rug, laid table, lit stove, wardrobe, coat hooks, VEGAB Rail + Mörker Watch posters, pendant + wall lanterns, crates/barrel/plant; full-height partition with **hinged interior door** into the **Bedroom** with double bed (2 pillows/plaid blanket), wardrobe, iron-bound chest, writing table + stool + ledgers/candle, red rug, harbour painting, Harvest Fair poster, pendant, plant, sack, crates; windows on three walls with curtains.
- **Tinker & Sons Workshop** — timber siding, corrugated metal roof, timber posts/braces, stone skirt, porch + hanging "TINKER & SONS" sign, lanterns; **Open Workshop** with a central assembly bench (half-built stool, mallet, jar, offcuts), right-wall workbench + vice/plane/chisels/jars/lantern + full wall **tool rack** (hammer, handsaw, spanners, tongs, supply shelf), back workbench under two-tier shelves (plank stack, toolbox, bottles, lantern), two steel lockers, lit stove with tall flue + rain cap through the roof, crates/barrel, plank stack, hardware poster; **Office Nook** behind a 1.28 m timber half-wall with desk, chair, ledgers, ink bottle, table lantern, shelves, coat hooks with coat/scarf/hat, hardware poster and its own window.
- **The Copper Kettle** — sage plaster, timber posts, terracotta roof, porch + hanging "THE COPPER KETTLE — ALES · STEW · ROOMS" sign, flower boxes, lanterns, curtains; **Taproom** with a six-bay bar counter (brass foot rail, panelled front) + stocked back-bar hutch, 5 stools, bar-top tankards/mugs/bottles/lantern/bowl; masonry **fireplace** with stone hearth, brick piers, quoins, stone lintel, lit logs/embers/flames, iron andirons, mantel with candles/tankard/jar, brick chimney breast + chimney, meadow painting; two square tables + 4 cushioned chairs with tankards, mugs, bread/cheese boards, candle/lantern; settle bench with cushions + coat hooks; 2 rugs; wrought-iron **candle chandelier** (open wheel + 5 candles), bar + table pendant lanterns, wall lanterns; barrels, crate, plant; VEGAB Rail / Harvest Fair / Mörker Watch posters + harbour/meadow paintings. The service aisle behind the bar is walkable (waypoint `behind_bar_aisle`).

### Standalone interior props (`models/props/`)

Every prop is a **single mesh node** with a bottom-centre pivot at `y = 0` (floor items) — wall-mounted pieces keep the wall plane at `z = 0` and protrude into `+Z` with the origin at the bottom of the piece (`wall_mounted: true` in the manifest) — and faces `+Z`. Sizes are width × height × depth in metres.

| id | name | file | size W×H×D (m) | tris | KB | pivot / placement |
|---|---|---|---:|---:|---:|---|
| `prop-bed` | Single Bed with Pillow & Blanket | `models/props/prop-bed.glb` | 1.12 × 1.16 × 2.02 | 388 | 351 | floor; head at −Z |
| `prop-table` | Farmhouse Table | `models/props/prop-table.glb` | 1.25 × 0.76 × 0.78 | 140 | 151 | floor |
| `prop-chair` | Cushioned Chair | `models/props/prop-chair.glb` | 0.44 × 0.94 × 0.44 | 188 | 155 | floor; faces +Z |
| `prop-stool` | Round Stool | `models/props/prop-stool.glb` | 0.33 × 0.50 × 0.34 | 96 | 147 | floor |
| `prop-bench` | Settle Bench | `models/props/prop-bench.glb` | 1.60 × 0.46 × 0.42 | 92 | 147 | floor |
| `prop-bookcase` | Filled Bookcase | `models/props/prop-bookcase.glb` | 1.06 × 2.09 × 0.38 | 1,064 | 286 | floor; filled with books, jars, bottle |
| `prop-wardrobe` | Panelled Wardrobe | `models/props/prop-wardrobe.glb` | 1.27 × 2.12 × 0.70 | 580 | 250 | floor |
| `prop-locker` | Steel Worker's Locker | `models/props/prop-locker.glb` | 0.54 × 1.91 × 0.60 | 232 | 155 | floor |
| `prop-stove` | Cast-Iron Stove with Kettle | `models/props/prop-stove.glb` | 1.04 × 2.15 × 1.00 | 540 | 381 | floor; includes 1.2 m flue stub — extend to a chimney |
| `prop-fireplace` | Masonry Fireplace with Lit Fire | `models/props/prop-fireplace.glb` | 2.85 × 3.08 × 1.06 | 702 | 537 | floor against wall; wall/back plane at −Z (protrudes +Z) |
| `prop-kitchen-counter` | Kitchen Counter with Inset Sink | `models/props/prop-kitchen-counter.glb` | 1.95 × 1.50 × 0.66 | 792 | 469 | floor against wall; back at −Z, includes tiled splash |
| `prop-wall-shelf` | Kitchen Wall Shelves (2 tiers) | `models/props/prop-wall-shelf.glb` | 1.44 × 0.73 × 0.25 | 369 | 167 | wall; z = 0 plane, extends +Z |
| `prop-crate` | Slatted Wooden Crate | `models/props/prop-crate.glb` | 0.61 × 0.58 × 0.64 | 132 | 150 | floor |
| `prop-barrel` | Staved Barrel | `models/props/prop-barrel.glb` | 0.59 × 0.88 × 0.56 | 240 | 226 | floor |
| `prop-chest` | Iron-Bound Blanket Chest | `models/props/prop-chest.glb` | 1.03 × 0.48 × 0.57 | 400 | 308 | floor |
| `prop-lantern` | Brass Carriage Lantern | `models/props/prop-lantern.glb` | 0.19 × 0.36 × 0.20 | 193 | 81 | floor / tabletop; warm emissive glass |
| `prop-pendant-lantern` | Hanging Iron Lantern | `models/props/prop-pendant-lantern.glb` | 0.27 × 1.05 × 0.26 | 291 | 158 | ceiling: origin at ceiling rose, hangs in −Y (not bottom-centre) |
| `prop-rug` | Woven Red Rug | `models/props/prop-rug.glb` | 2.33 × 0.014 × 1.50 | 38 | 168 | floor; top at y = 0.014, walkable |
| `prop-wall-art` | Framed Meadow Painting | `models/props/prop-wall-art.glb` | 0.91 × 0.71 × 0.095 | 190 | 286 | wall; z = 0 plane, extends +Z |
| `prop-poster` | VEGAB Rail Poster | `models/props/prop-poster.glb` | 0.44 × 0.59 × 0.02 | 14 | 434 | wall; z = 0 plane, extends +Z |
| `prop-tool-rack` | Wall Tool Rack with Tools | `models/props/prop-tool-rack.glb` | 1.98 × 1.35 × 0.265 | 653 | 409 | wall; z = 0 plane, extends +Z |
| `prop-coat-hooks` | Coat Peg Rail with Coat & Hat | `models/props/prop-coat-hooks.glb` | 1.00 × 0.86 × 0.36 | 248 | 155 | wall; z = 0 plane, extends +Z |
| `prop-wall-lantern` | Bracket Wall Lantern | `models/props/prop-wall-lantern.glb` | 0.19 × 0.52 × 0.33 | 233 | 154 | wall; z = 0 plane, extends +Z |
| `prop-potted-plant` | Flowering Potted Plant | `models/props/prop-potted-plant.glb` | 0.41 × 0.63 × 0.36 | 254 | 25 | floor; flat-colour materials only (no texture) |
| `prop-sack` | Burlap Sack | `models/props/prop-sack.glb` | 0.45 × 0.52 × 0.45 | 130 | 79 | floor |

All 13 requested furniture/prop categories are covered: bed, wooden table, chair, shelf/bookcase, wardrobe/locker, stove/fireplace, kitchen counter/sink, crate, barrel, lantern (table + pendant + wall), rug, wall art/poster, tool rack — plus stool, bench, chest, coat hooks, potted plant, sack. The same builders are reused inside the buildings.

---

## Door contract (what Godot integration can rely on)

Full details are in the manifest (`door_convention`, and per building `doors[]` + `nodes`):

- Each building GLB has **one root Empty node** named `<NameWithoutSpaces>_Root` at the origin, whose children are the static mesh nodes **`Structure`**, **`Roof`**, **`Furniture`**, **`Decor`** (all with identity transforms, geometry in building space) and the hinged mesh nodes whose names start with **`Door_`** (`Door_Front`; tenement also `Door_Interior`). Hierarchy depth is 2; there are no helper empties per prop.
  - `Structure` = walls with openings + frames/sills/muntins/glass, foundation/floor, exterior skirt, corner posts/top plate, gable braces, porch posts/roof/beams, entry ramp.
  - `Roof` = gable roof slopes, ridge cap, gable infill + vents, ceiling, exposed beams, chimney / flue / pipe cap. **Hide `Roof` for a cutaway/dollhouse view** or when the player enters, if desired.
  - `Furniture` = all furniture and contents; `Decor` = signs, curtains, wall art/posters, lanterns, window boxes, rugs (rugs are in Furniture), coat hooks, etc.
- **`Door_*` node origin = the hinge edge at interior-floor height** (`hinge_position` [x, 0.10, z]) on the wall mid-plane. The leaf mesh is authored in door-local space: **+X from the hinge across the opening**, +Y up, ~0.05 m thick; `width_m` is the leaf width, `height_m` the leaf height. Leaf geometry in GLB local X spans `[0.012, width − 0.012]`, height from ≈0.008 to `height`.
- Each `Door_*` node is exported **slightly ajar** so it is visible and clear of the frame: node `translation = hinge_position`, `rotation.y = deg_to_rad(rest_yaw_deg)` where `rest_yaw_deg = hinge_yaw_deg + rest_angle_deg`.
  - **Closed pose:** `rotation.y = deg_to_rad(hinge_yaw_deg)`.
  - **Open pose:** `rotation.y = deg_to_rad(hinge_yaw_deg + open_angle_deg)`; lerp `rotation.y` between the two, keeping `translation` fixed.
  - `hinge_yaw_deg` = rotation.y when closed (0 ⇒ leaf points along local +X from a left hinge; 180 ⇒ leaf points along local −X from a right hinge). `open_angle_deg` is the signed delta around +Y (positive = counter-clockwise seen from above, +X swings toward −Z). `swing_direction` is human-readable. `hinge_axis` is `+Y`.
  - Front doors: hinge on left jamb, `hinge_yaw_deg 0`, `open_angle_deg +84…+86`, rest +22…+25 ⇒ all open **inward**. Tenement `Door_Interior`: hinge right jamb at `[2.73, 0.10, −0.55]`, `hinge_yaw_deg 180`, `open_angle_deg −86`, `rest_angle_deg −40`, rest yaw 140 — opens inward into the bedroom; its leaf sits under the header and clears the wardrobe.
- **Clear openings** (structural, measured from static geometry at the door mid-plane): front doors **1.24–1.30 m wide × 2.24 m high**; tenement interior door **1.10 m × 2.24 m** — all ≥ the ASSET-SPEC minimum 1.10 × 2.20 m for a 0.7 m × 1.8 m capsule. Frame trim sits *outside* the opening span so it does not narrow the clear opening.
- **Static collision:** build from `Structure + Roof + Furniture + Decor` only; **exclude all `Door_*` leaves** (or give them a thin dynamic collider). Interior floor top = **y = 0.10**; the entry ramp is a walkable wedge meeting the floor at the front wall, so a capsule can climb from outer ground `y = 0`. Rugs, hearth pads and the ramp are ≤ 0.17 m high; beams/pendants/wall lanterns/signs are above head height (walkcheck ignores `y ≥ floor + 1.86` and `y ≤ floor + 0.075`).
- Manifest `clearance` per building: `reachable_interior_area_m2`, `interior_clear_rect_area_m2`, `waypoints[]` (x, z, room, reachable), `door_measurements[]` (measured clear width/height vs required 1.10/2.20, `passes_spec`), `capsule_diameter_m 0.70`, `grid_step_m 0.05`, `start` on the entry ramp. `entrance` gives opening span, clear width/height, ramp + porch geometry. `nodes.triangles_by_node` lists exact triangle counts per node.

### Verification evidence (2026-12-17)

- **GLB ↔ manifest checks:** 29/29 assets — file exists, bytes + SHA-256, valid GLB/glTF 2.0, node hierarchy (root Empty + static nodes + `Door_*` as direct children, identity static transforms), triangle counts equal manifest, material names/counts equal manifest, every texture embedded as a bufferView image, door translation = hinge and yaw = rest yaw (±0.05°), static bounds = manifest bounds (±0.05 m), floor y = 0.10, props single-node/size match. Re-run: `python tools/enterables/verify_assets.py`.
- **Blender 5.3.1 re-import** (`tools/enterables/verify_reimport.py`, real `bpy.ops.import_scene.gltf`): all 29 GLBs re-imported into clean scenes; triangle counts, material names, embedded images decoded, static node names, bounds, and every door's hinge position / rest yaw / local leaf extents match — **29/29 ok** (`.tools/enterables-preview/reimport_report.json`).
- **Godot 4.8 import/load** (`tools/enterables/run_godot_check.py`, isolated project `tools/enterables/godot_check/`, real glTF importer + `load()` + `instantiate()` headless): all 29 GLBs load, triangles and material names match, static nodes present, every `Door_*` is a `MeshInstance3D` at the expected hinge position with the expected `rotation.y` — **29/29 ok** (`.tools/enterables-preview/godot_report.json`). The check runs in a separate project so it does not touch the main `godot/` project or its `.godot` cache.
- **Numeric walk-in / doorway clearance** (`kit/walkcheck.py`, re-run live by `verify_assets.py`): a 0.35 m radius capsule (0.70 m diameter) is flood-filled on a 5 cm grid against all static non-`Door_*` triangles with `floor+0.075 < y < floor+1.86`; it starts on the entry ramp outside the front door. All waypoints are reachable in all four buildings:

| building | reachable interior area / clear-rect area | fraction | waypoints reachable | measured door clear W × H (m) |
|---|---|---:|---|---|
| `walkin-cottage` | 9.39 / 30.66 m² | 30.6 % | 8 / 8 | `Door_Front` 1.24 × 2.24 |
| `walkin-tenement` | 16.82 / 48.28 m² | 34.8 % | 11 / 11 | `Door_Front` 1.25 × 2.24; `Door_Interior` 1.10 × 2.24 |
| `walkin-workshop` | 17.04 / 42.03 m² | 40.5 % | 11 / 11 | `Door_Front` 1.25 × 2.24 |
| `walkin-tavern` | 20.96 / 55.55 m² | 37.7 % | 12 / 12 | `Door_Front` 1.30 × 2.24 |

  The reachable area is deliberately conservative: the raster expands every obstacle by the capsule radius (so each piece of furniture costs ~0.7 m of surrounding walkable band), treats any triangle in the capsule height band as blocking, and ignores movable door leaves. A fraction of ~30–40 % is expected for a fully furnished room and means the remaining floor is genuinely clear for the capsule — it is not a measure of empty floor area. Waypoint lists cover each room, entries, furniture fronts, the workshop office nook and the tavern service aisle.
- **Preview inspection:** every building has exterior, cutaway (with `Roof` hidden) and interior renders in `.tools/enterables-preview/` (`walkin-<id>-*.png`); the 22 renders were visually inspected during authoring (signs visible from the front, wall materials correct, firebox dark, no camera-inside-furniture shots, doorways open and framed, beds/furniture on the floor). `textures-contact.png` shows all generated textures.
- Machine-readable summary: `tools/enterables/verification_report.json` (`all_ok: true`), manifest `verification` block (`fully_verified: true`, 29 GLBs checked, 29 Blender re-imported, 29 Godot-loaded).

---

## Licensing & provenance

- **Generated pack dedication: CC0 1.0 Universal (public domain).** All geometry, generated textures, manifest and docs in this pack are original work generated by the scripts in `tools/enterables/` for this repository and are dedicated to the public domain under CC0 1.0. No attribution is required for the generated geometry/textures themselves; credit "Tetra Walk-In Kit (CC0)" is appreciated.
- **World / room theme remains CC BY-NC 4.0 project content.** In-world names, signage text, poster copy and lore references ("Tetra", "the Tetrahedron", "Mörker", "Vegab Rail", "Innanngaard", "Harbor Row", "The Copper Kettle", "Lower Third", "Tinker & Sons") are part of the Tetra setting. Used inside Tetra, the surrounding project content stays under CC BY-NC 4.0 ([`LICENSE-CONTENT`](../LICENSE-CONTENT)); the CC0 dedication here does not grant rights to the Tetra setting/lore outside the project's content licence. Sign/poster copy is placeholder lore — verify with the lore owners before shipping.
- **No downloaded or third-party art.** All 33 textures are procedurally generated by `tools/enterables/kit/texgen.py` (Pillow/numpy); **no ambientCG / Poly Haven / other downloaded textures were used** (none needed). No external models, no X-marked canon art, no ripped assets. Type on signs/posters was rasterised from locally installed Georgia / Segoe UI fonts into original generated textures (not redistributed as fonts).
- **Contributor:** generated CC0 pack assembled for Tetra by the `enterable-assets` workstream (2026-12-17); the only external contributor asset in this area remains RecloySo's pack (`recloyso/`, `docs/SUBMISSIONS.md`), which is untouched.
- **Replacing in place:** keep the manifest **ids**, file paths, node names (`Structure`, `Roof`, `Furniture`, `Decor`, `Door_Front`, `Door_Interior`), hinge-origin door convention, forecourt/pivot conventions and `entrance`/`floor_y` semantics, and Godot integration will keep working when handmade art replaces these GLBs. Update the manifest's `human_rework`, `description`, `triangles`, `materials`, `glb_sha256` and verification flags when you swap files. If a handmade building changes footprint or door positions, update `footprint`/`walls_clear_*`/`doors`/`clearance` accordingly (ids stay stable).

### Generated textures (all CC0, reproduced by `tools/enterables/kit/texgen.py`)

33 files in [`tools/enterables/textures/`](../tools/enterables/textures/) (regenerated deterministically; embedded copies live inside the GLBs):

- **Tiling 512² JPEGs:** `plaster_cream`, `plaster_ochre`, `plaster_sage`, `plaster_interior`, `brick_red`, `stone_base`, `wood_floor`, `wood_siding`, `wood_furniture`, `wood_dark`, `roof_terracotta`, `roof_slate`, `roof_metal`, `metal_iron`, `metal_brass`, `fabric_blanket`, `fabric_linen`, `wallpaper_stripe`, `tile_kitchen`; `grass` (preview ground only, never exported).
- **Full-UV signs (512×176 PNG):** `sign_cottage`, `sign_tenement`, `sign_workshop`, `sign_tavern` — rendered sign boards including painted borders + Tetra triangle / hammer / lantern emblems.
- **Full-UV posters (384×512 PNG):** `poster_rail` ("VEGAB RAIL — The Line Runs On"), `poster_morker` ("MÖRKER WATCH — Lamps Lit by Dusk"), `poster_harvest` ("INNANGAARD — Harvest Fair"), `poster_tenants` ("HARBOR ROW — Tenants' Notice"), `poster_hardware` ("TINKER & SONS — Tools Sharpened").
- **Full-UV paintings (384×288 PNG):** `art_meadow` (rolling hills, path, sun, trees), `art_harbor` (dusk harbour, lighthouse, sailboat, birds).
- **Full-UV rugs (512×384 JPG):** `rug_red`, `rug_blue` (geometric medallion rugs with borders).
- **Flat PBR / emissive materials** (`Glass_Window` translucent 0.28 alpha; `Lantern_Glass`, `Flame`, `Ember_Glow` emissive; `Dark_Interior`, ceramics, glass bottles, cloth, book covers, bread/cheese, leaf/flower, terracotta, wax, coal). `Glass_Lantern` etc. read well in Godot but are placeholder emissives — see lighting queue item 6.
- **Tile sizes** are declared per material in `tools/enterables/kit/materials.py` (metres per repeat, e.g. plaster 2.4 m, brick 1.6 m, wood floor 2.0 m); tiling UVs are world-space box-projected, so adjacent wall panels/trim align. Full-UV images use explicit 0–1 UVs.

---

## Known caveats & integration notes

- **No collision shapes are embedded in the GLBs.** This is intentional (Godot builds trimesh/convex per the task contract). Use the manifest `collision_hint`: static trimesh from `Structure + Roof + Furniture + Decor`, exclude `Door_*`; give door leaves a thin dynamic shape or animate them without static collision. Floor/wall/roof underside geometry is included in `Structure`/`Roof` so a concave collider works; convex decomposition per furniture piece is cheaper if you split `Furniture` on import.
- **Entry step:** outer ground is y = 0, interior floor top is y = 0.10. A stone ramp (≈0.95 m run, ~6° slope, 1.8–1.9 m wide) meets the floor at the front wall; there is also a stone plinth/skirt around the building. If your character controller does not handle a 0.10 m lip at the wall/threshold line, add a collision ramp from `entrance.ramp` or snap the player to `floor_y` inside the footprint. Doorway sill is flush with the interior floor (no raised threshold).
- **Doors are exported ajar** (rest pose 22–25° for front doors, 40° for the tenement interior door). If your interaction code expects a closed door at spawn, set `rotation.y = deg_to_rad(hinge_yaw_deg)` on load; otherwise use the exported `rest_yaw_deg`.
- **`Roof` node includes ceiling/beams/chimney.** Hiding `Roof` is a clean cutaway (as in previews), but also removes the ceiling and flue/chimney — fine for a character inside, not for an aerial view.
- **Single LOD; flat-shaded faceted geometry** (intentional low-poly style). No LODs, lightmaps, occlusion, normal maps, or collision meshes. Bevels are used on hero silhouettes only to hold the triangle budget.
- **Tavern is over the soft 12k tri aim (14,897).** Cottage 10,601, tenement 11,566, workshop 10,763. Props add 8,199 tris total if all were instanced once; instancing is free at runtime.
- **Props:** `prop-pendant-lantern` has a top-centre ceiling-rose pivot (hangs in −Y), not bottom-centre; wall-mounted props use a bottom-centre pivot **on the z = 0 wall plane**, extending into +Z; the fireplace and kitchen counter are floor pieces that sit against a wall at −Z (the counter includes a tiled backsplash up to 1.50 m). `prop-stove` includes a 1.2 m flue stub (overall 2.15 m) — extend it to a chimney when placed outdoors/under a roof. `prop-potted-plant`, `prop-sack` and some material slots are flat-colour only (no texture). Sizes in the table include small protrusions (handles, fringe).
- **Generated textures are stylised** and some patterns (terracotta roof, stone, wallpaper, plinth) repeat visibly on large surfaces; the signs/posters are ~170–430 KB PNGs each, making some GLBs larger than their triangle count suggests (e.g. `prop-poster` 14 tris / 434 KB; `walkin-tavern` 3.86 MB with 21 textures). Texture compression/atlas work is part of the human rework.
- **Emissive/transparent materials:** `Glass_Window` uses alpha blend (0.28); verify sorting in Forward+ and mobile/Compatibility. Lantern/candle/flame/ember emission is placeholder warm glow (Godot may import `KHR_materials_emissive_strength`; add real lights).
- **Preview renders are Blender Eevee stills** with throwaway preview lights/ground/path and a Nishita sky, not in-engine captures. `.tools/` is git-ignored working space; previews are referenced here for local inspection and can be copied to `docs/images/` by the docs owner if they should be published.
- **Lore/copy caveat:** names like "Willow Cottage", "Harbor Row No. 12", "Tinker & Sons" and "The Copper Kettle" are placeholder generated names, not canon; poster/sign text is placeholder. The project's prompt said the user wanted free assets "available in the readme and called out for human rerender or rework" — this document + the per-asset `human_rework` arrays are that callout. README/root docs are owned by the lead and are not edited by this pack.
- **No network fetches were required** (no CC0 downloads attempted; generation is deterministic/offline given the fonts listed above).
- **Worktree scope:** this pack touches only `tools/enterables/**`, `godot/assets/models/buildings/enterables/**`, `docs/FREE-ASSETS.md` and working files under `.tools/enterables-preview/**`. It does not edit Godot scripts, `recloyso/**`, README, layouts, crates or web.

---

## Reproduce / rebuild

```powershell
# from the repo root (E:\Dev\GitHub\Tetra)
# 1. regenerate all procedural CC0 textures (needs a Python 3 with Pillow + numpy;
#    the bundled DSH runtime Python works)
& 'C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe' tools/enterables/kit/texgen.py

# 2. export all GLBs + manifest + preview renders (Blender 5.3.1 portable, headless)
& '.tools\blender\blender-5.3.1-windows-x64\blender.exe' --background --factory-startup `
    --python tools/enterables/generate_assets.py -- --skip-textures

# 3. verify: Blender re-import, Godot 4.8 isolated import/load, manifest/GLB/walkcheck merge
& '.tools\blender\blender-5.3.1-windows-x64\blender.exe' --background --factory-startup --python tools/enterables/verify_reimport.py
& 'C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe' tools/enterables/run_godot_check.py
& 'C:\Users\JustinEarl\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe' tools/enterables/verify_assets.py
```

`generate_assets.py` auto-runs the texture generator if textures are missing (it searches `TETRA_PYTHON`, the bundled DSH runtime Python, then `python`); pass `--only walkin-cottage`, `--skip-props`, `--skip-render`, `--no-manifest` for quick iteration. See [`tools/enterables/README.md`](../tools/enterables/README.md) for the full CLI, file map and how to extend the kit. `tools/enterables/textures/` contains the generated source textures; GLBs embed their own copies, so they can be rebuilt without the texture cache as long as `texgen.py` runs.

*Last regenerated: 2026-12-17. Manifest `fully_verified: true`; 4 buildings + 25 props, 56,026 triangles, 29/29 GLBs verified in Blender 5.3.1 and Godot 4.8.*
