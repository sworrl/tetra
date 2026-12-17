# Godot Client / Rust Server Architecture

Tetra now has a Godot `4.8` desktop and WebGL2 browser client for the player-facing game and
keeps the Rust server, world generation, simulation, shared types, and admin tooling as the
source of truth. The original Bevy client remains in `crates/tetra-client` while feature parity
is migrated in small vertical slices.

## The Boundary

**Rust owns the world's state and rules.** **Godot owns how that world is presented and
controlled locally.**

| Concern | Owner | Where |
|---|---|---|
| Accounts, sessions, chat/system log, world clock, weather, players, NPC simulation, metabolism, persistence | Rust | `crates/tetra-server`, `crates/tetra-sim`, `crates/tetra-core` |
| Seeded terrain heightfields, ground classification, world props | Rust | `crates/tetra-worldgen` + Godot gateway in `crates/tetra-server` |
| Scene tree, terrain meshing and materials, lighting, sky, VFX, HUD, input, cameras, local character controller and building collision | Godot | `godot/` |
| Runtime building assets, manifest, town-quarter layout | Blender → GLB → Godot | `assets/source/submissions/recloyso/`, `tools/blender/`, `godot/assets/models/buildings/recloyso/` |

The Godot client does **not** reimplement procedural world generation, NPC simulation,
metabolism, crafting, or survival rules in GDScript. The Rust server remains the only
process that ticks those systems.

## Transport

There are two deliberately narrow network seams:

1. **Live multiplayer WebSocket** — the existing `ws://<host>:<port>/ws` endpoint and the
   existing JSON `ClientMsg` / `ServerMsg` protocol. The Godot client sends `Join`, `Move`,
   and later gameplay commands; it consumes `Welcome`, `WorldTick`, `CharacterSync`,
   `SystemLog`, and chunk patch messages. A `WorldTick` carries the clock, weather, all
   connected players, and NPC snapshots at the server's simulation cadence.
2. **Read-only Godot world gateway (HTTP)** — additive endpoints on the same Rust server:
   - `GET /api/godot/bootstrap` returns `protocol_version` (`1`), `world_seed`, `tick_hz`,
     `chunk_size`, `tile_size`, `chunk_world_size`, the canonical `faces` list, and
     `spawn_points` with ground-sampled `y` coordinates.
   - `GET /api/godot/chunks/{face}/{cx}/{cy}` returns `protocol_version`, `seed`,
     `terrain` (`coord`, `heights`, `ground`, `props`), and the persisted `delta` for that
     chunk. The client meshes the heights and colours the ground tiles; it never invents
     terrain.

The gateway is the reason the split can ship now without coupling a native Rust extension
to a particular Godot version or export platform. If client-side prediction later needs the
same deterministic Rust rules, that can be added behind a narrow GDExtension façade; Bevy
is not embedded in Godot, and the server is not rewritten in GDScript.

The gateway and the redesigned dashboard were deployed to the live shard on 2026-12-17.
The universe was reset to a fresh Bloom Year 1, Day 1 state the same day; a pre-reset
database backup was kept both in the deployment backup directory and in the local,
git-ignored `.tools/backups/` area.

### Authority status

The Rust server is authoritative for connected sessions, character records, world clock,
weather, NPCs, survival ticks, persistence, edits, and the world data it serves. The Godot
vertical slice currently uses the existing legacy `Move { pos, yaw }` message, so local
character collision is simulated in Godot and the server records/broadcasts the resulting
position. Tightening this to server-validated movement intents and reconciliation is the
next multiplayer hardening step, not something this first slice silently claims to have
solved.

## Connection and gameplay flow

1. Godot opens the WebSocket and sends `Join` (name, region, disposition).
2. Rust creates or loads the character and replies with `Welcome` containing the seed,
   `CharacterSheet`, clock, weather, and initial NPCs.
3. Godot calls `/api/godot/bootstrap`, then requests chunks in a radius around
   `character.pos.face/x/z`, builds terrain meshes and colliders, and places the RecloySo
   Quarter buildings at the terrain height under each building placement.
4. While connected, Godot sends its character position about ten times per second. The
   server's tick loop broadcasts `WorldTick` snapshots; Godot interpolates remote players and
   NPCs and updates the HUD.
   On the Lower Third, the default `--spawn=auto` presentation starts the local view at the
   gateway's bootstrap anchor `(-40,-140)` facing the quarter's recommended yaw (`-110°`),
   rather than at the randomly rolled home tile. The rolled `Welcome` position still centres
   the chunk stream; the client's first `Move` reports the chosen presentation start. This is
   an explicit client-side choice under the legacy client-trusted movement model;
   `--spawn=welcome` keeps the rolled position.
5. Rust persists characters and chunk edits to SQLite WAL. The gateway reports existing
   chunk deltas; voxel digging/deformation presentation is not yet ported to the Godot
   slice and remains available in the Bevy client.

## Asset integration

Blender files are source material, not runtime dependencies. `tools/blender/` exports 17
curated prefabs from the RecloySo submissions to binary glTF in the Godot project, and the
generated `manifest.json` records provenance and dimensions. `layouts/quarter.json` is a
new, reviewed layout around the Lower Third spawn with 16 placed buildings; the colossal
Kuppel dome is exported as a catalog-only landmark, and the contributor's own town layout is
kept as source but is not treated as the game level. See
[docs/SUBMISSIONS.md](SUBMISSIONS.md) for the file-by-file provenance and export notes.

Artists should keep submitting `.blend` sources **and** `.glb` exports following
[docs/ASSET-SPEC.md](ASSET-SPEC.md). Godot can import the GLBs directly and does not need
Blender installed on every player's or CI machine.

The 2026-12-17 world rework adds the generated, CC0 **Tetra Walk-In Kit** under
`godot/assets/models/buildings/enterables/` (4 enterable buildings, 25 props) plus
`layouts/enterables.json` for the Lower Third Walk-In Row. Godot's `enterables.gd` /
`enterable_door.gd` load it with trimesh collision and F-key hinged doors; the RecloySo
quarter shells remain exterior-only. See [WORLD-REWORK.md](WORLD-REWORK.md) and
[FREE-ASSETS.md](FREE-ASSETS.md).

## World rework extensions (2026-12-17)

The read-only gateway now carries three extra top-level fields per chunk:

- `water`: `tetra-gravity-head-v1` 17×17 `depth`, `flow_x`, `flow_z`, `speed` at the same grid as `terrain.heights` (surface Y = terrain Y + depth; flow in m/s). Bootstrap adds `hydrology` counts and 11 named hotspots across all four faces. Godot `hydrology.gd` builds the depth-coloured flow-advected water surfaces.
- `rail`: `items[]` of `rail_track` / `train_loco` / `train_wagon` with world x/y/z, `yaw_deg`, `length`, `consist_id`, `car_index`, `car_count`, plus counts. Godot `rail_network.gd` renders the overlap-continuous mainline and coupled VEGAB consists and skips legacy tile props.
- Walk-ins are client-loaded from the static asset manifest/layout rather than streamed from Rust; collision, doors, lighting and prompts are all client-side and local-only (no server sync/persistence yet).

`hydrology.rs` is the authoritative drainage/carving model; `rail.rs` is the authoritative mainline/consist generator. The gateway remains read-only and WebSocket protocol messages are unchanged. The production container now needs 1024 MB RAM and a generous ~45 s timeout for the first cold four-face atlas build (sequential); see [WORLD-REWORK.md §4](WORLD-REWORK.md).

### WebGL2 browser build

`web/play/` is the same Godot client exported for Web through `godot/export_presets.cfg`
(single-threaded `gl_compatibility`, no GDExtensions, about 32 MB WASM + 53 MB PCK). The default
WebSocket endpoint is derived from `window.location` as `ws(s)://<page host>/ws`; the browser
defaults to chunk radius 4 (81 chunks) while desktop keeps radius 5 (121). Runtime manifests and
layouts are included as JSON in the PCK. The old Bevy WebGL2 player is preserved under
`web/play-legacy/` with its asset paths rewritten for that prefix. Build/verify details:
[godot/README.md § WebGL2 browser build](../godot/README.md#webgl2-browser-build).

## What this first slice includes

- Rust-authored, persisted world seed and terrain streamed to Godot via HTTP.
- Real WebSocket join, ticks, character sync, remote player/NPC presentation, and reconnect.
- First-person walk/sprint/jump controller on Rust-generated terrain and building colliders.
- A new RecloySo building quarter built from the integrated submissions.
- Gravity-head hydrology with carved river beds, lakes, flow-vector water surfaces, and named hotspots on all four faces.
- One continuous VEGAB mainline with two coupled freight consists, replacing the old stepped track / side-by-side train props.
- A generated CC0 Walk-In Row (tavern, tenement, workshop, cottage) with working F-key doors, real interiors, and static trimesh collision.
- A styled connection/landing screen, in-game HUD, and documented command-line flags for
  automated verification.

## Not yet ported from the Bevy client

Inventory/crafting/build menus, dialogue and lore compendium, mining/voxel deformation,
building interiors beyond the Walk-In Row (notably RecloySo shells and procedural village houses), server-synced/save-persisted doors and loot containers, structural collapse, soft-body props, custom character
rigs, audio, and offline single-player mode are **not** yet feature-complete in Godot.
The Rust server and Bevy/WASM client stay intact during the transition. Each ported
feature should add a narrow server/gateway contract plus a Godot presentation slice rather
than copying server rules into GDScript.
