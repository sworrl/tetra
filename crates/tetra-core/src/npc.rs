use crate::coords::WorldPos;
use crate::rpg::{Faction, Saint};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NpcRole {
    MolstadtCitizen,
    Shopkeeper,
    FornFemCleric,
    SlumScavenger,
    VegabWarden,
    ChasmaMiner,
    FjellvikHoldout,
    VaagiDrifter,
}

impl NpcRole {
    pub fn label(self) -> &'static str {
        match self {
            NpcRole::MolstadtCitizen => "Molstadt Citizen",
            NpcRole::Shopkeeper => "Provisioner",
            NpcRole::FornFemCleric => "Forn-Fem Cleric",
            NpcRole::SlumScavenger => "Lower Third Scavenger",
            NpcRole::VegabWarden => "VEGAB Security Warden",
            NpcRole::ChasmaMiner => "Chasma Contract Miner",
            NpcRole::FjellvikHoldout => "Fjellvik Holdout",
            NpcRole::VaagiDrifter => "Road Drifter",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NpcBehaviorState {
    Patrolling,
    Working,
    Sheltering,
    Talking,
    Alert,
}

impl NpcBehaviorState {
    pub fn label(self) -> &'static str {
        match self {
            NpcBehaviorState::Patrolling => "Patrolling",
            NpcBehaviorState::Working => "Working",
            NpcBehaviorState::Sheltering => "Sheltering",
            NpcBehaviorState::Talking => "In Conversation",
            NpcBehaviorState::Alert => "Alert",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NpcSnapshot {
    pub id: String,
    pub name: String,
    pub role: NpcRole,
    pub saint: Saint,
    pub faction: Faction,
    pub pos: WorldPos,
    pub yaw: f32,
    pub home_x: f32,
    pub home_z: f32,
    pub state: NpcBehaviorState,
    pub lantern_on: bool,
    pub hostile: bool,
}
