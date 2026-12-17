# Tetra

![Tetra Innangaard Road](assets/branding/tetra-hero.png)

Open-source survival game, logistics sim, and multiplayer RPG set on Jeffiot's Tetrahedron ([jeffiot.net/tetra](https://jeffiot.net/tetra)). Built around a Rust-authoritative server, deterministic world generation and simulation, and a Godot 4.8 desktop and WebGL2 client. The original Bevy `0.15.3` client remains in the repo while features are ported.

Repo: [github.com/sworrl/tetra](https://github.com/sworrl/tetra)
Live server and Windows download: [tetra.falcontechnix.com](https://tetra.falcontechnix.com)
Play in the browser (Godot 4.8 WebGL2): [tetra.falcontechnix.com/play/](https://tetra.falcontechnix.com/play/)

No ads, no pay-to-play, no microtransactions.

## Help Wanted / Open Roles

We are pushing toward a cohesive **playable alpha before January 1, 2027** and most open needs do not require Rust code:

- **Open tasks board**: [Help Wanted Issues](https://github.com/sworrl/tetra/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
- **Full contributor guide**: [CONTRIBUTING.md](CONTRIBUTING.md)
- **Milestone plan**: [ROADMAP.md](ROADMAP.md)
- **3D / 2D / Audio spec**: [docs/ASSET-SPEC.md](docs/ASSET-SPEC.md)
- **Lore Compendium & Attribution**: [docs/LORE-COMPENDIUM.md](docs/LORE-COMPENDIUM.md) (mirrored in-game via `J` / `BCU -> CODEX`), [docs/COMMUNITY-LORE.md](docs/COMMUNITY-LORE.md), [docs/LORE-AND-DESIGN.md](docs/LORE-AND-DESIGN.md), and [CREDITS.md](CREDITS.md)

Top active needs right now:
1. **3D Modelers**: More community buildings and props in `.glb` (`1 unit = 1m`); the first RecloySo building pack is now live in the Godot quarter.
2. **2D Artists & Audio Designers**: World posters (`VEGAB`/`MEGAB`/`TTV`), portraits, and core wind/Mörker/clunk-light/mining SFX.
3. **Lore Checkers & Game Designers**: Canon accuracy audit against [jeffiot.net/tetra](https://jeffiot.net/tetra), Saint alignment perks, Achronia symptoms, and tightening the 20-minute survival loop.
4. **Rust / Godot Devs & Playtesters**: Godot client feature ports, server-validated movement, and breaking things on both clients.

## Current Features

- **Godot 4.8 Client, desktop + WebGL2 (`godot/`, served at `/play/`)**: The primary client connects to the Rust server over WebSocket, streams Rust-generated terrain through `/api/godot/*`, renders gravity-head water, the continuous VEGAB railway and coupled trains, the **RecloySo Quarter**, and the enterable **Walk-In Row** with F-key doors and trimesh collision. It runs from source on desktop and as a single-threaded `gl_compatibility` WebGL2 export; both interpolate remote players and NPCs and ship the styled HUD and shard log. See [docs/GODOT-ARCHITECTURE.md](docs/GODOT-ARCHITECTURE.md), [docs/WORLD-REWORK.md](docs/WORLD-REWORK.md), and the web export section in [godot/README.md](godot/README.md).
- **Shard Observatory Dashboard (`web/`, [tetra.falcontechnix.com](https://tetra.falcontechnix.com))**: Redesigned live telemetry cockpit with the four-face view, player/NPC/citizen registries, world ops, the RecloySo Quarter story, a maintained **Dev Notes** list ([dev-notes.json](web/data/dev-notes.json)), and a dated **Changelog** timeline ([changelog.json](web/data/changelog.json)). It polls the existing `/api/status` contract every five seconds. The browser player at `/play/` is now the Godot 4.8 WebGL2 build; the preserved legacy Bevy WebGL2 build is at `/play-legacy/`.
- **Legacy Bevy Client + Shared Simulation**: The features below remain available in the original Bevy client while they are migrated in slices. Rust still owns worldgen, simulation, and persistence for both clients.
- **1:1 Apex-North Triangular World (`tetra-worldgen`)**: `6000m` face radius pointing north at `(0, +12000m)` and spanning `20.78 km` across the southern base. Multi-biome terrain shapes `The Peak`, `Asterholm`, `Molstadt`, `Lower Third`, the excavated `Fjellvik Spire` quarry and cableway, `VEGAB Rail`, `Breakthrough Pass`, and `Chasma` oil-rig mining compounds, ringed by `850m`-wide edge mountain ridges.
- **Volumetric Digging, Node-Beam Structural Collapse, and Soft-Body Deformation (`structural.rs` + `deform.rs`)**: 3D voxel/SDF digging (`LMB` carves caves; `Shift+LMB` packs mounds) paired with `fast-surface-nets` trimesh colliders, static prop and building colliders, and a BeamNG-style material/load solver (`Concrete`, `Timber`, `Steel`, `StuccoBrick`, `Glass`, `ScrapSheet`). Removing or smashing ground-floor supports (`[V]` or `[LMB]`) or excavating foundation corners makes upper building bays visibly sag, tilt, detach, dent vertices on collision, and shatter into tumbling physics debris. Press `[T]` to toss real deformable physical items.
- **Walk-In Interiors and Deconstruction (`interiors.rs`)**: All six building types (`EuroTenement`, `BrutalistBlock`, `AsterholmVilla`, `SlumShanty`, `OldHouse`, `VegabBarracks`) generate hollow walk-in ground floors with modular wall panels, window walls, door frames, interior partitions, beds, stoves, lockers, shelves, and work tables. You can search containers (`F`), rest or warm up, place interior blueprints, and tear down pieces (`V`) synced across multiplayer chunks.
- **Pre-Player Life History, Home Quarters, and Physical Maps (`character.rs`)**: New citizens roll an adult age (`22..=52`), customizable skeleton proportions and look attributes, a district home address (`home_pos`, `home_label`), and background-based map access (`No Physical Map`, `RegionalMap`, or `VegabSurveyMap`). Lower-class citizens start with lived memory of their block and have to craft (`1 Cloth + 1 Timber`) or loot a `RegionalMap` to chart wider areas.
- **Autonomous NPCs and Reactive Portraits (`npc.rs` + `faces.rs`)**: Lore NPCs patrol their sectors, shelter indoors during Mörker or storms, carry lanterns, stop and turn toward you when speaking (`F`), and show a reactive painted portrait that tracks your cursor, blinks, changes expression, and animates speech.
- **Zero-PII 12-Word Accounts and Private Admin App (`tetra-admin`)**: Accounts use a local 12-word recovery phrase (`data/local_identity.txt` on desktop, `localStorage` on web) hashed locally with SHA-256. Public `/admin` HTTP routes are disabled; server administration runs over an isolated SSH tunnel in `tetra-admin`, protected by Windows DPAPI and per-request Ed25519 + nonce signatures.
- **Live Shard Telemetry API (`/api/status`)**: Rate-limited public JSON endpoint exposing live Tetra clock, weather, 4-face temperatures, NPC counts/districts, coordinate-free world ops, and legacy Windows client SHA-256 metadata.

## World Rework — Rail, Water & Walk-In Buildings

The procedural world received a dedicated pass on **2026-12-17**. Full algorithms, contracts, verification numbers and work orders are in [docs/WORLD-REWORK.md](docs/WORLD-REWORK.md). **Independent QA verdict: PASS** — 65/65 automated checks, no blocking product defects; see [docs/verification/world-rework.md](docs/verification/world-rework.md) and proof images in [docs/images/](docs/images/) (`world-rework-*.png`).

### Continuous railway and coupled trains — fixed

- The old tile-aligned track clutter (stepped `x=61/63` columns, rails drawn across the route) and the parallel row of train cars 20 m apart are **removed from world generation**.
- `crates/tetra-worldgen/src/rail.rs` now generates **one continuous VEGAB mainline** (`x = 58 + 6 cos(0.004 z)` on Innangaard), sampled every 1.9 m with 2.2 m overlapping track segments and tangent-aligned yaw.
- **Two coupled freight consists** ride that same centreline: `freight-lower-third` (locomotive + 4 wagons, z ≈ -158…-125, about 103 m east of the quarter spawn) and `yard-freight` (locomotive + 3 wagons, z ≈ 16…41). Car pitch is 8.2 m; couplers and car bodies line up; there is no second parallel track row.
- Gateway chunk data gains top-level `rail.items` (`rail_track` / `train_loco` / `train_wagon`, world x/y/z, `yaw_deg`, `length`, `consist_id`, `car_index`, `car_count`). Godot's `rail_network.gd` renders continuous ballast/sleepers/tie plates/rails and a distinct olive-and-gold VEGAB locomotive + wagons with couplers and layer-2 car collision. See [godot/screenshots/04-connected-train.png](godot/screenshots/04-connected-train.png).
- **Human rerender/rework:** the current train/track meshes are **interim generated Godot geometry**, and trains are static scenery. Replace with authored rolling stock/couplers/bogies, add schedules/motion/wheel rotation/rail audio, stations/sidings/signals, more line length, grade pitch/curve roll, and a Bevy consumer or retire the old Bevy rail view. Details in [docs/WORLD-REWORK.md §1](docs/WORLD-REWORK.md).

### Gravity-aware water and downhill flow — implemented

- `crates/tetra-worldgen/src/hydrology.rs` builds a deterministic water model **`tetra-gravity-head-v1`** using the existing `sample_tetra_gravity`: effective head `H = terrain_height + V` with `V` from gravity pullback toward the face centroid (flat ground drains to its centroid; ridges shed water). A 10 m per-face atlas runs priority-flood lakes, D8 steepest-descent drainage, flow accumulation and terminal lakes; rivers/lakes are refined and **carved into `sample_height`** at 2 m, so water sits in real beds below banks. Formal urban districts are drained to keep buildings dry.
- **All four faces are modelled** with rivers/lakes and their own terminal basins. `CROSS_FACE_ROUTING = false` in v1: every face is endorheic; the Innangaard↔Chasma breach is an inward-draining notch, not a cross-face conduit. This is an equilibrium drainage model, not a time-stepped CFD/rain simulation.
- Each Godot chunk response carries top-level `water` (`model`, `resolution:17`, `depth[289]`, `flow_x[289]`, `flow_z[289]`, `speed[289]`); surface Y = terrain Y + depth, velocity is in m/s. `/api/godot/bootstrap` adds `hydrology.counts` and named wet **hotspots**. At the default seed, Innangaard's **Lower Third Slagwater Run** stream is at (-2, -252), depth 0.82 m, speed 1.01 m/s, ~118 m south of spawn; **Lower Third Basin** lake is at (15, -225), depth 2.62 m. Others include Innangaard Great River (19.7, 70), Molstadt East Millpond (185, 85), Innangaard Terminal Basin (-155, -15), plus Chasma, Perata and Neder hotspots.
- Godot's `hydrology.gd` builds per-chunk water surfaces with depth-coloured semi-transparent Fresnel water, shoreline fade and **animated flow advected by the Rust flow vectors** (still lakes only ripple). See [godot/screenshots/03-water-flow.png](godot/screenshots/03-water-flow.png) and [godot/screenshots/05-lower-third-basin.png](godot/screenshots/05-lower-third-basin.png): stream feeding the basin, with the quarter and rail in view.
- **Verification:** 121 chunks give 3,715 wet vertices (961 flowing, 2,754 lake); 2,862 forward probes at 0.5/1/2 m steps show **max effective-head rise 0.0** and chunk-edge water diff 0.0; flat-plane gravity tests drain toward the centroid on all faces. Warm 121 chunks terrain+water ≈1.0 s (debug); first cold face atlas ≈2.6–3.0 s.
- **Human rerender/rework:** current water surfaces/shader are interim procedural visuals. Add finer re-routing in hero valleys, authored springs/waterfalls/fords/bridges, flow/foam/caustics/shoreline props, and optional full 3D polyhedral/cross-face gravity hydrology. Water currently has **no collision/swim/hydration gameplay** in Godot and no dynamic response to player terrain edits. Details and invariants in [docs/WORLD-REWORK.md §2](docs/WORLD-REWORK.md).

### Free Walk-In Kit — generated enterable buildings and interior props

To make actual buildings enterable **now**, while the hand-built RecloySo shells remain exterior-only, this pass adds the free **Tetra Walk-In Kit** (CC0 1.0 generated pack, generated in-house with Blender 5.3.1; no external/paid downloads). Assets are under `godot/assets/models/buildings/enterables/` with [manifest.json](godot/assets/models/buildings/enterables/manifest.json), [docs/FREE-ASSETS.md](docs/FREE-ASSETS.md) and reproducible generator [tools/enterables/README.md](tools/enterables/README.md).

| Walk-in building GLB | Name | Footprint | Tris | Interior |
|---|---|---|---:|---|
| [walkin-cottage.glb](godot/assets/models/buildings/enterables/models/walkin-cottage.glb) | Willow Cottage | 6.5 × 5.5 m | 10,601 | living-kitchen + sleeping alcove; bed, stove, kitchen run, table/chairs, chest, rugs, art, lanterns |
| [walkin-tenement.glb](godot/assets/models/buildings/enterables/models/walkin-tenement.glb) | Harbor Row No. 12 | 8.5 × 6.5 m | 11,566 | two rooms with interior door; bed, wardrobe, sink/counter, stove, table/chairs, books/posts, rugs |
| [walkin-workshop.glb](godot/assets/models/buildings/enterables/models/walkin-workshop.glb) | Tinker & Sons Workshop | 8.0 × 6.0 m | 10,763 | open workshop + half-wall office nook; benches, tool racks, lockers, crates, stove, shelves |
| [walkin-tavern.glb](godot/assets/models/buildings/enterables/models/walkin-tavern.glb) | The Copper Kettle (bonus) | 9.0 × 7.0 m | 14,897 | taproom; bar + shelves/bottles, tables/chairs, stone fireplace, chandelier, rugs, barrels |

Also included: **25 standalone prop GLBs** in `godot/assets/models/buildings/enterables/models/props/` (bed, table, chair, stool, bench, bookcase, wardrobe, locker, stove, fireplace, kitchen counter, wall shelf, crate, barrel, chest, lantern, pendant lantern, rug, wall art, poster, tool rack, coat hooks, wall lantern, potted plant, sack — 8,199 tris total). Pack total: **29 assets / 56,026 tris**, generated CC0 textures embedded. Every door (`Door_Front`, plus tenement `Door_Interior`) is a separate hinge-pivot leaf with 1.10–1.30 m clear opening × 2.18–2.24 m height; static collision excludes the leaf. Walk-in capsule checks pass all room waypoints; previews are in `.tools/enterables-preview/` (git-ignored).

**In the Godot client:** the four houses form the **Lower Third Walk-In Row** just west/south-west of the spawn forecourt (doors facing east toward the spawn): The Copper Kettle tavern at `(-57, -132)`, Harbor Row No. 12 tenement at `(-57, -116.5)`, Tinker & Sons Workshop at `(-57, -100.5)`, and Willow Cottage at `(-57.5, -88)`. Walk up to a porch: a centre-bottom prompt appears — press **F** to open/close the door (including the tenement's bedroom door), then walk inside over the stone apron. Static concave collision covers walls, floors, roofs and furniture; each door leaf has its own collider while closed that disables at 50% swing. Controls and QA flags are in [godot/README.md](godot/README.md); contract is in [docs/FREE-ASSETS.md](docs/FREE-ASSETS.md) and [docs/WORLD-REWORK.md §3](docs/WORLD-REWORK.md). In-engine proofs: [06-walkin-row.png](godot/screenshots/06-walkin-row.png), [07-walkin-cottage.png](godot/screenshots/07-walkin-cottage.png), [08-walkin-cottage-facade.png](godot/screenshots/08-walkin-cottage-facade.png), [09-walkin-cottage-interior.png](godot/screenshots/09-walkin-cottage-interior.png), [10-walkin-cottage-door-open.png](godot/screenshots/10-walkin-cottage-door-open.png), [15-walkin-workshop-interior.png](godot/screenshots/15-walkin-workshop-interior.png), [17-walkin-tavern-interior.png](godot/screenshots/17-walkin-tavern-interior.png). The automated `--auto-enter=<id>` runs walk with the real InputMap controller from the porch through the opened doorway to an interior waypoint (on floor, inside footprint, no teleport), close/reopen from inside and walk back out: cottage 15.27 m round trip, tenement 24.24 m including the bedroom, workshop 13.28 m, tavern 14.65 m. **QA flake disclosed:** the workshop's return leg is path-sensitive under open-loop auto-steer and clipped the assembly bench once (1 fail / 1 pass on the same deterministic start; the doorway/interior worked in both). Real players steer normally; independent QA records both runs.

**⚠️ Human rerender / rework queue — this pack is interim, not final art:**

1. **RecloySo shells remain static and non-enterable.** All 16 placed quarter GLBs keep their exterior-only meshes and combined AABB blockers. A human modeler must cut real wall/door openings, author interior plans/room contents, add hinge-origin door leaves and per-part collision. Do not simply add a doorway to an AABB over a sealed mesh.
   **Procedural worldgen houses** (`OldHouse`, `EuroTenement`, etc. outside the quarter) also still use their original solid primitive exterior/blocker in Godot; only the authored Walk-In Row is converted. The kit is ready to replace those next.
2. Replace generated plaster/brick/clapboard/roof/rug textures with hand-painted/higher-resolution PBR sets; taper the 14,897-tri tavern to LODs (drop/merge bottles first).
3. Rebuild primitive furniture silhouettes (cast-iron ranges, dressers, beds, tools, bar fittings, cutlery, clutter, shop/forge pieces); add workshop forge/repair pit and deeper tavern/tenement storytelling.
4. Replace placeholder building names, signs/poster copy with canon-reviewed lore; credit authors in [CREDITS.md](CREDITS.md).
5. Bake baked emissive placeholders → real Godot lights/GI/fire flicker/window shafts; review interiors at night/Mörker.
6. Doors are local single-player interaction only (not server-synced or persisted). Make lootable/dynamic props non-static, add container/inventory hooks/locks, server replication, door sounds and collision polish.

The source generator and verifier live in `tools/enterables/`; regenerate with `python tools/enterables/kit/texgen.py` then Blender headless on `tools/enterables/generate_assets.py` (exact commands in [docs/FREE-ASSETS.md](docs/FREE-ASSETS.md)). Do not edit generated GLBs by hand without updating the manifest hashes/metadata.

## Quickstart (Local)

### Godot client (new primary client)

Start the authoritative server:

```bash
cargo run -p tetra-server
```

In another terminal, launch the Godot project with Godot `4.8` (standard build):

```bash
godot --path godot
```

On this machine the portable editor is at `.tools\godot\Godot_v4.8-stable_win64.exe`. The app opens on the connection screen using `ws://127.0.0.1:8080/ws` and the `LowerThird` spawn; press **ENTER THE SHARD** to enter the RecloySo Quarter. Controls, unattended CLI flags, and architecture notes are in [godot/README.md](godot/README.md) and [docs/GODOT-ARCHITECTURE.md](docs/GODOT-ARCHITECTURE.md).

The browser build at `/play/` is this same Godot project exported for WebGL2. Locally, build it into `web/play/` with `godot --headless --path godot --export-release "Web" web/play/index.html` (templates and flags in [godot/README.md § WebGL2 browser build](godot/README.md#webgl2-browser-build)); the Web export derives its WebSocket URL from the page origin and defaults to 81 chunks. The live site serves it at [tetra.falcontechnix.com/play/](https://tetra.falcontechnix.com/play/); the old Bevy WebGL2 build is at `/play-legacy/`.

To try the Godot client against the **live shard**, enter `wss://tetra.falcontechnix.com/ws` as the server (the client derives `https://tetra.falcontechnix.com` for the world gateway). The live site serves the updated dashboard and `/api/godot/*` gateway alongside the existing `/ws` endpoint.

On the development PC, the desktop `Tetra.exe` and `Tetra-new.exe` are now lightweight native launchers: each reuses a healthy local dev gateway or starts one on `127.0.0.1:8080` with `data/tetra.db` and then opens the Godot client. `Tetra Admin.lnk` launches the rebuilt private admin console. See [tools/windows/README.md](tools/windows/README.md) for behavior, test flags, and rebuild steps; the replaced 150 MB legacy binaries are kept in `.tools/desktop-backup-*/`.

### Legacy Bevy desktop client

The original Bevy client still has the fuller gameplay feature set (inventory, building, digging, interiors, structural collapse). Start it in a third terminal:

```bash
cargo run -p tetra-client
```

For a second player on the same machine:

```bash
TETRA_PLAYER_NAME="Astrid Holm" cargo run -p tetra-client
```

## Controls — Bevy client (SCUM Scheme)

- `Mouse`: Free camera look (click viewport to lock cursor; `Esc` unlocks)
- `W A S D`: Move (`Shift` sprint, `Shift+W` auto-walk)
- `Mouse Wheel`: Adjust movement pace (`Creep / Walk / Jog / Run`) or rotate Blueprint ghost in Build Mode
- `C` / `X`: Toggle Crouch / Prone
- `Space`: Stand up from crouch/prone, or Jump
- `Q` / `E`: Tactical lean Left / Right
- `LeftAlt` (hold): Free-look without turning body
- `Right Mouse` (hold): Focus zoom (cancels Build Mode)
- `Enter` (or `F5`): Toggle 1st-person / 3rd-person camera
- `F`: Contextual interact (talk to NPCs, drink from pumps, search shelves/lockers, rest on beds, warm by stoves, extract Vilhälmite, feed blueprints, empty Auto-Miner / Ore Refinery hoppers)
- `V`: Deconstruct targeted interior wall, window, partition, or furniture piece into salvage
- `T`: Toss a physical deformable item (or timber test crate) along look direction
- `Left Mouse`: Use active quickslot (`1 Tool`: dent/smash structures or objects, carve `-1.0m`, or `Shift+LMB` pack mound `+1.0m`; `2 Water`; `3 Ration`; `4 Flare`; `5 Lantern`) or place blueprint
- `B`: Toggle Blueprint Ghost Build Mode (`R` cycles piece type)
- `G`: Toss a lit flare canister along look direction
- `L`: Toggle belt/hand lantern
- `Tab` / `I`: Toggle BCU Terminal (`Inventory`, `Metabolism`, `Craft & Build`, `Citizen`, `Map & Ops`, `Codex`, `System / Dev`)
- `M` / `J`: Open Tactical Map (`M`) or Lore Compendium (`J`) directly
- `Esc`: Disengage dialogue / Exit Build Mode / Close BCU / Open Pause Menu

## Workspace Map

- `crates/tetra-core`: Coordinates, tetrahedral gravity, `TetraClock`, `WeatherState`, `BlueprintTarget`, `StructureKind`, FNV RPG + `HumanoidAppearance` types, Zomboid inventory/recipes, SCUM metabolism, chunk deltas, WebSocket protocol, and Ed25519 admin auth.
- `crates/tetra-worldgen`: Deterministic geomorphology (`biomes.rs`), districts (`districts.rs`), volumetric SDF caves (`sdf.rs`), modular interiors (`interiors.rs`), **gravity-head hydrology** (`hydrology.rs`: effective-head drainage, lakes, carved river beds, 17×17 water/flow fields) and the **continuous railway/coupled-consist generator** (`rail.rs`).
- `crates/tetra-sim`: Character backstory/home roller, spawn gating, SCUM metabolism, NPC patrol/conversation state machine, legacy shallow water sim (superseded by worldgen hydrology for the Godot shard), spatial radiation, modular deconstruction, Node-Beam structural load solver (`structural.rs`), and industrial automation ticks.
- `crates/tetra-server`: Axum WebSocket server, `10 Hz` simulation loop, `12s` industrial tick, SQLite WAL persistence, static WebUI hosting, `/api/status` public telemetry (`status.rs`), the read-only `/api/godot/*` world gateway (`godot.rs`), and private loopback admin listener (`TETRA_ADMIN_BIND`).
- `godot/`: Godot `4.8` GDScript client (primary): landing/connection UI, WebSocket sync, Rust-streamed terrain mesh/collision, first-person controller, remote-player/NPC markers, HUD, quarter loader, animated depth/flow water (`hydrology.gd`), continuous track and coupled VEGAB trains (`rail_network.gd`), and the walk-in building/door system (`enterables.gd`, `enterable_door.gd`). Building assets live under `godot/assets/models/buildings/{recloyso,enterables}/`; verification captures are in `godot/screenshots/`.
- `crates/tetra-client`: Original Bevy `0.15.3` + `avian3d` + `bevy_egui` desktop/WASM client, retained during the Godot migration for full-feature playtesting, articulated rigs, deformation, and structural collapse.
- `crates/tetra-admin`: Local desktop operator tool sealed with Windows DPAPI + Ed25519 signing over an isolated SSH tunnel.
- `tools/blender/`: Reproducible inspection/export scripts for community Blender submissions; original `.blend` sources live under `assets/source/submissions/`.
- `tools/enterables/`: Generator/verifiers for the free CC0 Tetra Walk-In Kit (Blender buildings/furniture, procedural textures, clearance and manifest checks).
- `tools/windows/`: Native Rust Windows dev-launcher source/build/test scripts for the desktop `Tetra.exe` / `Tetra-new.exe` shortcuts and `Tetra Admin.lnk` compatibility notes.
- `tools/verify_godot_split.py`: Automated HTTP + WebSocket + artifact verifier for the base Rust/Godot slice. `tools/verify_world_rework.py` independently checks water/flow, rail/trains, walk-ins, licences, docs and proof images (65 checks; see [docs/verification/world-rework.md](docs/verification/world-rework.md)).
- `docs/`: [GODOT-ARCHITECTURE.md](docs/GODOT-ARCHITECTURE.md), [WORLD-REWORK.md](docs/WORLD-REWORK.md), [SUBMISSIONS.md](docs/SUBMISSIONS.md), [FREE-ASSETS.md](docs/FREE-ASSETS.md), the asset spec, lore compendium, and verification notes (alongside [CONTRIBUTING.md](CONTRIBUTING.md), [ROADMAP.md](ROADMAP.md), and [CREDITS.md](CREDITS.md)).
- `web/`: Shard Observatory dashboard and landing page (`index.html`, `assets/styles.css`, `assets/shard-status.js`, `data/dev-notes.json`, `data/changelog.json`), the Godot 4.8 WebGL2 browser build under `web/play/`, the preserved legacy Bevy WebGL2 build under `web/play-legacy/`, and lore codex under `web/lore/`.
- `deploy/`: Systemd unit, Docker Compose, Caddyfile, and SteamPipe templates under `deploy/steam/` (pending Jeffiot's licensing sign-off).

## Licensing and Attribution

- **Code**: GNU AGPLv3 ([LICENSE-CODE](LICENSE-CODE))
- **World lore and derived artwork**: Creative Commons Attribution-NonCommercial 4.0 International ([LICENSE-CONTENT](LICENSE-CONTENT))
- **Canon and artist credits**: [CREDITS.md](CREDITS.md)
