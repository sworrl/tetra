use crate::coords::ChunkCoord;
use crate::rpg::Saint;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlueprintTarget {
    Foundation,
    Wall,
    DoorFrame,
    WindowWall,
    WoodShelf,
    MetalLocker,
    BedFrame,
    WorkTable,
    BlackoutShelter,
    LanternPost,
    VilhaelmiteGenerator,
    AutoMiner,
    OreRefinery,
}

impl BlueprintTarget {
    pub fn label(self) -> &'static str {
        match self {
            BlueprintTarget::Foundation => "Modular Foundation",
            BlueprintTarget::Wall => "Palisade / Concrete Wall",
            BlueprintTarget::DoorFrame => "Timber Door Frame",
            BlueprintTarget::WindowWall => "Window Wall Panel",
            BlueprintTarget::WoodShelf => "Wooden Storage Shelf",
            BlueprintTarget::MetalLocker => "Steel Storage Locker",
            BlueprintTarget::BedFrame => "Timber Bed Frame",
            BlueprintTarget::WorkTable => "Joiner Work Table",
            BlueprintTarget::BlackoutShelter => "Blackout Shelter",
            BlueprintTarget::LanternPost => "Lantern Post",
            BlueprintTarget::VilhaelmiteGenerator => "Vilhaelmite Generator",
            BlueprintTarget::AutoMiner => "VEGAB Auto-Miner Rig",
            BlueprintTarget::OreRefinery => "VEGAB Ore Refinery",
        }
    }

    pub fn materials_needed(self) -> u8 {
        match self {
            BlueprintTarget::Foundation => 2,
            BlueprintTarget::Wall => 2,
            BlueprintTarget::DoorFrame => 2,
            BlueprintTarget::WindowWall => 2,
            BlueprintTarget::WoodShelf => 2,
            BlueprintTarget::MetalLocker => 3,
            BlueprintTarget::BedFrame => 3,
            BlueprintTarget::WorkTable => 3,
            BlueprintTarget::LanternPost => 2,
            BlueprintTarget::BlackoutShelter => 4,
            BlueprintTarget::VilhaelmiteGenerator => 5,
            BlueprintTarget::AutoMiner => 6,
            BlueprintTarget::OreRefinery => 8,
        }
    }

    pub fn all() -> &'static [BlueprintTarget] {
        &[
            BlueprintTarget::Foundation,
            BlueprintTarget::Wall,
            BlueprintTarget::DoorFrame,
            BlueprintTarget::WindowWall,
            BlueprintTarget::WoodShelf,
            BlueprintTarget::MetalLocker,
            BlueprintTarget::BedFrame,
            BlueprintTarget::WorkTable,
            BlueprintTarget::BlackoutShelter,
            BlueprintTarget::LanternPost,
            BlueprintTarget::VilhaelmiteGenerator,
            BlueprintTarget::AutoMiner,
            BlueprintTarget::OreRefinery,
        ]
    }

    pub fn into_structure(self, yaw_deg: i16) -> StructureKind {
        match self {
            BlueprintTarget::Foundation => StructureKind::ModularFoundation { yaw_deg },
            BlueprintTarget::Wall => StructureKind::ModularWall { yaw_deg },
            BlueprintTarget::DoorFrame => StructureKind::ModularDoorFrame { yaw_deg },
            BlueprintTarget::WindowWall => StructureKind::ModularWindowWall { yaw_deg },
            BlueprintTarget::WoodShelf => StructureKind::WoodShelf { yaw_deg },
            BlueprintTarget::MetalLocker => StructureKind::MetalLocker { yaw_deg },
            BlueprintTarget::BedFrame => StructureKind::BedFrame { yaw_deg },
            BlueprintTarget::WorkTable => StructureKind::WorkTable { yaw_deg },
            BlueprintTarget::BlackoutShelter => StructureKind::BlackoutShelter,
            BlueprintTarget::LanternPost => StructureKind::LanternPost,
            BlueprintTarget::VilhaelmiteGenerator => StructureKind::VilhaelmiteGenerator {
                active: true,
                fuel: 100.0,
            },
            BlueprintTarget::AutoMiner => StructureKind::AutoMiner {
                active: true,
                stored_ore: 0,
                stored_rock: 0,
                yaw_deg,
            },
            BlueprintTarget::OreRefinery => StructureKind::OreRefinery {
                stored_ore: 0,
                stored_metal: 0,
                yaw_deg,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StructureKind {
    LanternPost,
    BlackoutShelter,
    VilhaelmiteGenerator { active: bool, fuel: f32 },
    Blueprint {
        target: BlueprintTarget,
        added: u8,
        required: u8,
        yaw_deg: i16,
    },
    ModularFoundation { yaw_deg: i16 },
    ModularWall { yaw_deg: i16 },
    ModularDoorFrame { yaw_deg: i16 },
    ModularWindowWall { yaw_deg: i16 },
    WoodShelf { yaw_deg: i16 },
    MetalLocker { yaw_deg: i16 },
    BedFrame { yaw_deg: i16 },
    WorkTable { yaw_deg: i16 },
    AutoMiner {
        active: bool,
        stored_ore: u32,
        stored_rock: u32,
        yaw_deg: i16,
    },
    OreRefinery {
        stored_ore: u32,
        stored_metal: u32,
        yaw_deg: i16,
    },
    DugPit,
    MinedVilhaelmite,
    CorpseMarker {
        char_name: String,
        saint: Saint,
        cause: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkEdit {
    pub lx: u8,
    pub lz: u8,
    pub kind: StructureKind,
    pub author: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainDeform {
    pub lx: u8,
    pub lz: u8,
    pub dh: f32,
    pub dug_rock: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VoxelOp {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub radius: f32,
    /// Negative carves tunnels/caves/shafts; positive builds solid mounds/ramps.
    pub strength: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkDelta {
    pub coord: ChunkCoord,
    pub version: u64,
    pub edits: Vec<ChunkEdit>,
    #[serde(default)]
    pub height_deltas: Vec<TerrainDeform>,
    #[serde(default)]
    pub voxel_ops: Vec<VoxelOp>,
    #[serde(default)]
    pub removed_pieces: Vec<u32>,
}

impl ChunkDelta {
    pub fn empty(coord: ChunkCoord) -> Self {
        Self {
            coord,
            version: 0,
            edits: Vec::new(),
            height_deltas: Vec::new(),
            voxel_ops: Vec::new(),
            removed_pieces: Vec::new(),
        }
    }

    pub fn is_piece_removed(&self, piece_id: u32) -> bool {
        self.removed_pieces.contains(&piece_id)
    }

    pub fn height_offset_at(&self, lx: u8, lz: u8) -> f32 {
        self.height_deltas
            .iter()
            .find(|d| d.lx == lx && d.lz == lz)
            .map(|d| d.dh)
            .unwrap_or(0.0)
    }

    pub fn compress_bytes(&self) -> Result<Vec<u8>, String> {
        let json = serde_json::to_vec(self).map_err(|e| format!("serialize delta: {e}"))?;
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(&json)
            .map_err(|e| format!("compress delta: {e}"))?;
        encoder
            .finish()
            .map_err(|e| format!("finish compress delta: {e}"))
    }

    pub fn decompress_bytes(bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = DeflateDecoder::new(bytes);
        let mut json = Vec::new();
        decoder
            .read_to_end(&mut json)
            .map_err(|e| format!("decompress delta: {e}"))?;
        serde_json::from_slice(&json).map_err(|e| format!("deserialize delta: {e}"))
    }
}
