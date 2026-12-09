# Contributing to Tetra

Tetra is an open-source survival game, logistics sim, and multiplayer RPG set on Jeffiot's Tetrahedron ([jeffiot.net/tetra](https://jeffiot.net/tetra)). The core client, server, worldgen, and simulation run in Rust (Bevy `0.15.3`, Avian3D physics, `fast-surface-nets`, SQLite WAL), and the goal is to reach a solid playable alpha before January 1, 2027.

Most of what the project needs right now does **not** require writing Rust.

- Open tasks and roles: [Help Wanted Issues](https://github.com/sworrl/tetra/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
- 3D/2D model guidelines: [docs/ASSET-SPEC.md](docs/ASSET-SPEC.md)
- Open lore & gameplay questions: [docs/LORE-AND-DESIGN.md](docs/LORE-AND-DESIGN.md)
- Pre-New-Year milestone plan: [ROADMAP.md](ROADMAP.md)

## How to Help (No Coding Required)

### 1. 3D Modeling & Environment Art
Right now buildings and props are mostly procedural geometry. We need real meshes in `.glb` format (`1 unit = 1 meter`):
- **Distant / background shells**: Low-poly building exteriors (`200-1,200` tris) for `Molstadt`, `Lower Third`, and `Asterholm` skyline blocks.
- **Modular walk-in houses & interiors**: Hollow buildings with hinged doors, window frames, partition walls, and props (beds, stoves, lockers, shelves, worktables, TTV sets, public countdown clocks) that hook into our deconstruction and structural collapse system.
- **Vehicles & VEGAB props**: Ore carts, rail cars, generator units, auto-miner rigs, survival clutter.

See [docs/ASSET-SPEC.md](docs/ASSET-SPEC.md) for scale, pivot, and collision rules.

### 2. 2D Art, Portraits & World Signage
- Expressive NPC portrait sets / variations compatible with our reactive portrait shader/renderer (`faces.rs`).
- Inventory / BCU icons (`sprites/`), map markers, and worn concrete posters (`VEGAB`, `MEGAB`, `TTV`, `Forn-Fem` Saint emblems).

### 3. Game Design & Survival Loop
- Help lock down a tight pre-New-Year playable alpha loop: spawning into a quarter, scavenging/mining, surviving weather/Vilhälmite/Achronia, interacting with NPCs, and hauling or building.
- Help turn community TTRPG ideas (Saints as alignments, `d4` stat/skill scaling, Achronia "brain scramblage") into clean rules in [docs/LORE-AND-DESIGN.md](docs/LORE-AND-DESIGN.md).

### 4. Lore Checking & Canon Audit
- Spot-check our current districts, names, weather, Bloom (`365` days / `8,760h`) and Mörker (`730` days / `17,520h`) timekeeping, Forn-Fem Saints, Vaagi rules, and VEGAB operations against [jeffiot.net/tetra](https://jeffiot.net/tetra).
- Open an issue with corrections, missing landmarks, or Swedish/European Molstadt architectural details.

### 5. Audio & Sound Design
- Ambient wind, Mörker generator hum, municipal clunk-lights snapping on, footsteps by material, pickaxe/mining, structural creaking/collapse, and TTV radio static.

### 6. Rust / Bevy / Networking Developers
- Wire community `.glb` loading (`crates/tetra-client`) and hinged door opening/colliders.
- Profile terrain/mesh chunk streaming, improve multiplayer sync, and help test the `wasm32` web build.

### 7. Playtesters & Bug Hunters
- Download `Tetra.exe` from [tetra.falcontechnix.com](https://tetra.falcontechnix.com), join the live shard, try to break physics/interiors/multiplayer, and file a bug report.

## How to Submit Work

- **Not a Git user**: Open a [GitHub Issue](https://github.com/sworrl/tetra/issues/new/choose) with links/attachments (or reply/DM in the `#tetra-forum` thread on Jeffiot's Discord), and I'll integrate it and add you to [CREDITS.md](CREDITS.md).
- **Pull requests**: Fork the repo, run `cargo test --workspace` for Rust changes, and target `main`.

## Licensing and Attribution Rules

- **Code**: All Rust engine, client, server, and simulation code is licensed under GNU AGPLv3 ([LICENSE-CODE](LICENSE-CODE)).
- **Lore and derived artwork**: Follows Jeffiot's **CC BY-NC 4.0** terms ([LICENSE-CONTENT](LICENSE-CONTENT)) with explicit credit in [CREDITS.md](CREDITS.md).
- **Strict exclusion**: Do **NOT** copy, trace, or upload reference images stamped with the exclusion mark (`X`) on `jeffiot.net/tetra`. Only contribute original work or properly licensed CC BY-NC / CC0 assets.
