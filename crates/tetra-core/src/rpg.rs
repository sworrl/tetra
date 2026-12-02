use crate::coords::{Face, WorldPos};
use crate::items::{Inventory, ItemKind};
use crate::metabolism::Metabolism;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SocialClass {
    Slums,
    LowerWorking,
    Middle,
    Upper,
    AsterholmFringe,
}

impl SocialClass {
    pub fn label(self) -> &'static str {
        match self {
            SocialClass::Slums => "Slums",
            SocialClass::LowerWorking => "Lower Working",
            SocialClass::Middle => "Middle Class",
            SocialClass::Upper => "Upper Class",
            SocialClass::AsterholmFringe => "Asterholm Fringe",
        }
    }
}

/// Forn-Fem saints (plus rare Unassigned or The Fifth).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Saint {
    Milena,
    Phobos,
    Vlad,
    Valeda,
    Unassigned,
    TheFifth,
}

impl Saint {
    pub fn label(self) -> &'static str {
        match self {
            Saint::Milena => "Milena of Love",
            Saint::Phobos => "Phobos of Truth",
            Saint::Vlad => "Vlad of Power",
            Saint::Valeda => "Valeda of Vaagi",
            Saint::Unassigned => "Unassigned",
            Saint::TheFifth => "The Fifth",
        }
    }

    pub fn short_title(self) -> &'static str {
        match self {
            Saint::Milena => "of Milena",
            Saint::Phobos => "of Phobos",
            Saint::Vlad => "of Vlad",
            Saint::Valeda => "of Valeda",
            Saint::Unassigned => "(No Saint)",
            Saint::TheFifth => "of The Fifth",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VaagiStatus {
    None,
    Latent,
    Valder,
}

impl VaagiStatus {
    pub fn label(self) -> &'static str {
        match self {
            VaagiStatus::None => "None",
            VaagiStatus::Latent => "Latent",
            VaagiStatus::Valder => "Valder",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegionChoice {
    LowerThird,
    MolstadtOutskirts,
    RailCorridor,
    ChasmaFrontier,
}

impl RegionChoice {
    pub fn label(self) -> &'static str {
        match self {
            RegionChoice::LowerThird => "Lower Third",
            RegionChoice::MolstadtOutskirts => "Molstadt Outskirts",
            RegionChoice::RailCorridor => "VEGAB Rail Corridor",
            RegionChoice::ChasmaFrontier => "Chasma Frontier",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Disposition {
    Compassionate,
    Analytical,
    Ambitious,
    Mystic,
    Defiant,
}

impl Disposition {
    pub fn label(self) -> &'static str {
        match self {
            Disposition::Compassionate => "Compassionate",
            Disposition::Analytical => "Analytical",
            Disposition::Ambitious => "Ambitious",
            Disposition::Mystic => "Mystic",
            Disposition::Defiant => "Defiant",
        }
    }
}

/// FNV-style SPECIAL-derived attributes (1..=10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attributes {
    pub grit: u8,
    pub perception: u8,
    pub endurance: u8,
    pub presence: u8,
    pub intellect: u8,
    pub agility: u8,
}

/// FNV-style tagged/leveled skills (0..=100).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skills {
    pub mining: u8,
    pub mechanics: u8,
    pub survival: u8,
    pub alchemy: u8,
    pub speech: u8,
    pub barter: u8,
    pub medicine: u8,
    pub vaagi_control: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TraitKind {
    ChasmaLungs,
    NightShift,
    Scrambled,
    CompanyMan,
    SpireWatcher,
    SteadyHands,
}

impl TraitKind {
    pub fn label(self) -> &'static str {
        match self {
            TraitKind::ChasmaLungs => "Chasma Lungs",
            TraitKind::NightShift => "Night Shift",
            TraitKind::Scrambled => "Scrambled",
            TraitKind::CompanyMan => "Company Man",
            TraitKind::SpireWatcher => "Spire Watcher",
            TraitKind::SteadyHands => "Steady Hands",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Faction {
    Vegab,
    PoliticalCouncil,
    FjellvikHoldouts,
    MolstadtUnderground,
    FornFemClergy,
}

impl Faction {
    pub fn label(self) -> &'static str {
        match self {
            Faction::Vegab => "VEGAB",
            Faction::PoliticalCouncil => "Political Council",
            Faction::FjellvikHoldouts => "Fjellvik Holdouts",
            Faction::MolstadtUnderground => "Molstadt Underground",
            Faction::FornFemClergy => "Forn-Fem Clergy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionRep {
    pub faction: Faction,
    pub score: i16,
}

impl FactionRep {
    pub fn standing_label(self) -> &'static str {
        match self.score {
            s if s <= -60 => "Vilified",
            s if s <= -20 => "Shunned",
            s if s < 20 => "Neutral",
            s if s < 60 => "Accepted",
            _ => "Idolized",
        }
    }
}

fn default_age_years() -> u8 {
    29
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnownZone {
    pub face: Face,
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HumanoidAppearance {
    pub height_scale: f32,
    pub build_scale: f32,
    pub skin_tone: u8,
    pub hair_style: u8,
    pub hair_color: u8,
    pub coat_style: u8,
    pub facial_hair: u8,
}

impl Default for HumanoidAppearance {
    fn default() -> Self {
        Self {
            height_scale: 1.0,
            build_scale: 1.0,
            skin_tone: 1,
            hair_style: 0,
            hair_color: 1,
            coat_style: 0,
            facial_hair: 0,
        }
    }
}

impl HumanoidAppearance {
    pub fn from_seed(h: u64, class: SocialClass) -> Self {
        let coat_style = match class {
            SocialClass::Slums => ((h >> 24) % 2) as u8,
            SocialClass::LowerWorking => (1 + (h >> 24) % 2) as u8,
            SocialClass::Middle => (2 + (h >> 24) % 2) as u8,
            SocialClass::Upper | SocialClass::AsterholmFringe => (3 + (h >> 24) % 2) as u8,
        };
        Self {
            height_scale: 0.93 + ((h & 0xff) as f32 / 255.0) * 0.16,
            build_scale: 0.90 + (((h >> 8) & 0xff) as f32 / 255.0) * 0.22,
            skin_tone: ((h >> 16) % 5) as u8,
            hair_style: ((h >> 19) % 5) as u8,
            hair_color: ((h >> 22) % 5) as u8,
            coat_style: coat_style % 5,
            facial_hair: ((h >> 27) % 4) as u8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSheet {
    pub id: String,
    pub name: String,
    pub saint: Saint,
    pub social_class: SocialClass,
    pub vaagi: VaagiStatus,
    pub trade: String,
    pub debt_kronor: i64,
    pub level: u32,
    pub xp: u32,
    pub attributes: Attributes,
    pub skills: Skills,
    pub traits: Vec<TraitKind>,
    pub reputation: Vec<FactionRep>,
    pub inventory: Inventory,
    pub metabolism: Metabolism,
    pub pos: WorldPos,
    pub yaw: f32,
    pub spawn_region: RegionChoice,
    pub cause_of_death: Option<String>,
    #[serde(default = "default_age_years")]
    pub age_years: u8,
    #[serde(default)]
    pub backstory: String,
    #[serde(default)]
    pub home_pos: Option<WorldPos>,
    #[serde(default)]
    pub home_label: String,
    #[serde(default)]
    pub known_zones: Vec<KnownZone>,
    #[serde(default)]
    pub appearance: HumanoidAppearance,
}

impl CharacterSheet {
    pub fn max_carry_kg(&self) -> f32 {
        16.0 + (self.attributes.grit as f32 * 2.2) + (self.attributes.endurance as f32 * 1.1)
    }

    pub fn faction_score(&self, faction: Faction) -> i16 {
        self.reputation
            .iter()
            .find(|r| r.faction == faction)
            .map(|r| r.score)
            .unwrap_or(0)
    }

    pub fn has_physical_map(&self) -> bool {
        self.inventory.count(ItemKind::RegionalMap) > 0
            || self.inventory.count(ItemKind::VegabSurveyMap) > 0
    }

    pub fn has_vegab_survey_map(&self) -> bool {
        self.inventory.count(ItemKind::VegabSurveyMap) > 0
    }

    pub fn knows_point(&self, face: Face, x: f32, z: f32) -> bool {
        if self.has_vegab_survey_map() && matches!(face, Face::Innangaard | Face::Chasma) {
            return true;
        }
        self.known_zones.iter().any(|kz| {
            kz.face == face && ((kz.x - x).powi(2) + (kz.z - z).powi(2)).sqrt() <= kz.radius
        })
    }

    pub fn add_known_zone(
        &mut self,
        face: Face,
        x: f32,
        z: f32,
        radius: f32,
        label: impl Into<String>,
    ) -> bool {
        let min_sep = radius * 0.55;
        if self.known_zones.iter().any(|kz| {
            kz.face == face && ((kz.x - x).powi(2) + (kz.z - z).powi(2)).sqrt() < min_sep
        }) {
            return false;
        }
        if self.known_zones.len() >= 256 {
            return false;
        }
        self.known_zones.push(KnownZone {
            face,
            x,
            z,
            radius,
            label: label.into(),
        });
        true
    }
}

pub fn random_swedish_citizen_name(seed: u64) -> String {
    const FIRST: &[&str] = &[
        "Astrid", "Soren", "Freja", "Henrik", "Linnea", "Stellan", "Maja", "Oskar", "Ebba",
        "Viggo", "Signe", "Torsten", "Ingrid", "Hakon", "Lovisa", "Albin", "Klara", "Nils",
        "Ulrika", "Folke", "Dagny", "Gunnar", "Tove", "Ragnar", "Bodil", "Kaj", "Hilda", "Arvid",
        "Siri", "Bror", "Mikael", "Yrsa",
    ];
    const LAST: &[&str] = &[
        "Lindqvist", "Bergstrom", "Holm", "Soderberg", "Nystrom", "Ekman", "Forsberg", "Sandberg",
        "Lundgren", "Viklund", "Engstrom", "Hagg", "Blomqvist", "Sjoblom", "Hedlund", "Dahl",
        "Nordstrom", "Kallstrom", "Almqvist", "Vestergaard", "Falk", "Malmberg", "Stenberg",
        "Rydberg", "Akerlund", "Norberg", "Lindholm", "Wallin",
    ];
    let mut x = seed ^ 0x9e37_79b9_7f4a_7c15;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let f = FIRST[(x as usize) % FIRST.len()];
    let l = LAST[((x >> 16) as usize) % LAST.len()];
    format!("{f} {l}")
}
