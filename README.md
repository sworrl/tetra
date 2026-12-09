# Tetra

![Tetra Innangaard Road](assets/branding/tetra-hero.png)

Open-source survival game, logistics sim, and multiplayer RPG set on Jeffiot's Tetrahedron ([jeffiot.net/tetra](https://jeffiot.net/tetra)). Built in Rust with Bevy, Avian3D physics, `fast-surface-nets`, and a Rust + SQLite WAL server.

Repo: [github.com/sworrl/tetra](https://github.com/sworrl/tetra)
Live server and Windows download: [tetra.falcontechnix.com](https://tetra.falcontechnix.com)

No ads, no pay-to-play, no microtransactions.

## Help Wanted / Open Roles

We are pushing toward a cohesive **playable alpha before January 1, 2027** and most open needs do not require Rust code:

- **Open tasks board**: [Help Wanted Issues](https://github.com/sworrl/tetra/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
- **Full contributor guide**: [CONTRIBUTING.md](CONTRIBUTING.md)
- **Milestone plan**: [ROADMAP.md](ROADMAP.md)
- **3D / 2D / Audio spec**: [docs/ASSET-SPEC.md](docs/ASSET-SPEC.md)
- **Lore Compendium & Attribution**: [docs/LORE-COMPENDIUM.md](docs/LORE-COMPENDIUM.md) (mirrored in-game via `J` / `BCU -> CODEX`), [docs/COMMUNITY-LORE.md](docs/COMMUNITY-LORE.md), [docs/LORE-AND-DESIGN.md](docs/LORE-AND-DESIGN.md), and [CREDITS.md](CREDITS.md)

Top active needs right now:
1. **3D Modelers**: Tier 1 low-poly building shells (skyline density) and Tier 2 modular walk-in houses with hinged doors and props in `.glb` (`1 unit = 1m`).
2. **2D Artists & Audio Designers**: World posters (`VEGAB`/`MEGAB`/`TTV`), portraits, and core wind/Mörker/clunk-light/mining SFX.
3. **Lore Checkers & Game Designers**: Canon accuracy audit against [jeffiot.net/tetra](https://jeffiot.net/tetra), Saint alignment perks, Achronia symptoms, and tightening the 20-minute survival loop.
4. **Rust / Bevy Devs & Playtesters**: `.glb` scene loading, hinged door interaction, and breaking things on `Tetra.exe`.

## Current Features

- **1:1 Apex-North Triangular World (`tetra-worldgen`)**: `6000m` face radius pointing north at `(0, +12000m)` and spanning `20.78 km` across the southern base. Multi-biome terrain shapes `The Peak`, `Asterholm`, `Molstadt`, `Lower Third`, the excavated `Fjellvik Spire` quarry and cableway, `VEGAB Rail`, `Breakthrough Pass`, and `Chasma` oil-rig mining compounds, ringed by `850m`-wide edge mountain ridges.
- **Volumetric Digging, Node-Beam Structural Collapse, and Soft-Body Deformation (`structural.rs` + `deform.rs`)**: 3D voxel/SDF digging (`LMB` carves caves; `Shift+LMB` packs mounds) paired with `fast-surface-nets` trimesh colliders, static prop and building colliders, and a BeamNG-style material/load solver (`Concrete`, `Timber`, `Steel`, `StuccoBrick`, `Glass`, `ScrapSheet`). Removing or smashing ground-floor supports (`[V]` or `[LMB]`) or excavating foundation corners makes upper building bays visibly sag, tilt, detach, dent vertices on collision, and shatter into tumbling physics debris. Press `[T]` to toss real deformable physical items.
- **Walk-In Interiors and Deconstruction (`interiors.rs`)**: All six building types (`EuroTenement`, `BrutalistBlock`, `AsterholmVilla`, `SlumShanty`, `OldHouse`, `VegabBarracks`) generate hollow walk-in ground floors with modular wall panels, window walls, door frames, interior partitions, beds, stoves, lockers, shelves, and work tables. You can search containers (`F`), rest or warm up, place interior blueprints, and tear down pieces (`V`) synced across multiplayer chunks.
- **Pre-Player Life History, Home Quarters, and Physical Maps (`character.rs`)**: New citizens roll an adult age (`22..=52`), customizable skeleton proportions and look attributes, a district home address (`home_pos`, `home_label`), and background-based map access (`No Physical Map`, `RegionalMap`, or `VegabSurveyMap`). Lower-class citizens start with lived memory of their block and have to craft (`1 Cloth + 1 Timber`) or loot a `RegionalMap` to chart wider areas.
- **Autonomous NPCs and Reactive Portraits (`npc.rs` + `faces.rs`)**: Lore NPCs patrol their sectors, shelter indoors during Mörker or storms, carry lanterns, stop and turn toward you when speaking (`F`), and show a reactive painted portrait that tracks your cursor, blinks, changes expression, and animates speech.
- **Zero-PII 12-Word Accounts and Private Admin App (`tetra-admin`)**: Accounts use a local 12-word recovery phrase (`data/local_identity.txt` on desktop, `localStorage` on web) hashed locally with SHA-256. Public `/admin` HTTP routes are disabled; server administration runs over an isolated SSH tunnel in `tetra-admin`, protected by Windows DPAPI and per-request Ed25519 + nonce signatures.
- **Live Shard Telemetry Dashboard (`/api/status` + `web/`)**: Rate-limited public JSON endpoint exposing live Tetra clock, weather, 4-face temperatures, NPC counts/districts, coordinate-free world ops, and Windows client SHA-256 metadata for the status page at `web/index.html`.

## Quickstart (Local)

Start the authoritative server:

```bash
cargo run -p tetra-server
```

Start the native desktop client in another terminal:

```bash
cargo run -p tetra-client
```

For a second player on the same machine:

```bash
TETRA_PLAYER_NAME="Astrid Holm" cargo run -p tetra-client
```

## Controls (SCUM Scheme)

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
- `crates/tetra-worldgen`: Deterministic geomorphology (`biomes.rs`), districts (`districts.rs`), volumetric SDF caves (`sdf.rs`), and modular walk-in interiors (`interiors.rs`).
- `crates/tetra-sim`: Character backstory/home roller, spawn gating, SCUM metabolism, NPC patrol/conversation state machine, shallow water sim, spatial radiation, modular deconstruction, Node-Beam structural load solver (`structural.rs`), and industrial automation ticks.
- `crates/tetra-server`: Axum WebSocket server, `10 Hz` simulation loop, `12s` industrial tick, SQLite WAL persistence, static WebUI hosting, `/api/status` public telemetry (`status.rs`), and private loopback admin listener (`TETRA_ADMIN_BIND`).
- `crates/tetra-client`: Bevy `0.15.3` + `avian3d` + `bevy_egui` 3D desktop and WASM client, articulated humanoid rigs, live soft-body mesh deformation & collapsing building physics (`deform.rs`), reactive NPC portraits, and fog-of-war map UI.
- `crates/tetra-admin`: Local desktop operator tool sealed with Windows DPAPI + Ed25519 signing over an isolated SSH tunnel.
- `docs/`: [LORE-COMPENDIUM.md](docs/LORE-COMPENDIUM.md), [ASSET-SPEC.md](docs/ASSET-SPEC.md), [LORE-AND-DESIGN.md](docs/LORE-AND-DESIGN.md), and [COMMUNITY-LORE.md](docs/COMMUNITY-LORE.md) (alongside [CONTRIBUTING.md](CONTRIBUTING.md), [ROADMAP.md](ROADMAP.md), and [CREDITS.md](CREDITS.md)).
- `web/`: Public landing page and live shard telemetry frontend (`index.html`, `assets/shard-status.js`, `assets/styles.css`).
- `deploy/`: Systemd unit, Docker Compose, Caddyfile, and SteamPipe templates under `deploy/steam/` (pending Jeffiot's licensing sign-off).

## Licensing and Attribution

- **Code**: GNU AGPLv3 ([LICENSE-CODE](LICENSE-CODE))
- **World lore and derived artwork**: Creative Commons Attribution-NonCommercial 4.0 International ([LICENSE-CONTENT](LICENSE-CONTENT))
- **Canon and artist credits**: [CREDITS.md](CREDITS.md)
