# Tetra Roadmap

## Shipped Foundation (Early Dec 2026)
- Authoritative Rust + SQLite WAL multiplayer server (`10 Hz` sim, `12s` industrial ticks) + private Ed25519/DPAPI admin tool (`tetra-admin`).
- Live shard dashboard (`tetra.falcontechnix.com`) with `/api/status` telemetry and direct `Tetra.exe` download.
- 1:1 apex-north tetrahedral faces (`6,000 m` radius), multi-biome terrain, `Breakthrough Pass`, and `Fjellvik Spire`.
- Volumetric SDF digging/mounding, Zomboid-style modular walk-in building interiors, and BeamNG-style Node-Beam structural sag/collapse (`structural.rs` + `deform.rs`).
- Pre-player life history/home generation, articulated customizable humanoids, and reactive NPC portraits.

## Milestone 1: Playable Alpha (Target: Dec 31, 2026)
Focus: turn the tech prototype into a cohesive playable loop with community art and canon polish.

- [x] **Rust-authoritative → Godot client split (vertical slice)**: Godot `4.8` client joins the Rust server over WebSocket, streams Rust-generated terrain from the new `/api/godot/*` gateway, walks/collides in first person, renders remote players/NPCs and HUD, and ships the first integrated community building quarter (RecloySo).
- [x] **Shard Observatory + fresh Bloom**: Redesigned live dashboard with split-era data, engineering Dev Notes, and a dated Changelog; live server gateway deployed and universe reset to Bloom Year 1, Day 1.
- [ ] **Community `.glb` asset pipeline**: Load custom Tier 1 background building shells and Tier 2 modular walk-in houses/props with working hinged doors (`tetra-client`).
- [ ] **Godot parity pass**: Port inventory/crafting/build UI, dialogue, full hand-built interiors/doors beyond the Walk-In Row, digging/deformation presentation, audio, offline/local play, and server-validated movement from the Bevy baseline in small slices.
- [ ] **Countdown timekeeping pass**: Update HUD + live site clock to show Bloom/Mörker countdown hours (`8,760h` / `17,520h`) and place public municipal countdown clocks in `Lower Third` and `Molstadt Plaza`.
- [ ] **Tightened 20-minute survival loop**: Balance loot tables, recipe chains, hypothermia/heatstroke/Achronia pacing, and clear onboarding cues from a citizen's starting home.
- [ ] **Saint perks & Achronia effects**: Tie real traits/faction reactions to Saints and add subtle perceptual symptoms ("brain scramblage") at higher Achronia stages.
- [ ] **First audio pass**: Wind/Mörker ambience, clunk-lights, footsteps, mining/deconstruction, and structural collapse SFX.
- [ ] **Multiplayer & physics polish**: Verify smooth slope/sprint movement, player-to-player sync, and crash-free playtest sessions on the public shard.

## Milestone 2: Post-Alpha Expansion (2027)
- [ ] **VEGAB rail & drivable/rideable logistics**: Ore haulers along the rail corridor into `Breakthrough Pass`.
- [ ] **Deeper NPC schedules & faction quests**: 24/7 Bloom staggered citizen routines vs Mörker curfew shifts, trade/contract jobs, and `TTV` broadcast events.
- [ ] **Perata & Neder exploration**: Sub-zero survival gear, distinct architecture, and cross-face expeditions.
- [x] **Browser (WebGL2) playtest build**: Godot 4.8 `gl_compatibility` export live at `/play/` with the water/rail/Walk-In world slice (81-chunk radius, origin-derived WSS). The legacy Bevy WebGL2 build stays at `/play-legacy/`.
