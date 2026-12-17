# World Rework — Rail, Water, and Walk-In Buildings

This pass responds to three concrete world-generation reports:

- Trains were scattered beside a stepped, mis-aligned track instead of forming one connected train on one continuous line.
- Water was absent as a visual and physical system: damp tiles were painted blue, with no downhill routing from the tetrahedral gravity field and no Godot water surface or flow.
- Buildings were sealed boxes surrounded by one large collision AABB; nobody could approach a door, open it, or enter a furnished interior.

The world is still in alpha. This document states what is implemented now, how to reproduce it, what is generated or free, and what a human artist, level designer, or simulation developer should rework next.

**Independent QA:** `qa-verifier` built its own server from this source and ran [tools/verify_world_rework.py](../tools/verify_world_rework.py) plus real windowed Godot runs: **PASS, 65/65 checks**, no blocking product defects. Full evidence, commands, screenshot review, the disclosed workshop auto-enter flake and the rejected QA-steer A/B are in [docs/verification/world-rework.md](verification/world-rework.md). Proof images: `docs/images/world-rework-{water,train,walkin-exterior,walkin-interior,walkin-bedroom}.png`.

## 1. Continuous rail and coupled trains

### What was wrong

`crates/tetra-worldgen/src/districts.rs` emitted one track prop per tile whenever a tile centre happened to be within 1.1 m of `rail_center_x(z)`. The renderer drew each 2 m tile unrotated, so the track stepped between tile columns (`x = 61`, `x = 63`) and pointed across the route instead of along it. Train cars were emitted on a separate parallel line at `rail_center_x(z) + 7`, one car every 20 m, with 13 m gaps — cars beside each other, never coupled.

### Current generation

The new `crates/tetra-worldgen/src/rail.rs` models the VEGAB mainline analytically in world space instead of through tile-aligned clutter props.

- **One line:** `x(z) = 58 + 6 cos(0.004 z)` on Innangaard (`RAIL_FACE`), from z = -2048 m to 4400 m. Track centres are sampled every 1.9 m along Z. Each 2.2 m track segment overlaps its neighbour by 0.3 m, including across 32 m chunk seams.
- **Tangent alignment:** every item carries `yaw_deg = atan2(-tz, tx)` (Godot `rotation.y`), so the model's local **+X** long axis points along the line. There is one track layer, not a second parallel row.
- **Coupled consists:** two deterministic freight trains are generated on that same centreline. Each car is placed at `x(z)` with the same tangent yaw. All cars in a consist share `consist_id`, have sequential `car_index`, and are separated by an 8.2 m centre-to-centre pitch (7.4 m wagon + 0.8 m coupler gap; the locomotive is 7.8 m long, giving a 0.6 m locomotive-to-wagon gap).
  - `freight-lower-third` — locomotive + 4 wagons = **5 cars**, centres z = -158.0 to -125.2, x ≈ 62.84–63.26. Body spans z ≈ -161.9 to -121.5 in chunks `(Innangaard, cx=1, cy=-5/-4)`. This is about 103 m east of the Lower Third spawn: a real train on one track, not a row of cars.
  - `yard-freight` — locomotive + 3 wagons = **4 cars**, centres z = 16.0 to 40.6, x ≈ 63.92–63.99, in chunks `(1,0)` and `(1,1)`.
- **Grounding:** each item's `y` comes from the current generated terrain at its centre, after water carving. Train centres all lie on the centerline within centimetres; track and car geometry may extend into a neighbouring chunk even though each item is listed only by its centre chunk.
- **Legacy props removed:** `generate_structured_props` no longer emits `RailTrackSegment` or `VegabTrainCar`. Their `PropKind` variants remain for wire compatibility only.

### Runtime data

`GET /api/godot/chunks/{face}/{cx}/{cy}` now has a top-level `rail` object (in addition to `terrain`, `delta`, `water`):

```json
{
  "rail": {
    "items": [
      {
        "kind": "rail_track",
        "x": 62.85, "y": 2.31, "z": -158.95,
        "yaw_deg": -89.19,
        "length": 2.2,
        "consist_id": "", "car_index": -1, "car_count": 0
      }
    ],
    "track_count": 17,
    "train_count": 4,
    "consist_ids": ["freight-lower-third"]
  }
}
```

`kind` is `rail_track`, `train_loco`, or `train_wagon`. Coordinates are world-space centres in metres. `length` is the design length along local +X. The Godot client renders this top-level scene; the old tile props are not drawn.

### Godot rendering

`godot/scripts/rail_network.gd` consumes the top-level `rail` object from each chunk payload. It builds continuous ballast, sleepers, tie plates and twin rails per `rail_track` item, and a distinct olive/gold VEGAB locomotive plus four-axle freight wagons with drawbar/knuckle couplers, a headlamp and car collision on layer 2. The world add-chunk seam in `world.gd` accepts optional `water` and `rail` arguments; `main.gd` forwards both top-level objects and logs counts. Rendering a consistent view uses:

Practical documented run (use an up-to-date binary on its own port):

```powershell
$godot = ".\.tools\godot\Godot_v4.8-stable_win64.exe"
& $godot --path godot -- --autoconnect --name=RailShot --region=LowerThird `
  --server-url=ws://127.0.0.1:18377/ws --spawn-at=66.3,-170 --look-at=62.9,-143 `
  --pitch=-10 --hide-hud --quit-after=12 `
  --screenshot=E:/Dev/GitHub/Tetra/.tools/world-render-preview/train-d-clean.png
```

The committed proofs are `godot/screenshots/03-water-flow.png` (stream hotspot flowing into the Lower Third Basin), `04-connected-train.png` (locomotive + 4 wagons viewed along the mainline) and `05-lower-third-basin.png` (basin and foreground rails). `--no-water`, `--no-rail`, `--freeze-water` and `--hide-hud` are documented QA switches in `godot/README.md`.

At world ready, the verified fresh-DB run reported 121/121 chunks, 16/16 quarter buildings, 3,979 wet vertices in 19 water bodies (5 flowing, 14 still; 62 water chunks), and 186 track segments with 9 cars / 2 complete consists (5/5 `freight-lower-third`, 4/4 `yard-freight`). **Streaming caveat:** those totals need the 121-chunk window to reach chunk row `cy=1` (e.g. the yard-side stream). Windows centred at `cy=-5` stream only **7 of 9** cars — `freight-lower-third` is always complete 5/5, while `yard-freight` appears as 2/4 because its last cars lie in `cy=1`; the gateway scene is still coherent. Water collision/swimming and moving trains are not implemented; see the human queue below.

### Verification

Run `cargo test -p tetra-worldgen`. The rail unit and integration tests cover continuity and 0.3 m overlaps, tangent/chord agreement, unique ownership across chunk seams, coupled consist order/pitch, all cars on the centreline, both named consists, deterministic output, and absence of legacy rail/train props.

### Human rerender / rework queue

- [ ] **Replace the code-built track and train meshes** with authored VEGAB assets (cast bogies, brake gear, coupling chains/hoses, locomotive cab glazing, weathered olive/gold livery, destination boards, freight variants). The current geometry is generated in Godot as a readable interim; it is not final hero art.
- [ ] **Add motion and audio:** the trains are static museum pieces in this pass. A human should add a route schedule/speed curve, wheel rotation, rail-joint clacks, brake/steam effects, and optional passenger service.
- [ ] **Extend the line:** the mainline is Innangaard-only and ends at z = -2048 / +4400. Add authored stations, sidings, signals, catenary/poles, a proper loop or terminus, and a route toward Breakthrough Pass if revisiting the old east-west spur.
- [ ] **Suspension and slope:** cars use a rigid body orientation from the centre tangent and centre height; add slight grade pitch and curve roll, or split bodies/bogies, if looking closely at long trains.
- [ ] **Re-check yard composition by hand:** five-car and four-car consists are deterministic targets for screenshots/playtests, not a narrative railway layout. Add loading docks, sheds, parked wagons, and safe player paths.
- [ ] **Bevy legacy client:** its old tile prop renderer no longer receives those two prop kinds. Port the `rail` consumer or deliberately retire that view once Godot is the only shipped client.

Source of truth: `crates/tetra-worldgen/src/rail.rs`, `crates/tetra-worldgen/tests/rail_scene.rs`, gateway wiring in `crates/tetra-server/src/godot.rs`.

## 2. Gravity-aware water and downhill flow

### What existed before

- Water was a colour condition (`height < -4.2`) and a small per-chunk cellular sim in `tetra-sim/src/water.rs` that the server never stepped. Godot rendered no water surface and no flow.
- The only river carve was a sine valley in the far north; the Lower Third had some low blue tiles but nothing that read as a stream, lake, or moving water.

### Current model — `tetra-gravity-head-v1`

The new `crates/tetra-worldgen/src/hydrology.rs` builds a deterministic drainage atlas for every `(seed, face)` from the real pre-hydrology terrain and the existing `tetra_core::sample_tetra_gravity`.

1. **Effective hydraulic head.** On a face, gravity pulls horizontally toward the face centroid (the `pullback_xz` from `sample_tetra_gravity`). The gravitational potential per unit mass, written as metres of head, is `V = -(pullback_x * x + pullback_z * z) / cos(tilt)` — algebraically `|p|^2 / r_inscribed` outside the breach seam. The effective head is `H = terrain_height + V`. On flat ground `H` is a bowl with its minimum at the face centroid; ridges shed water away. Inside the Innangaard↔Chasma breach seam the existing gravity sample zeroes pullback; using that zero directly would punch a multi-kilometre artificial hole, so hydrology uses the analytic continuation `|p|^2 / r_inscribed` there to keep `H` continuous.
2. **Routing at 10 m.** Each face gets a world-aligned 10 m atlas (2081 × 1801 cells). A priority flood from the global minimum computes lake fill; lakes are depressions where `fill - H > 3 cm`. The terminal sink is raised by 1.25 m into a real endorheic terminal lake. Non-lake cells route by D8 steepest descent of effective head. Upstream drainage area accumulates in reverse flood order. Formal districts (Molstadt grid/plaza, The Peak, Asterholm, VEGAB yard, Fjellvik, Chasma compounds) are drained so buildings do not flood; Lower Third slums may pond.
3. **Rivers and lakes.** Cells with drainage area at least 0.40 km² form directed river reaches; half-width grows from 1.8 to 8.5 m and centre depth from 0.35 to 2.2 m with the square root of drainage area. Lakes are sinks: flow terminates there. Every face drains to its own terminal lake; `CROSS_FACE_ROUTING = false` in v1 and the breach is an inward-draining notch, not a conduit.
4. **2 m refinement and terrain.** At every 2 m chunk vertex the generator produces lake or river water, carves a bed under rivers/lakes so water sits below its banks (minimum depths enforced), and protects graded rail/road corridors. `WorldGenerator::sample_height` returns the final carved terrain. `sample_water` returns depth, flow, speed, carve, surface, effective head, and kind. `generate_chunk_with_water` returns both terrain and water for the gateway. Because channel centres follow the 10 m routing atlas and are refined only in cross-section at 2 m, fine terrain noise reads as bed roughness/pools.
5. **Flow direction.** `flow_x`/`flow_z` are horizontal **velocity components in m/s** (magnitude = `speed`) computed from steepest descent on the rendered water-surface effective head at 1 m lookahead, requiring a lower value at both 1 m and 2 m. Lakes and dry samples have zero flow. Vertical surface height can rise toward the face centroid while effective head falls; that is the expected equipotential on a tilted face, so downhill invariants are checked against effective head, not raw Y.

### Gateway and bootstrap data

Each chunk response now includes (top-level, aligned to the 17 × 17 terrain height grid, index `vz * 17 + vx`):

```json
{
  "water": {
    "model": "tetra-gravity-head-v1",
    "resolution": 17,
    "depth": [0.0, "... 289 finite metres, 0 = dry"],
    "flow_x": [0.0, "... 289 velocity components, m/s"],
    "flow_z": [0.0, "... 289 velocity components, m/s"],
    "speed": [0.0, "... 289 magnitudes, m/s"]
  }
}
```

Water surface Y = terrain vertex Y + depth. Godot uses depth above ~0.04 m as wet; flow vectors animate the river shader downstream, while still lakes have zero speed. Water is suppressed on protected road/rail beds (dry culvert gaps at crossings).

`GET /api/godot/bootstrap` now includes a `hydrology` summary: model, resolution, atlas-resolution counts per face (river cells/length, lake cells/area, max lake depth/drainage, terminal basin) and named wet **hotspots**. Default seed 4207374 on Innangaard:

| hotspot | kind | world x, z | note |
|---|---|---|---|
| Lower Third Slagwater Run | stream | -2, -252 | ~118 m south of the Lower Third spawn, sample depth 0.82 m, speed 1.01 m/s; best close screenshot |
| Lower Third Basin | lake | 15, -225 | ~101 m from spawn, sample depth 2.62 m |
| Innangaard Great River | river | 19.7, 70 | main valley river |
| Molstadt East Millpond | lake | 185, 85 | mill pond |
| Innangaard Terminal Basin | lake | -155, -15 | face terminal lake |

The summary also lists hotspots for Chasma, Perata and Neder, each of which is modelled and has its own terminal lake.

### Verification

- `cargo test -p tetra-worldgen`: hydrology unit + integration tests cover valid chunk fields, determinism, height/surface consistency, hotspots wet on all four faces and a river near Lower Third, lake sinks with near-zero flow, gravity-only flat-plane drainage toward the centroid on all four faces, and across 121 chunks: 3,715 wet vertices, 961 flowing, 2,754 lake, **2,862 forward probes at 0.5/1/2 m steps with maximum head rise 0.0**, chunk-edge max difference 0.0.
- `cargo test -p tetra-server`: 11 tests pass in isolation. The gateway contract test checks `water` arrays, flow/speed consistency, zero flow in lakes, seam agreement and the new `rail` field.
- Timing (debug, warm atlas): 121 chunks terrain+water ≈1.0 s. Cold first face atlas + chunk ≈2.6–3.0 s; bootstrap summary across all four cold atlases ≈6.8–7.0 s once, then cached (cache bounded at 12 seed/face entries).

### Honest limits and human rework queue

- [ ] **Not a transient CFD simulation.** It is a static equilibrium drainage model: no rainfall, evaporation, flood waves, sediment, or seasonal dam release. The legacy cellular sim in `tetra-sim/src/water.rs` still exists but is not authoritative for this world. A simulation developer should decide whether to evolve this atlas or replace the renderer feed with a stepped solver.
- [ ] **Per-face endorheic routing.** `CROSS_FACE_ROUTING = false`: the gravity potential is the face-plane potential of `sample_tetra_gravity` plus a seam continuation, not a full 3D polyhedral gravity solver. V1 should be extended if water is meant to spill through the geological breach or over ridges between faces.
- [ ] **10 m routing / 2 m carving.** Add finer re-routing or adaptive resolution in hero valleys; add authored springs, waterfalls, fords, bridges, and shorelines. Waterfall rendering is not included.
- [ ] **Art pass:** the current Godot water is an interim procedural surface/shader. A human environment artist should author flow/noise textures, foam at rapids/edges, depth tinting, caustics, shoreline decals, reeds/rocks, and bridge/culvert assets. Verify the flow animation visibly matches the Rust flow vectors rather than merely scrolling decoratively.
- [ ] **Gameplay integration:** water currently has no hydration/drowning/swimming/fishing mechanics in the Godot slice, and the legacy Bevy water sim does not know the new atlas. Add those rules in Rust and render them through Godot.
- [ ] **Chasma salinity, wetlands, terrain edits:** no salinity field, no dynamic response to player-dug terrain, no water in player-modified voxel tunnels yet. Preserve the monotonic-head tests when adding them.

Source of truth: `crates/tetra-worldgen/src/hydrology.rs`, `crates/tetra-worldgen/tests/hydrology.rs`, `crates/tetra-server/src/godot.rs`.

## 3. Walk-in buildings, working doors, and furnished interiors

### Current interim pack — Tetra Walk-In Kit (generated CC0)

All assets live under `godot/assets/models/buildings/enterables/` with a machine-readable `manifest.json`. They are original generated low-poly assets with embedded generated procedural textures; no third-party textures or paid assets were used.

| id | name | file | footprint | triangles | contents summary |
|---|---|---|---|---:|---|
| `walkin-cottage` | Willow Cottage | `models/walkin-cottage.glb` | 6.5 × 5.5 m (roof/porch extend) | 10,601 | living-kitchen + sleeping alcove, bed, stove, kitchen run, table/chairs, chest, rugs, art, lanterns |
| `walkin-tenement` | Harbor Row No. 12 | `models/walkin-tenement.glb` | 8.5 × 6.5 m | 11,566 | two rooms with interior door, bed, wardrobe, kitchen sink/counter, stove, table/chairs, books, posters, rugs |
| `walkin-workshop` | Tinker & Sons Workshop | `models/walkin-workshop.glb` | 8.0 × 6.0 m | 10,763 | open workshop + half-wall office nook, workbenches, tool racks, lockers, crates/jars, stove, shelves |
| `walkin-tavern` | The Copper Kettle | `models/walkin-tavern.glb` | 9.0 × 7.0 m (bonus) | 14,897 | taproom with bar/shelves/bottles, tables/chairs, stone fireplace, chandelier, rugs, barrels |

Also included: **25 standalone prop GLBs** in `models/props/` — bed, table, chair, stool, bench, bookcase, wardrobe, locker, stove, fireplace, kitchen counter, wall shelf, crate, barrel, chest, lantern, pendant lantern, rug, wall art, poster, tool rack, coat hooks, wall lantern, potted plant, sack (8,199 triangles total). The full pack is 29 assets / 56,026 triangles.

**Door contract.** Each building root has static mesh nodes `Structure`, `Roof`, `Furniture`, `Decor`, plus separate `Door_Front` (and `Door_Interior` on the tenement). A door node's origin is its hinge edge at floor height; exported ajar at `rest_yaw_deg`. Closed yaw and open yaw differ by `open_angle_deg` (inward 84–86°); its translation never changes. All clear door openings are 1.10–1.30 m wide × 2.18–2.24 m high. The interior floor is at y = 0.10 m and a stone entry ramp meets it from the outer ground. Capsule flood-fills with a 0.35 m radius (0.70 m diameter) reach every listed room waypoint (8/8 cottage, 11/11 tenement, 11/11 workshop, 12/12 tavern), and doors meet the clearance check.

### Godot integration — implemented

- `godot/scripts/enterables.gd` (world manager), `enterable_door.gd` (hinge state + collision) and `layouts/enterables.json` place **four buildings as the Lower Third Walk-In Row** directly west/south-west of the spawn forecourt, doors facing east toward the player: **The Copper Kettle** tavern at (-57, -132) yaw 90°; **Harbor Row No. 12** tenement at (-57, -116.5); **Tinker & Sons Workshop** at (-57, -100.5); **Willow Cottage** at (-57.5, -88). They sit on short stone terraces/aprons at sampled terrain height, clear of the 16 RecloySo footprints, rail and water, with local warm interior lights (13 total) replacing the Blender preview lighting. OBB/footprint overlap and walk checks are recorded in `.tools/enterability-preview/layout-validation.json`.
- **Static collision** is a concave trimesh over every non-door mesh (Structure/Roof/Furniture/Decor; 46,055 collision triangles across four houses) on layer 2, so walls, floors, furniture and roofs behave physically. The old single AABB blocker is not used. Each `Door_*` leaf has its own `StaticBody3D` while closed; its collision is turned off once the swing passes 50% and re-enabled as it closes. The leaf translation stays fixed at the manifest hinge; only `rotation.y` animates between `hinge_yaw_deg` and `hinge_yaw_deg + open_angle_deg` (0.36 s).
- **Controls: F** is the new `tetra_interact` action. Look at a door within ~3.5 m (or stand close enough) and press **F**: the center-bottom HUD prompt shows `Open front door · Willow Cottage · Living & Kitchen`, room name and distance; look again from inside to close. The HUD's Walk-in Buildings card lists the four houses, 5 doors, their rooms, nearest door distance and directions. Roofs and contents are real meshes; the interior is visible through the opening, windows and open door. The world blocks random procedural props inside the terrace footprint to keep walkways clear.
- **Validation evidence:** `godot/scripts/main.gd` has an `--auto-enter=<placement-id> --auto-shots=<dir>` QA mode that steers using InputMap forward/interact only (no teleport, no collision bypass). **All four houses pass**, walking from the porch through the opened door to an interior waypoint (`inside_footprint=true`, `on_floor=true`, feet on the interior floor, no teleport), closing/reopening from inside and walking back out: cottage 15.27 m round trip, tenement 24.24 m including the bedroom via `Door_Interior`, workshop 13.28 m, tavern 14.65 m. The QA logs report hinge translation unchanged, leaf rotation reaching 84°/86° (94° for the bedroom door), collider disabled at 51% swing, and clean shutdown. Final real-window screenshots are `godot/screenshots/06-walkin-row.png` (whole row), `07-walkin-cottage.png`, `08-walkin-cottage-facade.png`, `09-walkin-cottage-interior.png`, `10-walkin-cottage-door-open.png`, `11-walkin-tenement.png`, `12-walkin-tenement-interior.png`, `13-walkin-tenement-bedroom.png`, `14-walkin-workshop.png`, `15-walkin-workshop-interior.png`, `16-walkin-tavern.png`, `17-walkin-tavern-interior.png`. Raw logs and shots are in `.tools/enterability-preview/`.

**What was not converted:** the procedural village houses generated by Rust (`OldHouse`, `EuroTenement`, `SlumShanty`, etc.) still use their existing simple exterior/procedural Godot renderer and blockers outside the quarter. The new walk-in system renders the authored Walk-In Row and its reusable manifest; converting every procedural building kind to a kit prefab is the next step. **RecloySo quarter buildings remain static shells** (see human queue). The apartment/house interior screens in `godot/screenshots/` show the full in-game under the interim warm lighting; the first empty-cottage screen with nearly blank wall angle was replaced by a better interior vantage. Doors are local-only (reset on reload, no server replication), F is not remappable/pad-mapped, and there is no loot/container/upper-floor interaction yet.

### Free assets, licences, and provenance

- **Tetra Walk-In Kit** is dedicated **CC0 1.0 Universal** (generated geometry, procedural textures, manifest, scripts) by this project. It is free to reuse, edit, and rerender. The Tetra world/theme and in-world sign copy remain project content under **CC BY-NC 4.0**.
- Generator: `tools/enterables/generate_assets.py` + `tools/enterables/kit/` using headless Blender 5.3.1; deterministic. Textures: `tools/enterables/kit/texgen.py` (33 generated CC0 files, embedded in GLBs). Verification: `verify_reimport.py`, `run_godot_check.py`, `verify_assets.py` → 29/29 manifest↔GLB, Blender and Godot checks OK.
- **No external free asset downloads were introduced in this pass.** Everything in the Walk-In Kit is generated in-repo, so there is no ambiguous third-party licence. If a future contributor adds a CC0/CC-BY pack, record asset name, author, URL, licence/version, and required attribution in `docs/FREE-ASSETS.md` and `CREDITS.md` before committing it.
- Complete per-asset tables, texture list, geometry conventions, regeneration commands, and human work orders: **`docs/FREE-ASSETS.md`** and `tools/enterables/README.md`.

### Human rerender / rework queue for buildings

The generated kit is **interim** — good enough to walk into and read as a lived-in place now, not final shipped art. Replace files in place while keeping manifest ids and door-node conventions so Godot layouts survive.

- [ ] **RecloySo hand-built shells remain static exteriors.** All 16 placed quarter buildings still use their combined AABB collider and cannot be entered. A human modeler must give them real wall/door openings, handmade interior plans, plausible room contents, hinge-origin door leaves, and per-part collision. Until then, the nearby generated Walk-In Kit buildings are the playable enterable places. Do not mark this item done by adding an invisible AABB doorway to a sealed mesh.
- [ ] **Architecture and silhouettes:** replace generic plaster/brick/clapboard with authored hero buildings that vary by district and class; add stairwells/landings or second storeys, back rooms, pantries, service hatches, lofts, and more distinctive facades.
- [ ] **Textures/materials:** replace procedural plaster, stripe wallpaper, roof tiles, wood, and metal with hand-painted/higher-resolution PBR sets (dirt, rust, seams, wear). The tavern is 14,897 tris; build LODs and drop/merge back-bar bottles first.
- [ ] **Furniture and props:** replace primitive silhouettes with custom beds, cast-iron ranges, dressers, desks, tools, taproom fittings, food/cutlery, laundry, and clutter; the workshop has no forge/repair pit yet.
- [ ] **Lore and signage:** building names, business signs and posters are placeholder copy. Lore checkers should rewrite to canon and cite them in `CREDITS.md`.
- [ ] **Lighting and FX:** baked warm emissives are placeholders; add real Godot lights/GI probes/window shafts/fire flicker/smoke, and assess interiors at night/Mörker.
- [ ] **Gameplay and collision:** current doors are local single-player interaction, not server-synced or save-persisted. Lootable/dynamic props (crates, chests, shelves, chairs, tools) are static collision today. Separate them, add container/inventory hooks, lock states, and server replication in Rust rules.
- [ ] **Offline, audio, physics:** door creaks/latches, footsteps by floor material, ambient interiors, and collision-shape polish are future passes.

Source of truth: `godot/assets/models/buildings/enterables/manifest.json`, `docs/FREE-ASSETS.md`, `tools/enterables/`, and the Godot integration files listed in `godot/README.md`.

## 4. Production deployment notes (2026-12-17)

- The world-reworked Rust server was built for Linux in the production container and deployed to `/usr/local/bin/tetra-server`; the pre-world binary remains as `/usr/local/bin/tetra-server.pre-world-20261217-131820`. The live universe database was moved to `/var/lib/tetra/backups/pre-world-reset-20261217-131820/` and recreated fresh: **Bloom Year 1, Day 1**, 0 accounts, 0 characters, 0 chunk deltas, seed 4207374. A full pre-reset database remains in `/var/lib/tetra/backups/` and `.tools/backups/`.
- **Memory upgrade required:** a single cold 10 m hydrology atlas build peaks above the old 512 MB container limit and the old 450 MB systemd cap. `world_hydrology_summary` now builds the four face atlases **sequentially** (same deterministic data; no parallel OOM spike), and production runs in a **1024 MB** container with `MemoryMax=900M` (matching [deploy/tetra-server.service](../deploy/tetra-server.service)). Steady memory after warm-up is ~230 MB. Future refactors should keep the atlas builder's peak memory in mind; a compact/streamed atlas would allow returning to 512 MB.
- First cold `GET /api/godot/bootstrap` measured **18.83 s** on the 2 vCPU production container (all four atlases, then cached). The Godot HTTP timeout is now **45 s** for that reason; warm subsequent bootstrap/chunk requests are fast (the live chunk returned 11 KB with 289-value water arrays and 21 rail items). The live shard's `/api/godot/bootstrap`, `/api/godot/chunks/...`, `/api/status`, redesigned dashboard and new world-rework Dev Note/Changelog entry were verified after deployment. Restarting the service clears the warm cache, so the first join after a deploy may take ~19 s.
- **Growth path for humans:** if a smaller footprint is required, compress/reduce the atlas (or precompute to disk), stream summaries per face, or replace temporary per-build buffers with in-place passes. Do not re-enable parallel four-face cold builds inside a 512 MB cgroup.

## 5. WebGL2 browser build (same world, `/play/`)

The Godot client is also exported for the browser from `godot/export_presets.cfg` (single-threaded `gl_compatibility`, Web export template 4.8.stable). `web/play/` is the new browser player; the old Bevy WebGL2 build moved to `web/play-legacy/` and the landing page links to both. The Web build derives its WebSocket URL from the page origin (`wss://tetra.falcontechnix.com/ws` live), includes runtime manifests/layouts as JSON in the PCK, and defaults to chunk radius 4 (81 chunks) so the quarter, Walk-In Row, Slagwater Run and near-quarter freight all load. Desktop keeps radius 5 (121 chunks).

- **Verified in Chrome 159 on an RTX 5090 via D3D11 (1600×1000, local shard):** landing gate → Enter → world ready in **~25 s**, 81/81 chunks, RecloySo **16/16** (157,378 tris), Enterables **4/4** / 5 doors / 46,055 collision tris, hydrology 2,888 wet samples / 16 bodies / 47 water meshes, rail 152 track segments / near-quarter freight **5/5** (the yard consist lies outside radius 4). WASD moved the player and dropped the quarter distance from 49 m to 36 m. RecloySo proper (16/16) and Walk-In Row both render in WebGL2; the HUD still shows the correct 81-chunk counts.
- **Limits:** the headless test did not enter pointer lock (browser user-gesture rules), so mouse capture and F-door interaction need a manual browser check; door/enterable logic is shared with desktop, where all four auto-enter routes pass (workshop 1-fail/1-pass auto-steer flake disclosed). Software-rendered SwiftShader took 122 s for a radius-5 window, so GPU is required for reasonable load times. Payload is about 85 MB (32 MB WASM + 53 MB PCK).

**Live browser proof (2026-12-17):** [godot-webgl-live.png](images/godot-webgl-live.png). In headless Chrome on D3D11 against `https://tetra.falcontechnix.com/play/`, the page connected over `wss://tetra.falcontechnix.com/ws`, streamed **81/81** chunks and reported **World ready in 8.27 s** on the warm server, RecloySo **16/16**, Enterables **4/4**, hydrology 3,019 wet samples / 15 bodies, rail 152 track segments / **7 cars across 2 consists** (`freight-lower-third 5/5`, `yard-freight 2/4` — the streamed window included one yard car). **Live gateway fix:** Cloudflare compressed `/api/godot/*` JSON and Godot's web HTTP client failed to decompress it (`result 8`); gateway responses now send `Cache-Control: no-store, no-transform`, which stops CDN compression. Local proof capture: `godot/screenshots/18-webgl2-client.png`.
