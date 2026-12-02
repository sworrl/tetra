use std::collections::HashMap;
use tetra_core::{
    BlueprintTarget, ChunkCoord, ChunkDelta, ChunkEdit, Face, Inventory, ItemKind, StructureKind,
    TerrainDeform, VoxelOp, CHUNK_SIZE,
};
use tetra_worldgen::{sample_world_sdf, tile_hash, PropKind, StrataKind, WorldGenerator};

/// Applies a structure/mineral edit to a chunk delta.
/// Returns `Ok(true)` if a Vilhaelmite vein was depleted and global reserves should decrement.
pub fn apply_edit(delta: &mut ChunkDelta, edit: ChunkEdit) -> Result<bool, String> {
    if edit.lx as usize >= CHUNK_SIZE || edit.lz as usize >= CHUNK_SIZE {
        return Err("Tile coordinates out of chunk bounds".into());
    }

    let existing_idx = delta
        .edits
        .iter()
        .position(|e| e.lx == edit.lx && e.lz == edit.lz);

    if let Some(idx) = existing_idx {
        if matches!(delta.edits[idx].kind, StructureKind::MinedVilhaelmite)
            && matches!(edit.kind, StructureKind::MinedVilhaelmite)
        {
            return Err("Vein already depleted".into());
        }
        let mined_vein = matches!(edit.kind, StructureKind::MinedVilhaelmite);
        delta.edits[idx] = edit;
        delta.version += 1;
        return Ok(mined_vein);
    }

    let mined_vein = matches!(edit.kind, StructureKind::MinedVilhaelmite);
    delta.edits.push(edit);
    delta.version += 1;
    Ok(mined_vein)
}

/// Applies a deformable terrain dig (`dh < 0`) or earthwork raise (`dh > 0`) to a tile.
/// Returns `(updated_deform, mined_loot, silent_rad_dose_msv)`.
pub fn apply_terrain_deform(
    delta: &mut ChunkDelta,
    lx: u8,
    lz: u8,
    dh: f32,
) -> Result<(TerrainDeform, Vec<(ItemKind, u32)>, f32), String> {
    if lx as usize >= CHUNK_SIZE || lz as usize >= CHUNK_SIZE {
        return Err("Tile coordinates out of chunk bounds".into());
    }
    if !dh.is_finite() || dh.abs() > 3.0 || dh.abs() < 0.05 {
        return Err("Invalid terrain delta step".into());
    }

    let existing = delta
        .height_deltas
        .iter_mut()
        .find(|d| d.lx == lx && d.lz == lz);

    let new_dh;
    let dug_rock;
    if let Some(entry) = existing {
        new_dh = (entry.dh + dh).clamp(-12.0, 12.0);
        entry.dh = new_dh;
        if dh < 0.0 && new_dh <= -1.0 {
            entry.dug_rock = true;
        }
        dug_rock = entry.dug_rock;
    } else {
        new_dh = dh.clamp(-12.0, 12.0);
        dug_rock = dh < 0.0 && new_dh <= -1.0;
        delta.height_deltas.push(TerrainDeform {
            lx,
            lz,
            dh: new_dh,
            dug_rock,
        });
    }

    delta.version += 1;

    let mut loot = Vec::new();
    let mut rad_dose = 0.0;
    if dh < 0.0 {
        loot.push((ItemKind::ScrapRock, 1));
        let h = tile_hash(delta.version, delta.coord.face, lx as i32, lz as i32);
        if h % 5 == 0 {
            loot.push((ItemKind::ScrapMetal, 1));
        }
        if (delta.coord.face == Face::Chasma && new_dh <= -1.0 && h % 6 == 0)
            || (new_dh <= -3.5 && h % 14 == 0)
        {
            loot.push((ItemKind::RawVilhaelmite, 1));
            rad_dose = 4.5;
        }
    }

    Ok((
        TerrainDeform {
            lx,
            lz,
            dh: new_dh,
            dug_rock,
        },
        loot,
        rad_dose,
    ))
}

/// Applies a true 3D volumetric carve (`strength < 0`) or solid mound (`strength > 0`) operation.
pub fn apply_voxel_op(
    delta: &mut ChunkDelta,
    op: VoxelOp,
    gen: &WorldGenerator,
) -> Result<(Vec<(ItemKind, u32)>, f32, String), String> {
    if !op.x.is_finite()
        || !op.y.is_finite()
        || !op.z.is_finite()
        || !op.radius.is_finite()
        || !(0.5..=3.2).contains(&op.radius)
        || op.strength.abs() < 0.05
    {
        return Err("Invalid 3D voxel edit operation.".into());
    }

    // Deduplicate very close redundant ops to bound chunk delta growth
    if let Some(last) = delta.voxel_ops.last() {
        let dist_sq = (last.x - op.x).powi(2) + (last.y - op.y).powi(2) + (last.z - op.z).powi(2);
        if dist_sq < 0.12 && (last.strength * op.strength) > 0.0 {
            return Err("Already excavated at that exact spot.".into());
        }
    }

    let (_, strata) = sample_world_sdf(gen, delta.coord.face, op.x, op.y, op.z, &delta.voxel_ops);
    if delta.voxel_ops.len() >= 512 {
        delta.voxel_ops.remove(0);
    }
    delta.voxel_ops.push(op);
    delta.version += 1;

    let mut loot = Vec::new();
    let mut rad_dose = 0.0;
    let msg;

    if op.strength < 0.0 {
        loot.push((ItemKind::ScrapRock, 1));
        let h = tile_hash(delta.version, delta.coord.face, op.x as i32, op.z as i32);
        match strata {
            StrataKind::BuriedVilhaelmite => {
                loot.push((ItemKind::RawVilhaelmite, 1));
                rad_dose = 5.5;
                msg = "Excavated buried Vilhaelmite seam (+1 Raw Vilhaelmite, +1 Scrap Rock).".into();
            }
            StrataKind::DeepBasalt | StrataKind::SandstoneSlate => {
                if h % 4 == 0 {
                    loot.push((ItemKind::ScrapMetal, 1));
                    msg = "Carved slate/basalt (+1 Scrap Rock, +1 Scrap Metal).".into();
                } else {
                    msg = "Carved bedrock tunnel (+1 Scrap Rock).".into();
                }
            }
            _ => {
                msg = "Excavated earth (+1 Scrap Rock).".into();
            }
        }
    } else {
        msg = "Packed solid earthwork mound.".into();
    }

    Ok((loot, rad_dose, msg))
}

/// SCUM-style blueprint feeding & Tiberian Sun auto-miner / refinery hopper collection.
pub fn advance_blueprint_or_collect(
    delta: &mut ChunkDelta,
    lx: u8,
    lz: u8,
    inv: &mut Inventory,
) -> Result<(ChunkEdit, String), String> {
    let idx = delta
        .edits
        .iter()
        .position(|e| e.lx == lx && e.lz == lz)
        .ok_or_else(|| "No build site or industrial rig on that tile.".to_string())?;

    let author = delta.edits[idx].author.clone();
    let msg: String;

    match &mut delta.edits[idx].kind {
        StructureKind::Blueprint {
            target,
            added,
            required,
            yaw_deg,
        } => {
            let prefer_metal = matches!(
                target,
                BlueprintTarget::VilhaelmiteGenerator
                    | BlueprintTarget::AutoMiner
                    | BlueprintTarget::OreRefinery
                    | BlueprintTarget::LanternPost
                    | BlueprintTarget::MetalLocker
            );
            let order = if prefer_metal {
                [ItemKind::ScrapMetal, ItemKind::ScrapRock, ItemKind::Timber]
            } else {
                [ItemKind::Timber, ItemKind::ScrapRock, ItemKind::ScrapMetal]
            };
            let mat = order
                .into_iter()
                .find(|k| inv.consume_item(*k, 1))
                .ok_or_else(|| "Need Timber, Scrap Rock, or Scrap Metal to build.".to_string())?;

            *added = (*added).saturating_add(1);
            let cur_added = *added;
            let cur_req = *required;
            let completed_target = *target;
            let cur_yaw = *yaw_deg;

            if cur_added >= cur_req {
                delta.edits[idx].kind = completed_target.into_structure(cur_yaw);
                msg = format!("Completed {} (+1 {}).", completed_target.label(), mat.label());
            } else {
                msg = format!(
                    "Added 1x {} to {} blueprint ({}/{}).",
                    mat.label(),
                    completed_target.label(),
                    cur_added,
                    cur_req
                );
            }
        }
        StructureKind::AutoMiner {
            stored_ore,
            stored_rock,
            ..
        } => {
            let mut got_ore = 0u32;
            let mut got_rock = 0u32;
            while *stored_ore > 0 && inv.add_item(ItemKind::RawVilhaelmite, 1).is_ok() {
                *stored_ore -= 1;
                got_ore += 1;
            }
            while *stored_rock > 0 && inv.add_item(ItemKind::ScrapRock, 1).is_ok() {
                *stored_rock -= 1;
                got_rock += 1;
            }
            if got_ore == 0 && got_rock == 0 {
                if *stored_ore == 0 && *stored_rock == 0 {
                    msg = "Auto-Miner hopper empty (needs nearby generator/refinery power and Chasma/deep ore seam).".into();
                } else {
                    return Err("Pack full: cannot collect Auto-Miner hopper.".into());
                }
            } else {
                msg = format!(
                    "Collected {}x Raw Vilhaelmite, {}x Scrap Rock from Auto-Miner.",
                    got_ore, got_rock
                );
            }
        }
        StructureKind::OreRefinery {
            stored_ore,
            stored_metal,
            ..
        } => {
            let mut got_ore = 0u32;
            let mut got_metal = 0u32;
            while *stored_ore > 0 && inv.add_item(ItemKind::RawVilhaelmite, 1).is_ok() {
                *stored_ore -= 1;
                got_ore += 1;
            }
            while *stored_metal > 0 && inv.add_item(ItemKind::ScrapMetal, 1).is_ok() {
                *stored_metal -= 1;
                got_metal += 1;
            }
            if got_ore == 0 && got_metal == 0 {
                if *stored_ore == 0 && *stored_metal == 0 {
                    msg = "Ore Refinery bins empty (links to active Auto-Miners within 38m).".into();
                } else {
                    return Err("Pack full: cannot collect Ore Refinery bins.".into());
                }
            } else {
                msg = format!(
                    "Collected {}x Scrap Metal, {}x Raw Vilhaelmite from Ore Refinery.",
                    got_metal, got_ore
                );
            }
        }
        _ => {
            return Err("Nothing actionable in this structure.".into());
        }
    }

    delta.version += 1;
    let updated = delta.edits[idx].clone();
    let _ = author;
    Ok((updated, msg))
}

/// Steps Tiberian-Sun-inspired Auto-Miners (powered by Generators/Refineries) and Ore Refineries.
/// Returns `(patched_edits, global_vilhaelmite_depletion)`.
pub fn tick_industrial_automation(
    chunks: &mut HashMap<ChunkCoord, ChunkDelta>,
    gen: &WorldGenerator,
) -> (Vec<(ChunkCoord, ChunkEdit)>, f32) {
    let mut power_hubs: Vec<(Face, f32, f32)> = Vec::new();
    let mut node_coords: HashMap<ChunkCoord, Vec<(f32, f32)>> = HashMap::new();
    let mut dirty_slots: Vec<(ChunkCoord, usize)> = Vec::new();

    for (cc, delta) in chunks.iter() {
        let terrain = gen.generate_chunk(*cc);
        let mut nodes = Vec::new();
        for p in &terrain.props {
            if p.kind == PropKind::VilhaelmiteNode {
                let mined = delta.edits.iter().any(|e| {
                    e.lx == p.lx && e.lz == p.lz && matches!(e.kind, StructureKind::MinedVilhaelmite)
                });
                if !mined {
                    nodes.push(cc.tile_world_center(p.lx, p.lz));
                }
            }
        }
        node_coords.insert(*cc, nodes);

        for edit in &delta.edits {
            if matches!(
                edit.kind,
                StructureKind::VilhaelmiteGenerator { active: true, .. }
                    | StructureKind::OreRefinery { .. }
            ) {
                let (hx, hz) = cc.tile_world_center(edit.lx, edit.lz);
                power_hubs.push((cc.face, hx, hz));
            }
        }
    }

    let mut reserve_used = 0.0f32;
    let mut miner_locations: Vec<(ChunkCoord, usize, Face, f32, f32)> = Vec::new();

    // Pass 1: Auto-Miners extract rock + Vilhaelmite if powered & sitting on productive ground
    let chunk_keys: Vec<ChunkCoord> = chunks.keys().copied().collect();
    for cc in &chunk_keys {
        if let Some(delta) = chunks.get_mut(cc) {
            let has_deep_dig = delta.height_deltas.iter().any(|h| h.dh <= -2.0);
            let local_nodes = node_coords.get(cc).cloned().unwrap_or_default();

            for idx in 0..delta.edits.len() {
                let (lx, lz) = (delta.edits[idx].lx, delta.edits[idx].lz);
                let (mx, mz) = cc.tile_world_center(lx, lz);
                let powered = power_hubs.iter().any(|(pf, px, pz)| {
                    *pf == cc.face && ((px - mx).powi(2) + (pz - mz).powi(2)).sqrt() <= 34.0
                });
                let near_vein = cc.face == Face::Chasma
                    || has_deep_dig
                    || local_nodes
                        .iter()
                        .any(|(nx, nz)| ((nx - mx).powi(2) + (nz - mz).powi(2)).sqrt() <= 18.0);

                if let StructureKind::AutoMiner {
                    active: true,
                    stored_ore,
                    stored_rock,
                    ..
                } = &mut delta.edits[idx].kind
                {
                    miner_locations.push((*cc, idx, cc.face, mx, mz));
                    if powered {
                        let mut changed = false;
                        if *stored_rock < 24 {
                            *stored_rock += 1;
                            changed = true;
                        }
                        if near_vein && *stored_ore < 12 {
                            *stored_ore += 1;
                            reserve_used += 0.008;
                            changed = true;
                        }
                        if changed {
                            delta.version += 1;
                            dirty_slots.push((*cc, idx));
                        }
                    }
                }
            }
        }
    }

    // Pass 2: Ore Refineries pull from nearby Auto-Miners (38m radius) and smelt rock -> ScrapMetal
    let mut refinery_coords: Vec<(ChunkCoord, usize, Face, f32, f32)> = Vec::new();
    for cc in &chunk_keys {
        if let Some(delta) = chunks.get(cc) {
            for (idx, edit) in delta.edits.iter().enumerate() {
                if matches!(edit.kind, StructureKind::OreRefinery { .. }) {
                    let (rx, rz) = cc.tile_world_center(edit.lx, edit.lz);
                    refinery_coords.push((*cc, idx, cc.face, rx, rz));
                }
            }
        }
    }

    for (r_cc, r_idx, r_face, rx, rz) in refinery_coords {
        let mut add_ore = 0u32;
        let mut add_metal = 0u32;

        for (m_cc, m_idx, m_face, mx, mz) in &miner_locations {
            if *m_face != r_face {
                continue;
            }
            if ((mx - rx).powi(2) + (mz - rz).powi(2)).sqrt() > 38.0 {
                continue;
            }
            if let Some(m_delta) = chunks.get_mut(m_cc) {
                if let StructureKind::AutoMiner {
                    stored_ore,
                    stored_rock,
                    ..
                } = &mut m_delta.edits[*m_idx].kind
                {
                    let mut m_changed = false;
                    if *stored_ore >= 1 && add_ore < 4 {
                        *stored_ore -= 1;
                        add_ore += 1;
                        m_changed = true;
                    }
                    if *stored_rock >= 2 && add_metal < 2 {
                        *stored_rock -= 2;
                        add_metal += 1;
                        m_changed = true;
                    }
                    if m_changed {
                        m_delta.version += 1;
                        dirty_slots.push((*m_cc, *m_idx));
                    }
                }
            }
        }

        if add_ore > 0 || add_metal > 0 {
            if let Some(r_delta) = chunks.get_mut(&r_cc) {
                if let StructureKind::OreRefinery {
                    stored_ore,
                    stored_metal,
                    ..
                } = &mut r_delta.edits[r_idx].kind
                {
                    *stored_ore = (*stored_ore + add_ore).min(24);
                    *stored_metal = (*stored_metal + add_metal).min(24);
                    r_delta.version += 1;
                    dirty_slots.push((r_cc, r_idx));
                }
            }
        }
    }

    dirty_slots.sort();
    dirty_slots.dedup();

    let mut patched = Vec::with_capacity(dirty_slots.len());
    for (cc, idx) in dirty_slots {
        if let Some(delta) = chunks.get(&cc) {
            if let Some(edit) = delta.edits.get(idx) {
                patched.push((cc, edit.clone()));
            }
        }
    }

    (patched, reserve_used)
}

/// Deconstructs an existing modular worldgen interior panel or piece of furniture into salvage.
pub fn deconstruct_interior_piece(
    delta: &mut ChunkDelta,
    piece_id: u32,
    piece_label: &str,
    inv: &mut Inventory,
) -> Result<String, String> {
    if piece_id == 0 || piece_label == "Floor Slab" {
        return Err("Cannot dismantle structural floor slab.".into());
    }
    if delta.is_piece_removed(piece_id) {
        return Err("That piece has already been dismantled.".into());
    }

    let loot: &[(ItemKind, u32)] = match piece_label {
        "Wall Panel" => &[(ItemKind::Timber, 2), (ItemKind::ScrapRock, 1)],
        "Window Wall" => &[(ItemKind::Timber, 1), (ItemKind::GlassVial, 1)],
        "Door Frame" => &[(ItemKind::Timber, 2), (ItemKind::ScrapMetal, 1)],
        "Interior Partition" => &[(ItemKind::Timber, 2)],
        "Wooden Shelf" => &[(ItemKind::Timber, 2)],
        "Steel Locker" => &[(ItemKind::ScrapMetal, 2)],
        "Bed Frame" => &[(ItemKind::Timber, 2), (ItemKind::Cloth, 1)],
        "Work Table" => &[(ItemKind::Timber, 2), (ItemKind::ScrapMetal, 1)],
        "Kitchen Counter" => &[(ItemKind::Timber, 1), (ItemKind::ScrapMetal, 1)],
        "Stove / Heater" => &[(ItemKind::ScrapMetal, 3)],
        _ => &[(ItemKind::Timber, 1)],
    };

    delta.removed_pieces.push(piece_id);
    delta.version += 1;

    let mut gained = Vec::new();
    for &(item, qty) in loot {
        if inv.add_item(item, qty).is_ok() {
            gained.push(format!("+{qty} {}", item.label()));
        }
    }
    let summary = if gained.is_empty() {
        "pack full".to_string()
    } else {
        gained.join(", ")
    };
    Ok(format!("Dismantled {piece_label} ({summary})."))
}
