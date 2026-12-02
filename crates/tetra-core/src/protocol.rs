use crate::clock::TetraClock;
use crate::coords::{ChunkCoord, WorldPos};
use crate::delta::{ChunkDelta, ChunkEdit, StructureKind, TerrainDeform, VoxelOp};
use crate::items::{ItemKind, RecipeId};
use crate::npc::NpcSnapshot;
use crate::rpg::{CharacterSheet, Disposition, HumanoidAppearance, RegionChoice, Saint, SocialClass};
use crate::weather::WeatherState;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSnapshot {
    pub id: String,
    pub name: String,
    pub saint: Saint,
    pub social_class: SocialClass,
    pub pos: WorldPos,
    pub yaw: f32,
    pub alive: bool,
    #[serde(default)]
    pub appearance: HumanoidAppearance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMsg {
    Join {
        name: String,
        region: RegionChoice,
        disposition: Disposition,
        #[serde(default)]
        account_id: Option<String>,
        #[serde(default)]
        auth_key_hex: Option<String>,
        #[serde(default)]
        appearance: Option<HumanoidAppearance>,
    },
    Move {
        pos: WorldPos,
        yaw: f32,
    },
    PlaceEdit {
        coord: ChunkCoord,
        lx: u8,
        lz: u8,
        kind: StructureKind,
    },
    InteractStructure {
        coord: ChunkCoord,
        lx: u8,
        lz: u8,
    },
    MineVilhaelmite {
        coord: ChunkCoord,
        lx: u8,
        lz: u8,
    },
    DeformTerrain {
        coord: ChunkCoord,
        lx: u8,
        lz: u8,
        dh: f32,
    },
    VoxelEdit {
        coord: ChunkCoord,
        op: VoxelOp,
    },
    DeconstructPiece {
        coord: ChunkCoord,
        piece_id: u32,
        piece_label: String,
    },
    TalkNpc {
        npc_id: String,
        option_idx: usize,
    },
    EngageNpc {
        npc_id: String,
    },
    DisengageNpc {
        npc_id: String,
    },
    GatherNearby,
    Craft {
        recipe: RecipeId,
    },
    UseItem {
        item: ItemKind,
    },
    Relieve,
    DevToggleSeason,
    Respawn {
        name: String,
        region: RegionChoice,
        disposition: Disposition,
        #[serde(default)]
        account_id: Option<String>,
        #[serde(default)]
        auth_key_hex: Option<String>,
        #[serde(default)]
        appearance: Option<HumanoidAppearance>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ServerMsg {
    Welcome {
        seed: u64,
        character: CharacterSheet,
        clock: TetraClock,
        global_vilhaelmite_pct: f32,
        dev_mode: bool,
        #[serde(default)]
        weather: WeatherState,
        #[serde(default)]
        npcs: Vec<NpcSnapshot>,
    },
    WorldTick {
        clock: TetraClock,
        global_vilhaelmite_pct: f32,
        players: Vec<PlayerSnapshot>,
        #[serde(default)]
        weather: WeatherState,
        #[serde(default)]
        npcs: Vec<NpcSnapshot>,
    },
    ChunkSync {
        delta: ChunkDelta,
    },
    ChunkPatched {
        coord: ChunkCoord,
        version: u64,
        edit: ChunkEdit,
    },
    TerrainDeformed {
        coord: ChunkCoord,
        version: u64,
        deform: TerrainDeform,
    },
    VoxelEdited {
        coord: ChunkCoord,
        version: u64,
        op: VoxelOp,
    },
    PieceRemoved {
        coord: ChunkCoord,
        version: u64,
        piece_id: u32,
    },
    CharacterSync {
        character: CharacterSheet,
        log_messages: Vec<String>,
    },
    CharacterDied {
        cause: String,
        corpse_pos: WorldPos,
        corpse_edit: ChunkEdit,
        coord: ChunkCoord,
    },
    SystemLog {
        message: String,
    },
    Error {
        message: String,
    },
}
