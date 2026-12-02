use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActivityLevel {
    Resting,
    Walking,
    Exerting,
}

/// Nutritional and chemical profile for consumables and lore tinctures.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NutritionProfile {
    pub kcal: f32,
    pub water_ml: f32,
    pub protein_g: f32,
    pub carbs_g: f32,
    pub fat_g: f32,
    pub sodium: f32,
    pub potassium: f32,
    pub vit_c: f32,
    pub vit_d: f32,
    pub volume_pct: f32,
    pub toxin: f32,
    pub rad_clear_msv: f32,
    pub temp_delta_c: f32,
    pub stimulant_bpm: f32,
}

/// SCUM-style detailed physiological and metabolic state.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Metabolism {
    // Energy & body composition
    pub kcal_in_today: f32,
    pub kcal_out_today: f32,
    pub glycogen_kcal: f32,
    pub body_fat_kg: f32,
    pub muscle_mass_kg: f32,

    // Macronutrient stores (0..100%)
    pub protein_pct: f32,
    pub carbs_pct: f32,
    pub fat_pct: f32,

    // Electrolytes & vitamins (0..100%)
    pub sodium_pct: f32,
    pub potassium_pct: f32,
    pub vitamin_c_pct: f32,
    pub vitamin_d_pct: f32,

    // Digestion & fluid pipeline
    pub stomach_pct: f32,
    pub stomach_kcal: f32,
    pub stomach_water_ml: f32,
    pub stomach_protein_g: f32,
    pub stomach_carbs_g: f32,
    pub stomach_fat_g: f32,
    pub intestine_pct: f32,
    pub water_ml: f32,
    pub bladder_pct: f32,
    pub bowel_pct: f32,

    // Thermoregulation, cardio & trauma
    pub core_temp_c: f32,
    pub sweat_ml_hr: f32,
    pub shivering: bool,
    pub heart_rate_bpm: f32,
    pub stamina_pct: f32,
    pub blood_ml: f32,
    pub sleep_debt_pct: f32,

    // Toxins & silent Vilhaelmite radiation -> Achronia
    pub toxin_load: f32,
    pub radiation_msv: f32,
    pub achronia_stage: u8,
    pub health: f32,
    pub alive: bool,
}

impl Metabolism {
    pub fn healthy() -> Self {
        Self {
            kcal_in_today: 0.0,
            kcal_out_today: 0.0,
            glycogen_kcal: 1500.0,
            body_fat_kg: 12.0,
            muscle_mass_kg: 32.0,
            protein_pct: 75.0,
            carbs_pct: 75.0,
            fat_pct: 75.0,
            sodium_pct: 80.0,
            potassium_pct: 80.0,
            vitamin_c_pct: 80.0,
            vitamin_d_pct: 75.0,
            stomach_pct: 12.0,
            stomach_kcal: 180.0,
            stomach_water_ml: 120.0,
            stomach_protein_g: 10.0,
            stomach_carbs_g: 20.0,
            stomach_fat_g: 6.0,
            intestine_pct: 15.0,
            water_ml: 2800.0,
            bladder_pct: 10.0,
            bowel_pct: 10.0,
            core_temp_c: 37.0,
            sweat_ml_hr: 20.0,
            shivering: false,
            heart_rate_bpm: 68.0,
            stamina_pct: 100.0,
            blood_ml: 5000.0,
            sleep_debt_pct: 0.0,
            toxin_load: 0.0,
            radiation_msv: 0.0,
            achronia_stage: 0,
            health: 100.0,
            alive: true,
        }
    }

    pub fn hydration_pct(&self) -> f32 {
        ((self.water_ml / 3200.0) * 100.0).clamp(0.0, 100.0)
    }
}
