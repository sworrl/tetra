use tetra_core::{
    Attributes, CharacterSheet, Disposition, Face, Faction, FactionRep, HumanoidAppearance,
    Inventory, ItemKind, KnownZone, Metabolism, RegionChoice, Saint, Skills, SocialClass,
    TraitKind, VaagiStatus, WorldPos,
};
use tetra_worldgen::{find_nearest_home_building, tile_hash, WorldGenerator};
use uuid::Uuid;

/// Deterministically rolls a new Tetra character with FNV RPG stats, Zomboid starter pack,
/// SCUM metabolism, and class-gated spawn location.
pub fn roll_character(
    seed: u64,
    account_nonce: u64,
    name: String,
    requested_region: RegionChoice,
    disposition: Disposition,
    gen: &WorldGenerator,
) -> CharacterSheet {
    let h0 = tile_hash(seed ^ account_nonce.wrapping_mul(0x9e37_79b9), Face::Innangaard, 17, -31);
    let h1 = tile_hash(h0, Face::Chasma, 71, 13);
    let h2 = tile_hash(h1, Face::Perata, -43, 89);

    let class_roll = h0 % 100;
    let social_class = match class_roll {
        0..=24 => SocialClass::Slums,
        25..=64 => SocialClass::LowerWorking,
        65..=89 => SocialClass::Middle,
        90..=97 => SocialClass::Upper,
        _ => SocialClass::AsterholmFringe,
    };

    let saint_roll = h1 % 100;
    let saint = if saint_roll == 99 {
        Saint::TheFifth
    } else if disposition == Disposition::Defiant && saint_roll < 28 {
        Saint::Unassigned
    } else if social_class == SocialClass::Slums && saint_roll < 15 {
        Saint::Unassigned
    } else {
        match disposition {
            Disposition::Compassionate => Saint::Milena,
            Disposition::Analytical => Saint::Phobos,
            Disposition::Ambitious => Saint::Vlad,
            Disposition::Mystic => Saint::Valeda,
            Disposition::Defiant => match saint_roll % 4 {
                0 => Saint::Phobos,
                1 => Saint::Valeda,
                2 => Saint::Vlad,
                _ => Saint::Milena,
            },
        }
    };

    let vaagi_roll = (h1 >> 16) % 1000;
    let vaagi = if vaagi_roll < 5 {
        VaagiStatus::Valder
    } else if vaagi_roll < 205 {
        VaagiStatus::Latent
    } else {
        VaagiStatus::None
    };

    let mut attributes = match social_class {
        SocialClass::Slums => Attributes {
            grit: 6,
            perception: 6,
            endurance: 7,
            presence: 3,
            intellect: 4,
            agility: 6,
        },
        SocialClass::LowerWorking => Attributes {
            grit: 7,
            perception: 5,
            endurance: 7,
            presence: 4,
            intellect: 5,
            agility: 5,
        },
        SocialClass::Middle => Attributes {
            grit: 5,
            perception: 6,
            endurance: 5,
            presence: 6,
            intellect: 6,
            agility: 5,
        },
        SocialClass::Upper => Attributes {
            grit: 4,
            perception: 6,
            endurance: 4,
            presence: 7,
            intellect: 7,
            agility: 5,
        },
        SocialClass::AsterholmFringe => Attributes {
            grit: 4,
            perception: 6,
            endurance: 5,
            presence: 8,
            intellect: 7,
            agility: 5,
        },
    };

    match disposition {
        Disposition::Compassionate => attributes.presence = (attributes.presence + 1).min(10),
        Disposition::Analytical => attributes.intellect = (attributes.intellect + 1).min(10),
        Disposition::Ambitious => attributes.grit = (attributes.grit + 1).min(10),
        Disposition::Mystic => attributes.perception = (attributes.perception + 1).min(10),
        Disposition::Defiant => attributes.agility = (attributes.agility + 1).min(10),
    }

    let mut skills = Skills {
        mining: 12 + attributes.grit * 2,
        mechanics: 10 + attributes.intellect * 2,
        survival: 14 + attributes.endurance * 2,
        alchemy: 10 + attributes.intellect * 2,
        speech: 10 + attributes.presence * 2,
        barter: 10 + attributes.presence * 2,
        medicine: 10 + attributes.perception * 2,
        vaagi_control: match vaagi {
            VaagiStatus::None => 2,
            VaagiStatus::Latent => 14,
            VaagiStatus::Valder => 38,
        },
    };

    let starting_trait = match social_class {
        SocialClass::Slums => TraitKind::NightShift,
        SocialClass::LowerWorking => TraitKind::ChasmaLungs,
        SocialClass::Middle => TraitKind::SteadyHands,
        SocialClass::Upper => TraitKind::CompanyMan,
        SocialClass::AsterholmFringe => TraitKind::SpireWatcher,
    };
    if starting_trait == TraitKind::SteadyHands {
        skills.mechanics = (skills.mechanics + 10).min(100);
        skills.alchemy = (skills.alchemy + 8).min(100);
    }

    let trade = match social_class {
        SocialClass::Slums => "Scavenger / Night Sweeper",
        SocialClass::LowerWorking => "VEGAB Rail & Shaft Contractor",
        SocialClass::Middle => "Switchboard & Lamp Tech",
        SocialClass::Upper => "Council Clerk / Auditor",
        SocialClass::AsterholmFringe => "Asterholm Courier",
    }
    .to_string();

    let debt_kronor = match social_class {
        SocialClass::Slums => 1_800,
        SocialClass::LowerWorking => 3_400,
        SocialClass::Middle => 1_200,
        SocialClass::Upper => 250,
        SocialClass::AsterholmFringe => 0,
    };

    let reputation = vec![
        FactionRep {
            faction: Faction::Vegab,
            score: match social_class {
                SocialClass::LowerWorking | SocialClass::Upper => 20,
                SocialClass::Slums => -25,
                _ => 0,
            },
        },
        FactionRep {
            faction: Faction::PoliticalCouncil,
            score: match social_class {
                SocialClass::Slums => -35,
                SocialClass::LowerWorking => -10,
                SocialClass::Upper | SocialClass::AsterholmFringe => 25,
                _ => 0,
            },
        },
        FactionRep {
            faction: Faction::FjellvikHoldouts,
            score: match social_class {
                SocialClass::Slums | SocialClass::LowerWorking => 20,
                SocialClass::Upper => -25,
                _ => 5,
            },
        },
        FactionRep {
            faction: Faction::MolstadtUnderground,
            score: match social_class {
                SocialClass::Slums => 30,
                SocialClass::AsterholmFringe => -15,
                _ => 5,
            },
        },
        FactionRep {
            faction: Faction::FornFemClergy,
            score: match saint {
                Saint::Unassigned | Saint::TheFifth => -20,
                _ => 15,
            },
        },
    ];

    // Spawn gating: lower classes are steered away from upper districts; higher classes can enter anywhere allowed.
    let effective_region = match social_class {
        SocialClass::Slums => match requested_region {
            RegionChoice::MolstadtOutskirts => RegionChoice::LowerThird,
            other => other,
        },
        _ => requested_region,
    };

    let (face, base_x, base_z) = match effective_region {
        RegionChoice::LowerThird => (Face::Innangaard, -40.0, -140.0),
        RegionChoice::MolstadtOutskirts => (Face::Innangaard, -40.0, 70.0),
        RegionChoice::RailCorridor => (Face::Innangaard, 20.0, 20.0),
        RegionChoice::ChasmaFrontier => (Face::Chasma, 340.0, -36.0),
    };

    let age_years = 22 + ((h0 >> 32) % 31) as u8;
    let appearance = HumanoidAppearance::from_seed(h0 ^ h2, social_class);

    let dx = ((h2 & 0xff) as f32 / 255.0 - 0.5) * 48.0;
    let dz = (((h2 >> 8) & 0xff) as f32 / 255.0 - 0.5) * 48.0;
    let (sx, sy, sz, home_label) =
        find_nearest_home_building(gen, face, base_x + dx, base_z + dz);
    let home_pos = WorldPos::new(face, sx, sy, sz);

    let mut inventory = Inventory::default_starter_containers();
    let _ = inventory.add_item(ItemKind::Pickaxe, 1);
    let _ = inventory.add_item(ItemKind::Wrench, 1);
    let _ = inventory.add_item(ItemKind::DistillKit, 1);
    let _ = inventory.add_item(ItemKind::CleanWater, 2);
    let _ = inventory.add_item(ItemKind::NoodleSoup, 1);
    let _ = inventory.add_item(ItemKind::CannedRation, 1);
    let _ = inventory.add_item(ItemKind::GlassVial, 2);
    let _ = inventory.add_item(ItemKind::BloomHerb, 2);
    let _ = inventory.add_item(ItemKind::MorkerMoss, 2);
    let _ = inventory.add_item(ItemKind::Timber, 4);
    let _ = inventory.add_item(ItemKind::ScrapRock, 4);
    let _ = inventory.add_item(ItemKind::Cloth, 2);

    let mut known_zones = vec![KnownZone {
        face,
        x: sx,
        z: sz,
        radius: if age_years >= 38 { 650.0 } else { 420.0 },
        label: format!("Home: {home_label}"),
    }];

    match social_class {
        SocialClass::Slums => {
            if age_years >= 36 {
                known_zones.push(KnownZone {
                    face: Face::Innangaard,
                    x: -45.0,
                    z: -240.0,
                    radius: 460.0,
                    label: "Lower Third Drains".into(),
                });
            }
        }
        SocialClass::LowerWorking => {
            if age_years >= 30 {
                let _ = inventory.add_item(ItemKind::RegionalMap, 1);
            }
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 0.0,
                z: 32.0,
                radius: 480.0,
                label: "Molstadt Plaza".into(),
            });
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 58.0,
                z: 12.0,
                radius: 420.0,
                label: "VEGAB Rail Yard".into(),
            });
        }
        SocialClass::Middle => {
            let _ = inventory.add_item(ItemKind::RegionalMap, 1);
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 0.0,
                z: 32.0,
                radius: 520.0,
                label: "Molstadt Plaza".into(),
            });
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 58.0,
                z: 180.0,
                radius: 520.0,
                label: "VEGAB Rail Corridor".into(),
            });
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 760.0,
                z: 180.0,
                radius: 550.0,
                label: "Fjellvik Trail".into(),
            });
        }
        SocialClass::Upper | SocialClass::AsterholmFringe => {
            let _ = inventory.add_item(ItemKind::VegabSurveyMap, 1);
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 0.0,
                z: 32.0,
                radius: 650.0,
                label: "Molstadt Plaza".into(),
            });
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 0.0,
                z: 5000.0,
                radius: 900.0,
                label: "Asterholm Council".into(),
            });
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 0.0,
                z: 9400.0,
                radius: 750.0,
                label: "The Peak Approach".into(),
            });
            known_zones.push(KnownZone {
                face: Face::Innangaard,
                x: 6820.0,
                z: 0.0,
                radius: 620.0,
                label: "Breakthrough Pass".into(),
            });
        }
    }

    if age_years >= 38 && !matches!(social_class, SocialClass::Upper | SocialClass::AsterholmFringe) {
        known_zones.push(KnownZone {
            face: Face::Innangaard,
            x: 0.0,
            z: -1200.0,
            radius: 500.0,
            label: "Old Highway Milepost".into(),
        });
    }

    let map_note = if inventory.count(ItemKind::VegabSurveyMap) > 0 {
        "Carrying a stamped VEGAB Survey Map."
    } else if inventory.count(ItemKind::RegionalMap) > 0 {
        "Carrying a creased Regional Map."
    } else {
        "No physical map in pack yet; relying on lived memory of home streets."
    };
    let backstory = format!(
        "Age {age_years}, {} raised on {} in {}. Works as {} ({}). Keeps a room at {}. {}",
        social_class.label(),
        face.display_name(),
        saint.label(),
        trade,
        disposition.label(),
        home_label,
        map_note
    );

    CharacterSheet {
        id: Uuid::new_v4().to_string(),
        name,
        saint,
        social_class,
        vaagi,
        trade,
        debt_kronor,
        level: 1,
        xp: 0,
        attributes,
        skills,
        traits: vec![starting_trait],
        reputation,
        inventory,
        metabolism: Metabolism::healthy(),
        pos: home_pos,
        yaw: 0.0,
        spawn_region: effective_region,
        cause_of_death: None,
        age_years,
        backstory,
        home_pos: Some(home_pos),
        home_label,
        known_zones,
        appearance,
    }
}
