use crate::metabolism::NutritionProfile;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemKind {
    // Raw materials
    Timber,
    ScrapRock,
    ScrapMetal,
    RawVilhaelmite,
    Cloth,
    GlassVial,
    BloomHerb,
    MorkerMoss,

    // Zomboid tools (condition 0.0..=1.0, not consumed on craft)
    Pickaxe,
    Wrench,
    DistillKit,

    // Wearables & deployable kits
    BlackoutMask,
    LanternPostKit,
    BlackoutShelterKit,
    GeneratorKit,

    // Food, water & lore alchemy tinctures
    CleanWater,
    NoodleSoup,
    CannedRation,
    ElectrolyteBrew,
    MorkerSpirit,
    ChelationTincture,
    VilhaelmiteElixir,
    FieldBandage,

    // Maps & survey charts
    RegionalMap,
    VegabSurveyMap,
}

impl ItemKind {
    pub fn label(self) -> &'static str {
        match self {
            ItemKind::Timber => "Timber",
            ItemKind::ScrapRock => "Scrap Rock",
            ItemKind::ScrapMetal => "Scrap Metal",
            ItemKind::RawVilhaelmite => "Raw Vilhaelmite",
            ItemKind::Cloth => "Cloth",
            ItemKind::GlassVial => "Glass Vial",
            ItemKind::BloomHerb => "Bloom Herb",
            ItemKind::MorkerMoss => "Morker Moss",
            ItemKind::Pickaxe => "Pickaxe",
            ItemKind::Wrench => "Wrench",
            ItemKind::DistillKit => "Distill Kit",
            ItemKind::BlackoutMask => "Blackout Mask",
            ItemKind::LanternPostKit => "Lantern Post Kit",
            ItemKind::BlackoutShelterKit => "Blackout Shelter Kit",
            ItemKind::GeneratorKit => "Vilhaelmite Generator Kit",
            ItemKind::CleanWater => "Clean Water",
            ItemKind::NoodleSoup => "Noodle Soup",
            ItemKind::CannedRation => "VEGAB Canned Ration",
            ItemKind::ElectrolyteBrew => "Electrolyte Brew",
            ItemKind::MorkerSpirit => "Morker Spirit",
            ItemKind::ChelationTincture => "Chelation Tincture",
            ItemKind::VilhaelmiteElixir => "Vilhaelmite Elixir",
            ItemKind::FieldBandage => "Field Bandage",
            ItemKind::RegionalMap => "Regional Map",
            ItemKind::VegabSurveyMap => "VEGAB Survey Map",
        }
    }

    pub fn unit_weight_kg(self) -> f32 {
        match self {
            ItemKind::Timber => 1.2,
            ItemKind::ScrapRock => 1.4,
            ItemKind::ScrapMetal => 1.1,
            ItemKind::RawVilhaelmite => 0.8,
            ItemKind::Cloth => 0.2,
            ItemKind::GlassVial => 0.15,
            ItemKind::BloomHerb => 0.1,
            ItemKind::MorkerMoss => 0.1,
            ItemKind::Pickaxe => 2.6,
            ItemKind::Wrench => 1.3,
            ItemKind::DistillKit => 1.8,
            ItemKind::BlackoutMask => 0.15,
            ItemKind::LanternPostKit => 2.8,
            ItemKind::BlackoutShelterKit => 5.5,
            ItemKind::GeneratorKit => 7.0,
            ItemKind::CleanWater => 0.6,
            ItemKind::NoodleSoup => 0.5,
            ItemKind::CannedRation => 0.45,
            ItemKind::ElectrolyteBrew => 0.4,
            ItemKind::MorkerSpirit => 0.35,
            ItemKind::ChelationTincture => 0.25,
            ItemKind::VilhaelmiteElixir => 0.2,
            ItemKind::FieldBandage => 0.15,
            ItemKind::RegionalMap => 0.08,
            ItemKind::VegabSurveyMap => 0.12,
        }
    }

    pub fn is_perishable(self) -> bool {
        matches!(self, ItemKind::NoodleSoup | ItemKind::BloomHerb | ItemKind::MorkerMoss)
    }

    pub fn is_tool(self) -> bool {
        matches!(self, ItemKind::Pickaxe | ItemKind::Wrench | ItemKind::DistillKit)
    }

    pub fn default_uses(self) -> Option<u8> {
        match self {
            ItemKind::CleanWater => Some(2),
            ItemKind::ElectrolyteBrew | ItemKind::MorkerSpirit | ItemKind::ChelationTincture => Some(2),
            ItemKind::NoodleSoup | ItemKind::CannedRation | ItemKind::VilhaelmiteElixir | ItemKind::FieldBandage => Some(1),
            _ => None,
        }
    }

    pub fn nutrition(self) -> Option<NutritionProfile> {
        match self {
            ItemKind::CleanWater => Some(NutritionProfile {
                kcal: 0.0,
                water_ml: 450.0,
                protein_g: 0.0,
                carbs_g: 0.0,
                fat_g: 0.0,
                sodium: 2.0,
                potassium: 1.0,
                vit_c: 0.0,
                vit_d: 0.0,
                volume_pct: 12.0,
                toxin: 0.0,
                rad_clear_msv: 0.0,
                temp_delta_c: -0.15,
                stimulant_bpm: 0.0,
            }),
            ItemKind::NoodleSoup => Some(NutritionProfile {
                kcal: 540.0,
                water_ml: 320.0,
                protein_g: 22.0,
                carbs_g: 68.0,
                fat_g: 16.0,
                sodium: 18.0,
                potassium: 10.0,
                vit_c: 8.0,
                vit_d: 2.0,
                volume_pct: 22.0,
                toxin: 0.0,
                rad_clear_msv: 0.0,
                temp_delta_c: 0.35,
                stimulant_bpm: 0.0,
            }),
            ItemKind::CannedRation => Some(NutritionProfile {
                kcal: 720.0,
                water_ml: 60.0,
                protein_g: 32.0,
                carbs_g: 74.0,
                fat_g: 28.0,
                sodium: 24.0,
                potassium: 12.0,
                vit_c: 14.0,
                vit_d: 8.0,
                volume_pct: 18.0,
                toxin: 0.0,
                rad_clear_msv: 0.0,
                temp_delta_c: 0.0,
                stimulant_bpm: 0.0,
            }),
            ItemKind::ElectrolyteBrew => Some(NutritionProfile {
                kcal: 90.0,
                water_ml: 500.0,
                protein_g: 0.0,
                carbs_g: 22.0,
                fat_g: 0.0,
                sodium: 28.0,
                potassium: 26.0,
                vit_c: 16.0,
                vit_d: 0.0,
                volume_pct: 14.0,
                toxin: 0.0,
                rad_clear_msv: 0.0,
                temp_delta_c: -0.45,
                stimulant_bpm: 2.0,
            }),
            ItemKind::MorkerSpirit => Some(NutritionProfile {
                kcal: 180.0,
                water_ml: 120.0,
                protein_g: 0.0,
                carbs_g: 14.0,
                fat_g: 0.0,
                sodium: 2.0,
                potassium: 4.0,
                vit_c: 6.0,
                vit_d: 18.0,
                volume_pct: 8.0,
                toxin: 4.0,
                rad_clear_msv: 0.0,
                temp_delta_c: 0.7,
                stimulant_bpm: 6.0,
            }),
            ItemKind::ChelationTincture => Some(NutritionProfile {
                kcal: 20.0,
                water_ml: 150.0,
                protein_g: 0.0,
                carbs_g: 4.0,
                fat_g: 0.0,
                sodium: 6.0,
                potassium: 10.0,
                vit_c: 24.0,
                vit_d: 4.0,
                volume_pct: 6.0,
                toxin: 2.0,
                rad_clear_msv: 35.0,
                temp_delta_c: 0.0,
                stimulant_bpm: 4.0,
            }),
            ItemKind::VilhaelmiteElixir => Some(NutritionProfile {
                kcal: 40.0,
                water_ml: 100.0,
                protein_g: 0.0,
                carbs_g: 10.0,
                fat_g: 0.0,
                sodium: 10.0,
                potassium: 8.0,
                vit_c: 0.0,
                vit_d: 0.0,
                volume_pct: 5.0,
                toxin: 12.0,
                rad_clear_msv: 0.0,
                temp_delta_c: 0.25,
                stimulant_bpm: 36.0,
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ContainerKind {
    Pockets,
    Belt,
    CanvasPack,
}

impl ContainerKind {
    pub fn label(self) -> &'static str {
        match self {
            ContainerKind::Pockets => "Coat Pockets",
            ContainerKind::Belt => "Work Belt",
            ContainerKind::CanvasPack => "Canvas Pack",
        }
    }

    pub fn capacity_kg(self) -> f32 {
        match self {
            ContainerKind::Pockets => 6.0,
            ContainerKind::Belt => 4.0,
            ContainerKind::CanvasPack => 18.0,
        }
    }

    pub fn weight_reduction(self) -> f32 {
        match self {
            ContainerKind::Pockets => 0.0,
            ContainerKind::Belt => 0.25,
            ContainerKind::CanvasPack => 0.40,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub id: u64,
    pub kind: ItemKind,
    pub qty: u32,
    pub condition: f32,
    pub freshness: Option<f32>,
    pub uses_remaining: Option<u8>,
}

impl ItemInstance {
    pub fn raw_weight_kg(&self) -> f32 {
        self.kind.unit_weight_kg() * self.qty as f32
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Container {
    pub kind: ContainerKind,
    pub items: Vec<ItemInstance>,
}

impl Container {
    pub fn raw_weight_kg(&self) -> f32 {
        self.items.iter().map(|i| i.raw_weight_kg()).sum()
    }

    pub fn effective_weight_kg(&self) -> f32 {
        self.raw_weight_kg() * (1.0 - self.kind.weight_reduction())
    }

    pub fn remaining_capacity_kg(&self) -> f32 {
        (self.kind.capacity_kg() - self.raw_weight_kg()).max(0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncumbranceTier {
    None,
    Heavy,
    VeryHeavy,
    Overloaded,
}

impl EncumbranceTier {
    pub fn label(self) -> &'static str {
        match self {
            EncumbranceTier::None => "Normal",
            EncumbranceTier::Heavy => "Heavy Load",
            EncumbranceTier::VeryHeavy => "Very Heavy",
            EncumbranceTier::Overloaded => "Overloaded",
        }
    }

    pub fn speed_mult(self) -> f32 {
        match self {
            EncumbranceTier::None => 1.0,
            EncumbranceTier::Heavy => 0.85,
            EncumbranceTier::VeryHeavy => 0.65,
            EncumbranceTier::Overloaded => 0.40,
        }
    }

    pub fn exertion_mult(self) -> f32 {
        match self {
            EncumbranceTier::None => 1.0,
            EncumbranceTier::Heavy => 1.25,
            EncumbranceTier::VeryHeavy => 1.6,
            EncumbranceTier::Overloaded => 2.2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    pub next_item_id: u64,
    pub containers: Vec<Container>,
}

impl Inventory {
    pub fn default_starter_containers() -> Self {
        Self {
            next_item_id: 1,
            containers: vec![
                Container {
                    kind: ContainerKind::Pockets,
                    items: Vec::new(),
                },
                Container {
                    kind: ContainerKind::Belt,
                    items: Vec::new(),
                },
                Container {
                    kind: ContainerKind::CanvasPack,
                    items: Vec::new(),
                },
            ],
        }
    }

    pub fn total_effective_weight_kg(&self) -> f32 {
        self.containers.iter().map(|c| c.effective_weight_kg()).sum()
    }

    pub fn encumbrance(&self, max_carry_kg: f32) -> EncumbranceTier {
        let w = self.total_effective_weight_kg();
        let cap = max_carry_kg.max(1.0);
        if w > cap * 1.25 {
            EncumbranceTier::Overloaded
        } else if w > cap {
            EncumbranceTier::VeryHeavy
        } else if w > cap * 0.75 {
            EncumbranceTier::Heavy
        } else {
            EncumbranceTier::None
        }
    }

    pub fn count(&self, kind: ItemKind) -> u32 {
        self.containers
            .iter()
            .flat_map(|c| c.items.iter())
            .filter(|i| i.kind == kind)
            .map(|i| i.qty)
            .sum()
    }

    pub fn has_working_tool(&self, kind: ItemKind) -> bool {
        self.containers
            .iter()
            .flat_map(|c| c.items.iter())
            .any(|i| i.kind == kind && i.qty > 0 && i.condition > 0.05)
    }

    pub fn degrade_tool(&mut self, kind: ItemKind, amount: f32) {
        for c in &mut self.containers {
            if let Some(item) = c
                .items
                .iter_mut()
                .find(|i| i.kind == kind && i.qty > 0 && i.condition > 0.0)
            {
                item.condition = (item.condition - amount).max(0.0);
                return;
            }
        }
    }

    pub fn add_item(&mut self, kind: ItemKind, qty: u32) -> Result<(), String> {
        if qty == 0 {
            return Ok(());
        }
        let unit_w = kind.unit_weight_kg();
        let needed = unit_w * qty as f32;

        // Try preferred containers: Belt for tools, CanvasPack for bulk, Pockets fallback.
        let preferred: [ContainerKind; 3] = if kind.is_tool() {
            [
                ContainerKind::Belt,
                ContainerKind::Pockets,
                ContainerKind::CanvasPack,
            ]
        } else {
            [
                ContainerKind::CanvasPack,
                ContainerKind::Pockets,
                ContainerKind::Belt,
            ]
        };

        for target_kind in preferred {
            if let Some(container) = self.containers.iter_mut().find(|c| c.kind == target_kind) {
                if container.remaining_capacity_kg() + 1e-4 >= needed {
                    // Stack non-tools if matching freshness/uses.
                    if !kind.is_tool() && kind.default_uses().is_none() {
                        if let Some(existing) = container.items.iter_mut().find(|i| i.kind == kind)
                        {
                            existing.qty += qty;
                            return Ok(());
                        }
                    }
                    let id = self.next_item_id;
                    self.next_item_id += 1;
                    container.items.push(ItemInstance {
                        id,
                        kind,
                        qty,
                        condition: 1.0,
                        freshness: if kind.is_perishable() { Some(1.0) } else { None },
                        uses_remaining: kind.default_uses(),
                    });
                    return Ok(());
                }
            }
        }

        Err(format!(
            "Not enough container space for {}x {} ({:.1} kg)",
            qty,
            kind.label(),
            needed
        ))
    }

    pub fn consume_item(&mut self, kind: ItemKind, mut qty: u32) -> bool {
        if self.count(kind) < qty {
            return false;
        }
        for c in &mut self.containers {
            let mut idx = 0;
            while idx < c.items.len() && qty > 0 {
                if c.items[idx].kind == kind {
                    if c.items[idx].qty <= qty {
                        qty -= c.items[idx].qty;
                        c.items.remove(idx);
                        continue;
                    } else {
                        c.items[idx].qty -= qty;
                        qty = 0;
                    }
                }
                idx += 1;
            }
        }
        true
    }

    /// Consumes a single dose of a multi-use or single-use item.
    /// Returns `(freshness, removed_empty)` if found.
    pub fn take_consumable_dose(&mut self, kind: ItemKind) -> Option<(Option<f32>, bool)> {
        for c in &mut self.containers {
            if let Some(pos) = c.items.iter().position(|i| i.kind == kind && i.qty > 0) {
                let freshness = c.items[pos].freshness;
                if let Some(uses) = c.items[pos].uses_remaining {
                    if uses > 1 {
                        c.items[pos].uses_remaining = Some(uses - 1);
                        return Some((freshness, false));
                    }
                }
                if c.items[pos].qty > 1 {
                    c.items[pos].qty -= 1;
                    c.items[pos].uses_remaining = kind.default_uses();
                    return Some((freshness, false));
                } else {
                    c.items.remove(pos);
                    return Some((freshness, true));
                }
            }
        }
        None
    }

    pub fn tick_spoilage(&mut self, sim_dt_secs: f32, ambient_temp_c: f32) {
        let heat_mult = if ambient_temp_c > 25.0 {
            1.0 + (ambient_temp_c - 25.0) * 0.08
        } else if ambient_temp_c < 8.0 {
            0.35
        } else {
            1.0
        };
        // Perishable items lose freshness over ~2.5 sim days at 20C.
        let decay = (sim_dt_secs / (2.5 * 86_400.0)) * heat_mult;
        for c in &mut self.containers {
            for item in &mut c.items {
                if let Some(ref mut f) = item.freshness {
                    *f = (*f - decay).max(0.0);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StationKind {
    None,
    HeatSource,
    Workbench,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RecipeId {
    ElectrolyteBrew,
    MorkerSpirit,
    ChelationTincture,
    VilhaelmiteElixir,
    FieldBandage,
    NoodleSoup,
    LanternPostKit,
    BlackoutShelterKit,
    GeneratorKit,
    RegionalMap,
}

#[derive(Debug, Clone, Copy)]
pub struct RecipeDef {
    pub id: RecipeId,
    pub name: &'static str,
    pub tools_required: &'static [ItemKind],
    pub inputs: &'static [(ItemKind, u32)],
    pub output: (ItemKind, u32),
    pub station: StationKind,
    pub req_alchemy: u8,
    pub req_mechanics: u8,
    pub req_survival: u8,
    pub xp_reward: u32,
}

const RECIPES: &[RecipeDef] = &[
    RecipeDef {
        id: RecipeId::ElectrolyteBrew,
        name: "Electrolyte Brew",
        tools_required: &[ItemKind::DistillKit],
        inputs: &[(ItemKind::CleanWater, 1), (ItemKind::BloomHerb, 1)],
        output: (ItemKind::ElectrolyteBrew, 1),
        station: StationKind::None,
        req_alchemy: 10,
        req_mechanics: 0,
        req_survival: 10,
        xp_reward: 25,
    },
    RecipeDef {
        id: RecipeId::MorkerSpirit,
        name: "Morker Spirit",
        tools_required: &[ItemKind::DistillKit],
        inputs: &[(ItemKind::CleanWater, 1), (ItemKind::MorkerMoss, 2)],
        output: (ItemKind::MorkerSpirit, 1),
        station: StationKind::None,
        req_alchemy: 15,
        req_mechanics: 0,
        req_survival: 15,
        xp_reward: 30,
    },
    RecipeDef {
        id: RecipeId::ChelationTincture,
        name: "Chelation Tincture",
        tools_required: &[ItemKind::DistillKit],
        inputs: &[
            (ItemKind::GlassVial, 1),
            (ItemKind::BloomHerb, 1),
            (ItemKind::MorkerMoss, 1),
        ],
        output: (ItemKind::ChelationTincture, 1),
        station: StationKind::None,
        req_alchemy: 20,
        req_mechanics: 0,
        req_survival: 0,
        xp_reward: 45,
    },
    RecipeDef {
        id: RecipeId::VilhaelmiteElixir,
        name: "Vilhaelmite Elixir",
        tools_required: &[ItemKind::DistillKit],
        inputs: &[
            (ItemKind::GlassVial, 1),
            (ItemKind::RawVilhaelmite, 1),
            (ItemKind::MorkerMoss, 1),
        ],
        output: (ItemKind::VilhaelmiteElixir, 1),
        station: StationKind::None,
        req_alchemy: 25,
        req_mechanics: 0,
        req_survival: 0,
        xp_reward: 55,
    },
    RecipeDef {
        id: RecipeId::FieldBandage,
        name: "Field Bandage",
        tools_required: &[],
        inputs: &[(ItemKind::Cloth, 2)],
        output: (ItemKind::FieldBandage, 1),
        station: StationKind::None,
        req_alchemy: 0,
        req_mechanics: 0,
        req_survival: 5,
        xp_reward: 15,
    },
    RecipeDef {
        id: RecipeId::NoodleSoup,
        name: "Noodle Soup",
        tools_required: &[],
        inputs: &[(ItemKind::CleanWater, 1), (ItemKind::BloomHerb, 1)],
        output: (ItemKind::NoodleSoup, 1),
        station: StationKind::HeatSource,
        req_alchemy: 0,
        req_mechanics: 0,
        req_survival: 10,
        xp_reward: 25,
    },
    RecipeDef {
        id: RecipeId::LanternPostKit,
        name: "Lantern Post Kit",
        tools_required: &[ItemKind::Wrench],
        inputs: &[(ItemKind::Timber, 2), (ItemKind::ScrapMetal, 1)],
        output: (ItemKind::LanternPostKit, 1),
        station: StationKind::None,
        req_alchemy: 0,
        req_mechanics: 10,
        req_survival: 0,
        xp_reward: 25,
    },
    RecipeDef {
        id: RecipeId::BlackoutShelterKit,
        name: "Blackout Shelter Kit",
        tools_required: &[ItemKind::Wrench],
        inputs: &[(ItemKind::Timber, 4), (ItemKind::Cloth, 2)],
        output: (ItemKind::BlackoutShelterKit, 1),
        station: StationKind::None,
        req_alchemy: 0,
        req_mechanics: 15,
        req_survival: 15,
        xp_reward: 40,
    },
    RecipeDef {
        id: RecipeId::GeneratorKit,
        name: "Vilhaelmite Generator Kit",
        tools_required: &[ItemKind::Wrench],
        inputs: &[
            (ItemKind::ScrapMetal, 3),
            (ItemKind::RawVilhaelmite, 1),
            (ItemKind::ScrapRock, 2),
        ],
        output: (ItemKind::GeneratorKit, 1),
        station: StationKind::None,
        req_alchemy: 0,
        req_mechanics: 25,
        req_survival: 0,
        xp_reward: 65,
    },
    RecipeDef {
        id: RecipeId::RegionalMap,
        name: "Hand-Drawn Regional Map",
        tools_required: &[],
        inputs: &[(ItemKind::Cloth, 1), (ItemKind::Timber, 1)],
        output: (ItemKind::RegionalMap, 1),
        station: StationKind::None,
        req_alchemy: 0,
        req_mechanics: 0,
        req_survival: 10,
        xp_reward: 20,
    },
];

pub fn all_recipes() -> &'static [RecipeDef] {
    RECIPES
}

pub fn recipe_def(id: RecipeId) -> &'static RecipeDef {
    RECIPES
        .iter()
        .find(|r| r.id == id)
        .expect("recipe table complete")
}
