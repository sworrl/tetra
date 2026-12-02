use tetra_core::{recipe_def, CharacterSheet, ItemKind, Metabolism, RecipeId, StationKind};

/// Crafts a recipe using Zomboid tool checks, skill gates, station checks, and ingredient consumption.
pub fn craft_recipe(
    character: &mut CharacterSheet,
    recipe: RecipeId,
    has_heat_source: bool,
    has_workbench: bool,
) -> Result<String, String> {
    let def = recipe_def(recipe);

    if character.skills.alchemy < def.req_alchemy {
        return Err(format!(
            "Requires Alchemy {} (have {})",
            def.req_alchemy, character.skills.alchemy
        ));
    }
    if character.skills.mechanics < def.req_mechanics {
        return Err(format!(
            "Requires Mechanics {} (have {})",
            def.req_mechanics, character.skills.mechanics
        ));
    }
    if character.skills.survival < def.req_survival {
        return Err(format!(
            "Requires Survival {} (have {})",
            def.req_survival, character.skills.survival
        ));
    }

    match def.station {
        StationKind::None => {}
        StationKind::HeatSource if !has_heat_source => {
            return Err("Requires a nearby active generator or heat source".into());
        }
        StationKind::Workbench if !has_workbench => {
            return Err("Requires a nearby workbench".into());
        }
        _ => {}
    }

    for &tool in def.tools_required {
        if !character.inventory.has_working_tool(tool) {
            return Err(format!("Requires working {}", tool.label()));
        }
    }

    for &(item, qty) in def.inputs {
        if character.inventory.count(item) < qty {
            return Err(format!("Missing {}x {}", qty, item.label()));
        }
    }

    for &(item, qty) in def.inputs {
        character.inventory.consume_item(item, qty);
    }
    for &tool in def.tools_required {
        character.inventory.degrade_tool(tool, 0.03);
    }

    let (out_item, out_qty) = def.output;
    character.inventory.add_item(out_item, out_qty)?;

    character.xp += def.xp_reward;
    let next_threshold = character.level * 120;
    let mut leveled = false;
    if character.xp >= next_threshold {
        character.level += 1;
        character.skills.alchemy = (character.skills.alchemy + 3).min(100);
        character.skills.mechanics = (character.skills.mechanics + 3).min(100);
        character.skills.survival = (character.skills.survival + 3).min(100);
        leveled = true;
    }

    if leveled {
        Ok(format!(
            "Crafted {}x {}. Level {} reached.",
            out_qty,
            out_item.label(),
            character.level
        ))
    } else {
        Ok(format!("Crafted {}x {}.", out_qty, out_item.label()))
    }
}

/// Consumes one dose/unit of a food, water, bandage, or lore alchemy tincture.
pub fn use_item(character: &mut CharacterSheet, item: ItemKind) -> Result<Vec<String>, String> {
    if !character.metabolism.alive {
        return Err("Character is dead".into());
    }

    if item == ItemKind::FieldBandage {
        if character.inventory.take_consumable_dose(item).is_none() {
            return Err("No Field Bandage in pack".into());
        }
        character.metabolism.health = (character.metabolism.health + 22.0).min(100.0);
        character.metabolism.blood_ml = (character.metabolism.blood_ml + 350.0).min(5000.0);
        return Ok(vec!["Applied Field Bandage (+22 HP).".into()]);
    }

    let profile = item
        .nutrition()
        .ok_or_else(|| format!("{} cannot be consumed directly", item.label()))?;

    let (freshness, _) = character
        .inventory
        .take_consumable_dose(item)
        .ok_or_else(|| format!("No {} in pack", item.label()))?;

    let mut logs = Vec::new();
    let meta = &mut character.metabolism;
    let fresh_mult = freshness.unwrap_or(1.0);

    meta.kcal_in_today += profile.kcal * fresh_mult;
    meta.stomach_pct = (meta.stomach_pct + profile.volume_pct).min(100.0);
    meta.stomach_kcal += profile.kcal * fresh_mult;
    meta.stomach_water_ml += profile.water_ml;
    meta.stomach_protein_g += profile.protein_g * fresh_mult;
    meta.stomach_carbs_g += profile.carbs_g * fresh_mult;
    meta.stomach_fat_g += profile.fat_g * fresh_mult;

    meta.sodium_pct = (meta.sodium_pct + profile.sodium).min(100.0);
    meta.potassium_pct = (meta.potassium_pct + profile.potassium).min(100.0);
    meta.vitamin_c_pct = (meta.vitamin_c_pct + profile.vit_c * fresh_mult).min(100.0);
    meta.vitamin_d_pct = (meta.vitamin_d_pct + profile.vit_d * fresh_mult).min(100.0);
    meta.core_temp_c = (meta.core_temp_c + profile.temp_delta_c).clamp(32.0, 42.0);
    meta.heart_rate_bpm = (meta.heart_rate_bpm + profile.stimulant_bpm).min(190.0);
    meta.toxin_load += profile.toxin;

    if fresh_mult < 0.35 {
        meta.toxin_load += 16.0;
        logs.push(format!(
            "Consumed spoiled {} (toxin load increased).",
            item.label()
        ));
    } else {
        logs.push(format!("Consumed {}.", item.label()));
    }

    if profile.rad_clear_msv > 0.0 {
        let alchemy_bonus = 1.0 + (character.skills.alchemy as f32 / 100.0);
        let cleared = profile.rad_clear_msv * alchemy_bonus;
        meta.radiation_msv = (meta.radiation_msv - cleared).max(0.0);
        logs.push("Chelation flush eased a dull metallic headache.".into());
    }

    if item == ItemKind::VilhaelmiteElixir {
        meta.sleep_debt_pct = (meta.sleep_debt_pct - 45.0).max(0.0);
        meta.stamina_pct = 100.0;
        meta.health = (meta.health + 15.0).min(100.0);
        meta.radiation_msv += 28.0;
        logs.push("Vilhaelmite Elixir kicked in: pulse racing, vision sharp.".into());
    }

    Ok(logs)
}

pub fn relieve_metabolism(meta: &mut Metabolism) -> Vec<String> {
    let mut logs = Vec::new();
    if meta.bladder_pct > 15.0 || meta.bowel_pct > 15.0 {
        meta.bladder_pct = 0.0;
        meta.bowel_pct = 0.0;
        logs.push("Relieved bladder and bowels.".into());
    } else {
        logs.push("No need to relieve right now.".into());
    }
    logs
}
