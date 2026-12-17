# Contributing to Tetra

Tetra is an open-source survival game, logistics sim, and multiplayer RPG set on Jeffiot's Tetrahedron ([jeffiot.net/tetra](https://jeffiot.net/tetra)). The authoritative server, worldgen, shared simulation, and persistence are Rust; the primary player client is Godot `4.8` (GDScript), with the original Bevy `0.15.3` client kept in-tree while features are ported. The goal is to reach a solid playable alpha before January 1, 2027.

Most of what the project needs right now does **not** require writing Rust.

- Open tasks and roles: [Help Wanted Issues](https://github.com/sworrl/tetra/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
- 3D/2D model guidelines: [docs/ASSET-SPEC.md](docs/ASSET-SPEC.md)
- Rust/Godot split and gateway contract: [docs/GODOT-ARCHITECTURE.md](docs/GODOT-ARCHITECTURE.md)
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

### 6. Rust / Networking Developers
- Own the authoritative server, worldgen, simulation, and the `/api/godot/*` gateway in `crates/`.
- Harden movement to server-validated intents, add gameplay commands to the gateway, and keep the Bevy/WASM client compiling.

### 7. Godot / GDScript Developers
- Port Bevy-client gameplay slices into `godot/`: inventory/crafting UI, hinged doors and interiors, mining/deformation presentation, dialogue, and audio.
- Improve terrain streaming, interpolation, character presentation, and waterfront/weather visuals without moving simulation rules into GDScript.
- See [godot/README.md](godot/README.md) for the runnable slice and CLI test flags.

### 8. Playtesters & Bug Hunters
- Run the Godot client against a local or live shard, or download the legacy `Tetra.exe` from [tetra.falcontechnix.com](https://tetra.falcontechnix.com). Try to break movement, terrain collision, multiplayer sync, and the new RecloySo Quarter, then file a bug report.

## How to Submit Work

- **Not a Git user**: Open a [GitHub Issue](https://github.com/sworrl/tetra/issues/new/choose) with links/attachments (or reply/DM in the `#tetra-forum` thread on Jeffiot's Discord), and I'll integrate it and add you to [CREDITS.md](CREDITS.md).
- **Pull requests**: Fork the repo, run `cargo test --workspace` for Rust changes, validate Godot scripts with Godot `4.8`, and target `main`. Blender source files are welcome alongside exported `.glb`s; see [docs/SUBMISSIONS.md](docs/SUBMISSIONS.md) for how the first community pack was handled.

## Licensing and Attribution Rules

- **Code**: All Rust engine, client, server, and simulation code is licensed under GNU AGPLv3 ([LICENSE-CODE](LICENSE-CODE)).
- **Lore and derived artwork**: Follows Jeffiot's **CC BY-NC 4.0** terms ([LICENSE-CONTENT](LICENSE-CONTENT)) with explicit credit in [CREDITS.md](CREDITS.md).
- **Strict exclusion**: Do **NOT** copy, trace, or upload reference images stamped with the exclusion mark (`X`) on `jeffiot.net/tetra`. Only contribute original work or properly licensed CC BY-NC / CC0 assets.
