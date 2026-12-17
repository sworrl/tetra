# Independent verification — Godot client / Rust server split

| | |
|---|---|
| **Date** | 2026-12-17 (America/New_York; runs 16:19–16:31 UTC) |
| **Verifier** | `qa-verifier` — independent of the server, client and asset owners; did not edit their files |
| **Verdict** | **PASS** — no blocking defects found. Automated verifier: **106 / 106 checks passed, 0 failed, 0 warnings**, exit 0 |
| **Baseline** | `24c6715` + the uncommitted Godot split work (`crates/tetra-server/src/godot.rs`, `godot/`, `godot/assets/models/buildings/recloyso/`, `tools/blender/`) |
| **Server under test** | Own `target/debug/tetra-server.exe` on `127.0.0.1:18333`, fresh DB `.tools/qa-godot-split-20261217/tetra.db`, seed `4207374`, PID 47708 — stopped after verification |
| **Untouched** | Pre-existing integration server on `127.0.0.1:8080` (PID 50272) was left running for the whole session |
| **Tooling** | Python 3.11.0, `websocket-client` 1.9.2, Pillow 13.0.0, Godot `v4.8.stable.official.6b1d9928d` (portable console + GUI executables), Rust debug binary built 2026-12-17 10:56 local |

**Artifacts owned / delivered by this verification**

- [`tools/verify_godot_split.py`](../../tools/verify_godot_split.py) — automated HTTP + WebSocket + artifact verifier (exit non-zero on any failure).
- [`docs/images/godot-client-quarter.png`](../images/godot-client-quarter.png) — fresh windowed in-game capture (terrain + RecloySo quarter + HUD).
- [`docs/images/godot-client-landing.png`](../images/godot-client-landing.png) — fresh windowed landing-gate capture.
- [`docs/verification/evidence/`](evidence/) — verbatim verification output, Godot/server logs, cargo and validator logs.

## 1. Proof screenshots (real windowed captures, 1600×900)

Captured by the client itself (`Viewport.get_texture().get_image()` via `--screenshot`) in real windowed
`forward_plus` (Vulkan) runs against the QA server above. The client log reports the actual window as
`size=(1600, 900) viewport_visible=(1600.0, 900.0)`; Playwright/Pillow inspection confirms 1600×900 RGB,
non-black and varied content.

![RecloySo Quarter from the Lower Third gateway spawn anchor](../images/godot-client-quarter.png)

*Quarter run (`QaWindow-e215`): Blistering Clear, 06:13, 1 online / 20 NPCs, 16/17 assets placed
(157,378 building triangles; `kuppel-dome` is catalog-only), 121 chunks / 61,952 terrain triangles.
Visible: Rust-generated terrain, Arcanum Church and the lane, office blocks, Molstadt Library dome,
west-lane houses, the RECLOYSO QUARTER landmark label, HUD cards, shard log and an NPC label.
SHA-256 `053ce24812983a2858383ce393bd339c6795fd0ac26413fbea2b7acfac6ead36`, 879,846 bytes.*

![Tetra Godot landing gate](../images/godot-client-landing.png)

*Landing-gate run (`--menu-shot`): hero art, handle/region/disposition/server fields, ENTER THE SHARD and QUIT.
SHA-256 `3723909279fcb8c01e40c2aad1c5a527ce80bf82b6f5a098e2d323e0fc7d3302`, 1,183,177 bytes.*

## 2. Server under test

I started my **own** server from the newly built binary so the pre-existing `:8080` integration server and
`.tools/integration/tetra.db` were never touched:

```powershell
$qa = ".tools/qa-godot-split-20261217"
New-Item -ItemType Directory -Force $qa | Out-Null
$env:TETRA_BIND = "127.0.0.1:18333"
$env:TETRA_DB   = "$qa/tetra.db"
$p = Start-Process -FilePath (Resolve-Path "target/debug/tetra-server.exe") `
    -WorkingDirectory (Get-Location) `
    -RedirectStandardOutput "$qa/server.stdout.log" `
    -RedirectStandardError  "$qa/server.stderr.log" `
    -PassThru -WindowStyle Hidden
Set-Content "$qa/server.pid" $p.Id
```

Observed: PID 47708 started `2026-12-17T16:19:15Z`; `GET /health` returned HTTP 200
`{"status":"ok","seed":4207374,"season":"Bloom","day":1,"online_players":0,"global_vilhaelmite_pct":18.5}`.
Server stdout contained only the startup line and the expected "private admin listener disabled" warning;
stderr was empty ([server-qa.stdout.log](evidence/server-qa.stdout.log), [server-qa.stderr.log](evidence/server-qa.stderr.log)).

Cleanup: `Stop-Process -Id 47708 -Force`; PID 47708 no longer exists, a new bind of `127.0.0.1:18333`
succeeded, no `Godot*` processes remain, and the only remaining `tetra-server.exe` is the pre-existing
integration server (PID 50272, `:8080`, still healthy). No stray QA server process or port collision.

## 3. Automated verifier

```powershell
python tools/verify_godot_split.py --url http://127.0.0.1:18333 --require-screenshot `
    --json-report docs/verification/evidence/godot-split-verify.json
```

**Result: `RESULT: PASS -- 106 checks passed, 0 failed, 0 warnings, 2.2 s`; exit 0.**
Full output: [godot-split-verify.log](evidence/godot-split-verify.log) · machine-readable evidence:
[godot-split-verify.json](evidence/godot-split-verify.json). Breakdown: 73 HTTP checks, 15 WebSocket
checks, 18 artifact/screenshot checks. The final run used handles `QaV-b68a80-A` / `QaV-b68a80-B`.

The script is read-only against the repo/server and accepts `--url` for any already-running server; it
creates only two throw-away characters (random handles, new `Move` positions) and closes both sockets.
Failure paths were self-tested: an unreachable `--ws-url` exited 1 (`73 passed, 1 failed`) and an
unreachable HTTP URL exited 1 (`0 passed, 1 failed`), so a failed section cannot pass silently.

### 3.1 HTTP contract — 73 checks passed

- `GET /health`: HTTP 200, `application/json`, `status=ok`, seed `4207374` = bootstrap seed, season
  `Bloom`, day `1`, online 0, `global_vilhaelmite_pct=18.5`.
- `GET /api/godot/bootstrap`: HTTP 200, JSON, `Cache-Control: no-store`,
  `X-Content-Type-Options: nosniff`. All documented fields present:
  `protocol_version=1`, `world_seed=4207374`, `tick_hz=10`, `chunk_size=16`, `tile_size=2.0`,
  `chunk_world_size=32.0` (`= 16 × 2.0`), `faces=["Innangaard","Chasma","Perata","Neder"]`.
  `spawn_points` has exactly `LowerThird`, `MolstadtOutskirts`, `RailCorridor`, `ChasmaFrontier` with the
  documented face/x/z anchors and finite y:
  `LowerThird=Innangaard(-40,-140)@7.528734`, `MolstadtOutskirts=Innangaard(-40,70)@3.073824`,
  `RailCorridor=Innangaard(20,20)@5.49692`, `ChasmaFrontier=Chasma(340,-36)@13.902567`.
  **Independent cross-check:** each bootstrap `y` equals the exact heightfield vertex returned by the
  chunk endpoint at that anchor (max abs diff `0 m`, 4/4; e.g. `Innangaard/-2/-5` vertex `(vx=12, vz=10)`).
- **Chunk endpoint** — 10 chunks fetched across all four faces, all 200 JSON with `no-store`/`nosniff`,
  `protocol_version=1`, `seed=4207374`, matching `terrain.coord`/`delta.coord`, **289 finite heights**,
  **256 ground kinds** from the documented enum, valid prop tiles/kinds/offsets, and delta arrays
  (`version`, `edits`, `height_deltas`, `voxel_ops`, `removed_pieces`; all empty on the fresh DB):

  | Chunk | Height range (m) | Ground kinds | Props |
  |---|---|---|---:|
  | `Innangaard/0/-4` | 8.34 … 10.62 | SlumMud | 7 |
  | `Innangaard/-2/-5` (anchor) | 1.27 … 8.05 | SlumMud | 5 |
  | `Innangaard/-2/2` (Molstadt spawn) | 1.98 … 5.99 | Cobble, DryRoad | 4 |
  | `Innangaard/0/0` (RailCorridor spawn) | 2.43 … 7.99 | Cobble, DryRoad | 6 |
  | `Innangaard/1/-4` (+X seam neighbour) | 2.85 … 10.49 | GrassValley, RailBed, SlumMud | 12 |
  | `Innangaard/0/-3` (+Z seam neighbour) | 7.82 … 9.93 | SlumMud | 5 |
  | `Chasma/10/-2` (Chasma spawn) | 13.31 … 62.13 | MountainRock, RailBed | 10 |
  | `Chasma/-3/-2` (negative coords) | 33.48 … 54.64 | ChasmaShale, MountainRock | 2 |
  | `Perata/0/0` | 93.15 … 97.00 | MountainRock | 2 |
  | `Neder/0/0` | -14.35 … -11.11 | ChasmaShale | 2 |

  Seven of the eight ground kinds were observed; `Water` did not occur in these ten sampled chunks (all
  returned kinds are valid enum values). **Determinism:** a repeat GET of `Innangaard/0/-4` returned
  identical terrain and delta. **Seam continuity:** `0/-4` east edge vs `1/-4` west edge and `0/-4` north
  edge vs `0/-3` south edge both matched with max abs diff `0 m` over all 17 vertices each.
- **Bad requests → JSON 400** (`{"error": "..."}` only, plus gateway headers) for: unknown face `Atlantis`;
  wrong-case faces `innangaard` and `INNANGAARD`; non-integer `abc`/`1.5`; out-of-i32 values
  `999999999999`/`-999999999999`. A valid request after the error cases still returned 200.
- Note: `/health` is the pre-existing public status endpoint and carries no `no-store`/`nosniff`;
  those two headers are asserted on `/api/godot/*`, where they are present.

### 3.2 WebSocket contract — 15 checks passed

Two independent raw `websocket-client` clients joined `LowerThird` as `QaV-b68a80-A` and `QaV-b68a80-B`
(real `Join` → `Welcome`, `WorldTick`, `SystemLog`, `Move`):

- **Welcome:** both received their own character (`id=50ba2753-2738-4245-a538-a8a080358038`,
  `id=4662a0b4-78b3-4259-8138-4e8947efd2b9`), seed `4207374`, clock, weather and 20 NPCs.
  Welcome positions: A `Innangaard(-55.0, 6.786487, -124.65)`, B `Innangaard(-65.0, 4.7410135, -144.65)`.
- **SystemLog / players see each other:** A received the join SystemLog for A and B; B received its own
  join SystemLog. After B joined, a single A tick listed both players (A and B), a B tick listed both at
  the Welcome positions with the matching player ids, and A's tick showed B with B's Welcome id/position.
- **Bidirectional Move evidence** (a tick that arrived *after* the send, on both sockets):

  | Sender | Sent `Move` | Own later tick (latency) | Other client's later tick |
  |---|---|---|---|
  | A | pos `Innangaard(-48.5, 6.786487, -128.9)`, yaw `1.25` | exact pos/yaw, 78 ms | B saw it after 188 ms |
  | B | pos `Innangaard(-70.25, 4.7410135, -141.15)`, yaw `1.111` | exact pos/yaw, 109 ms | A saw it after 203 ms |

- **Live ticks:** 18 `WorldTick`s over 1.61 s = **10.57 Hz** (server advertises `tick_hz=10`).
  Tags observed: `Welcome`, `WorldTick`, `SystemLog`, `CharacterSync`; **no `Error` frames**.
  `/health online_players` became 2 while both were connected and returned to 0 after both closed.

## 4. Godot import

Portable Godot: `.tools/godot/Godot_v4.8-stable_win64_console.exe` (reports `4.8.stable.official.6b1d9928d`).

```powershell
& ".tools/godot/Godot_v4.8-stable_win64_console.exe" --headless --path godot --import
```

`IMPORT_EXIT=0`, no `SCRIPT ERROR` / `ERROR` / warning lines ([godot-import-inplace.log](evidence/godot-import-inplace.log)).

For a genuinely cold, cache-independent import I copied `godot/` to
`.tools/qa-godot-split-20261217/cold-import/godot`, removed the copy's `.godot/` and `*.glb.import`, and ran
`--headless --path <copy> --import`:

- exit 0; reimported **17 GLBs + `tetra-hero.png` + `tetra-icon.png`** (19 steps) and generated **17
  `.scn`** files under the copy's `.godot/imported/`; no errors or warnings
  ([godot-import-cold.log](evidence/godot-import-cold.log)).
- Local-cache note (resolved during the session): at the time of this QA pass the worktree's git-ignored
  `godot/.godot/imported/` still contained old screenshot textures (`01-landing.png`, `02-quarter.png`,
  `test-quarter*.png`) from before `godot/screenshots/.gdignore` was added; the cold import did **not**
  import `screenshots/`, so clean checkouts were never affected. The Godot client owner subsequently
  removed those stale entries and re-ran `--headless --path godot --import` with 0 errors. The cache now
  holds only the 17 GLB + 2 UI PNG imports (38 files) and no screenshot-derived textures; no
  client/asset/server files changed and the verified screenshots/evidence remain byte-identical.

## 5. Windowed runs against the QA server

All gameplay runs used the portable console executable, Forward+ (Vulkan), `--path godot --resolution 1600x900`,
and the documented user args after `--`. The server was my `127.0.0.1:18333` instance. No client source,
asset export or server file was edited.

### 5.1 Quarter capture (16 s) — exit 0

```powershell
& ".tools/godot/Godot_v4.8-stable_win64_console.exe" --path godot --resolution 1600x900 -- `
  --autoconnect --name=QaWindow-e215 --region=LowerThird `
  --server-url=ws://127.0.0.1:18333/ws --quit-after=16 `
  --screenshot=E:/Dev/GitHub/Tetra/docs/images/godot-client-quarter.png `
  --log-file=E:/Dev/GitHub/Tetra/.tools/qa-godot-split-20261217/godot-window-quarter.log
```

Key observed log lines ([godot-window-quarter.log](evidence/godot-window-quarter.log),
[stdout/stderr capture](evidence/godot-window-quarter.stdout.log)):

```text
Welcome received: ... name=QaWindow-e215 face=Innangaard pos=(-55.00, 6.79, -124.65) seed=4207374 npcs=20
Clock: elapsed=22410.3s · Weather: BlisteringClear intensity=0.65
Bootstrap: protocol_version=1 world_seed=4207374 tick_hz=10 chunk_size=16 tile_size=2.00 chunk_world_size=32.00 ...
RecloySo manifest: 17 assets, 16 placements, anchor=(-40.0, -140.0) face=Innangaard
Terrain stream complete: 121 ok, 0 failed, 121 requested (took 0.60s since welcome)
RecloySo Quarter: placed=16/16 placements, assets_with_placements=16/17, triangles=157378,
  missing_asset_ids=[], failed_files=[], other_face=0, no_terrain=0
Spawn: using gateway spawn anchor (LowerThird) at (-40.00, -140.00)
Initial view: layout recommended yaw -110.0° (view.recommended_spawn_yaw_deg)
World ready in 1.08s: chunks=121 props=489 props_skipped=158 terrain_tris=61952
  height_range=[-5.78, 10.70]; player feet=(-40.00, 7.53, -140.00) yaw=-110.0°
First Move sent: pos=(-40.00, 8.61, -140.00) face=Innangaard yaw=-1.92
Screenshot saved: E:/Dev/GitHub/Tetra/docs/images/godot-client-quarter.png (1600x900)
Shutdown: uptime=16.0s in_game=true ticks_received=158 moves_sent=144 chunks=121
  world_ready=true events_tolerated=0 gate_requests=122 gate_failures=0
```

The screenshot was visually inspected (see §1): terrain, the quarter buildings, landmark label and the
full HUD are present and readable; it is not black/empty. The 17-asset manifest resolves to 16 placed
assets + catalog-only `kuppel-dome`; the HUD and log report 16/16 placements, 157,378 drawn building
triangles from 16 assets. Godot stdout/stderr had no `SCRIPT ERROR`, engine error, connection error or
teardown noise.

### 5.2 Landing gate — exit 0

```powershell
& ".tools/godot/Godot_v4.8-stable_win64_console.exe" --path godot --resolution 1600x900 -- `
  --menu-shot --screenshot=E:/Dev/GitHub/Tetra/docs/images/godot-client-landing.png `
  --screenshot-delay=2.5 --quit-after=8 `
  --log-file=E:/Dev/GitHub/Tetra/.tools/qa-godot-split-20261217/godot-window-landing.log
```

Observed: `Landing gate shown — waiting for player input`,
`Screenshot saved: .../godot-client-landing.png (1600x900)` at 2.75 s, clean shutdown at 8 s with
`in_game=false` ([godot-window-landing.log](evidence/godot-window-landing.log)). The gate renders the
hero art and styled handle/region/disposition/server fields (default server field shows
`ws://127.0.0.1:8080/ws`, as documented for interactive use).

### 5.3 Real controller walk / sprint / jump — exit 0

```powershell
& ".tools/godot/Godot_v4.8-stable_win64_console.exe" --path godot --resolution 1600x900 -- `
  --autoconnect --name=QaWalk-664a --region=LowerThird `
  --server-url=ws://127.0.0.1:18333/ws `
  --auto-walk=8 --auto-sprint --auto-jump --quit-after=18 `
  --screenshot=E:/Dev/GitHub/Tetra/.tools/qa-godot-split-20261217/godot-window-walk.png `
  --screenshot-delay=6.0 `
  --log-file=E:/Dev/GitHub/Tetra/.tools/qa-godot-split-20261217/godot-window-walk.log
```

Observed ([godot-window-walk.log](evidence/godot-window-walk.log),
[stdout/stderr capture](evidence/godot-window-walk.stdout.log)):

```text
QA auto-walk: holding forward + sprint for 8.0s from (-40.00, 7.65, -140.00)
QA auto-jump: jump pressed at feet y=7.74, on_floor=true
QA auto-jump: peak rise 1.05 m; feet y=8.02 (start 7.74); on_floor=false
QA auto-walk finished: from (-40.00, -140.00) to (3.64, 9.01, -119.80), moved 48.09 m; on_floor=true
Shutdown: uptime=18.0s in_game=true ticks_received=179 moves_sent=156 ...
```

The character actually moved 48.09 m across the Rust-generated terrain while walking/sprinting, left the
ground for a 1.05 m jump peak, continued walking, and ended on the floor (`on_floor=true`; there is no
separate "landed" log line — the later grounded walk and final `on_floor=true` are the landing evidence).
The optional scratch screenshot from this run was captured at 3840×2224 because a desktop interaction
resized the window mid-run; it is kept only in `.tools/qa-godot-split-20261217/` and is **not** one of the
published 1600×900 proofs. The physics log and exit code are unaffected. No further windowed runs were
started after this; no Godot windows remain open.

## 6. Tests and asset validation

| Command | Result |
|---|---|
| `cargo test -p tetra-server --color never` | **PASS** — 6 lib tests + 4 integration tests = 10 passed, 0 failed; 0 ignored; exit 0 ([cargo-test.log](evidence/cargo-test.log)) |
| `python tools/blender/validate_recloyso.py` | **VALIDATION OK: 17 assets / 170803 tris / 16 placements / 0 overlaps / 0 spawn violations (5 warnings)**; exit 0 ([validate-recloyso.log](evidence/validate-recloyso.log)) |
| `python tools/verify_godot_split.py --url http://127.0.0.1:18333 --require-screenshot` | **PASS** — 106/106 checks, 0 failed, 0 warnings; exit 0 ([godot-split-verify.log](evidence/godot-split-verify.log)) |

The six lib tests are the gateway contract tests in `godot::tests` (bootstrap metadata/sampled spawns,
authoritative terrain + empty delta, persisted deltas, JSON-400 cases, chunk burst outside the status
rate limiter, canonical names). The four integration tests cover admin auth/world controls, public
status redaction, account recovery and live broadcast + SQLite restart persistence. The validator's 5
warnings are the previously documented ones (three kept props hidden inside buildings; 2.79 m /
2.61 m sampled terrain relief under `sport-arena` / `molstadt-library`).

## 7. Independently checked manifest / layout / GLB facts

Performed by the verifier directly against the files under `godot/assets/models/buildings/recloyso/`
(not by trusting the asset tooling's report):

- `manifest.json`: 17 unique assets, `asset_count=17`, `triangle_total=170803` = sum of
  `assets[].triangles`; 170,803 triangles total; every entry has name/file/category/triangles/bounds with
  consistent `size = max - min` per axis. **All 17 referenced GLB files exist**, with actual bytes =
  `glb_bytes` (5.61 MiB total) and SHA-256 = `glb_sha256`; each file has a valid `glTF` v2 header,
  `asset.version="2.0"`, at least one mesh, and zero embedded images/textures. Exactly **17 `.glb` files**
  exist on disk and they match the manifest set (no extras, none missing).
- `layouts/quarter.json`: anchor `Innangaard (-40, -140)` equals bootstrap `LowerThird` x/z and the
  layout's `terrain.anchor_height_m=7.528734` equals bootstrap `LowerThird.y`; `placements` has **16**
  entries, all with valid manifest asset ids, finite x/z/yaw, `scale=1.0`, no duplicates; `not_placed` is
  exactly `kuppel-dome`; placed ∪ catalog-only = all 17 assets; `view.recommended_spawn_yaw_deg=-110.0`.
- **Terrain radius:** max placement distance from the anchor = **107.07 m** (limit 5 chunks × 32 m =
  160 m); max distance from the rolled Welcome spawn A `(-55,-124.65)` = **112.66 m** (≤ 160 m). All 16
  placements therefore lie inside the streamed 11×11-chunk terrain region.
- **Live terrain reference check:** each layout `terrain_y` matches the gateway's bilinear height sample
  at its (x,z) within **0.0048 m** max (tolerance 0.05 m), for seed `4207374`; only the 16 placements and
  the anchor are checked this way. This confirms the layout's terrain report was produced from the same
  Rust heightfield the client fetches.
- **Screenshots:** both `docs/images/godot-client*.png` are valid PNGs, 1600×900, ≥ 30 KiB, non-black and
  varied (quarter mean luma 91.57 / std 49.27 / 5710 distinct colours in a 160×90 sample; landing 26.33 /
  34.53 / 4280).

## 8. Residual limitations versus Bevy parity

These are the documented boundaries of this vertical slice, not regressions found by this verification
(see `docs/GODOT-ARCHITECTURE.md` and `godot/README.md` for the full list):

- **Gameplay actions:** the Godot client only sends `Join` and `Move`; inventory/crafting, dialogue,
  combat, gathering, building placement, `PlaceEdit`, `DeformTerrain`, `VoxelEdit`, `Respawn`, `TalkNpc`
  etc. remain server/Bevy features. Chunk patch/terrain/voxel/removal messages are tolerated/logged but
  not applied to meshes/colliders.
- **Terrain edits:** persisted `delta.edits` only hide mined Vilhaelmite nodes; `height_deltas` and
  `voxel_ops` are not meshed. A fresh/unmodified world renders exactly; an edited world shows base
  terrain only.
- **Streaming:** chunks are loaded once (radius 5 around the rolled spawn chunk + quarter/spawn needs);
  no unloading, LOD or new-chunk streaming while walking beyond the loaded region; no long-distance
  teleport/respawn beyond the nearby free-spawn search.
- **Authority:** movement is the legacy client-trusted `Move { pos, yaw }`; collision is local Godot
  physics and there is no server-side movement validation/reconciliation yet.
- **Characters/NPCs:** remote players are stylised low-poly avatars with labels, not Bevy articulated
  rigs/animations; appearance fields are not rendered per-part. NPCs are shown for the active face only.
- **Other faces:** Chasma/Perata/Neder join with Rust terrain, props and avatars, but the RecloySo quarter
  is Innangaard-only; Perata/Neder reuse the stylised sky palette.
- **Visual/asset parity:** lighting/weather follow server clock/weather in a stylised way (not a pixel
  match of Bevy). GLBs embed no textures (curated flat PBR fallback palette; source images were missing);
  building collision is one combined AABB per placement, so doors/interiors are not walkable and large
  footprints on slopes may show small corner gaps/embedding (relief up to 2.79 m). Ground/procedural props
  are low-poly placeholders; no clouds/rain/snow/water simulation, audio, menus, map, codex, admin tools,
  key rebinding, controller support, localization, options screens, offline mode or FPS counter.
- **Screenshot mode:** `--screenshot` implies no mouse capture and a headless run skips screenshots;
  this is deliberate QA behaviour. Interactive mouse capture / real user input was not exercised by this
  independent verifier (the root agent covers the hands-on UI check); the auto-walk/jump flags were the
  only scripted input used.

### Non-blocking cosmetic observations

- In the hero screenshot the two-line 3D landmark label (`RECLOYSO QUARTER` / `LOWER THIRD · INNANGAARD`)
  overlaps its own subtitle line at this camera angle (the same is visible in the committed
  `godot/screenshots/02-quarter.png`). It remains readable but is a typography/label-spacing nit for a
  future polish pass.
- The local, git-ignored `godot/.godot/imported/` cache held pre-`.gdignore` screenshot textures at QA
  time as noted in §4; the client owner cleaned these during the session and the cache now contains only
  the 17 GLB + 2 UI PNG imports. A cold import is clean; runtime and committed files were unaffected.

## 9. Reproducibility

1. **Build/warm the server (if not already built).** While the pre-existing `:8080` server is running its
   executable is locked; if it is already up to date, run it as-is. If a rebuild is needed, stop only your
   own server or use an already-built binary. Then start a fresh instance exactly as in §2, choosing a free
   port (e.g. 18333) and a new DB path under `.tools/qa-.../`; wait for `GET /health`.
2. **Run the automated verifier** as in §3 against your URL. `--require-screenshot` additionally asserts
   `docs/images/godot-client*.png`; omit it for a fresh checkout or use `--screenshot-dir`. Useful flags:
   `--skip-http`, `--skip-ws`, `--skip-artifacts`, `--timeout`, `--chunk-radius` (default 5),
   `--json-report`, `--handle-prefix`. Handles are random per run unless `--handle-prefix` is given.
   Expect a PASS with 106 checks when screenshots are present (103 without).
3. **Import check:** run the in-place import command in §4, or copy the project, delete the copy's
   `.godot/` + `*.glb.import`, and run the same `--import` against the copy for a cold check.
4. **Windowed proof runs:** use the commands in §5 with your own URL and fresh handles; use absolute
   `--screenshot`/`--log-file` paths. Screenshots are `1600x900` at `--resolution 1600x900` with default
   window size; do not resize the window mid-run if you want a 1600×900 capture. Flags after `--` go to
   the client; engine flags before it.
5. **Tests:** `cargo test -p tetra-server` and `python tools/blender/validate_recloyso.py` as in §6.
6. **Cleanup:** stop only the PID you started (`Stop-Process -Id <your-pid> -Force`), verify no `Godot*`
   or extra `tetra-server.exe` remains (leave the `:8080` integration server and its DB alone), and
   optionally delete your `.tools/qa-.../` scratch directory.

### Expected invariant vs run-to-run variation

- **Invariants:** gateway constants (`protocol_version=1`, `tick_hz=10`, 16×16 tiles at 2 m = 32 m
  chunks), 289 heights / 256 ground cells, seed consistency, deterministic chunks and seam match,
  manifest 17 assets / 170,803 tris / 16 placements, 17 GLBs, 121 chunks, 16/16 placed assets and
  157,378 placed building triangles, 61,952 terrain triangles, 20 NPCs, no Error frames, no script/import
  errors, clean exit 0.
- **Legitimately varies:** random rolled spawn within ±24 m of the anchor (and thus streamed chunk
  centring, prop counts 489–495 and `height_range`), the 10.57 Hz / latency figures, server game clock and
  weather-driven sky (this run was `Blistering Clear` at 06:13; another hour may be hazier), characters'
  rolled class/trade and the random QA handles. Screenshot byte hashes vary with clock/label text.
- **Not re-run here:** Blender 5.3.1 `verify_glb_import.py` (optional per task; Godot cold import +
  pure-Python manifest/SHA/glTF checks covered this), a windowed Chasma/other-face run, long soak / FPS
  measurement, or manual mouse-look.

*Verification evidence produced 2026-12-17. Raw logs are preserved under
[`docs/verification/evidence/`](evidence/).*
