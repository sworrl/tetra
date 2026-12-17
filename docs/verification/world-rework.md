# Independent verification — World Rework (water flow, rail/trains, walk-in buildings)

| | |
|---|---|
| **Date** | 2026-12-17 (America/New_York; QA window ≈ 13:15–13:30 local / 18:15–18:30 UTC) |
| **Verifier** | `qa-verifier` — independent of the hydrology, rail, walk-in-kit, client and docs owners; edited only the verifier, this report and `docs/images/world-rework-*.png` |
| **Verdict** | **PASS** on the current source — no blocking product defects found. `tools/verify_world_rework.py`: **65 / 65 checks passed, 0 failed, 0 warnings**, exit 0. One disclosed **QA-automation flake** (workshop `--auto-enter`, 1 fail / 1 pass; door/interior itself works) and minor doc inconsistencies were reported and corrected/disclosed. |
| **Server under test** | My own build in isolated `target/qa-world-rework`, final rebuild **2026-12-17 13:22:35** from current source, PID 37500, `127.0.0.1:18433`, fresh DB `.tools/qa-world-rework/tetra2.db`, seed `4207374` |
| **Source state verified** | `hydrology.rs` `5a0336fc7fe2d0c7…` (sequential-atlas memory patch), `rail.rs` `f93e97afe2a4491b…`, `godot.rs` `7daae0050253bed5…`, `godot/scripts/main.gd` `d801d282e968f067…` (reverted/original, 94,325 B), `world_gateway.gd` `8f7e661cd893f408…` (45 s request timeout) |
| **Untouched** | Other agents' servers on `:8080`, `:18377`, `:18411`, `:18412` and their DBs — only my own PID was stopped at the end |
| **Tooling** | Python 3.11.0, Pillow 13.0.0, Godot `v4.8.stable.official.6b1d9928d` portable console exe, Rust/Cargo debug build |

**Deliverables owned by this QA pass**

- [`tools/verify_world_rework.py`](../../tools/verify_world_rework.py) — reproducible HTTP + water/flow + rail + artifact/licence/screenshot verifier; exits non-zero on failure.
- [`docs/verification/world-rework.md`](world-rework.md) — this report.
- 5 fresh, inspected proof captures in [`docs/images/world-rework-*.png`](../images/) (below).
- Raw QA logs and verifier JSON live in the git-ignored `.tools/qa-world-rework/` (paths quoted below for traceability).

## 1. Proof screenshots (real windowed 1600×900 captures, inspected)

All five were captured by the client itself (`--screenshot` / `--auto-shots`) against **my** server on
`:18433`, then visually reviewed. Water and train use `--hide-hud`; walk-in shots include the HUD so the
door prompt/cards/shard log are visible.

![Lower Third stream flowing into the basin](../images/world-rework-water.png)

**Water — `world-rework-water.png`** (`QaW-f8a1`, `--spawn-at=-14,-246 --look-at=-2,-251 --pitch=-20
--hide-hud`; 126 chunks = 121 + 5 approach chunks). The blue-green basin fills the right/centre with
specular highlights, a rippled/flow-streaked lower stream enters from the left foreground, and the
terrain shoreline cuts the surface (no flat blue-ground tint). Village houses, streetlamp, road and the
railway are visible beyond; the far water/rail line crosses the upper background. Log:
`Hydrology: wet_samples=3996 … water_bodies=19 (flowing=5 still=14) water_tris=8418 … chunks_with_water=63`.
*A still image cannot prove shader motion. I confirmed in `godot/scripts/hydrology.gd` that
`UV2 = (flow_x, flow_z)` and the fragment `wave_height(p, flow, spd, t)` advects its ripple field as
`p - flow * t * flow_scale` (with zero-speed lakes skipping directional drift), and `--freeze-water`
pins `freeze_time = 0`; I did not run a frozen-vs-animated A/B capture.*

![Coupled VEGAB freight on the continuous mainline](../images/world-rework-train.png)

**Train — `world-rework-train.png`** (`QaT-e67b`, `--spawn-at=66.3,-170 --look-at=62.9,-143 --pitch=-10
--hide-hud`). Locomotive (olive/gold VEGAB livery, lit headlamp) plus coupled wagons recede along a
single ballasted track with visible couplers/drawbars; every car sits on the same rails, no parallel
row or off-line car. A foreground streetlamp pole crosses the left side of the frame (low-poly
street furniture, not a rail defect) and the RecloySo label sits in the upper right. Log:
`Rail: track_items=186 track_segments_built=186 track_meshes=11 track_tris=78120 locos=2 wagons=7 cars=9
car_tris=34136 colliders=9 consists=2 [freight-lower-third 5/5 cars, yard-freight 4/4 cars]`.

![Willow Cottage front door with the F prompt](../images/world-rework-walkin-exterior.png)

**Walk-in exterior/prompt — `world-rework-walkin-exterior.png`** (`QaC-9a41`, cottage-west, original
`main.gd`). Willow Cottage porch/sign/door, the `F — Open front door · Willow Cottage · Living &
Kitchen` prompt, the **WALK-IN BUILDINGS** card (`4 BLDG · 5 DOORS · 48K TRIS`, rooms and per-house door
counts, “NEAREST DOOR · 3 m ahead · F to open”) and the shard log (121 chunks, 186 track segments /
9 cars / 2 consists, 3,979 wet samples / 19 bodies, 4 furnished interiors / 5 hinged doors) are visible.

![Inside Willow Cottage: kitchen counter, lit stove, open front door](../images/world-rework-walkin-interior.png)

**Furnished interior — `world-rework-walkin-interior.png`** (same run, `cottage-west-04-interior`).
Open wooden front door onto the porch, tiled kitchen counter with sink/tap, stocked shelves, lit
cast-iron stove, plank floor, rug and a lantern are rendered; the prompt reads `F — Close front door ·
Willow Cottage · Living & Kitchen`, and the shard log shows `Door collision … DISABLED at swing 50%`,
`Door settled … state=open … yaw=84.0° collider=off`. No sky/void is visible inside the room.

![Harbor Row No. 12 bedroom reached through Door_Interior](../images/world-rework-walkin-bedroom.png)

**Bedroom via interior door — `world-rework-walkin-bedroom.png`** (`QaN-e971`, tenement-west,
`tenement-west-06-bedroom`). Bed with plaid blanket/pillows, wardrobe/chest, patterned rug, curtained
window and wallpaper are visible; the shard log records `Door_Interior — state=open … yaw=94.0° …
collider=off` and the door-collision disable at 51% swing; the Walk-In card shows Harbor Row No. 12
with 2 doors / Living-Kitchen + Bedroom. The auto-enter log confirms the player walked to this point
through the opened interior doorway.

## 2. Own fresh server build (isolated target, current source)

The shared `target/debug/tetra-server.exe` was old/locked by the root dev server, and the pre-existing
`target/hydro-test-build` was only used to seed a cache. I built my own copy under
`target/qa-world-rework`:

```powershell
$qa = ".tools/qa-world-rework"
New-Item -ItemType Directory -Force $qa | Out-Null
if (!(Test-Path "target/qa-world-rework")) { Copy-Item -Recurse target/hydro-test-build target/qa-world-rework }
cargo clean -p tetra-server -p tetra-worldgen --target-dir target/qa-world-rework
cargo build -p tetra-server --target-dir target/qa-world-rework
```

- First build: exit 0, `Compiling tetra-core → tetra-worldgen → tetra-sim → tetra-server` finished in
  **16.30 s**; binary 128,228,642 B at **13:15:35**.
- After the root memory fix (`world_hydrology_summary` now builds the four face atlases sequentially;
  `hydrology.rs` mtime 13:19:06) and Godot `REQUEST_TIMEOUT_SEC = 45` (13:21:03), I rebuilt from current
  source: exit 0, finished in **7.04 s**, binary **127,931,448 B at 13:22:35**. All HTTP/water/rail
  verifier evidence below is from this rebuilt binary.

Start command (my own port/DB; other servers left alone):

```powershell
$env:TETRA_BIND = "127.0.0.1:18433"
$env:TETRA_DB   = "$qa/tetra2.db"
$p = Start-Process -FilePath (Resolve-Path "target/qa-world-rework/debug/tetra-server.exe") `
    -WorkingDirectory (Get-Location) -RedirectStandardOutput "$qa/server2.stdout.log" `
    -RedirectStandardError "$qa/server2.stderr.log" -PassThru -WindowStyle Hidden
```

Observed: PID 37500, `tetra-server starting public listener on 127.0.0.1:18433 (seed=4207374,
db=.tools/qa-world-rework/tetra2.db)`; stderr empty; the only other server log line is the expected
“private admin listener disabled” warning. `/health` → `status=ok seed=4207374 season=Bloom day=1
online_players=0 global_vilhaelmite_pct=18.5`.

**Memory/timeout patch:** the first verification run immediately after the rebuild took **9.7 s total**
including the cold four-face hydrology-summary build and the 154-chunk fetch; the warm rerun took
**2.5 s**. This host is not the 2-core production container (where root measured ~19 s and OOM before
the sequential patch), so I did not reproduce the production memory limit; the rebuilt binary built
the summary sequentially without error, produced identical deterministic counts/hotspots and served
all chunks. Godot `world_gateway.gd` now uses `REQUEST_TIMEOUT_SEC = 45.0`; my local cold bootstrap
needed only ~5–10 s. After QA I stopped only PID 37500; other servers/DBs were untouched.

## 3. Automated verifier — 65 checks passed, 0 failed, 0 warnings

```powershell
python tools/verify_world_rework.py --url http://127.0.0.1:18433 --require-screenshots `
    --json-report .tools/qa-world-rework/verify-final.json
```

Final run (current reverted `main.gd`, current docs/source): **`RESULT: PASS -- 65 checks passed, 0
failed, 0 warning(s), 3.2 s`**, exit 0; `verify-final.log` at 13:28:51. Breakdown: 11 bootstrap/HTTP
checks, 14 water/flow checks, 12 rail checks, 28 artifact/licence/screenshot checks. The script is
read-only against repo/server and can be pointed at any running URL (default window: 121 chunks
around `Innangaard(-2,-4)`; `--center-cx/--center-cy`, `--skip-world`, `--skip-artifacts`,
`--require-screenshots`).

### 3.1 Bootstrap + hydrology summary

- `/api/godot/bootstrap`: HTTP 200 JSON, `Cache-Control: no-store`, `nosniff`, base contract
  (`protocol_version=1`, `tick_hz=10`, chunk 16 / tile 2.0 / world 32.0, faces
  `Innangaard, Chasma, Perata, Neder`), seed `4207374` = `/health.seed`, `LowerThird =
  Innangaard(-40,-140)@7.528734`.
- `hydrology`: `model=tetra-gravity-head-v1`, `resolution=17`. Global `river_cells=59,857`,
  `river_length_m=778,966.2`, `lake_cells=7,310`, `lake_area_m2=731,000` = sums of per-face counts.
  Every face has real river reaches, lakes, a terminal basin and >1,000,000 m² drainage:

  | Face | river cells / length | lake cells / area | max lake depth | terminal (x,z) |
  |---|---|---|---:|---|
  | Innangaard | 16,785 / 218,356.95 m | 726 / 72,600 m² | 21.42 m | (-155, -15) |
  | Chasma | 19,382 / 256,214.48 m | 4,140 / 414,000 m² | 29.71 m | (-145, -55) |
  | Perata | 11,869 / 154,070.98 m | 2,002 / 200,200 m² | 28.36 m | (155, -45) |
  | Neder | 11,821 / 150,323.73 m | 442 / 44,200 m² | 11.51 m | (-45, -25) |

- 11 named hotspots, with a river/stream and a lake on every face: Lower Third Slagwater Run
  `(-2,-252)` stream, Lower Third Basin `(15,-225)` lake, Innangaard Great River `(19.675,70)`,
  Molstadt East Millpond `(185,85)`, Innangaard Terminal Basin `(-155,-15)`, Chasma Red Wash /
  Chasma Saltpan, Perata Wild Run / Perata Tarn, Neder Abyssal Rill / Neder Deep Sink.
- **All 11 hotspots are actually wet via live bilinear chunk fields**: e.g. Slagwater Run depth
  `0.8244 m`, speed `1.0065 m/s`; Lower Third Basin depth `2.6232 m`, speed `0`; Great River depth
  `1.205 m`, speed `0.7038 m/s`; Chasma Red Wash depth `3.82 m`, speed `2.6 m/s`; lakes Chasma Saltpan
  `22.84 m` and Perata Tarn `28.29 m` are still. The nearest river/stream hotspot is 118.3 m from
  (-40,-140) and the nearest lake hotspot 101.2 m; the 121-chunk window has **21 flowing + 1,629
  still wet vertices within 120.5 m** of spawn (nearest wet vertex 10.0 m).

### 3.2 Water field / flow invariants (121-chunk window)

154 unique chunks fetched in 0.44 s: the 121 streamed chunks plus a rail-corridor superset
(all responses HTTP 200 JSON/no-store/nosniff; every chunk has `water` and `rail`).

- **121-chunk counts** (sum of 17×17 vertex arrays; seam vertices are shared, so unique world
  vertices are fewer): **wet (depth > 0.04 m) = 3,979; flowing = 1,328; still/lake = 2,651; 62 chunks
  contain water**. All 289 values in each of `depth`, `flow_x`, `flow_z`, `speed` are finite; all
  non-negative; all `model`/`resolution` match.
- **Flowing vertices:** `|(flow_x,flow_z)| == speed` (max error `3.45e-07`), `0.17 ≤ speed ≤ 2.6`
  (observed `0.1847 … 2.6000 m/s`), D8 unit direction (max error `1.65e-07`), wet depth > 0.04 m.
  1,203 unique flowing world vertices.
- **Lakes:** every still wet vertex has `flow_x = flow_z = speed = 0.0`, depth `≥ 0.069 m` (observed
  min `0.0700 m`, max `2.789 m`) — effectively zero lake flow. Still water is not a stopped river:
  flowing and still sets are disjoint by `speed` and consistent with hotspots.
- **Continuity:** all 220 adjacent chunk seams compared over 17 shared vertices × 4 fields:
  **max |Δ| = 0.0**.
- **Effective-head monotonicity** on `H = terrain_height + depth + (x²+z²)/r_inscribed`
  (`r_inscribed = 6000/√2`), computed from live terrain+water arrays at 2 m vertices and following
  the actual D8 flow arrows:
  - one-step downstream checks: **1,189 arrows, 0 rises > 2 mm, max rise 3.487e-06 m**;
  - arrow-field chains (following each vertex’s own arrow, up to 8 steps): **8,249 step checks,
    1,090 chains ≥ 3 steps, 219 chains terminate in a still lake, 0 rises, max rise 3.487e-06 m**.
  The only “rise” is float-rounding scale; no physical climbing.
- **Gravity-only synthetic probe** (documented flat-plane `V = r²/r_inscribed`): 24 in-face sample
  points across all 4 faces, steepest-descent direction alignment error `1.11e-16`, every path walks
  toward its face centroid with non-increasing `V` and reaches r < 20 m (max 840 five-metre steps).
  `cargo test -p tetra-worldgen` additionally exercises the real `gravity_drain_direction` /
  `sample_water` path (`gravity_only_flat_plane_drains_toward_face_centroid` passes).

### 3.3 Rail continuity and coupled trains

- 371 track items consolidated over the corridor `z = -511.85 … 191.15` (chunks `cx=1`,
  `cy=-16…5`; includes 20+ chunk seams) — all owned exactly once by their centre chunk; no rail in
  other columns/faces (checked 154 chunks; all other chunks have empty `rail`). `rail` summary
  `track_count` / `train_count` / `consist_ids` agree with `items` everywhere.
- **One centreline:** every item x within `1e-4` of `58 + 6·cos(0.004·z)` (max off-centreline
  `3.82e-06 m`); x range `[55.25, 64.00]`, never a second `+7 m` row or tile-stepped layer. Item yaw
  matches analytic tangent within `0.02°`; track yaws `-90.95° … -88.63°`.
- **Track continuity:** consecutive centre spacing `1.8999 … 1.9001 m` (nominal 1.9); chord
  `1.8999 … 1.9006 m`; each 2.2 m segment overlaps its neighbour by **≥ 0.2994 m** (nominal 0.3);
  chord-vs-tangent yaw error ≤ `0.0054°`; unique z centres 371/371; no duplicate/parallel layer.
- **Coupled consists** (9 cars, both full):
  - `freight-lower-third`: 5 cars (loco + 4 wagons), z `-158.0 … -125.2`, x `62.84 … 63.26`,
    centres spacing `8.201 m` (nominal 8.2), body gaps `0.601 / 0.801 / 0.801 / 0.801 m`;
    nearest car **103.08 m** from the Lower Third spawn, all x > 40 m.
  - `yard-freight`: 4 cars (loco + 3 wagons), z `16.0 … 40.6`, x `63.92 … 63.99`, spacing `8.200 m`,
    gaps `0.60 / 0.80 / 0.80 m`.
  - Car indices `0..n-1` ordered along +z, `car_count` consistent, loco is index 0, all wheels
    centres on the same centreline/tangent; chord yaw agrees within 0.1°; cross-consist separation
    ≥ 141.2 m (no overlap). One chunk window centred at `cy=-5` can show **7 of 9** cars because
    yard cars at z 32.4/40.6 fall outside that 121-chunk stream; the 5-car near-quarter freight is
    always present. (The verifier uses the corridor superset so it can assert both complete consists;
    the README/window caveat was reported and root updated the docs.)
- **Legacy rail/train props gone:** scanned 619 prop items across 161 fetched chunks; **0**
  `RailTrackSegment` / `VegabTrainCar`; top prop kinds are SlumShanty 225, CypressTree 123,
  Streetlamp 123, WaterPump 39, Boulder 37.

### 3.4 Enterables, licences, docs and links

- **Manifest:** `schema_version "1.0"`, `asset_count=29` = **4 buildings + 25 props**,
  `triangle_total=56,026` = sum of all asset triangles = **47,827 building + 8,199 prop** tris.
  Unique ids, human-rework arrays on all four buildings, pack CC0 1.0 licence, generated/placeholder
  interim labels and a 110-entry human-rework queue note are present.
- **29 GLBs:** every manifest file exists under
  `godot/assets/models/buildings/enterables/`; on-disk `.glb` set equals manifest exactly (4
  buildings + 25 `models/props/prop-*.glb`, no extras/missing); file bytes = `glb_bytes`, SHA-256 =
  `glb_sha256`, all have valid `glTF` v2 containers with `asset.version = 2.0` and ≥ 1 mesh.
- **Doors / static collision contract:** each building has the required static nodes
  (`Structure`, `Roof`, `Furniture`, `Decor`); each has separate `Door_Front` (+ `Door_Interior` on
  the tenement) and **no door leaf is in the static mesh nodes**; clear openings `1.10–1.30 m × 2.24 m`
  (>= 1.10 × 2.18 spec), `height_m ≥ 2.18`, hinge position + open angles recorded (84°/84°/86°/94° for
  the tenement’s interior door). Total **5 door leaves**.
- **Layout** `layouts/enterables.json`: “Lower Third Walk-In Row”, face `Innangaard`, exactly 4
  placements at the documented coordinates and yaw 90° — `tavern-west` (-57,-132), `tenement-west`
  (-57,-116.5), `workshop-west` (-57,-100.5), `cottage-west` (-57.5,-88) — each with QA waypoint
  metadata. Max distance from spawn 54.9 m (≤160 m streamed radius). **No wet vertex (depth > 0.045 m)
  lies inside any building footprint + 1.5 m porch/apron** (max depth 0.0000 m; the nearby stream at
  (-56,-80) is ~8 m north of the cottage and outside its terrace).
- **Licences/provenance:** pack is CC0 1.0, generated in-house by `tools/enterables/` (Blender 5.3.1 +
  procedural Pillow textures); `FREE-ASSETS.md` states no downloaded/third-party art and no external
  models; only the pre-existing RecloySo pack is named as an external contributor asset and is
  untouched; all four buildings carry explicit human-rework queues and the docs label the kit interim
  generated placeholder art.
- **Docs:** `README.md` has the “World Rework — Rail, Water & Walk-In Buildings” section with the water
  model, both consists, all four building names, human rerender/rework callouts, RecloySo static-shell
  callout and links to `docs/FREE-ASSETS.md` / `docs/WORLD-REWORK.md`; `docs/WORLD-REWORK.md` covers
  the model, `CROSS_FACE_ROUTING = false`, rail/consist details, `Door_Interior`, the kit and limits
  (“RecloySo hand-built shells remain static exteriors”); `godot/README.md` documents
  `--no-water`, `--no-rail`, `--freeze-water`, `--hide-hud`, `--no-enterables`, `--auto-enter=`,
  `--auto-shots=` and the `hydrology.gd` / `rail_network.gd` / `enterables.gd` scripts.
  **Local Markdown links: 34/34 README, 7/7 FREE-ASSETS, 12/12 godot README, 0 local links in
  WORLD-REWORK — all resolve.**
- `tools/enterables/verification_report.json`: generator-side `all_ok=True` for 29 assets (supporting
  artifact; my own manifest/GLB/SHA/header/door checks above are the primary evidence).
- **5 proof screenshots** in `docs/images/world-rework-*.png`: all valid 1600×900 PNGs, non-black,
  varied content (mean luma 63–106, std 38–62, 3.9k–8.2k distinct colours in 160×90 samples).

### 3.5 Documentation findings reported during QA (and disposition)

1. **Prop triangle count was 8,299 in three docs vs 8,199 in the manifest** (`README.md:73`,
   `docs/FREE-ASSETS.md:170`, `docs/WORLD-REWORK.md:165`). Manifest: 47,827 building + 8,199 prop =
   56,026 total; 47,827+8,299 would be 56,126. Reported to root; root corrected all three to **8,199**
   at 13:25:30. The verifier now asserts the manifest sum and that stale `8,299` is absent.
2. **“Every auto-enter log shows 9 cars” was too strong:** with a rolled spawn chunk at `cy=-5`, the
   121-chunk window contains only 2 of the 4 yard cars (7 cars total; near 5/5 always); full 9/9
   requires the window to include chunk `(1,1)`. Reported; root updated the streaming/count caveats.
   My rail invariants use the corridor superset for the full-consist assertions and separately
   verified the window-dependent counts.
3. **Workshop `--auto-enter` return-leg flake** and the rejected QA-steer patch — see §4.3/§4.4.

## 4. Godot 4.8 import and windowed runs

Portable Godot: `.tools/godot/Godot_v4.8-stable_win64_console.exe` (`4.8.stable.official.6b1d9928d`).
All windowed runs used Forward+ (Vulkan), `--path godot --resolution 1600x900`, user args after `--`,
against `ws://127.0.0.1:18433/ws`. No client source or asset was edited by me.

### 4.1 Import

```powershell
& $godot --headless --path godot --import
# cold copy: copy godot/ to .tools/qa-world-rework/cold-import/godot, remove .godot + *.glb.import, then:
& $godot --headless --path .tools/qa-world-rework/cold-import/godot --import
```

Both exited **0** with no `SCRIPT ERROR` / `ERROR` / warning lines. Cold import generated **46 `.scn`**
(17 RecloySo + 29 enterables) and **142 `.ctex`** texture imports. In-place import log:
`.tools/qa-world-rework/godot-import.log`; cold log: `.tools/qa-world-rework/godot-import-cold.log`.

### 4.2 Water and train captures (current client scripts)

```powershell
& $godot --path godot --resolution 1600x900 -- --autoconnect --name=QaW-f8a1 --region=LowerThird `
  --server-url=ws://127.0.0.1:18433/ws --hide-hud --screenshot-delay=2.0 --quit-after=13 `
  --spawn-at=-14,-246 --look-at=-2,-251 --pitch=-20 `
  --screenshot=E:/Dev/GitHub/Tetra/docs/images/world-rework-water.png `
  --log-file=E:/Dev/GitHub/Tetra/.tools/qa-world-rework/godot-water.log

& $godot --path godot --resolution 1600x900 -- --autoconnect --name=QaT-e67b --region=LowerThird `
  --server-url=ws://127.0.0.1:18433/ws --hide-hud --screenshot-delay=2.0 --quit-after=13 `
  --spawn-at=66.3,-170 --look-at=62.9,-143 --pitch=-10 `
  --screenshot=E:/Dev/GitHub/Tetra/docs/images/world-rework-train.png `
  --log-file=E:/Dev/GitHub/Tetra/.tools/qa-world-rework/godot-train.log
```

| Run | Chunks | World ready | Hydrology log | Rail log | Screenshot | Exit |
|---|---|---|---|---|---|---|
| Water `QaW-f8a1` | 126 (121 + 5 approach chunks) | 3.86 s | wet 3996, cells 4209, 19 bodies (5 flowing/14 still), 8418 tris, 63 chunks | 203 segments, 2 locos, 7 wagons, 9 cars, 2 consists (5/5 + 4/4) | 1600×900 at 6.22 s | 0 |
| Train `QaT-e67b` | 126 | 3.86 s | wet 4151, cells 4346, 19 bodies (6/13), 8692 tris, 64 chunks | 186 segments, 9 cars, 2 consists (5/5 + 4/4), 9 colliders | 1600×900 at 6.09 s | 0 |

Both had `Enterables: placed=4/4 placements, doors=5, triangles=47827, collision_tris=46055,
interior_lights=17, missing_assets=[], failed_files=[], no_terrain=[], missing_nodes=[]`,
`legacy_rail_props_skipped=0`, `unknown_items=0`, `events_tolerated=0`, `gate_failures=0`, clean
shutdown. Screenshots inspected in §1.

*Capture timing note:* these two (and the walk-in proof shots) were captured while my first QA build
(13:15:35) was running, before root’s 13:19 sequential-atlas memory patch and 13:21 client 45 s
timeout bump. Both changes are non-visual (summary construction order, timeout constant); the rebuilt
13:22:35 binary produced identical deterministic bootstrap/water/rail values (`wet=3979`, `flowing=1328`,
`still=2651`, 371 corridor tracks, 9 cars) as verified in §3. Godot proof images therefore show the
same world/geometry as the final build; no visual output changed.

### 4.3 Auto-enter (current source = original `main.gd` `d801d282…`) — 3 of 4 first-attempt PASS, workshop flake

```powershell
& $godot --path godot --resolution 1600x900 -- --autoconnect --name=<fresh-handle> `
  --region=LowerThird --server-url=ws://127.0.0.1:18433/ws `
  --auto-enter=<cottage-west|tenement-west|workshop-west|tavern-west> `
  --auto-shots=E:/Dev/GitHub/Tetra/.tools/qa-world-rework/enter-shots --quit-after=60..90 `
  --log-file=E:/Dev/GitHub/Tetra/.tools/qa-world-rework/godot-enter-<id>.log
```

All runs: 121/121 chunks, 16/16 RecloySo quarter (157,378 tris), `Enterables: placed=4/4, doors=5,
triangles=47827, collision_tris=46055, interior_lights=17`, `Hydrology: wet_samples=3979 …
water_bodies=19`, `Rail: track_items=186 … cars=9 … 2 consists`, `legacy_rail_props_skipped=0`,
`events_tolerated=0`. The auto-enter steering uses only real `InputMap` forward + `tetra_interact`
actions (no teleport, no collision bypass); hinge translation is asserted unchanged on every door
settle; walking legs are logged with `on_floor` and inside/outside footprint flags.

| Placement | Handle | Result | Door sequence (state / collider) | Outside→inside evidence | Round trip |
|---|---|---|---|---|---:|
| cottage-west | `QaC-9a41` | **PASS** | front 0→84° closed→open; collider off at 50% swing; close/reopen inside; tidy close outside; toggles 4 | THROUGH at local (0.00,2.17); INSIDE at (0.14,1.83), on_floor=true, feet_y−floor=+0.019 m, 2.21 m walked from porch, no teleport | **15.35 m** |
| tenement-west | `QaN-e971` | **PASS** | `Door_Front` 0→84°; `Door_Interior` 180→94° (collider off at 51%); close/reopen inside; tidy front close; toggles 4; hinge translations unchanged | Living-Kitchen local (-0.01,1.92), on_floor=true, +0.017 m, 2.67 m from porch; then INSIDE BEDROOM local (1.38,-1.61), on_floor=true, 1.74 m through open `Door_Interior` | **24.15 m** |
| workshop-west (run 1) | `QaK-f7af` | **FAIL** | front 0→84° opened (collider off at 52%); door never closed; 4 shots | THROUGH at local (-2.03,2.39); INSIDE at (-1.45,0.75), on_floor=true, +0.018 m, 3.54 m from porch. Return leg to inside anchor stuck at (-55.30,5.90,-99.12), 0.80 m short, on_floor=true; inside yaw 95.2° | 7.91 m logged (incomplete) |
| workshop-west (retry) | `QaW2-c264` | **PASS** | same door 0→84°, collider off/on, close/reopen inside, tidy close, toggles 4 | INSIDE at (-1.45,0.75), on_floor=true, +0.018 m, 3.54 m; inside yaw 72.4°; stage/return succeeds | **13.28 m** |
| tavern-west | `QaV-c324` | **PASS** | front 0→86°, collider off at 51%, close/reopen inside, tidy close, toggles 4 | THROUGH at local (2.00,2.90); INSIDE at (0.46,0.87), on_floor=true, +0.019 m, 4.18 m walked from porch | **14.65 m** |

**Flake finding (reported to root + godot-client; disclosed in README as a QA-automation caveat):**
workshop failed 1 of 2 otherwise identical runs. Both entered the workshop on foot through the opened
door and stood on the interior floor; the failure is the automation’s return walk to the inside
anchor clipping the assembly bench when the final inside yaw was 95.2° (vs 72.4° on passing runs).
The retry passed all four door toggles and the round trip. This is not a door/collision blocker; no
gameplay code was changed. Logs: `.tools/qa-world-rework/godot-enter-workshop-west.log` and
`…-retry.log`; passing shots in `.tools/qa-world-rework/enter-shots/`.

### 4.4 Rejected QA-only auto-steer patch — independent A/B (not published as proof)

While this QA pass was running, the client owner briefly patched `main.gd` (transient hash
`be1b1135…`, mtime 13:25:32) to pre-aim/stage the auto-enter return leg, then reverted it to
`d801d282…` at 13:26:20. My final auto-enter batch happened to run against that transient patched
file (fresh handles, same server; these runs are **ignored** for current-source evidence and none of
their shots are in `docs/images/`):

- workshop-west `QaFK-55c7`: **PASS** 13.44 m (5 shots) — the intended fix worked there;
  tavern-west `QaFV-dcba`: **PASS** 14.65 m.
- **cottage-west `QaFC-f8b7`: FAIL** at the inside reopen — `Door not targeted before pressing F;
  prompt=''` (12.20 m, 4 shots); it had walked inside on floor and closed the door.
- **tenement-west `QaFN-c9a0`: FAIL** returning from the bedroom — stuck 1.26 m short of the inside
  anchor at (-54.99,6.60,-116.87), 19.73 m logged; it had reached the bedroom and toggled
  `Door_Interior`.

So the patch traded the workshop flake for cottage/tenement failures; I reported this immediately and
it was **not applied** (current source remains `d801d282…`; parked under
`.tools/godot-client-enter-fixture/DO_NOT_APPLY.md`). Logs: `.tools/qa-world-rework/godot-final-enter-*.log`.
Current README/docs now disclose the original workshop 1-fail/1-pass flake and that “all four PASS”
is not deterministic; the product doors/interiors passed in every run attempted.

### 4.5 Error scan

All current-source windowed logs (water, train, 4 auto-enter + workshop retry) and both import logs
contain **no** `SCRIPT ERROR`, engine `ERROR`, import/connection error, or teardown noise (expected
strings such as `failed_files=[]`, `0 failed`, `gate_failures=0` only). Server stderr was empty.

## 5. Cargo tests (final source, final isolated build)

| Command | Result |
|---|---|
| `cargo test -p tetra-worldgen --target-dir target/qa-world-rework` | **30 passed, 0 failed** (21 unit incl. 9 rail/hydrology module tests; 5 hydrology integration; 4 rail_scene integration), exit 0 |
| `cargo test -p tetra-server --target-dir target/qa-world-rework` | **11 passed, 0 failed** (7 lib incl. `chunk_exposes_water_flow_rail_and_seam_consistent_fields`; 4 multiplayer integration), exit 0 |

Key independent tests passing: `gravity_only_flat_plane_drains_toward_face_centroid`,
`flow_descends_effective_head_and_lakes_are_still_sinks_across_121_chunks`,
`hotspots_cover_all_faces_and_lower_third_river`,
`chunk_water_contract_determinism_and_height_consistency`,
`near_quarter_freight_is_a_coupled_train_on_the_mainline`,
`chunk_scene_is_continuous_owns_items_once_and_covers_the_quarter`,
`legacy_rail_and_train_props_are_gone_from_generated_chunks`, plus the gateway water/rail contract.
Final logs: `.tools/qa-world-rework/cargo-test-worldgen-final.log` and
`cargo-test-server-final.log` (pre-patch identical runs also in the same scratch dir).

## 6. Residual limits and honest caveats

- **Water is an equilibrium drainage model, not a transient CFD/rain simulation.** `tetra-gravity-head-v1`
  uses a 10 m per-face routing atlas, D8 steepest descent on effective head, priority-flood lakes and
  2 m carving; no rainfall, evaporation, flood waves, sediment, seasonal release or dynamic response
  to player terrain edits. `CROSS_FACE_ROUTING = false`: every face is endorheic; the
  Innangaard↔Chasma breach is not a cross-face conduit. Chasma salinity, wetlands, waterfalls, fords,
  bridges, reeds/foam art are future work.
- **Water is presentation only in Godot:** no collision/swim/drowning/hydration/fishing gameplay; the
  legacy `tetra-sim/src/water.rs` cellular sim is not authoritative for this world. Shader is interim
  procedural (Fresnel/depth tint + flow-advected ripples); I visually verified the surface is not flat
  blue ground, but a still capture cannot prove animation direction — no frozen-vs-animated A/B was
  captured. Water bodies are faceted at 2 m shoreline cells (visible in the proof shot).
- **Rail/trains:** generated interim Godot geometry; trains are static scenery (no schedule, motion,
  wheel rotation, audio, signals, stations/sidings). Cars use rigid centre tangent/height (no grade
  pitch/curve roll); the line is Innangaard-only (`z=-2048…4400`); the Bevy client has no `rail`
  consumer. The 5-car near-quarter train and yard train are deterministic scenery placements, not a
  narrative rail network; a 121-chunk stream centred at `cy=-5` shows 7/9 cars (yard 2/4) while the
  5-car freight is always present. Legacy tile rail/train prop kinds remain in the enum only.
- **Walk-in buildings are interim generated placeholder art, not final quality:** procedural boxes/
  lathes + Pillow textures, flat-shaded, single LOD, clean but kit-like; no authored hero architecture,
  normal/roughness maps, bespoke signage, real GI/fire light, upper floors, basements, forge/repair
  pit, cutlery/clutter polish, loot containers, NPC nav or audio. The tavern is 14,897 tris (over the
  soft 12k aim). `RecloySo` quarter shells remain **static exterior-only** with combined AABB blockers
  (16/16 still loaded/static; not enterable) and procedural worldgen houses outside the row also
  remain solid. The kit’s 29 assets are CC0 in-house generated; no external downloads; credits/
  rework queues are in docs/CREDITS/manifest. Doors are **local single-player interaction only** — not
  server-synced/persisted, reset on reload, F not remappable/pad-mapped; walk-in collision is a
  per-mesh concave trimesh (46,055 tris) with static furniture, not per-prop dynamic/lootable.
  Walk-in foundations/aprons/lighting are client-side presentation over kit GLBs.
- **Auto-enter QA is non-deterministic for workshop-west** (1-fail/1-pass on current source; cause and
  retry in §4.3); README now discloses this. The rejected QA-steer patch is not applied; no source
  change was made by me.
- **Scope limits of this QA pass:** full HTTP/water/rail invariants on default seed `4207374` over 121
  streamed chunks + a 20-chunk corridor superset (not the whole 6000 m face); all four faces were
  probed for hotspots/counts/first chunks, but windowed runs were Lower Third only; no multi-seed,
  multi-hour soak, FPS/performance, or 2-core production memory test (the sequential-summary patch
  was exercised on this host: first post-rebuild verification 9.7 s total, warm 2.5 s). No Blender
  re-import/regeneration was re-run (Godot cold import + manifest/SHA/GLB/door checks covered the
  artifacts); no manual human mouse-look/F-key playtest (auto-enter drives the real InputMap actions).
  The 5 proof shots were captured on the pre-memory-patch binary as noted in §4.2; deterministic data
  was re-verified on the final rebuilt binary.

## 7. Reproducibility

1. **Build/run an up-to-date server on a unique port + fresh DB** (do not touch other agents’ servers):
   build `cargo build -p tetra-server --target-dir target/qa-world-rework` (or an isolated target dir
   of your choice), set `TETRA_BIND=127.0.0.1:18433`, `TETRA_DB=.tools/qa-world-rework/tetra2.db`, run
   the binary from the repo root, wait for `/health`. Cold bootstrap builds the four hydrology atlases
   sequentially; the client timeout is 45 s (my host needed ~5–10 s; the 2-core production container
   ~19 s after the memory fix).
2. **Run the verifier** against the URL:
   `python tools/verify_world_rework.py --url http://127.0.0.1:18433 --require-screenshots --json-report <path>`.
   Expect **65 passed, 0 failed, 0 warnings** on this source/docs/screenshot set with
   `--require-screenshots` as shown (64 without that flag on the same five images; fewer if proof
   images are absent).
   The script downloads 121 + corridor + hotspot chunks, checks all water/rail/artifact invariants,
   and exits non-zero on any failure. Use `--center-cx/--center-cy` if checking a different 121-chunk
   window; default hotspot names/thresholds are for seed `4207374`.
3. **Cargo tests:** `cargo test -p tetra-worldgen --target-dir target/qa-world-rework` (30) and
   `cargo test -p tetra-server --target-dir target/qa-world-rework` (11).
4. **Godot import:** run `--headless --path godot --import`; for a cold check copy the project, remove
   `.godot/` and `*.glb.import`, then import the copy. Expect exit 0, 46 `.scn` (17 RecloySo + 29
   enterables), no errors/warnings.
5. **Windowed proofs:** use the commands in §4.2/§4.3 with your own server URL and fresh handles;
   keep `--screenshot` absolute paths; water/train use `--hide-hud`, auto-enter uses `--auto-shots`.
   Auto-enter exits itself on PASS/FAIL; `--quit-after` is a safety net. A fresh handle each run avoids
   persisted rolled-position drift; `--spawn-at` can shift the 121-chunk centre (my water/train runs
   needed 126 chunks = 121 + 5 approach chunks).
6. **Cleanup:** stop only your own PID (`Stop-Process -Id <pid> -Force`), verify no `Godot*`/extra
   `tetra-server` remains while leaving `:8080`, `:18377`, `:18411`, `:18412` alone, and remove your
   `.tools/qa-.../` scratch if desired.

### Invariant vs run-to-run variation

- **Invariants:** hydrology model `tetra-gravity-head-v1`, 11 hotspots, per-face totals; 121 window
  counts `wet=3979, flowing=1328, still=2651` (for the fixed `(-2,-4)` window at seed `4207374`);
  seam diff 0; monotone effective head; 371 corridor track segments / spacing 1.9 / overlap ≥0.299 /
  one centreline; 9 cars / 2 consists with 8.2 m pitch and 0.6–0.8 m gaps; 29 enterables / 56,026 tris
  / 5 doors; 8,199 prop tris; 16/16 quarter; 186 rail segments and 3,979 wet samples in the default
  auto-enter window; 4/4 walk-ins placed.
- **Legitimately varies:** rolled spawn position/handle and therefore streamed chunk window
  (121±approach chunks; yard-freight can be 4/4 or 2/4; water counts 3,979 vs 3,996/4,151 with
  `--spawn-at`; prop counts), game clock/weather lighting, latencies/frame timing (which drives the
  workshop auto-steer flake), and screenshot pixels/hashes. The production server clock/weather can
  legitimately differ from the committed captures.

*Verified 2026-12-17 by `qa-verifier`. Final verifier run: 65/65 PASS at 13:28:51 local against
`127.0.0.1:18433` (PID 37500, rebuilt from current source) with `main.gd` hash `d801d282…`. Raw scratch
logs: `.tools/qa-world-rework/`.*
