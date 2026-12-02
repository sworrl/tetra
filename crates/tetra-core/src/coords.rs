use serde::{Deserialize, Serialize};

pub const CHUNK_SIZE: usize = 16;
pub const TILE_SIZE: f32 = 2.0;
pub const CHUNK_WORLD_SIZE: f32 = CHUNK_SIZE as f32 * TILE_SIZE;

/// The four faces of the Tetrahedron.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Face {
    Innangaard,
    Chasma,
    Perata,
    Neder,
}

impl Face {
    pub fn display_name(self) -> &'static str {
        match self {
            Face::Innangaard => "Innangaard",
            Face::Chasma => "Chasma",
            Face::Perata => "Perata",
            Face::Neder => "Neder",
        }
    }

    pub fn color_hint(self) -> &'static str {
        match self {
            Face::Innangaard => "Yellow",
            Face::Chasma => "Red",
            Face::Perata => "Green",
            Face::Neder => "Blue",
        }
    }

    pub fn db_key(self) -> &'static str {
        match self {
            Face::Innangaard => "innangaard",
            Face::Chasma => "chasma",
            Face::Perata => "perata",
            Face::Neder => "neder",
        }
    }

    pub fn from_db_key(s: &str) -> Option<Self> {
        match s {
            "innangaard" => Some(Face::Innangaard),
            "chasma" => Some(Face::Chasma),
            "perata" => Some(Face::Perata),
            "neder" => Some(Face::Neder),
            _ => None,
        }
    }
}

/// Persistent chunk key across any face of the Tetra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ChunkCoord {
    pub face: Face,
    pub cx: i32,
    pub cy: i32,
}

impl ChunkCoord {
    pub fn new(face: Face, cx: i32, cy: i32) -> Self {
        Self { face, cx, cy }
    }

    pub fn from_world(face: Face, x: f32, z: f32) -> Self {
        Self {
            face,
            cx: (x / CHUNK_WORLD_SIZE).floor() as i32,
            cy: (z / CHUNK_WORLD_SIZE).floor() as i32,
        }
    }

    pub fn world_origin(self) -> (f32, f32) {
        (
            self.cx as f32 * CHUNK_WORLD_SIZE,
            self.cy as f32 * CHUNK_WORLD_SIZE,
        )
    }

    /// Returns local tile `(lx, lz)` inside this chunk for a world `(x, z)`.
    pub fn local_tile(x: f32, z: f32) -> (u8, u8) {
        let tx = (x / TILE_SIZE).floor() as i32;
        let tz = (z / TILE_SIZE).floor() as i32;
        let lx = tx.rem_euclid(CHUNK_SIZE as i32) as u8;
        let lz = tz.rem_euclid(CHUNK_SIZE as i32) as u8;
        (lx, lz)
    }

    pub fn tile_world_center(self, lx: u8, lz: u8) -> (f32, f32) {
        let (ox, oz) = self.world_origin();
        (
            ox + (lx as f32 + 0.5) * TILE_SIZE,
            oz + (lz as f32 + 0.5) * TILE_SIZE,
        )
    }

    pub fn neighbors_radius(self, r: i32) -> Vec<ChunkCoord> {
        let mut out = Vec::with_capacity(((r * 2 + 1) * (r * 2 + 1)) as usize);
        for dy in -r..=r {
            for dx in -r..=r {
                out.push(ChunkCoord::new(self.face, self.cx + dx, self.cy + dy));
            }
        }
        out
    }
}

/// World-space position anchored to a Tetra face.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WorldPos {
    pub face: Face,
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl WorldPos {
    pub fn new(face: Face, x: f32, y: f32, z: f32) -> Self {
        Self { face, x, y, z }
    }

    pub fn chunk_coord(&self) -> ChunkCoord {
        ChunkCoord::from_world(self.face, self.x, self.z)
    }

    pub fn distance_xz(&self, other: &WorldPos) -> f32 {
        if self.face != other.face {
            return f32::INFINITY;
        }
        let dx = self.x - other.x;
        let dz = self.z - other.z;
        (dx * dx + dz * dz).sqrt()
    }
}
