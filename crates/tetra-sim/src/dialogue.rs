use tetra_core::{CharacterSheet, Faction, ItemKind, NpcRole, Saint};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillCheck {
    None,
    Skill { name: &'static str, min: u8 },
    Attr { name: &'static str, min: u8 },
    FactionMin { faction: Faction, min: i16 },
    SaintIs(Saint),
}

#[derive(Debug, Clone)]
pub struct DialogueOption {
    pub label: &'static str,
    pub check: SkillCheck,
    pub response_pass: &'static str,
    pub response_fail: &'static str,
    pub rep_delta: Option<(Faction, i16)>,
    pub trade_item: Option<ItemKind>,
}

pub fn check_passes(sheet: &CharacterSheet, check: SkillCheck) -> bool {
    match check {
        SkillCheck::None => true,
        SkillCheck::Skill { name, min } => {
            let val = match name {
                "mining" => sheet.skills.mining,
                "mechanics" => sheet.skills.mechanics,
                "survival" => sheet.skills.survival,
                "alchemy" => sheet.skills.alchemy,
                "speech" => sheet.skills.speech,
                "barter" => sheet.skills.barter,
                "medicine" => sheet.skills.medicine,
                "vaagi_control" => sheet.skills.vaagi_control,
                _ => 0,
            };
            val >= min
        }
        SkillCheck::Attr { name, min } => {
            let val = match name {
                "grit" => sheet.attributes.grit,
                "perception" => sheet.attributes.perception,
                "endurance" => sheet.attributes.endurance,
                "presence" => sheet.attributes.presence,
                "intellect" => sheet.attributes.intellect,
                "agility" => sheet.attributes.agility,
                _ => 0,
            };
            val >= min
        }
        SkillCheck::FactionMin { faction, min } => sheet.faction_score(faction) >= min,
        SkillCheck::SaintIs(saint) => sheet.saint == saint,
    }
}

pub fn evaluate_option(
    sheet: &mut CharacterSheet,
    opt: &DialogueOption,
) -> (bool, &'static str) {
    let (ok, msg, _) = evaluate_npc_option(sheet, opt);
    (ok, msg)
}

pub fn evaluate_npc_option(
    sheet: &mut CharacterSheet,
    opt: &DialogueOption,
) -> (bool, &'static str, Option<ItemKind>) {
    let ok = check_passes(sheet, opt.check);
    if ok {
        if let Some((faction, delta)) = opt.rep_delta {
            if let Some(entry) = sheet.reputation.iter_mut().find(|r| r.faction == faction) {
                entry.score = (entry.score + delta).clamp(-100, 100);
            }
        }
        let granted = if let Some(item) = opt.trade_item {
            if sheet.inventory.add_item(item, 1).is_ok() {
                Some(item)
            } else {
                None
            }
        } else {
            None
        };
        (true, opt.response_pass, granted)
    } else {
        (false, opt.response_fail, None)
    }
}

pub fn vegab_contract_terminal_options() -> Vec<DialogueOption> {
    vec![
        DialogueOption {
            label: "[Speech 24] Request hazard payout for Chasma shift.",
            check: SkillCheck::Skill {
                name: "speech",
                min: 24,
            },
            response_pass: "Terminal prints a begrudging 400 kronor stipend voucher.",
            response_fail: "Terminal rejects query: contractor status waives hazard claims.",
            rep_delta: Some((Faction::Vegab, -5)),
            trade_item: None,
        },
        DialogueOption {
            label: "[Mechanics 22] Bypass fuel lock on rail yard pump.",
            check: SkillCheck::Skill {
                name: "mechanics",
                min: 22,
            },
            response_pass: "Relay clicks open. Yard generator line restored.",
            response_fail: "Tamper seal trips; incident logged to VEGAB security.",
            rep_delta: Some((Faction::FjellvikHoldouts, 10)),
            trade_item: None,
        },
    ]
}

pub fn npc_dialogue_options(role: NpcRole) -> Vec<DialogueOption> {
    match role {
        NpcRole::Shopkeeper => vec![
            DialogueOption {
                label: "[Barter 14] Trade local rumors for a sealed ration.",
                check: SkillCheck::Skill {
                    name: "barter",
                    min: 14,
                },
                response_pass: "Provisioner slides a dented tin across the counter: 'Keep quiet where you got this.'",
                response_fail: "Provisioner shakes head: 'Bring real salvage next time, neighbor.'",
                rep_delta: Some((Faction::MolstadtUnderground, 5)),
                trade_item: Some(ItemKind::CannedRation),
            },
            DialogueOption {
                label: "Spare a canteen refill before Morker hits?",
                check: SkillCheck::None,
                response_pass: "You top up 1x Clean Water from the shopkeeper's rainwater butt.",
                response_fail: "",
                rep_delta: None,
                trade_item: Some(ItemKind::CleanWater),
            },
        ],
        NpcRole::FornFemCleric => vec![
            DialogueOption {
                label: "[Saint: Milena] Ask for a silent cleansing draught.",
                check: SkillCheck::SaintIs(Saint::Milena),
                response_pass: "'Milena keeps the greyness from your marrow.' Handed 1x Chelation Tincture.",
                response_fail: "Cleric studies your eyes: 'Only those under Milena or versed in alchemy keep it down.'",
                rep_delta: Some((Faction::FornFemClergy, 8)),
                trade_item: Some(ItemKind::ChelationTincture),
            },
            DialogueOption {
                label: "[Alchemy 18] Discuss Morker Moss heavy-metal chelation.",
                check: SkillCheck::Skill {
                    name: "alchemy",
                    min: 18,
                },
                response_pass: "Impressed, the cleric shares a spare vial of Chelation Tincture.",
                response_fail: "Cleric murmurs a prayer over a dry brass censer and says nothing further.",
                rep_delta: Some((Faction::FornFemClergy, 6)),
                trade_item: Some(ItemKind::ChelationTincture),
            },
        ],
        NpcRole::SlumScavenger => vec![
            DialogueOption {
                label: "[Survival 15] Where does drainage collect away from VEGAB?",
                check: SkillCheck::Skill {
                    name: "survival",
                    min: 15,
                },
                response_pass: "'Follow the wet slag east past the rails, or sink your own bore pit. Take this scrap.'",
                response_fail: "'Eyes on your own boots, uptowner.'",
                rep_delta: Some((Faction::MolstadtUnderground, 6)),
                trade_item: Some(ItemKind::ScrapMetal),
            },
            DialogueOption {
                label: "What's word in Lower Third?",
                check: SkillCheck::None,
                response_pass: "'Rent climbs before Bloom ends. Nobody owns the well pumps anymore.'",
                response_fail: "",
                rep_delta: None,
                trade_item: None,
            },
        ],
        NpcRole::VegabWarden => vec![
            DialogueOption {
                label: "[Speech 20] Show contractor transit clearance for the Breakthrough Pass.",
                check: SkillCheck::Skill {
                    name: "speech",
                    min: 20,
                },
                response_pass: "Warden stamps your sleeve cuff: 'Two months rig shift, no detours off the track.'",
                response_fail: "Warden taps baton: 'Unregistered diggers stay clear of VEGAB rail bed.'",
                rep_delta: Some((Faction::Vegab, 5)),
                trade_item: Some(ItemKind::ElectrolyteBrew),
            },
            DialogueOption {
                label: "Ask about the Olympus edge ridges.",
                check: SkillCheck::None,
                response_pass: "'Wait till you climb past the bend. Gravity pulls you sideways back down toward Molstadt.'",
                response_fail: "",
                rep_delta: None,
                trade_item: None,
            },
        ],
        NpcRole::ChasmaMiner => vec![
            DialogueOption {
                label: "[Mining 16] Compare Auto-Miner placement near red rock veins.",
                check: SkillCheck::Skill {
                    name: "mining",
                    min: 16,
                },
                response_pass: "'Drop a Vilhaelmite Generator within 34m and an Ore Refinery within 38m. Here, chew moss.'",
                response_fail: "'Keep coughing like that and you won't last a Bloom shift.'",
                rep_delta: Some((Faction::Vegab, 4)),
                trade_item: Some(ItemKind::MorkerMoss),
            },
            DialogueOption {
                label: "Need water out here?",
                check: SkillCheck::None,
                response_pass: "'Every drop comes through the pass on flatcars. Guard your canisters.'",
                response_fail: "",
                rep_delta: None,
                trade_item: None,
            },
        ],
        NpcRole::FjellvikHoldout => vec![
            DialogueOption {
                label: "[Mechanics 18] Help bypass a frost-locked generator coil.",
                check: SkillCheck::Skill {
                    name: "mechanics",
                    min: 18,
                },
                response_pass: "'Clean splice. Take these field wraps.' (+1 Field Bandage)",
                response_fail: "Holdout watches your hands suspiciously: 'Leave the wrench alone.'",
                rep_delta: Some((Faction::FjellvikHoldouts, 8)),
                trade_item: Some(ItemKind::FieldBandage),
            },
            DialogueOption {
                label: "Ask about crossing toward Perata.",
                check: SkillCheck::None,
                response_pass: "'Sheer 200-meter basalt ridges and sixty degrees of sideways gravity. Nobody climbs over without a seam.'",
                response_fail: "",
                rep_delta: None,
                trade_item: None,
            },
        ],
        NpcRole::VaagiDrifter => vec![
            DialogueOption {
                label: "[Perception 6] Watch the dust along the highway berm.",
                check: SkillCheck::Attr {
                    name: "perception",
                    min: 6,
                },
                response_pass: "Drifter nods toward the dry cut: 'Deep caves down past six meters hold clean veins if you dig down.'",
                response_fail: "Drifter pulls his hood low against the wind and walks on.",
                rep_delta: None,
                trade_item: Some(ItemKind::BloomHerb),
            },
        ],
        NpcRole::MolstadtCitizen => vec![
            DialogueOption {
                label: "[Presence 5] Trade greetings on the street.",
                check: SkillCheck::Attr {
                    name: "presence",
                    min: 5,
                },
                response_pass: "'Morker is coming faster this cycle. Keep kerosene and canned rations dry.'",
                response_fail: "Citizen hurries past without looking up.",
                rep_delta: None,
                trade_item: None,
            },
        ],
    }
}
