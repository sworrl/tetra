# Tetra 3D & 2D Asset Spec

Primary target engine: **Godot `4.8`** (`1 unit = 1 meter`). The original **Bevy `0.15.3` + Avian3D** client is still supported during migration.

Godot imports the exported `.glb` directly; it does not open `.blend` files at runtime. Keep Blender as the editable source and export one building/assembly per `.glb` (or clearly named child nodes for doors and other moving parts).

## Global 3D Rules

- **Format**: `.glb` (glTF 2.0 binary) preferred. Blender `.blend` source files are welcome alongside the exported `.glb`.
- **Scale & orientation**: `1.0` unit = `1.0` meter. `+Y` up, `-Z` forward, `+X` right.
- **Origin**: Bottom-center at `(0, 0, 0)` on the floor/ground plane (`Y = 0` sits flush on terrain/slab). Doors are the exception: put their pivot on the hinge edge at floor height (`Y = 0`).
- **Transforms**: Apply rotation and scale (`Ctrl+A` in Blender) before exporting so nodes import at `1.0, 1.0, 1.0`.
- **Materials**: Standard PBR (`BaseColor`, `Roughness`, `Metallic`, optional `Normal`). Low-res flat/palette textures or vertex colors work great and keep downloads small.
- **Excluded canon art**: Never use `X`-marked images from `jeffiot.net/tetra` as textures or 1:1 copies.

## Two Building Tiers (Both Needed)

### Tier 1: Distant / Background Shells
Used for skyline density, distant `Molstadt` blocks, `Lower Third` shanties, and background structures players do not enter:
- **Poly budget**: `200 - 1,200` triangles per building shell.
- **Geometry**: Closed outer shell, no interior rooms, painted/extruded shallow window recesses (solid faces, no glass/hollow backs needed).
- **Texture**: Shared color palette or `256x256` / `512x512` tiled stucco/concrete/brick trim sheet.

### Tier 2: Modular Walk-In Buildings & Interiors
Used for playable buildings where players walk inside, loot furniture, break walls (`[V]`), or collapse supports with `structural.rs`:
- **Story height**: `3.2 m` floor-to-ceiling (`0.25 m` slab thickness).
- **Doorway opening**: Minimum `1.1 m` wide x `2.2 m` tall so the player capsule (`~0.7 m` diameter, `1.8 m` tall) walks cleanly through without snagging.
- **Grid snap**: Keep modular wall panels in `2.0 m` or `4.0 m` widths (`0.2 m` wall thickness) so pieces align with the procedural floor slab and Node-Beam collapse system (`BuildingStructuralRoot` / `BuildingUpperSection`).
- **Doors**: Export the door frame as part of the wall/frame piece, and export the door **leaf** as a separate `.glb` (or named child node `DoorLeaf_Hinge`) with its origin at the hinge edge so code can swing it open/closed.
- **Windows**: Open frame cutout; separate thin glass pane mesh optional (`Glass` breaks first in the structural solver).
- **Poly budget**: `1,500 - 6,000` triangles for a whole multi-part building assembly.

## Props, Furniture & Characters

- **Furniture / interactables** (separate `.glb` per item, origin at bottom-center):
  - `bed_cot.glb`, `stove_heater.glb`, `locker_metal.glb`, `shelf_wood.glb`, `worktable.glb`, `chair_wood.glb`, `ttv_set.glb`, `countdown_clock_pillar.glb` (`~3.5 m` tall public Mörker countdown clock for slums/plazas).
- **Tools / world items**: `pickaxe.glb`, `lantern.glb`, `canteen.glb`, `vilhaelmite_shard.glb`, `ore_crate.glb`, `generator.glb`.
- **Wearables / character parts**: Average citizen standing height is `1.75 m` (`models.rs`). Keep coats, backpacks, helmets, and heads centered around a neutral T/A-pose or attach-point origin.

## 2D Assets & Audio

- **2D Icons / Sprites**: Square PNG (`128x128` or `256x256`), transparent background.
- **Posters / Signage**: `256x512` or `512x512` PNG (`VEGAB`, `MEGAB`, `TTV`, `Molstadt`, `Forn-Fem`).
- **Audio**: `.ogg` (preferred for Godot) or `.wav`, `44.1 kHz` or `48 kHz`, mono for 3D world SFX and stereo for ambient loops, normalized around `-14 LUFS` / `-3 dB` peak so nothing clips.

## Repo Folder Target

- `assets/models/buildings/shells/` (Tier 1 background buildings)
- `assets/models/buildings/modular/` (Tier 2 walls, frames, hinged doors, roofs)
- `assets/models/props/` (furniture, clocks, tools, industrial rigs)
- `assets/audio/` (`ambient/`, `sfx/`)
- `assets/sprites/` (UI/world 2D textures & posters)

## Accepted Community Pack

The first integrated community submission is the **RecloySo** low-poly building pack. Original `.blend` files are archived under `assets/source/submissions/recloyso/`; curated runtime `.glb`s, their manifest, and the new quarter layout are in `godot/assets/models/buildings/recloyso/`. See `docs/SUBMISSIONS.md` for provenance, per-asset exports, and regeneration commands. Submitting `.blend` plus `.glb` is preferred, but the repository's `tools/blender/` scripts can export the next pack from Blender sources.
