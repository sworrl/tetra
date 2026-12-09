# Tetra Lore & Game Design Notes

Reference canon: [jeffiot.net/tetra](https://jeffiot.net/tetra)

This document tracks what the codebase already models vs open lore/design questions where community feedback directly shapes the game before the New Year alpha.

## What Is Already Built in Code

- **1:1 Apex-North Geometry (`tetra-core`, `tetra-worldgen`)**: Four triangular faces (`Innangaard`, `Chasma`, `Perata`, `Neder`) at `6,000 m` face radius pointing north (`(0, +12,000 m)`) with an `850 m` edge mountain rim and `Breakthrough Pass` linking `Innangaard` and `Chasma`.
- **Seasons & Clock (`clock.rs`)**: `365` Bloom days (`8,760` hours of unbroken daylight) and `730` Mörker days (`17,520` hours of darkness), with municipal generator `clunk_lights_on` toggles during Mörker.
- **Districts (`districts.rs`)**: `The Peak`, `Asterholm`, `Molstadt`, `Lower Third`, `Fjellvik Spire` (quarry + cableway), `VEGAB Rail`, `Desert Highway`, `Breakthrough Pass`, and `Chasma` mining compounds.
- **Characters & Background (`rpg.rs`, `character.rs`)**: Social class (`Slums`, `LowerWorking`, `Middle`, `Upper`, `AsterholmFringe`), starting home quarters, lived map coverage (`No Physical Map`, `RegionalMap`, `VegabSurveyMap`), Saints (`Milena`, `Phobos`, `Vlad`, `Valeda`, `Unassigned`, `TheFifth`), and `VaagiStatus` (`None`, `Latent`, `Valder`).
- **Survival & Physics (`metabolism.rs`, `structural.rs`, `deform.rs`)**: Hunger, hydration, core temperature, stamina, Vilhälmite radiation -> Achronia stages, voxel digging/mounding, walk-in building deconstruction, and Node-Beam structural collapse.

## Open Design & Lore Questions

### 1. Timekeeping & Daily Rhythm Without Sunset
Community ideas already raised on Discord:
- Counting down remaining hours to the next season shift (`8,760h -> 0` in Bloom; `17,520h -> 0` in Mörker) instead of standard `Day 1 / Day 2` dates.
- Big public countdown clock monoliths in `Lower Third` / `Molstadt Plaza`.
- `TTV` broadcast cutoffs and `VEGAB` shift sirens enforcing artificial "days" during endless light/dark.
- **Open ask**: How do citizens verbally schedule things in-world (e.g. NPC dialogue lines), and what hours should `clunk lights` + `TTV` curfews flip?

### 2. Forn-Fem Saints & TTRPG Alignment Mapping
The `#tetra-forum` TTRPG thread suggested using a `d4` + 4 core stats + Saints as Pathfinder-style alignments.
- **Open ask**: If we define concrete modifiers for each Saint (`Milena`, `Phobos`, `Vlad`, `Valeda`, `Unassigned`, `TheFifth`) across survival, crafting, NPC disposition, and Vaagi affinity, what fits canon best without turning it into fantasy magic?

### 3. Vilhälmite Poisoning & Achronia ("Brain Scramblage")
Right now Achronia stage `1+` drains health/stamina and tints the viewport border.
- **Open ask**: What should mild vs severe Achronia actually do to the player? Ideas on the table: subtle compass/countdown hallucination glitches, corrupted NPC text lines, false footsteps/shadows during Mörker, or unstable latent `Vaagi` surges.

### 4. Pre-Jan-1 Playable Alpha Loop
What does a new player do in their first 20 minutes on the shard?
- Target loop to tighten before Dec 31:
  1. Roll/spawn at your citizen home with background gear/map state.
  2. Scavenge buildings & talk to sector NPCs to orient yourself and craft/find a map + tools.
  3. Head toward `Breakthrough Pass` / `Chasma` or build up a shelter against cold/heat and Achronia.
  4. Haul refined Vilhälmite or salvage back to `Molstadt` / `VEGAB` drop-offs.
- **Open ask**: What progression gates, crafting bottlenecks, or faction tensions make that 20-minute loop feel unmistakably like Tetra instead of a generic survival sandbox?

### 5. Architectural & Visual Canon Checks
- `Innangaard`: European stucco/concrete blocks (`Molstadt`), Swedish signage/names, wide empty desert highways, shanties welded in `Lower Third`.
- `Chasma`: red rock craters, oil-rig style `VEGAB` barracks, floodlights, heavy pipes/rails.
- **Open ask**: Which specific landmarks from `jeffiot.net/tetra` are missing or inaccurate right now?
