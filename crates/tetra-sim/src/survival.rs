use tetra_core::{
    ActivityLevel, Attributes, EncumbranceTier, Metabolism, Season, TraitKind, WeatherKind,
};

#[derive(Debug, Clone, Copy)]
pub struct EnvironmentSample {
    pub season: Season,
    pub weather: WeatherKind,
    pub ambient_temp_c: f32,
    pub in_shelter: bool,
    pub in_light: bool,
    pub near_water: bool,
    pub radiation_msv_hr: f32,
    pub generator_heat: bool,
    pub activity: ActivityLevel,
    pub encumbrance: EncumbranceTier,
}

#[derive(Debug, Clone, Default)]
pub struct SurvivalOutcome {
    pub logs: Vec<String>,
    pub died_cause: Option<String>,
}

/// Advances SCUM-level physiological metabolism, fluid balance, digestion, thermoregulation,
/// and silent Vilhaelmite radiation / Achronia progression.
pub fn step_metabolism(
    meta: &mut Metabolism,
    attrs: &Attributes,
    traits: &[TraitKind],
    env: &EnvironmentSample,
    sim_dt_secs: f32,
    rng_seed: u64,
) -> SurvivalOutcome {
    let mut out = SurvivalOutcome::default();
    if !meta.alive || sim_dt_secs <= 0.0 {
        return out;
    }

    let dt_hours = sim_dt_secs / 3600.0;
    let dt_days = sim_dt_secs / 86_400.0;
    let prev_achronia = meta.achronia_stage;

    // 1. Thermoregulation & sweating / shivering
    let shelter_offset = if env.in_shelter {
        if env.ambient_temp_c > 24.0 {
            -6.0
        } else {
            8.0
        }
    } else {
        0.0
    };
    let heat_offset = if env.generator_heat { 12.0 } else { 0.0 };
    let effective_ambient =
        env.ambient_temp_c + env.weather.temp_offset_c() + shelter_offset + heat_offset;

    let activity_heat = match env.activity {
        ActivityLevel::Resting => 0.0,
        ActivityLevel::Walking => 0.5,
        ActivityLevel::Exerting => 1.3,
    };
    let target_core = 37.0 + ((effective_ambient - 22.0) * 0.14) + activity_heat;
    meta.core_temp_c += (target_core - meta.core_temp_c) * (dt_hours * 1.6).min(1.0);

    if meta.core_temp_c > 37.3 {
        meta.sweat_ml_hr = ((meta.core_temp_c - 37.2) * 320.0).clamp(40.0, 950.0);
        meta.shivering = false;
    } else if meta.core_temp_c < 35.8 {
        meta.sweat_ml_hr = 10.0;
        meta.shivering = true;
    } else {
        meta.sweat_ml_hr = 25.0;
        meta.shivering = false;
    }

    // 2. Heart rate & stamina
    let target_hr = match env.activity {
        ActivityLevel::Resting => 64.0,
        ActivityLevel::Walking => 98.0,
        ActivityLevel::Exerting => 142.0,
    } + if meta.shivering { 18.0 } else { 0.0 };
    meta.heart_rate_bpm += (target_hr - meta.heart_rate_bpm) * (sim_dt_secs * 0.25).min(1.0);

    let stamina_delta = match env.activity {
        ActivityLevel::Resting => 18.0 * dt_hours * 60.0,
        ActivityLevel::Walking => -1.5 * env.encumbrance.exertion_mult() * dt_hours * 60.0,
        ActivityLevel::Exerting => -12.0 * env.encumbrance.exertion_mult() * dt_hours * 60.0,
    };
    meta.stamina_pct = (meta.stamina_pct + stamina_delta).clamp(0.0, 100.0);

    // 3. Calorie expenditure (BMR + activity + shivering + encumbrance)
    let bmr_kcal_per_hr = 78.0;
    let act_mult = match env.activity {
        ActivityLevel::Resting => 1.0,
        ActivityLevel::Walking => 2.4,
        ActivityLevel::Exerting => 4.2,
    };
    let shiver_kcal = if meta.shivering { 120.0 } else { 0.0 };
    let end_factor = 1.0 - ((attrs.endurance as f32 - 5.0) * 0.02);
    let burn_kcal =
        (bmr_kcal_per_hr * act_mult * env.encumbrance.exertion_mult() + shiver_kcal)
            * dt_hours
            * end_factor.max(0.75);
    meta.kcal_out_today += burn_kcal;

    // Draw energy from glycogen -> body fat -> muscle mass
    if meta.glycogen_kcal >= burn_kcal {
        meta.glycogen_kcal -= burn_kcal;
        meta.carbs_pct = (meta.carbs_pct - burn_kcal * 0.035).clamp(0.0, 100.0);
    } else {
        let rem = burn_kcal - meta.glycogen_kcal;
        meta.glycogen_kcal = 0.0;
        meta.carbs_pct = (meta.carbs_pct - 2.0 * dt_hours).clamp(0.0, 100.0);
        let fat_kcal_avail = meta.body_fat_kg * 7700.0;
        if fat_kcal_avail >= rem {
            meta.body_fat_kg -= rem / 7700.0;
            meta.fat_pct = (meta.fat_pct - rem * 0.02).clamp(0.0, 100.0);
        } else {
            meta.body_fat_kg = 0.0;
            let muscle_rem = rem - fat_kcal_avail;
            meta.muscle_mass_kg = (meta.muscle_mass_kg - muscle_rem / 4000.0).max(12.0);
            meta.protein_pct = (meta.protein_pct - muscle_rem * 0.04).clamp(0.0, 100.0);
        }
    }

    // 4. Stomach -> intestine -> bloodstream digestion
    if meta.stomach_pct > 0.0 {
        let digest_frac = (dt_hours * 0.38).min(1.0);
        let d_kcal = meta.stomach_kcal * digest_frac;
        let d_water = meta.stomach_water_ml * digest_frac;
        let d_p = meta.stomach_protein_g * digest_frac;
        let d_c = meta.stomach_carbs_g * digest_frac;
        let d_f = meta.stomach_fat_g * digest_frac;

        meta.stomach_kcal -= d_kcal;
        meta.stomach_water_ml -= d_water;
        meta.stomach_protein_g -= d_p;
        meta.stomach_carbs_g -= d_c;
        meta.stomach_fat_g -= d_f;
        meta.stomach_pct = (meta.stomach_pct * (1.0 - digest_frac)).max(0.0);

        meta.glycogen_kcal = (meta.glycogen_kcal + d_kcal * 0.65).min(2200.0);
        meta.protein_pct = (meta.protein_pct + d_p * 0.6).min(100.0);
        meta.carbs_pct = (meta.carbs_pct + d_c * 0.5).min(100.0);
        meta.fat_pct = (meta.fat_pct + d_f * 0.6).min(100.0);
        meta.water_ml = (meta.water_ml + d_water).min(3500.0);

        meta.intestine_pct = (meta.intestine_pct + digest_frac * 25.0).min(100.0);
        meta.bladder_pct = (meta.bladder_pct + (d_water / 22.0)).min(100.0);
    }

    // Intestine -> bowel conversion
    if meta.intestine_pct > 0.0 {
        let move_amt = (meta.intestine_pct * dt_hours * 0.25).min(meta.intestine_pct);
        meta.intestine_pct -= move_amt;
        meta.bowel_pct = (meta.bowel_pct + move_amt * 0.7).min(100.0);
    }

    // 5. Hydration, sweat loss, and water source refill
    let sweat_loss = meta.sweat_ml_hr * dt_hours;
    let resp_loss = 35.0 * dt_hours;
    meta.water_ml = (meta.water_ml - sweat_loss - resp_loss).max(0.0);
    meta.sodium_pct = (meta.sodium_pct - (sweat_loss * 0.015)).clamp(0.0, 100.0);
    meta.potassium_pct = (meta.potassium_pct - (sweat_loss * 0.012)).clamp(0.0, 100.0);

    if env.near_water {
        let prev = meta.water_ml;
        meta.water_ml = (meta.water_ml + 480.0 * dt_hours * 4.0).min(3200.0);
        if prev < 1800.0 && meta.water_ml >= 1800.0 {
            out.logs.push("Refilled fluids at water pump.".into());
        }
    }

    // 6. Vitamin D & C (Bloom sun boosts Vit D, Morker drains it)
    if env.season == Season::Bloom && !env.in_shelter {
        meta.vitamin_d_pct = (meta.vitamin_d_pct + 18.0 * dt_days).min(100.0);
    } else {
        meta.vitamin_d_pct = (meta.vitamin_d_pct - 6.0 * dt_days).max(0.0);
    }
    meta.vitamin_c_pct = (meta.vitamin_c_pct - 4.0 * dt_days).max(0.0);

    // 7. Sleep debt (Bloom continuous sunlight hurts sleep unless inside BlackoutShelter)
    let night_shift_bonus = if traits.contains(&TraitKind::NightShift) {
        0.75
    } else {
        1.0
    };
    if env.in_shelter {
        meta.sleep_debt_pct = (meta.sleep_debt_pct - 18.0 * dt_hours).max(0.0);
    } else if env.season == Season::Bloom {
        meta.sleep_debt_pct =
            (meta.sleep_debt_pct + 9.0 * dt_hours * night_shift_bonus).min(100.0);
    } else {
        meta.sleep_debt_pct =
            (meta.sleep_debt_pct + 4.5 * dt_hours * night_shift_bonus).min(100.0);
    }

    // 8. Liver toxin clearance
    meta.toxin_load = (meta.toxin_load - 3.5 * dt_hours).max(0.0);
    if meta.toxin_load > 45.0 {
        meta.health -= (meta.toxin_load - 45.0) * 0.12 * dt_hours;
    }

    // 9. Silent Vilhaelmite radiation -> Achronia Syndrome
    if env.radiation_msv_hr > 0.0 {
        let lung_mult = if traits.contains(&TraitKind::ChasmaLungs) {
            0.7
        } else {
            1.0
        };
        meta.radiation_msv += env.radiation_msv_hr * dt_hours * lung_mult;
    }
    meta.achronia_stage = if meta.radiation_msv >= 300.0 {
        3
    } else if meta.radiation_msv >= 150.0 {
        2
    } else if meta.radiation_msv >= 50.0 {
        1
    } else {
        0
    };
    if meta.achronia_stage > prev_achronia {
        let line = match (rng_seed ^ meta.achronia_stage as u64) % 3 {
            0 => "Memory mismatch: you remember the city lights clunking off two days from now.",
            1 => "Scrambled recollection: you already buried your pickaxe before you arrived here.",
            _ => "Achronia pulse: you clearly recall your funeral before signing the VEGAB sheet.",
        };
        out.logs.push(line.to_string());
    }

    // 10. Health impacts from physiological extremes
    if meta.core_temp_c > 39.5 {
        meta.health -= (meta.core_temp_c - 39.5) * 14.0 * dt_hours;
    } else if meta.core_temp_c < 34.5 {
        meta.health -= (34.5 - meta.core_temp_c) * 12.0 * dt_hours;
    }
    if meta.water_ml < 900.0 {
        meta.health -= ((900.0 - meta.water_ml) / 900.0) * 18.0 * dt_hours;
    }
    if meta.muscle_mass_kg < 16.0 {
        meta.health -= 15.0 * dt_hours;
    }
    if meta.radiation_msv > 350.0 {
        meta.health -= ((meta.radiation_msv - 350.0) * 0.06) * dt_hours;
    }

    // Passive recovery when fed, hydrated, warm, and sheltered
    if meta.core_temp_c >= 36.0
        && meta.core_temp_c <= 38.0
        && meta.water_ml > 2000.0
        && meta.toxin_load < 15.0
        && meta.radiation_msv < 250.0
        && meta.health < 100.0
    {
        meta.health = (meta.health + 4.5 * dt_hours).min(100.0);
    }

    if meta.health <= 0.0 || meta.blood_ml < 2800.0 {
        meta.health = 0.0;
        meta.alive = false;
        let cause = if meta.core_temp_c > 39.5 {
            "Heatstroke during Bloom"
        } else if meta.core_temp_c < 34.5 {
            "Hypothermia in Morker"
        } else if meta.water_ml < 900.0 {
            "Severe dehydration"
        } else if meta.radiation_msv >= 300.0 {
            "Vilhaelmite radiation & Achronia collapse"
        } else if meta.toxin_load > 45.0 {
            "Toxic poisoning"
        } else {
            "Starvation and metabolic failure"
        };
        out.died_cause = Some(cause.to_string());
    }

    out
}
