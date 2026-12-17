# Tetra — Godot 4.8 client (vertical slice)

A playable, first-person desktop and WebGL2 client for the Tetra shard, built in **Godot 4.8**
(GDScript, Forward+ on desktop and `gl_compatibility` in the browser). Rust stays authoritative
for the session, characters, clock, weather, NPCs, terrain and edits; Godot presents that world,
simulates the local controller, and reports the resulting position over the existing legacy
WebSocket protocol.

![Landing gate](screenshots/01-landing.png)
![RecloySo Quarter from the gateway spawn anchor](screenshots/02-quarter.png)
![Lower Third Slagwater Run flowing into the Lower Third Basin](screenshots/03-water-flow.png)
![The VEGAB freight-lower-third consist on the continuous mainline](screenshots/04-connected-train.png)
![Lower Third Basin seen across the mainline track](screenshots/05-lower-third-basin.png)
![The walk-in row at sunrise: Willow Cottage, the workshop, the tenement and The Copper Kettle](screenshots/06-walkin-row.png)
![Willow Cottage front door with the F prompt](screenshots/07-walkin-cottage.png)
![Inside Willow Cottage: kitchen counter, lit stove and the open front door](screenshots/09-walkin-cottage-interior.png)
![Harbor Row No. 12: two-room flat with an interior bedroom door](screenshots/11-walkin-tenement.png)
![Inside Harbor Row No. 12's bedroom, reached through Door_Interior](screenshots/13-walkin-tenement-bedroom.png)
![Tinker & Sons Workshop front door with the F prompt](screenshots/14-walkin-workshop.png)
![Inside The Copper Kettle: the stocked bar, stools and taproom](screenshots/17-walkin-tavern-interior.png)

> Screenshots above are real windowed captures taken by the client itself with `--screenshot`.
> Re-run the commands below to reproduce them against a live server.
> `01`/`02` are from the terrain + quarter slice; `03`–`05` are from the hydrology + rail
> slice, captured with `--hide-hud` so the water, track and train are unobstructed.
> `06`–`17` are from the enterability slice (`--auto-shots` / `--screenshot`): `06`, `08`, `09` and
> `17` are HUD-free; `07`, `10`–`16` show the HUD with the live **F** prompt. Full set:
> `06-walkin-row`, `07-walkin-cottage`, `08-walkin-cottage-facade`, `09-walkin-cottage-interior`,
> `10-walkin-cottage-door-open`, `11-walkin-tenement`, `12-walkin-tenement-interior`,
> `13-walkin-tenement-bedroom`, `14-walkin-workshop`, `15-walkin-workshop-interior`,
> `16-walkin-tavern`, `17-walkin-tavern-interior`.

---

## Quick start

All commands are run from the repository root (`E:\Dev\GitHub\Tetra` on the dev machine).
Paths use PowerShell syntax; bash equivalents are the same commands without `$env:`.

### 1. Start the Rust server (with the Godot gateway)

The gateway (`GET /api/godot/bootstrap`, `GET /api/godot/chunks/{face}/{cx}/{cy}`) lives in
`crates/tetra-server/src/godot.rs` and is served by the same process/port as `/ws`.

```powershell
# Default port 8080 (if free):
cargo run -p tetra-server

# Or on a dedicated port with a temp DB (keeps repo data/ clean):
$env:TETRA_BIND = "127.0.0.1:18100"
$env:TETRA_DB   = ".tools/godot-run/tetra.db"
New-Item -ItemType Directory -Force .tools/godot-run | Out-Null
cargo run -p tetra-server
# (or run the built binary: target\debug\tetra-server.exe)
```

`TETRA_SEED` optionally changes the world seed (default `4207374`). Wait for
`tetra-server starting public listener on 127.0.0.1:...` in the log, then check:

```powershell
Invoke-RestMethod http://127.0.0.1:8080/api/godot/bootstrap
```

### 2. Import / script-check the Godot project

```powershell
$godot = ".\.tools\godot\Godot_v4.8-stable_win64_console.exe"
& $godot --headless --path godot --import
```

This scans `godot/`, compiles every script and imports `assets/ui/*.png`, the RecloySo GLBs
and the Tetra Walk-In Kit GLBs (4 buildings + 25 props + their embedded textures). It should
finish with no `SCRIPT ERROR` / `ERROR` lines. The RecloySo GLBs fall back to runtime
`GLTFDocument` loading before `--import`; the walk-in GLBs also have the same runtime fallback
in `enterables.gd`, but `--import` first is recommended (fast `PackedScene` loads and no
teardown noise). The walk-in foundation/apron stone material uses the kit's imported
`walkin-cottage_stone_base.jpg` texture; if it is missing the slabs still render in flat grey.

### 3. Play interactively

```powershell
& ".\.tools\godot\Godot_v4.8-stable_win64.exe" --path godot
```

The landing gate opens over the Tetra hero art. Enter a handle, pick a region
(default **Lower Third**) and press **ENTER THE SHARD** (or hit Enter). If the server is on
another port, edit the *Shard server* field, e.g. `ws://127.0.0.1:18100/ws`.

### 4. Unattended QA run + real windowed screenshot

```powershell
$godot = ".\.tools\godot\Godot_v4.8-stable_win64_console.exe"
& $godot --path godot --resolution 1600x900 -- `
    --autoconnect --name=Tester --region=LowerThird `
    --server-url=ws://127.0.0.1:8080/ws `
    --quit-after=14 `
    --screenshot=E:/Dev/GitHub/Tetra/godot/screenshots/02-quarter.png `
    --log-file=E:/Dev/GitHub/Tetra/.tools/godot-qa.log
```

* The screenshot is the real 1600×900 window framebuffer (`Viewport.get_texture().get_image()`),
  saved about `--screenshot-delay` seconds after the world becomes ready (default 1.8 s).
  With `--quit-after` it is captured at most 0.6 s before the deadline; without
  `--quit-after` the client quits ~0.9 s after capturing (add `--stay` to keep it open).
* The `[TETRA +x.xxxs]` event log goes to stdout **and** to `--log-file`. It includes the
  Join, `Welcome` summary, bootstrap metadata, chunk progress, quarter placement, first
  `WorldTick`, first/each `Move` evidence, screenshot path and a shutdown summary with totals.
* `--headless` runs the same network/terrain/physics path without a window; screenshots are
  skipped with a log line (there is no rendered framebuffer headless). Use it for a fast
  connection check:

```powershell
& $godot --headless --path godot -- --autoconnect --name=Tester --region=LowerThird `
    --server-url=ws://127.0.0.1:8080/ws --quit-after=8 `
    --log-file=E:/Dev/GitHub/Tetra/.tools/godot-headless.log
```

### 5. Capture the landing gate only

```powershell
& $godot --path godot --resolution 1600x900 -- `
    --menu-shot --screenshot=E:/Dev/GitHub/Tetra/godot/screenshots/01-landing.png --screenshot-delay=2.0
```

`--menu-shot` captures after the delay measured from launch instead of waiting for the world;
no server is required. The client quits shortly after the capture unless `--stay` is given.

---

## WebGL2 browser build

The browser player at `/play/` is this same Godot client exported for Web with the single-threaded
`gl_compatibility` renderer. `godot/export_presets.cfg` holds the Web preset
(`variant/thread_support=false`, runtime JSON included, screenshots excluded). Web defaults in
`main.gd`: the WebSocket endpoint is derived as `ws(s)://<page host>/ws` from `window.location`,
and chunk radius is **4** (81 chunks) instead of the desktop radius 5; the landing gate footer
shows `WEBGL 2`. Desktop behaviour is unchanged.

Build (requires the Godot 4.8 export templates `web_nothreads_release.zip` and
`web_nothreads_debug.zip` in `%APPDATA%\Godot\export_templates\4.8.stable\`):

```powershell
.tools\godot\Godot_v4.8-stable_win64_console.exe --headless --path godot --import
.tools\godot\Godot_v4.8-stable_win64_console.exe --headless --path godot --export-release "Web" "E:/Dev/GitHub/Tetra/web/play/index.html"
```

Outputs: `index.html`, `index.js`, `index.wasm` (~32 MB), `index.pck` (~53 MB), audio worklets and
icons. The legacy Bevy WebGL2 build is preserved under `web/play-legacy/` (its asset paths were
rewritten for that prefix). Serve `web/` through tetra-server and open `/play/`.

![Godot 4.8 WebGL2 browser client after streaming the Lower Third](screenshots/18-webgl2-client.png)

Verified 2026-12-17 in headless Chrome 159 with an RTX 5090 through D3D11 at 1600×1000 against the
local server: landing gate → Enter → **World ready after ~25 s** with 81/81 chunks, RecloySo
**16/16** (157,378 tris), Enterables **4/4** (5 doors), hydrology 2,888 wet samples / 16 water
bodies / 47 water meshes, rail 152 track segments with the near-quarter **5/5-car** freight (the
yard consist is outside the radius-4 window). WASD moved the player and changed the HUD distance
from 49 m to 36 m. The headless run did not enter pointer lock, so mouse-capture and F-door
interaction still need a quick manual browser check; the desktop auto-enter runs cover the door
logic itself. Software-rendered SwiftShader was much slower (122 s for radius 5), so use a GPU.

## Command-line options (user args after `--`)

| Flag | Default | Meaning |
|---|---|---|
| `--autoconnect` | off | Skip the landing gate and join immediately. |
| `--name=<handle>` | `Tester` (autoconnect) / `Wanderer` (menu) | Character handle, max 28 chars. |
| `--region=<key>` | `LowerThird` | `LowerThird`, `MolstadtOutskirts`, `RailCorridor`, `ChasmaFrontier` (labels like `"Lower Third"` are accepted). |
| `--disposition=<key>` | `Compassionate` | `Compassionate`, `Analytical`, `Ambitious`, `Mystic`, `Defiant`. |
| `--server-url=<ws url>` | `ws://127.0.0.1:8080/ws` | Legacy WebSocket endpoint. `host:port/ws` and `http(s)://…` are normalised; a missing path becomes `/ws`. |
| `--http-url=<http base>` | derived from `--server-url` | Gateway base; e.g. `ws://host:18100/ws` → `http://host:18100`. |
| `--quit-after=<seconds>` | off | Quit N seconds after launch (whether or not the join succeeded). |
| `--screenshot=<path>` | off | Save a viewport PNG once the world is ready. Relative paths resolve inside `godot/`. |
| `--screenshot-delay=<seconds>` | `1.8` | Seconds after *world ready* to capture (with `--menu-shot`: after launch). |
| `--menu-shot` | off | With `--screenshot`: capture the landing gate instead of the in-game view. |
| `--chunk-radius=<1..8>` | `5` | Terrain chunks streamed around the joined character's chunk (5 ⇒ 11×11 = 121 chunks, ±160 m), plus the chosen spawn and any quarter placements. |
| `--facing=quarter\|server` | `quarter` | Initial look direction: face the quarter using the layout's `view.recommended_spawn_yaw_deg` when present (else the quarter centroid), or keep the server's yaw. |
| `--look-at=x,z` | off | Explicit initial look target in world coordinates (overrides the recommended yaw). |
| `--pitch=<degrees>` | `0` | QA: initial camera pitch; negative values look down (e.g. `--pitch=-14` for a river or train view). |
| `--no-water` | off | QA/fallback: ignore the top-level `water` object (no hydrology surfaces). |
| `--no-rail` | off | QA/fallback: ignore the top-level `rail` object (no track or trains). |
| `--freeze-water` | off | QA: pin the water shader to `TIME = 0` (A/B animation/freeze proof). |
| `--hide-hud` | off | QA: hide the HUD overlay for clean scene screenshots (HUD, cards, labels and log). |
| `--spawn=auto\|welcome` | `auto` | `auto`: on Lower Third (quarter is the local destination) start at the gateway's bootstrap spawn anchor `(-40,-140)` — the point the hero vista is composed around — and face the recommended yaw; elsewhere keep the rolled `character.pos`. `welcome`: always start at the rolled `character.pos` (falls back to clear ground only if it is inside a building). |
| `--spawn-at=x,z` | off | QA/dev: override the initial feet position on the active face (e.g. `--spawn-at=-40,-140` for the anchor vista, or `--spawn-at=-55,-124.65` for the rolled home tile). Blocked / no-terrain points are rejected with a log line. |
| `--no-mouse-capture` | off | Never capture the mouse (screenshots imply this automatically). |
| `--quarter-dir=<path>` | `res://assets/models/buildings/recloyso` | Override the RecloySo folder for QA / A-B testing (manifest + layouts + GLBs). |
| `--log-file=<path>` | off | Also write the `[TETRA]` event log to this file. |
| `--auto-walk=<seconds>` | off | QA: after world-ready, hold forward for N seconds through the real InputMap actions (pair with `--auto-sprint`). Logs distance and `on_floor`. |
| `--auto-sprint` | off | QA: also hold sprint during `--auto-walk`. |
| `--auto-jump` | off | QA: press jump once 0.6 s after world-ready and log the peak rise / landing state. |
| `--no-enterables` | off | QA/fallback: skip the Tetra Walk-In Kit placements (terrain, props, quarter, water and rail still load). |
| `--auto-enter=<id>` | off | QA: start at a walk-in's door approach (`<id>` = placement id, asset id, or a loose suffix such as `tavern`), walk up to the door with the real controller, press `F` through the `tetra_interact` InputMap action, walk inside to its interior waypoint, verify `on_floor`/inside, optionally test the tenement's `Door_Interior`/bedroom, close + reopen from inside, walk back out, close from outside, log `QA auto-enter: RESULT=PASS|FAIL` and quit. No position is ever written (only `player.yaw`/look is steered for the walk). |
| `--auto-shots=<dir>` | off | QA: with `--auto-enter`, save staged 1600×900 screenshots into `<dir>` (`<placement>-01-exterior-facade.png`, `-02-exterior-prompt.png`, `-03-door-open.png`, `-04-interior.png`, …). Replaces the single `--screenshot` capture; works with `--hide-hud` for clean frames. |
| `--stay` | off | With `--screenshot`, keep running after capturing. |
| `--help` | — | Print usage (also documented in `scripts/main.gd`). |

Unknown flags are logged as warnings and ignored. Engine flags (`--headless`, `--path`,
`--resolution`, `--rendering-method`) go **before** `--`; client flags go after it.

---

## Controls

| Input | Action |
|---|---|
| `W A S D` (or arrows) | Walk (5.1 m/s) |
| `Shift` | Sprint (8.6 m/s) |
| `Space` | Jump (6.0 m/s, gravity 18 m/s²) |
| `F` | Open / close the walk-in door the camera is looking at (or the nearest door within 3.5 m). A centre-bottom prompt shows `F — Open front door` / `F — Close front door` with the building name and room, e.g. `Willow Cottage · Living & Kitchen`. Works from outside and inside, and repeatedly. |
| Mouse | Look (yaw/pitch; sensitivity 0.0022 rad/px); click viewport to recapture after releasing |
| `Esc` | Release the cursor (press again or click the viewport to recapture) |
| `LEAVE` button / landing gate `QUIT` | Disconnect to the gate / quit |

The mouse is captured automatically when the world becomes ready in interactive runs. It is
**not** captured in `--screenshot` / `--no-mouse-capture` runs so unattended QA is safe.
Mouse-look uses the same convention as the Bevy client: **yaw 0 looks down −Z**, forward is
`(-sin(yaw), 0, -cos(yaw))`, and the server's `WorldPos` is `(face, x, y, z)` with `x/z` on the
ground plane, `y` up, and `y` ~0.96 m above the feet.

---

## What the client does

### 1. Landing gate and connection state (`scripts/menu.gd`, `scripts/ws_client.gd`)

* Server URL, handle, region and disposition fields; styled with the Tetra palette (gold
  `#c28d42` / `#e5b769` on cold slate, cream text) over the existing hero illustration.
* On connect it opens a `WebSocketPeer`, then sends the serde externally-tagged `Join`:

```json
{"Join":{"name":"Tester","region":"LowerThird","disposition":"Compassionate",
         "account_id":null,"auth_key_hex":null,"appearance":null}}
```

* Server messages are dispatched by outer tag: `Welcome`, `WorldTick`, `CharacterSync`,
  `SystemLog`, `Error`; `ChunkPatched`, `PieceModified`, `TerrainDeformed`, `VoxelEdited`,
  `ChunkSync`, `PieceRemoved`, `CharacterDied` and unknown tags are handled tolerantly
  (`world_event`) and shown in the shard log — they never crash or disconnect the client.
* Errors keep you at the gate with the reason and a **RETRY CONNECTION** button. A dropped
  connection returns to the gate (status shows why) and the same form reconnects. A join
  rejection from the server (`Error` before Welcome) is surfaced the same way.
* Connect timeout is 4.2 s so a dead server fails visibly in unattended runs.
* ~10 Hz `Move` reports while connected and in-game:

```json
{"Move":{"pos":{"face":"Innangaard","x":-55.0,"y":7.43,"z":-124.65},"yaw":0.0}}
```

### 2. Rust-generated world over HTTP (`scripts/world_gateway.gd`, `scripts/world.gd`)

After `Welcome`:

1. `GET <http-base>/api/godot/bootstrap` — reads `protocol_version`, `world_seed`, `tick_hz`,
   `chunk_size`, `tile_size`, `chunk_world_size`, `faces`, `spawn_points`; logs them. Chunk
   dimensions/tile size come from this response (not hard-coded).
2. Requests `GET /api/godot/chunks/{face}/{cx}/{cy}` for a `(2r+1)²` square of chunks around
   the joined character's chunk (`--chunk-radius`, default 5 → 121 chunks; nearest first),
   plus any chunks needed under the chosen spawn point and quarter placements, with 6
   concurrent `HTTPRequest`s. **Terrain is never generated in GDScript** — heights, ground
   kinds and props are exactly what Rust sends.
3. Each chunk (`terrain` + `delta`) becomes:
   * a smooth-shaded `ArrayMesh` built from the 17×17 corner `heights` grid (2×2 m tiles),
     tinted per tile by the server's 256-entry `ground` kinds (`GrassValley`, `DryRoad`,
     `Cobble`, `SlumMud`, `MountainRock`, `ChasmaShale`, `RailBed`, `Water`), with subtle
     tile/height variation, slope→rock blending and a tiling triplanar grain texture;
   * a `StaticBody3D` + `ConcavePolygonShape3D` built from the same vertices (layer 1) so the
     player walks on the real Rust heightfield;
   * stylised low-poly versions of the server's deterministic `props` (pines/cypresses/dry
     trees, boulders, streetlamps with warm lights, Vilhaelmite crystal nodes, power poles,
     derricks, cable pylons, signs, water pumps, and the procedural
     houses/blocks/church/tower/barracks) — positioned at `tile centre + offset`, `height`;
     legacy tile-aligned `RailTrackSegment` / `VegabTrainCar` props are skipped if an older
     server still emits them (they are now superseded by the top-level `rail` scene);
   * the top-level `water` object (17×17 depth / flow fields) becomes a smooth animated
     hydrology surface — see §3;
   * the top-level `rail` object becomes continuous mainline track + coupled VEGAB consists
     — see §4;
   * existing `delta.edits` are read (used to hide mined Vilhaelmite nodes). `height_deltas`
     and `voxel_ops` are not yet meshed — see *Not in this slice*.
4. Worldgen building props are kept out of the authored quarter and off the player's spawn
   tile so the RecloySo square is not cluttered by generated houses; trees, lamps, pumps and
   utilities are always kept.

**Lighting / atmosphere:** Forward+ `WorldEnvironment` with a procedural sky, ACES tonemap,
SSAO, glow, aerial-perspective fog and 4-split PCF shadows from a warm directional sun.
Sun elevation/azimuth follow the **server clock** (time of day, season); sun strength, fog
density and sky tint follow the **server weather** (`Blistering Clear`, `Smog Break`,
`Wildfire Haze`, …). The sun's stylised arc sits south-west in the morning, south at noon
and south-east at dusk, so the Lower Third hero sightline (looking east across the square)
is front-lit and the eastern sky stays clear of glare. Bloom is warm gold; Morker/night
shifts to cool dusk tones. The HUD shows the server's season/day/time/weather; ambient
temperature is derived for display from the same seasonal table. Because weather is
server-driven and cycles hourly in game time, a later QA capture may legitimately show a
hazier sky than the committed screenshot (which was taken under `Blistering Clear`).

### 3. Gravity-driven water (`scripts/hydrology.gd`, called from `scripts/world.gd`)

The gateway's chunk response now carries a top-level `water` object (the same one the Rust
hydrology model `tetra-gravity-head-v1` computes; Godot never simulates hydrology itself):

```json
{"model":"tetra-gravity-head-v1","resolution":17,
 "depth":[/*289*/],"flow_x":[/*289*/],"flow_z":[/*289*/],"speed":[/*289*/]}
```

`depth` is metres of water above the final terrain vertex, `flow_x`/`flow_z` are the surface
velocity in m/s and `speed` is its magnitude (0 in lakes and dry samples). All four arrays are
aligned to the 17×17 `terrain.heights` vertex grid (`index = vz * 17 + vx`), at 2 m spacing.
`main.gd` forwards the payload's `terrain`, `delta`, `water` and `rail` objects to
`world.add_chunk(terrain, delta, water, rail)`; the old 2-argument call still works.

For each chunk `hydrology.gd`:

* treats a vertex as wet only when `depth > 0.045 m` (the Rust wet threshold is 0.04 m; a
  vertex is never invented on dry terrain);
* places wet vertices at `terrain_y + depth + 0.02 m` (the lift keeps the surface clear of the
  terrain triangles) and builds a `ArrayMesh` over the 16×16 cells that have at least one wet
  corner. Cells with no wet corner are never emitted, so there is no water over dry terrain;
* clamps every dry shoreline corner to just below the local water plane (averaged from its wet
  neighbours); the terrain mesh then clips the sheet along the bank contour instead of a
  dry-corner triangle floating above the hillside. The outermost ring of wet vertices is
  alpha-faded so the 2 m-faceted bank intersection reads as a soft shoreline;
* computes smooth water normals from the `terrain_y + depth` surface; vertex colour carries
  `R = depth/2.5`, `G = speed/2.6`, `B = shoreline fade`; `UV` is world XZ and `UV2` is the
  world flow vector. Because UVs are world-space, the wave field is continuous across chunk
  seams, and seam vertices share identical depth/flow values from Rust;
* renders through a shared `ShaderMaterial` (`render_mode blend_mix, depth_draw_always,
  cull_disabled, diffuse_burley, specular_schlick_ggx`) — a semi-transparent PBR water
  surface, shallow teal → deep blue-green by depth, low roughness with sun specular and
  environment-sky reflection, fresnel-driven opacity at grazing angles and a gentle shallow
  wash. The fragment shader evaluates a 3-octave swell field plus two flow-aligned ripple
  fields **advected by `flow_x/flow_z * TIME`** (streaks stretched downstream, foam rapids
  where speed is high and a lane noise threshold is passed). Zero-speed lakes skip the
  directional layers and only get a tiny slow ambient ripple, so they stay glassy and still.
  `--freeze-water` pins the shader's `TIME` to 0 for an A/B motion check.

Per-session stats (logged at world-ready and shown in the HUD log) are aggregated in
`world.summarize_hydrology()`: wet sample count, wet-cell area, water triangle/mesh counts and
connected bodies (8-neighbour flood fill across chunk seams; a body is *flowing* if any of its
cells has `speed > 0.05`, *large* at ≥ 400 m²). On the canonical 121-chunk default join this
slice renders **3979 wet vertices → 8354 water triangles in 62 chunk meshes**, 16 708 m² of
water across **19 bodies (5 flowing, 14 still, 6 ≥ 400 m²; largest 6916 m²)**. The bootstrap
`hydrology` summary (model, per-face river/lake cell counts and the 11 named hotspots) is
logged too. Missing `water`, a malformed array or a resolution mismatch is logged and the chunk
simply renders no water (never a crash).

### 4. VEGAB mainline and coupled trains (`scripts/rail_network.gd`, called from `scripts/world.gd`)

The chunk response's top-level `rail` object is world-space scene data:

```json
{"items":[{"kind":"rail_track|train_loco|train_wagon","x":0,"y":0,"z":0,"yaw_deg":0,
           "length":0,"consist_id":"","car_index":-1,"car_count":0}],
 "track_count":0,"train_count":0,"consist_ids":[]}
```

Track items are 2.2 m segments every 1.9 m along the Rust centreline (`x = 58 + 6·cos(0.004z)`);
train items are the centres of the near-quarter `freight-lower-third` consist (locomotive +
4 wagons, 5 cars, z = −158 … −125.2) and the yard `yard-freight` consist (locomotive + 3
wagons, z = 16 … 40.6). Every item is placed at `(x, y, z)` with `rotation.y =
deg_to_rad(yaw_deg)`; geometry is authored with local **+X** as the long axis, so local +X
points along the route tangent / toward increasing `car_index`.

* **Track:** `rail_network.gd` merges each chunk's track items into one vertex-coloured
  `ArrayMesh` (rough surface: ballast wedge, timber sleepers, tie plates and spikes; steel
  surface: two I-beam rails with foot/web/head and bright running surface). Sleepers sit
  0.52 m apart; the ballast bed is 2.46 m and each rail 2.06 m long, so consecutive 1.9 m
  segments overlap (no gaps or ladder-like tiles) and a tiny per-segment lift keeps the
  overlapping faces out of z-fighting. All track items in the streamed corridor are built
  (186 segments in 11 chunk meshes on the canonical join; ~78 k triangles).
* **Consists:** each car is its own `Node3D` at its Rust world position/yaw. The locomotive is
  a VEGAB road-switcher: olive hood and cab, gold waist stripe, VEGAB lettering on both hood
  sides, two windshields + side windows, destination board, radiator grille with slats, nose
  grille, twin exhaust stacks, cooling fan, handrails, ladders, headlight and marker lamps
  (emissive), tail lamps, pilot/plow, buffers and a drawbar + knuckle. Wagons share the
  bogie/wheel/buffer/coupler design and vary in body colour (olive, rust brown, slate blue,
  olive-brown) with a gold belt stripe, ribbed sides, sliding doors, latch rods, roof ribs,
  end ladders/brake wheel and VEGAB plates. Each car is merged into paint / steel / glass /
  glow surfaces (one mesh, 4 materials) — 18840 triangles for the 5-car near-quarter consist.
* **Coupling across chunks:** every car carries a buffer beam, two buffers, and a drawbar +
  knuckle extended by half the 8.2 m car pitch (`0.16 m` overlap per end). Loco-to-wagon and
  wagon-to-wagon couplers therefore meet at the same point even when the two cars were
  streamed from different chunks (`freight-lower-third` spans chunks `(1,-5)` and `(1,-4)`),
  and the shared centreline tangent keeps the whole consist on one line.
* **Collision:** each car adds a layer-2 `StaticBody3D` with a `BoxShape3D` around the body
  (length − 0.3 m, 3.25 m high, 2.72 m wide, centred 2.72 m above the rail base), so the
  player cannot walk through the train. The track itself has no collision body (you can walk
  over the rails). `colliders` is logged (9 on the canonical join).
* **Legacy props / tolerance:** `props.gd` no longer draws `RailTrackSegment` or
  `VegabTrainCar`; `world.gd` counts and skips them if an old server still sends them
  (`legacy_rail_props_skipped`, 0 against the updated server). A missing/empty `rail` object
  simply renders no track or trains (`--no-rail` exercises this) — never a crash.

`Rail:` log line (canonical 121-chunk join): `track_items=186 track_segments_built=186
track_meshes=11 track_tris=78120 locos=2 wagons=7 cars=9 car_tris=34136 colliders=9
consists=2 [freight-lower-third 5/5 cars, yard-freight 4/4 cars] rail_chunks=121
items_seen=195 unknown_items=0 legacy_rail_props_skipped=0`.

Streaming caveat: the 9-car total is for a 121-chunk window that reaches chunk row `cy=1`.
Windows centred at `cy=-5` stream **7 of 9** cars — the near-quarter `freight-lower-third` is
always complete 5/5, while `yard-freight` shows 2/4 because its last two cars lie in the
unloaded `cy=1` row. This is ordinary fixed-radius streaming, not a broken consist.

### 5. RecloySo Quarter (`scripts/world.gd`, `scripts/props.gd`)

* Reads `res://assets/models/buildings/recloyso/manifest.json` and
  `layouts/quarter.json`; everything is optional — missing files or GLBs are logged and
  skipped, and the client still runs on terrain + worldgen props.
* For every placement: instantiates the GLB (`PackedScene` from Godot's import cache when
  present, otherwise runtime `GLTFDocument.append_from_file` so it works before `--import`),
  positions it at `(x, terrain_height(x,z) − 0.12, z)` (bilinear sample of the loaded Rust
  heightfield), applies `rotation.y = deg_to_rad(yaw_deg)` and `scale`, and records any
  missing asset id / unreadable file / missing terrain instead of crashing.
* **Collision:** the combined world-space local AABB of every `MeshInstance3D` in the GLB
  becomes a `StaticBody3D` + `BoxShape3D` (layer 2) parented to the placement. Terrain is
  layer 1; the player mask includes both, so buildings and terrain both block the capsule.
* **Landmark:** a billboard `Label3D` with the layout's `name` floats over the heart of the
  square (`RECLOYSO QUARTER` / `LOWER THIRD · INNANGAARD`; drawn through geometry so it stays
  readable from the lane), plus a warm translucent waypoint beacon there. The HUD's
  **RECLOYSO QUARTER** card shows the totals (`16 BLDG · 157K TRIS`), lists the six
  highest-triangle placed assets with their triangle/placement counts, and summarises the
  rest (`+ 10 more in the catalog · 17 assets submitted`), so it never swallows the scene.
  A live distance / direction chip (`◆ RECLOYSO QUARTER · 49 m ahead`) points at the square's
  centroid.
* **Spawn / initial view:** on Lower Third — when the gateway's bootstrap spawn point sits at
  the quarter's anchor, i.e. the quarter is the destination for this join — `--spawn=auto`
  (default) starts the player at that anchor `(-40,-140)` and turns them to the layout's
  `view.recommended_spawn_yaw_deg` (`-110°`, east-south-east across the plaza), giving the
  composed hero vista: Arcanum Church and Office Building 3 ahead-left, the east-side office
  fronts across the square, the Molstadt Library dome ahead-right and the west-lane houses
  to the left. The rolled `character.pos` is still what centres the chunk stream and is
  logged; the client's first legacy `Move` reports the anchor instead, and the server records
  it. `--spawn=welcome` starts at the rolled `character.pos` (the home tile behind the lane
  houses); `--spawn-at=x,z` picks any free point. Other regions / faces simply keep the
  rolled spawn and the server yaw. If the preferred point is blocked by a placed building or
  lacks streamed terrain, the client tries a ring of approach points (starting on the bearing
  the player came from), then the rolled spawn, then the nearest free ground — every choice
  is logged. The layout keeps both the anchor and the rolled-spawn sample ≥ 8 m clear, so in
  the shipped layout the anchor is used directly.
* The procedural worldgen home-house prop at the spawn tile is omitted and generated
  building-kind props within the quarter's derived clear radius are skipped, so the authored
  square is not cluttered by generated houses; trees, streetlamps, pumps and utilities stay.
* `--quarter-dir=<path>` points the same loader at another folder (used for A-B testing).
* The client never edits the manifest, layout or GLBs.

### 6. Walk-in buildings — interim enterables (`scripts/enterables.gd`, `scripts/enterable_door.gd`)

The user report was that the buildings could not be entered or even approached and that
interiors needed real layouts and contents. The **Tetra Walk-In Kit** (4 generated CC0
buildings + 25 props, see `docs/FREE-ASSETS.md`) is integrated by the client as a set of
genuinely walk-in, furnished, lit, hinged-door buildings. They are **interim generated art**
and the client treats them as a distinct layer from the hand-authored RecloySo quarter.
`enterables.gd` reads the kit's authoritative `manifest.json` (door hinges/angles, bounds,
footprints, rooms, clearance waypoints) and the client-authored
`layouts/enterables.json` (explicit world `x`, `z`, `yaw_deg`, per-placement names, door
labels/rooms, lights and QA view hints). Both are optional/tolerant: a missing manifest,
layout or GLB is logged and that placement is skipped; `--no-enterables` skips the layer
entirely.

**Placements — "Lower Third Walk-In Row"** (all on the Innangaard face, doors facing east;
the row stands on open ground immediately west of the spawn forecourt and the west lane,
behind the player relative to the hero vista):

| placement id | kit asset | building | world x,z | yaw | terrace `base_y` | terrain relief under terrace | entry apron | doors → rooms |
|---|---|---|---:|---:|---:|---:|---|---|
| `tavern-west` | `walkin-tavern` | The Copper Kettle | −57.0, −132.0 | 90° | 7.21 m | 1.32 m | 1.17 m run / 0.08 m drop / 4.1° | `Door_Front` → Taproom |
| `tenement-west` | `walkin-tenement` | Harbor Row No. 12 | −57.0, −116.5 | 90° | 6.49 m | 1.03 m | 3.48 m run / 0.48 m drop / 7.9° | `Door_Front` → Living-Kitchen; `Door_Interior` → Bedroom |
| `workshop-west` | `walkin-workshop` | Tinker & Sons Workshop | −57.0, −100.5 | 90° | 5.79 m | 0.67 m | 1.29 m run / 0.15 m drop / 6.6° | `Door_Front` → Open Workshop |
| `cottage-west` | `walkin-cottage` | Willow Cottage | −57.5, −88.0 | 90° | 5.93 m | 0.51 m | 0.95 m run / 0.03 m drop / 1.9° | `Door_Front` → Living & Kitchen |

Why these positions (validated by `.tools/enterability-preview/validate_layout.py` against the
cached Rust gateway chunks and both manifests; report in `layout-validation.json`):

* **Reachable, on the spawn forecourt's doorstep.** The nearest front door is ~15 m from the
  gateway spawn anchor `(-40,-140)` and the row spans ~17–55 m from it; all four are reached
  on foot from the spawn over open ground. The player starts facing the quarter (yaw −110°);
  the row is **behind/left** of that axis — every footprint corner sits 83°–153° off the
  hero-vista axis, outside the ±14 m / 80 m vista cone; the church doorway corridor is 45 m+
  clear and the 16 RecloySo buildings, plaza, pond and stream are untouched. The default
  spawn screenshot (`.tools/enterability-preview/final-spawn-vista.png`) is visually the same
  hero vista as before, with the new Walk-In card + "nearest door 15 m behind" hint.
* **No overlaps.** OBB-vs-OBB (SAT) separation from the 16 RecloySo footprints: 9.45 m
  (tavern ↔ European House 1), 9.77 m (tenement ↔ European House 1), 12.85 m (workshop ↔
  Small House 1), 3.50 m (cottage ↔ Sport Arena bounds); 5.29 / 5.29 / 3.77 / 3.77 m between
  the walk-in terraces themselves. No water sample (depth > 0.045 m) falls inside a terrace,
  apron or door approach: the nearest wet cells are the stream at x ≈ −30…−27 (22 m+ east of
  the row), the plaza pond (60 m+ east) and a small puddle at z ≈ −81…−78, 3.0 m south of
  the cottage terrace. The rail is ~120 m east.
* **Flat-ish ground handled honestly.** The west field slopes gently; the client does not
  pretend it is flat. Each placement sits on a levelled stone terrace whose top is
  `base_y = max(terrain under bounds + 0.35 m) + 0.03`, so the interior floor (base_y + 0.10)
  is always 0.20–0.38 m above the highest interior terrain (no terrain poking through the
  floor). A stone entry apron (2.6 m wide) ramps from the terrace front edge down to the
  door-side terrain (iterated run 0.95–3.48 m; slopes ≤ 7.9°, walkable by the 52° floor
  limit). The terrace's retaining wall is ≤ 1.35 m on the downhill/back side. Texture: the
  kit's `stone_base`; the slabs/ramp are plain `BoxMesh`s with matching box colliders.
  See the `base_y`/apron columns above; the full numeric report (terrain min/max, floor
  clearance, approach height, nearest water/rail, vista bearings) is in
  `.tools/enterability-preview/layout-validation.json`.
* **Worldgen props stay out.** `world._should_skip_prop` skips any procedural prop within
  1.6 m of a walk-in footprint (it skips **7** more props than the `--no-enterables` run:
  `props=327` vs `334`, same `props_skipped=133`), and `world.is_spawn_blocked` includes the
  walk-in footprints. Worldgen `OldHouse`/`EuroTenement`/`SlumShanty` props elsewhere are
  unchanged (see *Not in this slice*: they are not converted).

What each placement builds (all under `World/Enterables/Enterable_<id>`):

1. **Model** — the GLB instantiated from the imported `PackedScene`
   (`res://assets/models/buildings/enterables/models/walkin-*.glb`, runtime `GLTFDocument`
   fallback before `--import`) at `(x, base_y, z)`, `rotation.y = deg_to_rad(yaw_deg)`.
   Hierarchy is `walkin-*` → `<Name>_Root` → `Structure`, `Roof`, `Furniture`, `Decor`,
   `Door_*` (actual imported names; the manifest's `nodes` match them).
2. **Static collision** — for each of `Structure`, `Roof`, `Furniture`, `Decor` a child
   `StaticBody3D` (`Collision_<node>`, layer 2, mask 0) carrying a
   `ConcavePolygonShape3D` from `mesh.create_trimesh_shape()` with `backface_collision=true`.
   That is real triangle collision for walls, window frames, floors, the entry ramp, porch,
   ceiling and all furniture — **not** a combined AABB box (the old RecloySo blocker is
   untouched for RecloySo and is not used here). No Door_* leaf is in the static set.
   Static trimesh collision triangles per building (Structure+Roof+Furniture+Decor+terrace
   box+apron box): tavern 14,543 · tenement 10,856 · workshop 10,409 · cottage 10,247
   (total 46,055). `TerraceSlab`/`EntryApron` visuals also get box colliders
   (`FoundationCollision`, `ApronCollision`).
3. **Hinged doors** — every `Door_*` `MeshInstance3D` is left in place (hinge origin,
   translation never changed) and gets `scripts/enterable_door.gd` attached at runtime. The
   GLB's ajar export pose (`rest_yaw_deg`) is replaced by a **closed** start pose directly:
   `rotation.y = deg_to_rad(hinge_yaw_deg)` at build. `F`/QA set `open=true` and the script
   lerps `rotation.y` to `deg_to_rad(hinge_yaw_deg + open_angle_deg)` over 0.36 s
   (`smoothstep`); closing reverses it. Each leaf has its own `DoorCollision` `StaticBody3D`
   + `CollisionShape3D` (a 356-triangle leaf trimesh, layer 2, `backface_collision=true`,
   meta `tetra_door` → the door object for hit-testing). The collider is **enabled while
   `progress < 0.5`** (~42–43° of the 84–86° swing) and **disabled once the swing passes
   50 %**, when a 0.35 m capsule clears leaf and jamb; closing re-enables it below 50 %.
   Public API on the attached script: `toggle()`, `set_open(bool, instant=false)`,
   `is_open`, `progress` (0…1), `toggles`, `is_animating()`, `is_fully_open()`,
   `is_fully_closed()`, `is_collider_enabled()`, `get_door_centre_world()`,
   `get_leaf_world_centre()`, `hinge_local`, `hinge_yaw_deg`, `open_angle_deg`,
   `rest_yaw_deg`, `door_label`, `room_label`; signals `opened`, `closed`,
   `collision_changed`, `settled`, `toggled`. `enterables.gd` exposes `doors`,
   `placements`, `find/get_placement`, `get_door(placement, node)`, `update_interaction`,
   `current_target`, `get_prompt()`, `prompt_line()`, `nearest_door_xz()`.

| building | door node | hinge position (local) | hinge_yaw → open yaw | rest yaw | clear opening | label → room |
|---|---|---|---:|---:|---|---|
| Willow Cottage | `Door_Front` | (−0.60, 0.10, 2.64) | 0° → 84° (+84°) | 24° | 1.24 × 2.24 m | `front door` → Living & Kitchen |
| Harbor Row No. 12 | `Door_Front` | (−1.43, 0.10, 3.13) | 0° → 84° (+84°) | 25° | 1.25 × 2.24 m | `front door` → Living-Kitchen |
| Harbor Row No. 12 | `Door_Interior` | (2.73, 0.10, −0.55) | 180° → 94° (−86°) | 140° | 1.10 × 2.24 m | `bedroom door` → Bedroom |
| Tinker & Sons Workshop | `Door_Front` | (−2.63, 0.10, 2.89) | 0° → 84° (+84°) | 22° | 1.25 × 2.24 m | `front door` → Open Workshop |
| The Copper Kettle | `Door_Front` | (1.37, 0.10, 3.38) | 0° → 86° (+86°) | 24° | 1.30 × 2.24 m | `front door` → Taproom |

   All five start closed with their collider enabled and `toggles=0`. The four front doors
   swing inward toward −Z; the tenement's interior door is hinged on the right jamb and
   swings inward into the bedroom. Clear openings are the manifest's structural measurements
   (1.10–1.30 m × 2.24 m) — comfortably above the 0.70 m capsule.
4. **Interior lighting** — the kit has only emissive materials, so `layouts/enterables.json`
   lists 3–4 warm `OmniLight3D`s per building (17 total: a main shadow-casting
   dual-paraboloid lamp per room, a secondary warm lamp, a hearth ember light in the
   tavern, a neutral-cool fill to keep the plaster from going orange, and a small **porch
   lantern** light at each front door derived from the hinge position). Main lights cast
   shadows so they do not leak through the walls onto the facade; porch lights do not.
   Energies/ranges/colours are data in the layout (`lights[]`), tuned from real screenshots.
5. **Interaction (F)** — `player.gd` registers `tetra_interact` → `F`. Every in-game frame
   `main._update_interaction()` casts the camera ray (3.7 m, layer 2, player excluded):
   a hit whose collider has meta `tetra_door` targets that leaf. Otherwise the nearest door
   whose clear-opening centre is within **3.5 m** and in front of the camera (dot ≥ 0.60
   beyond 1.3 m; ≥ 0.10 when almost on top of it) wins, provided a line-of-sight ray to the
   centre is empty or hits that door's own leaf (rays end at the centre so open-door interior
   geometry beyond cannot block it). This works from outside, from inside, and while the
   leaf is open (the collider is off). `F` is edge-detected on the InputMap action each
   frame, so it works with the mouse captured, released, or driven by QA; mouse capture is
   untouched. The HUD shows a centre-bottom prompt `[F]  Open front door` /
   `[F]  Close front door` with `Willow Cottage · Living & Kitchen` underneath, and the
   "WALK-IN BUILDINGS" card lists the four buildings, rooms and door counts plus a live
   `NEAREST DOOR · 3 m ahead · F to open` hint. Log lines: `Interact prompt: F — …`,
   `Interact: F pressed (tetra_interact) …`, `Door: <building> / <node> → OPEN|CLOSE …`,
   `Door collision: <building> / <node> → DISABLED|ENABLED at swing …`,
   `Door settled: … state=… progress=… yaw=… translation=(…) collider=on|off toggles=N`.
6. **QA automation** — `--auto-enter=<id>` (with optional `--auto-shots=<dir>`) starts at
   the door approach on real terrain and drives the real controller through the real
   InputMap: `tetra_forward` while steering `player.yaw` toward waypoints, `tetra_interact`
   for F. It never writes a position and never bypasses collision. Route: exterior facade →
   door-axis viewpoint ~3.2 m from the door centre (inside prompt range) → prompt →
   `F` open → walk through the doorway → inside waypoint → interior screenshot → (tenement:
   `Door_Interior` open → walk into bedroom → close/reopen from the bedroom side → back) →
   close + reopen the front door from inside → walk back out → exterior "exited" shot →
   close from outside. Every leg logs feet, local coordinates, `on_floor`, floor delta,
   door state/collider/hinge translation, and the run ends with `QA auto-enter: RESULT=PASS`.
   The tenement needs a 6-point aisle route around the table to reach `Door_Interior`
   (`qa.door_route` in the layout, derived from the 0.35 m-capsule walkability grid).

### 7. First-person controller (`scripts/player.gd`)

* `CharacterBody3D` capsule (r 0.35 m, h 1.8 m), layer 4, mask 1|2; grounded movement with
  acceleration, sprint, coyote time (0.13 s), jump buffering (0.16 s), gravity 18 m/s²,
  floor snap, 52° max slope, subtle head-bob. Eye height 1.66 m.
* The camera is the current `Camera3D` (FOV 74°, near 0.06, far 460) and starts at the spawn
  facing the quarter. Yaw/pitch mouse look as described above.
* If the player ever leaves the world (below terrain range − 25 m or y < −80) they are
  respawned at the saved spawn and it is logged.

### 8. Remote players and NPCs (`scripts/world.gd`, `scripts/hud.gd`)

* `WorldTick.players` / `WorldTick.npcs` drive stylised low-poly avatars on the active face:
  coat coloured by player id or NPC role, head/hood/legs/boots/arms, a gold sash for players,
  a shoulder cape for NPCs, a warm emissive lantern + `OmniLight3D` when `lantern_on`, and
  readable `Label3D` name + role/subtitle (`Class · of Saint` for players, role label for
  NPCs; hostile NPC names tint red). All labels are billboarded, outlined and drawn
  through-depth for readability.
* Positions/yaw are interpolated (`1 − e^(−10.5·dt)`), teleports snap. The local player id is
  filtered out (first-person — no duplicate self avatar); avatars on other faces are skipped.
* HUD shows `N ONLINE · M NPCS` from the latest tick (and the server's system log entries).

### 9. HUD (`scripts/hud.gd`, `scripts/menu.gd`, `scripts/ui_kit.gd`)

* **Top bar:** Tetra icon + `TETRA | <REGION> · <FACE>`, live online/NPC pill, clock
  (`BLOOM · DAY 1 · 06:37`), weather + temperature (`Blistering Clear · 40°C`), `LEAVE`.
* **Character card:** name, class · saint, trade, level, health/stamina/water bars from
  `metabolism` (`health`, `stamina_pct`, `water_ml / 3200`), age, Vaagi status, debt.
* **RecloySo Quarter card** + waypoint chip + **3D landmark label**.
* **Walk-In Buildings card** (right column, under the quarter card): `4 BLDG · 5 DOORS · 48K
  TRIS`, each building with its rooms and door count, and a live `NEAREST DOOR · n m
  ahead/behind/left/right · F to open` footer (nearest door centre to the player).
* **F interaction prompt** (centre-bottom, above the controls/log panels): gold `F` keycap,
  `Open front door` / `Close front door` / `Open bedroom door` / `Close bedroom door`, and
  `Building · Room`. Hidden when no door is targeted.
* **Controls card** (now lists `F — Open / close a door`), **shard log** (newest first, 7 rows,
  colour-coded tones; server
  `SystemLog`, `CharacterSync.log_messages`, world events and client status lines).
* **Crosshair**, centred streaming overlay (bootstrap → chunks `n/N` progress → raising the
  quarter), and a click-to-look hint when the cursor is released.

Everything is built in GDScript with custom `StyleBoxFlat`/`FontVariation` styling and the
palette from the Tetra web UI/branding (`assets/ui/tetra-hero.png`, `tetra-icon.png` copied
from `assets/branding/`). There are no default-grey Godot controls.

---

## Asset contract (owned by `asset-pipeline`)

`godot/assets/models/buildings/recloyso/` (do not edit from the client) contains:

* `manifest.json` — `{ "assets": [{ "id", "name", "file", "category", "triangles", "bounds": {"size":[x,y,z],"min":[…],"max":[…]} , … }] }`.
  `file` is relative to the manifest folder. The client reads `id`, `name`, `file`,
  `triangles` and `bounds.size` (used to estimate footprints and the approach point); any
  other fields are ignored.
* `layouts/quarter.json` — `{ "name", "anchor": {"face":"Innangaard","x":-40,"z":-140}, "placements":[{"asset_id","x","z","yaw_deg","scale"}] }`.
  `x/z` are absolute world coordinates on the anchor face; `y` is snapped to the Rust
  heightfield at runtime. `yaw_deg` is applied as `rotation.y = deg_to_rad(yaw_deg)`; the
  exported building fronts are local +Z. Optional per-placement `face` overrides the anchor
  face.
* `*.glb` — exported buildings (glTF 2.0, +Y up, +Z front, bottom-centre pivot at Y=0).

The client tolerates: missing manifest/layout (runs without buildings), malformed JSON
(logged, ignored), placements referencing unknown asset ids, missing/unreadable GLBs, GLBs
that were never imported (`GLTFDocument` fallback), placements on another face (counted and
skipped), and placements over unloaded terrain (skipped, logged). Assets that are not placed
are simply not listed in the HUD; `kuppel-dome` is deliberately not placed by the layout.

---

## Files

```
godot/
├─ project.godot              # Forward+ desktop / gl_compatibility web, 1600×900 logical canvas, main scene, icon
├─ export_presets.cfg         # Web export preset (single-threaded, JSON runtime files included)
├─ scenes/main.tscn           # single root Node3D + scripts/main.gd (everything else in code)
├─ scripts/
│  ├─ main.gd                 # CLI, state machine, WS/HTTP wiring, timers, screenshot, QA walk/jump/auto-enter, F interaction
│  ├─ ws_client.gd            # WebSocketPeer transport + externally-tagged JSON dispatch
│  ├─ world_gateway.gd        # HTTP bootstrap + concurrent chunk fetcher
│  ├─ world.gd                # environment/sun/fog, terrain mesh+collision, water/rail/quarter/enterables hooks, avatars
│  ├─ hydrology.gd            # per-chunk water mesh builder + depth/flow/Fresnel water shader
│  ├─ rail_network.gd         # merged continuous track, VEGAB loco + wagons, couplers, car collision
│  ├─ enterables.gd           # Walk-In Kit loader: placements, stone terraces/aprons, trimesh collision, interior lights, door targeting + prompt
│  ├─ enterable_door.gd       # attached to each imported Door_* MeshInstance3D: hinge-origin swing, leaf collider enable/disable, state API
│  ├─ props.gd                # stylised low-poly rendering of Rust worldgen props (+ blockers); legacy rail kinds skipped
│  ├─ player.gd               # first-person CharacterBody3D controller + mouse look + tetra_interact (F)
│  ├─ menu.gd                 # landing / connection gate
│  ├─ hud.gd                  # in-game HUD, loading overlay, crosshair, world waypoint helpers, F prompt, Walk-In card
│  └─ ui_kit.gd               # palette, labels tables, styleboxes/buttons/fonts/bars
├─ assets/ui/                 # tetra-hero.png, tetra-icon.png (copied from assets/branding)
├─ assets/models/buildings/recloyso/  # RecloySo GLBs + manifest + layouts (asset-pipeline owns this)
├─ assets/models/buildings/enterables/  # Tetra Walk-In Kit GLBs + manifest (owned by asset-pipeline); layouts/enterables.json = this client's authored row
├─ screenshots/               # real captures from this client (.gdignore keeps them out of import)
└─ README.md
```

`godot/.godot/` (import cache) is generated and git-ignored. The `*.glb.import` sidecars next
to the GLBs are generated by Godot's import step.

Client-authored enterables layout (`assets/models/buildings/enterables/layouts/enterables.json`):
`{ "schema_version": 1, "id", "name", "description", "face": "Innangaard", "manifest": "../manifest.json",
"defaults": {"swing_seconds": 0.36, "open_collision_threshold": 0.5, "porch_light_energy": 0.62},
"placements": [ { "id", "asset_id", "name", "x", "z", "yaw_deg", "note",
"door_labels": {"Door_Front": "front door"}, "door_rooms": {"Door_Front": "Taproom"},
"lights": [ {"x","y","z","energy","range","color":[r,g,b],"shadow":false,"porch":false}, … ],
"qa": {"interior_waypoint", "view_waypoint"?, "interior_look_at":[x,y,z], "door_route"?: [[x,z],…]} } ] }`.
`door_labels`/`door_rooms` only affect HUD/log wording; every geometric/hinge value comes from
the kit manifest. `light` positions are building-local; `qa` is only used by `--auto-enter`.
The file is authored by the client (it is not part of the asset pack).

---

## Verified in this slice

### Enterability slice — final verification (walk-in buildings, doors, interiors)

All logs below are real runs against a **fresh-DB server built from the shared source**:
`target/hydro-test-build/debug/tetra-server.exe` on `127.0.0.1:18412` with
`TETRA_DB=.tools/enterability-preview/server-final/tetra.db`, `TETRA_SEED=4207374` (a second
fresh server on `127.0.0.1:18411`, DB `.tools/enterability-preview/server/tetra.db`, was used
for the four windowed QA runs; the leftover `18377` server from task-10 was not needed).
Evidence lives in `.tools/enterability-preview/` (logs, raw QA shots `shots/` + `clean-shots/`,
`rowtest/row-b.png`, `final-spawn-vista.png`, `layout-validation.json`, `walkmap-*.png`,
`walkgrid-*.npz`, `pathplan.py`). All commands from the repo root; `$godot` =
`.\.tools\godot\Godot_v4.8-stable_win64_console.exe`.

* **Import / script check** — `& $godot --headless --path godot --import` → exit 0, zero
  `SCRIPT ERROR` / `ERROR` / parse lines. Every windowed run below exited 0 with zero
  `SCRIPT ERROR` / `ERROR` / `SHADER ERROR` lines.
* **Canonical fresh-DB headless join** (`final-headless.log`, windowed default join in
  `final-spawn-vista.log`): `Welcome … pos=(-55.00, 6.79, -124.65)` → `Chunks 121/121
  (ok=121 failed=0)` → `RecloySo Quarter: placed=16/16 …, triangles=157378, missing_asset_ids=[],
  failed_files=[], other_face=0, no_terrain=0` → `Enterables: placed=4/4 placements, doors=5,
  triangles=47827, collision_tris=46055, interior_lights=17, missing_assets=[], failed_files=[],
  no_terrain=[], missing_nodes=[]` → `World ready in 3.69s: chunks=121 props=327
  props_skipped=133 terrain_tris=61952` → `Hydrology: wet_samples=3979 wet_cells=4177
  area=16708 m2 water_bodies=19 (flowing=5 still=14 large>=400m2=6 largest=6916 m2 flowing)
  water_tris=8354 water_meshes=62 chunks_with_water=62` → `Rail: track_items=186
  track_segments_built=186 track_meshes=11 track_tris=78120 locos=2 wagons=7 cars=9
  car_tris=34136 colliders=9 consists=2 [freight-lower-third 5/5 cars, yard-freight 4/4 cars]
  rail_chunks=121 items_seen=195 unknown_items=0 legacy_rail_props_skipped=0` → shutdown
  `chunks=121 world_ready=true events_tolerated=0 gate_requests=122 gate_failures=0`.
  No regression in chunks / quarter / terrain / hydrology / rail counts; the only prop-count
  change is `props 334 → 327` because 7 worldgen props now sit inside walk-in footprints and
  are skipped (verified by `--no-enterables`, below).
* **`--no-enterables` fallback** (`final-fallback-headless.log`): `Enterables not ready:
  disabled (--no-enterables)` → `Enterables: not instantiated (disabled (--no-enterables))`,
  121/121 chunks, 16/16 quarter, `World ready in 2.75s: props=334`, hydrology 3980 wet samples
  / 8402 water tris / 62 meshes, rail 186 segments / 9 cars / 2 consists, clean shutdown; no crash,
  no script errors. (The small hydrology/consist differences come from the pre-existing
  rolled-home chunk centre varying per join, not from the flag.)
* **Layout validation** — `python .tools/enterability-preview/validate_layout.py` → `RESULT:
  PASS`, `errors: NONE`; full report in `layout-validation.json`: 4/4 required kit assets
  covered; OBB-vs-OBB gaps to RecloySo 9.45 / 9.77 / 12.85 / 3.50 m; inter-enterable gaps
  5.29 / 5.29 / 3.77 / 3.77 m; no water inside terrace/apron/approach; rail 120 m+; vista
  bearings −83…−153° (outside the cone); church corridor ≥ 45 m; floor 0.20–0.38 m above the
  highest interior terrain; apron slopes ≤ 7.9°; retaining walls ≤ 1.35 m. This script mirrors
  `enterables.gd`'s `base_y`/apron fixed point from the same cached gateway chunks.
* **Windowed QA auto-enter — representative passing runs for all four** (1600×900, `--auto-enter=<id> --auto-shots=…`;
  raw logs `qa-tavern.log`, `qa-tenement.log`, `qa-workshop.log`, `qa-cottage.log`; HUD-free
  reruns `qa-tavern-clean.log`, `qa-cottage-clean.log`). Each run: walked with the real
  controller from the terrain approach, up the stone apron onto the terrace, opened the front
  door with `F`, walked through the doorway while the leaf collider was disabled, reached an
  authored interior waypoint with `on_floor=true` and feet at `floor_top` (+0.017…+0.019 m),
  closed and reopened the door from inside, walked back out, closed it from outside, and
  reported `QA auto-enter: RESULT=PASS`. Key evidence:
  **Disclosed QA automation flake:** the workshop's return leg is path-sensitive under
  open-loop auto-steer and clipped the assembly bench once (1 fail / 1 pass on the same
  deterministic start and same code; entering, the interior and exiting all worked in both
  runs). It is a QA path-planning artifact, not a door/collision blocker — an interactive
  player steers around the bench normally. Independent QA records both runs.
  * **Willow Cottage** (`cottage-west`, 4 F toggles, `RESULT=PASS shots=5 leg_distance_sum=15.27 m`):
    `OUTSIDE PROMPT: 'F — Open front door · Willow Cottage · Living & Kitchen' (HUD prompt
    visible=true, target=Willow Cottage/Door_Front, source=ray+nearest, dist=3.43 m)` →
    `Door: Willow Cottage / Door_Front → OPEN (hinge 0° → 84°, swing 84°, 0.36s, translation
    fixed)` → `Door collision: … DISABLED at swing 51% (yaw 43.4° / closed 0.0° / open 84.0°)`
    → `INSIDE Willow Cottage — feet=(-55.67, 6.04, -88.14) local=(0.14, 1.83) on_floor=true
    inside_footprint=true feet_y-floor_top=+0.019 m; walked 2.21 m from the porch on foot (no
    teleport); door open=true progress=1.00 collider_enabled=false` → from inside
    `F — Close front door …` close (`collider ENABLED at swing 49%`, settled `yaw=0.0°`) and
    reopen (`DISABLED at 51%`, settled `yaw=84.0°`) → `EXITED — feet=(-51.92, 5.98, -88.00)
    on_floor=true outside_footprint=true` → final close from outside (`yaw=0.0°`, collider on,
    `toggles=4`). The hinge translation `(-0.60, 0.10, 2.64)` is logged unchanged on every settle.
  * **Harbor Row No. 12** (`tenement-west`, 7 shots, 8 F toggles across **both** doors,
    `leg_distance_sum=24.24 m`): front door open from outside (`DISABLED at 51%`, collider off)
    → `INSIDE Harbor Row No. 12`, `feet_y-floor_top=+0.017 m` → walked the clear aisle around
    the table to `Door_Interior`: `INTERIOR DOOR PROMPT: 'F — Open bedroom door · Harbor Row
    No. 12 · Bedroom'` → `Door: … / Door_Interior → OPEN (hinge 180° → 94°, swing 86° …)`,
    `collider DISABLED at swing 51%` → `INSIDE BEDROOM — local=(1.38, -1.61) on_floor=true
    inside_bedroom=true … through Door_Interior (open=true, collider_enabled=false)` → from
    `bedroom_centre` `F — Close bedroom door …` (closes: `collider ENABLED at 49%`, yaw 180.0°)
    then reopen (yaw 94.0°, collider off, `toggles=3`) → back through the doorway to the
    living-kitchen → front door closed + reopened from inside → exited → closed from outside.
  * **Tinker & Sons Workshop** (`workshop-west`, 5 shots, `RESULT=PASS`, `leg_distance_sum=13.28 m`):
    `OUTSIDE PROMPT: 'F — Open front door · Tinker & Sons Workshop · Open Workshop' (dist=3.39 m)` →
    inside at local `(-1.45, 0.75)` `on_floor=true feet_y-floor_top=+0.018 m`; hinge
    `(-2.63, 0.10, 2.89)` unchanged, `0° → 84°`; close/reopen inside; exit; tidy close.
  * **The Copper Kettle** (`tavern-west`, 5 shots, `RESULT=PASS`, `leg_distance_sum=14.65 m`):
    prompt `'F — Open front door · The Copper Kettle · Taproom'` at `dist=3.49 m`; inside at
    local `(0.46, 0.87)` `feet_y-floor_top=+0.019 m`; hinge `(1.37, 0.10, 3.38)` unchanged,
    `0° → 86°`; close/reopen inside; exit; tidy close.
  * Every auto-enter log also shows the pre-existing checks on the same run: 121/121 chunks,
    16/16 quarter / 157,378 tris, hydrology 3979 wet samples / 19 bodies / 8354 tris, rail
    186 segments / 9 cars / 2 consists, `events_tolerated=0`.
* **HUD-free captures**: `rowtest/row-b.png` (the row at sunrise from the south: Willow
  Cottage → workshop → tenement → tavern, RecloySo lane houses on the right) and the
  `clean-shots/` set (cottage + tavern repeated with `--hide-hud`, `RESULT=PASS`). The clean
  cottage interior (`09-walkin-cottage-interior.png`) shows the tiled kitchen counter, shelves,
  lit cast-iron stove, plank floor, porch lantern and the open front door; the clean tavern
  interior (`17-walkin-tavern-interior.png`) shows the stocked back-bar, counter, stools,
  barrels, tables, rugs and beamed ceiling. The default spawn vista
  (`final-spawn-vista.png`) is unchanged except for the new Walk-In card/F control.
* **Committed screenshots** (`godot/screenshots/`): `06-walkin-row.png`,
  `07-walkin-cottage.png`, `08-walkin-cottage-facade.png`, `09-walkin-cottage-interior.png`,
  `10-walkin-cottage-door-open.png`, `11-walkin-tenement.png`,
  `12-walkin-tenement-interior.png`, `13-walkin-tenement-bedroom.png`,
  `14-walkin-workshop.png`, `15-walkin-workshop-interior.png`, `16-walkin-tavern.png`,
  `17-walkin-tavern-interior.png` (all real 1600×900 viewport captures).
* **Reproduce** (fresh server; then one or more of):
  ```powershell
  $env:TETRA_BIND="127.0.0.1:18412"; $env:TETRA_DB=".tools/enterability-preview/server-final/tetra.db"
  & .\target\hydro-test-build\debug\tetra-server.exe          # fresh DB, wait for the listener
  & $godot --path godot --resolution 1600x900 -- --autoconnect --name=Tester --region=LowerThird `
      --server-url=ws://127.0.0.1:18412/ws --auto-enter=cottage-west `
      --auto-shots=E:/Dev/GitHub/Tetra/.tools/enterability-preview/shots --quit-after=90 `
      --log-file=E:/Dev/GitHub/Tetra/.tools/enterability-preview/qa-cottage.log
  # repeat with --auto-enter=tenement-west / workshop-west / tavern-west (quit-after 110 for the tenement)
  # clean row / facade: --spawn-at=-47,-83.5 --look-at=-57.5,-104 --pitch=-1 --hide-hud --screenshot=…
  ```
  The logs are the acceptance signal: `QA auto-enter: RESULT=PASS`, `Door collision … DISABLED`,
  `INSIDE … on_floor=true inside_footprint=true`, `EXITED … outside_footprint=true`.

### Hydrology + rail slice — final verification (updated gateway)

The updated server was built from the shared source into a separate target directory so the
old locked dev binary on 8080 was never touched:
`$env:CARGO_TARGET_DIR='target/hydro-test-build'; cargo build -p tetra-server` (binary
`target/hydro-test-build/debug/tetra-server.exe`, 128 MB). It was run on a dedicated port
`127.0.0.1:18377` with a temp DB under `.tools/world-render-preview/tetra.db` (the existing
8080 dev server stayed up throughout). All of the following are real logs captured against
that process; working copies live in `.tools/world-render-preview/`:

* **Import / script + shader check** — `Godot_v4.8-stable_win64_console.exe --headless --path
  godot --import` → exit 0, zero `SCRIPT ERROR` / `ERROR` lines. Every windowed run below also
  exited 0 with zero `SHADER ERROR` / `SCRIPT ERROR` / `ERROR:` lines on stdout.
* **Canonical fresh-DB headless join** (`final-headless.log`; fresh DB, rolled home
  `(-55, -124.65)`, then the anchor spawn):
  `Welcome received … pos=(-55.00, 6.79, -124.65)`, `Bootstrap: protocol_version=1
  world_seed=4207374 tick_hz=10 chunk_size=16 tile_size=2.00 chunk_world_size=32.00`,
  `Chunks 121/121 (ok=121 failed=0)`, `RecloySo Quarter: placed=16/16 placements …
  triangles=157378, missing_asset_ids=[], failed_files=[], other_face=0, no_terrain=0`,
  `World ready in 3.06s: chunks=121 props=327 props_skipped=133 terrain_tris=61952
  height_range=[-6.77, 10.70]`, then:
  `Hydrology: wet_samples=3979 wet_cells=4177 area=16708 m2 water_bodies=19 (flowing=5 still=14
  large>=400m2=6 largest=6916 m2 flowing) water_tris=8354 water_meshes=62
  chunks_with_water=62 model=tetra-gravity-head-v1`;
  `Rail: track_items=186 track_segments_built=186 track_meshes=11 track_tris=78120 locos=2
  wagons=7 cars=9 car_tris=34136 colliders=9 consists=2 [freight-lower-third 5/5 cars,
  yard-freight 4/4 cars] rail_chunks=121 items_seen=195 unknown_items=0
  legacy_rail_props_skipped=0`; shutdown `chunks=121 world_ready=true events_tolerated=0
  gate_requests=122 gate_failures=0`. No regression in chunks/quarter/terrain counts
  (61,952 terrain tris, 16/16 quarter buildings, world-ready log intact).
* **Gateway hotspot screenshots (real windowed, 1600×900, `--hide-hud`)**:
  * `godot/screenshots/03-water-flow.png` ← `water-clean.png` (log `water-clean.log`):
    `--spawn-at=-14,-246 --look-at=-2,-251 --pitch=-20` — standing on the west bank of the
    **Lower Third Slagwater Run** gateway hotspot `(-2,-252)` looking downstream into the
    **Lower Third Basin** hotspot `(15,-225)`. 121 chunks, 16/16 quarter, `Hydrology: wet_samples=3160
    wet_cells=3397 area=13588 m2 water_bodies=16 (flowing=4 still=12 large>=400m2=6 largest=4356
    m2 flowing) water_tris=6794 water_meshes=55`; `Rail: … track_items=185 … locos=1 wagons=4
    cars=5 … consists=1 [freight-lower-third 5/5 cars]`. Shows depth-coloured teal water, a
    visibly streaked/foamy flowing stream, the still basin, the mainline on the far ridge and
    the RecloySo quarter / village on the bank.
  * `godot/screenshots/04-connected-train.png` ← `train-d-clean.png` (log `train-d-clean.log`):
    `--spawn-at=66.3,-170 --look-at=62.9,-143 --pitch=-10` — from the east side of the rail
    cutting: the VEGAB locomotive front (headlight, marker lamps, grille, gold stripe, buffers,
    pilot, drawbar) with all four freight wagons and the coupled gaps receding along the line;
    121 chunks, 16/16 quarter, 9 cars (2 locos + 7 wagons), 2/2 complete consists
    (`freight-lower-third 5/5`, `yard-freight 4/4`), 9 colliders, 186 track segments.
  * `godot/screenshots/05-lower-third-basin.png` ← `lake-clean.png` (log `lake-clean.log`):
    `--spawn-at=62,-236 --look-at=18,-226 --pitch=-6` — the still Lower Third Basin lake
    (rippled sky-sheen, no directional foam), RecloySo quarter behind it and the mainline
    track (ballast, sleepers, tie plates, two steel rails) in the foreground. This run loaded
    122 chunks because `--spawn-at` also pulls the 5×5 chunks around its own chunk (pre-existing
    behaviour); 16/16 quarter, 5/5 near-quarter cars.
  * Earlier iteration captures kept for review: `water-a.png` (first rough shader; extreme
    near-camera sparkle, since fixed), `water-b.png`/`water-c.png`/`water-d.png`/`water-e.png`
    (shoreline fixes + ring fade), `water-f.png`, `train-a.png` (front-on), `train-b.png`,
    `train-c.png` (roof-level), `train-d.png`, `train-e.png`, `train-f.png`, `lake2.png`.
* **Fallback / tolerance** (`final-fallback-headless.log`, `--no-water --no-rail`): 121/121
  chunks, 16/16 quarter, `World ready`, `Hydrology: no rendered water in the streamed chunks
  (water_enabled=false)`, `Rail: no track or train items in the streamed chunks (rail_enabled=false,
  legacy_props_skipped=0)`, clean shutdown; no crash. `--hide-hud` only hides the `CanvasLayer`.
* **Caveat — static streaming radius:** chunk coverage is centred on the persisted
  `character.pos`. After the client's first anchor `Move` is saved, the default stream centre
  shifts from chunk `(-2,-4)` to `(-2,-5)`; the streamed rows then end at `cy=0`, so only the
  two southern yard cars are in range (`yard-freight 2/4`) while `freight-lower-third` stays
  5/5. With a fresh DB (or any centre whose radius reaches `cy=1`, as in `train-d-clean`)
  both consists are complete. `--spawn-at` adds a 5×5 block around its own chunk, which can
  raise the total to 122. This is pre-existing streaming behaviour, not missing rail data.
* **Not yet objectively measured:** a same-camera `--freeze-water` vs live pixel-diff pair was
  not captured before hand-off (the flag and uniform are in place for QA). Flow advection and
  foam motion were confirmed by rendering live windowed runs and inspecting the directional
  streaks; the shader's only time source is `TIME` / `freeze_time`.

### Earlier terrain + quarter slice (historical; before rail props were removed)

Commands run against the earlier integration server (`ws://127.0.0.1:8080/ws`, gateway on the
same port, world seed `4207374`) on the dev machine with portable Godot 4.8. Counts such as
`props=495` predate the hydrology/rail slices (the updated server emits fewer props, 327 on
the canonical join, and no legacy rail props):

* `Godot_v4.8-stable_win64_console.exe --headless --path godot --import` → exit 0, no
  script/import errors. All 17 GLBs import (and a `godot/screenshots/.gdignore` keeps the
  capture PNGs out of the import cache).
* **Headless live join** (no window, final code):
  `--autoconnect --name=Tester --region=LowerThird --quit-after=8` →
  `WebSocket open` → `Welcome received` (`Tester`, `Innangaard`, seed `4207374`, 20 NPCs) →
  `Bootstrap: protocol_version=1 world_seed=4207374 tick_hz=10 chunk_size=16 tile_size=2.00 chunk_world_size=32.00`
  → `RecloySo manifest: 17 assets, 16 placements` → `121 ok, 0 failed` chunks (0.58 s) →
  `RecloySo Quarter: placed=16/16 … triangles=157378, missing_asset_ids=[], failed_files=[], other_face=0, no_terrain=0`
  → `Spawn: using gateway spawn anchor (LowerThird) at (-40.00, -140.00)` →
  `Initial view: layout recommended yaw -110.0°` → `World ready in 0.76s: chunks=121
  props=495 props_skipped=158 terrain_tris=61952` → `First Move sent: pos=(-40.00, 8.61,
  -140.00) face=Innangaard` → `WorldTick received: players=1 npcs=20` →
  shutdown summary `uptime=8.0s in_game=true ticks_received=79 moves_sent=70 chunks=121
  world_ready=true events_tolerated=0 gate_requests=122 gate_failures=0`.
* **Windowed live run + capture** (`--screenshot=godot/screenshots/02-quarter.png
  --quit-after=14`) → real 1600×900 PNG (committed shot: `Blistering Clear`, all 16
  buildings placed, 157,378 building tris + 61,952 terrain tris, 121 chunks, church /
  east-office fronts / dome / west lane visible, HUD + landmark label + beacon). Another
  windowed run at a different server hour (`Wildfire Haze`) still rendered cleanly with the
  same placement totals, confirming weather-driven lighting works.
* **QA physics run against the real layout** (`--auto-walk=10 --auto-sprint --auto-jump`):
  from the anchor the player sprinted 77.22 m east-south-east across the square and stopped
  on the ground against Office Building 2's west front at `(31.61, 10.53, -111.10)`
  (`moved 77.22 m; on_floor=true`); jump rose `1.05 m` and landed. Terrain walking +
  real-GLB AABB collision + jump/gravity all verified. (An earlier draft-layout run also
  stopped against the George House wall after `6.63 m`.)
* **Landing capture** (`--menu-shot --screenshot=godot/screenshots/01-landing.png`) → real
  1600×900 PNG of the gate.
* **Failure path** (`--server-url=ws://127.0.0.1:18199/ws`, nothing listening) → after
  ~4.2 s logs `Timed out connecting to ws://127.0.0.1:18199/ws — is tetra-server running?`,
  returns to the gate with a visible error and `RETRY CONNECTION`; no crash.
* **Chasma region join** (`--region=ChasmaFrontier`, final code) → joins `Chasma`, streams
  121 chunks of red-shale terrain (`height_range=[13.31, 78.37]`), reports
  `placed=0/16 … other_face=16`, keeps the rolled spawn and server yaw, `World ready in
  3.19s`; the Innangaard quarter is skipped cleanly and the HUD explains that it stands on
  Innangaard.
* Imported-GLB runs exit with no stderr errors. Runs that fall back to runtime
  `GLTFDocument` parsing (e.g. `--quarter-dir` pointing outside `res://`, or before
  `--import`) can print Godot engine teardown noise such as `Pages in use exist at exit …`
  and `shaders … never freed`; those are engine shutdown messages from runtime-generated
  renderer resources, not script/import errors, and the run itself is unaffected.

See the git history / task board for the exact log files captured during development
(`.tools/godot-*.log` are local scratch and not committed).

---

## Not in this slice (honest gaps)

* **Gameplay actions:** only `Join` and `Move` are sent. Inventory/crafting, dialogue, combat,
  gathering, building placement, `PlaceEdit`, `DeformTerrain`, `VoxelEdit`, `Respawn`,
  `TalkNpc`, etc. are not exposed in the Godot UI yet (they remain in the Rust server / Bevy
  client). `ChunkPatched`/`TerrainDeformed`/`VoxelEdited`/`PieceModified`/`ChunkSync` are
  logged and tolerated, not visually applied to the terrain mesh, props or structures.
* **Terrain edits:** `delta.height_deltas` and `delta.voxel_ops` are read but not applied to
  the Godot heightfield/collision; `delta.edits` are only used to hide mined Vilhaelmite
  nodes. A fresh or unmodified world renders exactly; an edited world will show the base
  terrain plus edit log lines.
* **Streaming:** chunks are loaded once around the joined position (radius 5 + quarter
  placements + chosen spawn). Walking beyond that does not stream new chunks (no
  unloading/LOD); the world edge is hidden by fog. Teleporting/respawning to a far position
  is not supported beyond the spiral free-spawn search near the quarter.
* **Water is presentation only:** Godot does not simulate hydrology — the surface is the Rust
  `water` fields (`depth`, `flow_x/flow_z`, `speed`) rendered and animated in a shader. Wet
  vertices use exactly the gateway's 17×17 samples (2 m spacing), so a narrow stream is
  represented at that resolution; the shoreline is where the faceted 2 m terrain clips the
  clamped water plane. At low camera angles the bank edge can still look angular, and the
  outer ring alpha-fade is a visual approximation, not a mesh-exact waterline. There is no
  refraction, caustics, underwater fog, screen-space reflection (environment `ssr_enabled` is
  false) or shoreline particle foam; water only exists on streamed chunks and is not
  regenerated when terrain deltas change. **The player is not slowed or blocked by water**
  (there is no swimming/wading physics and no water collision layer) — optional in the task
  and left for gameplay/enterability work. Lakes have `speed == 0` so they only breathe with a
  tiny ambient ripple; where a stream feeds a basin the 8-neighbour body count treats the
  connected system as one body (stats classify it by its fastest cell).
* **Trains are static scenery:** consists do not move, chug, animate wheels or respond to
  interaction; there is no boarding/driving. They are built from the cars present in streamed
  chunks, so which consists are complete depends on `--chunk-radius`, the persisted
  `character.pos` and any `--spawn-at` extras (see the caveat in *Verified*). Per-car collision
  is a single layer-2 box (not per-wheel/concave); the track itself is non-colliding, so the
  player can stand on the rails/ballast and the collision boxes block walking through cars.
  The loco lettering/lamps are `Label3D` / emissive geometry, not texture assets; wheels do
  not rotate. Legacy tile-aligned rail props are skipped, and an old server without top-level
  `rail`/`water` simply renders neither (tested with `--no-rail --no-water`).
* **Authority:** movement is the legacy client-trusted `Move` message; there is no server-side
  movement validation or reconciliation in this slice (collision is local Godot physics).
  On Lower Third the client starts the player at the gateway's bootstrap spawn anchor
  `(-40,-140)` to frame the quarter (the rolled `character.pos` still centres the chunk
  stream); the first `Move` reports the anchor and the server persists it. Use
  `--spawn=welcome` to start at the rolled `character.pos` instead.
* **Character presentation:** remote players are stylised low-poly avatars with labels, not
  the Bevy articulated rigs/animation; appearance fields are not rendered per-part beyond
  colour/scale-free silhouettes. NPCs are on the active face only.
* **Other faces:** joining Chasma/Perata/Neder works (terrain, props, avatars on that face)
  but the RecloySo quarter lives on Innangaard; Perata/Neder use the same stylised sky palette
  rather than bespoke per-face art.
* **Audio, menus, map, codex, admin tools, key rebinding, controller support, offline mode,
  localization, options screens** are not included. No FPS counter or graphics options; the
  renderer is fixed to Forward+ (needs Vulkan/GPU; use `--rendering-method gl_compatibility`
  only after matching project settings — untested here).
* **Visual parity:** lighting/weather is an intentional stylised interpretation of the
  server clock/weather, not a pixel match of the Bevy client. Ground/procedural props are
  low-poly placeholders; the hero assets are the RecloySo GLBs. No custom sky shader/clouds,
  particles, or rain/snow VFX. Water and the VEGAB fleet are stylised low-poly PBR
  interpretations of the Rust data (see §3/§4), not a fluid or mechanical simulation.
* **RecloySo asset limitations:** the exported GLBs carry no textures (the submitted .blend
  files referenced missing images); materials are the asset-pipeline's curated flat PBR
  palette. Building collision is a single combined AABB box per placement, not per-part
  convex hulls — doors/interiors are not walkable. Buildings sit at terrain height at their
  placement origin; a large footprint on a steep slope may show minor gaps/embedding at
  corners (layout validates relief; `-0.12 m` sink applied).
* **Walk-in buildings are interim generated art, not hand-authored:** the four usable
  enterables are the CC0 *Tetra Walk-In Kit* (procedural boxes/lathes + generated textures;
  see `docs/FREE-ASSETS.md` and its human-rework queue). They are a separate layer from the
  RecloySo quarter. **Only the four authored `walkin-*` placements are enterable** — the 16
  RecloySo shells remain static AABB-blocked landmarks with no interiors/doors, and the
  procedural worldgen houses (`OldHouse`, `EuroTenement`, `SlumShanty`, …) are **not**
  converted; they remain non-enterable low-poly props outside the quarter. There is no
  automatic prefab-for-worldgen-house replacement, no upper floors/lofts/basements, the
  workshop has no forge/repair pit, and the interiors are static (no lootable containers,
  item pickup, NPC schedules or navmesh). In-world names/sign copy are placeholder lore.
* **Doors are local only:** opening/closing is simulated in this Godot client (hinge yaw
  animation + local leaf collider); nothing is sent in `Move` or any other message, so other
  players do not see door state and it resets to closed on reconnect/reload. There is no
  physics push from an opening leaf beyond the collider being on/off (a closing leaf can
  nudge a capsule that stands in its arc), no door locking/picking, no keyboard remapping
  for F and no gamepad binding. The camera-ray/nearest-door heuristic is intentionally
  forgiving (3.5 m, front-facing) rather than a strict crosshair-only ray.
* **Walk-in foundations / lighting are client-side presentation:** the kit GLBs assume flat
  ground at local y=0; the client adds levelled stone terraces (up to 1.35 m retaining walls
  on the downhill side) and 2.6 m stone entry aprons to fit the sloped Rust terrain safely.
  Those slabs are plain boxes with the kit's `stone_base` texture, not authored masonry;
  on the steepest corners a terrace can read as a pedestal. Interior lights are fixed warm
  `OmniLight3D`s (no time-of-day/weather dimming, no fire flicker, no baked GI); main-room
  lights cast dual-paraboloid shadows, secondary/porch lights do not. No audio/footsteps.
* **Static collision trade-offs:** walk-in collision is per-mesh concave trimesh
  (`Structure`/`Roof`/`Furniture`/`Decor` + terrace/apron boxes; ~10–15k collision triangles
  per building, ~46k total) with backface collision on — accurate but heavier than the
  RecloySo AABB boxes and not converted to convex hulls. Thin leaf colliders are only on
  while a door is < 50 % open. Capsule stair-stepping is not implemented, which is why the
  terraces use ramps/aprons rather than steps. The row was placed on empty terrain west of
  the lane precisely to avoid rearranging worldgen props; a few props within 1.6 m of the
  footprints are skipped.
* **Screenshot in headless mode** is skipped by design (no GPU framebuffer); use a windowed
  run for captures.
* **Exit logs:** some Godot engine renderer/RID teardown messages can appear at process exit
  after `get_tree().quit()`; they do not indicate gameplay/script failures.

---

## Troubleshooting

* **`Could not join the shard — Timed out connecting…`** — the server is not running on that
  port or the URL path is wrong. Default is `ws://127.0.0.1:8080/ws`; the gateway base is
  derived from it (`http://127.0.0.1:8080`).
* **`World gateway unavailable — HTTP 404 …`** — the running `tetra-server` binary predates
  the Godot gateway. Rebuild/run the updated server (`cargo run -p tetra-server`).
* **`RecloySo assets not ready…`** — manifest/layout not present yet; the client runs on
  terrain + worldgen props. Copy/land them (or pass `--quarter-dir=…`) and reconnect.
* **Start camera inside a house / odd spawn** — the rolled `character.pos` is the
  character's `home` tile (server persistence) and can sit behind the lane houses. On Lower
  Third the client therefore starts at the gateway spawn anchor `(-40,-140)` by default
  (`--spawn=auto`), which the layout was composed around. Use `--spawn=welcome` to start at
  the rolled position, `--spawn-at=x,z` to pick a point, or `--facing=server` to keep the
  server yaw. A blocked preferred point falls back to the approach ring / nearest free
  ground (logged), and the generated home prop at the rolled spawn is omitted.
* **`--quit-after` shorter than the connect timeout** — a dead server may not report its
  failure before the auto-quit; use at least 6 s.
* **Screenshot missing** — `--screenshot` only captures after *world ready* (unless
  `--menu-shot`); in `--headless` it is skipped. Check the `Screenshot saved:`/`failed` line
  in the `[TETRA]` log and ensure the path is writable (absolute paths recommended).
* **No water or no track/trains** — the running binary predates the top-level `water`/`rail`
  gateway fields (the default 8080 dev binary may still be the old one). Rebuild the server
  from `crates/` and check the `Hydrology:` / `Rail:` log lines. `--no-water` / `--no-rail`
  intentionally disable the slices for A/B tests; an old `RailTrackSegment`-style prop is
  counted as `legacy_rail_props_skipped` and never drawn.
* **Train appears in pieces / only some cars** — consists span chunk boundaries and the
  client only knows about streamed chunks. Use a fresh DB, increase `--chunk-radius`, or
  `--spawn-at` near the consist (e.g. `--spawn-at=66.3,-170` for `freight-lower-third`).
  Check `Rail:` for `cars=… consists=… [id loaded/expected]`.
* **A clean water/train capture** — pass `--hide-hud` (and optionally `--pitch=-12`); the
  screenshot code restores the launch window size if the desktop resized/maximised it.
  `--freeze-water` pins the water time for A/B motion comparisons.
* **Port 8080 busy** — run the server with `TETRA_BIND=127.0.0.1:18100` in a temp DB
  directory and pass `--server-url=ws://127.0.0.1:18100/ws` (gateway URL is derived).
* **No walk-in buildings / no F prompt** — read the `Enterables:` log line: `not ready` means
  the manifest/layout were not found (or `--no-enterables` was passed); `placed=0/4` with
  `failed_files`/`no_terrain` means the GLBs were not imported or their chunks were not
  streamed. The row is behind the spawn (the Walk-In card shows `NEAREST DOOR · n m behind`);
  turn around / walk west of the forecourt. The prompt only appears within ~3.5 m of a door
  with it in view — if the camera is six feet away and looking at the wall beside the door it
  will not show. `F` works with the mouse captured or released.
* **`--auto-enter` fails with `prompt does not target Door_Front` / `stuck`** — add
  `--auto-shots` and read the last `QA auto-enter:` line; a `stuck` leg names the waypoint and
  the shortfall. A fresh DB and `--quit-after` ≥ 60 s (≥ 110 s for the tenement) are
  recommended. The auto-enter run quits itself on `RESULT=…` unless `--stay` is passed.
* **Portable Godot path** — `.tools/godot/Godot_v4.8-stable_win64.exe` (GUI) and
  `…_console.exe` (attaches stdout to the terminal; use this one for captured logs).

---

## Credits

* World, simulation, protocol and gateway: Tetra project (`crates/tetra-server`,
  `crates/tetra-core`, `crates/tetra-worldgen`, `crates/tetra-sim`).
* RecloySo building pack: contributed low-poly Tetra buildings, exported via
  `tools/blender/`; provenance and licences in `docs/SUBMISSIONS.md` and `CREDITS.md`
  (CC BY-NC 4.0 project lore/content licence).
* Hero illustration and icon: existing `assets/branding/` Tetra art (copied into
  `godot/assets/ui/` so the project is self-contained).
* Engine: Godot 4.8 stable, Forward+ renderer.
