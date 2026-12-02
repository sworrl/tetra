use crate::{PropKind, WorldGenerator};
use tetra_core::{ChunkCoord, Face, ItemKind, CHUNK_WORLD_SIZE, TILE_SIZE};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteriorPieceKind {
    FloorSlab,
    WallPanel,
    WindowWall,
    DoorFrame,
    InteriorPartition,
    WoodShelf,
    MetalLocker,
    BedFrame,
    WorkTable,
    KitchenCounter,
    StoveHeater,
}

impl InteriorPieceKind {
    pub fn label(self) -> &'static str {
        match self {
            InteriorPieceKind::FloorSlab => "Floor Slab",
            InteriorPieceKind::WallPanel => "Wall Panel",
            InteriorPieceKind::WindowWall => "Window Wall",
            InteriorPieceKind::DoorFrame => "Door Frame",
            InteriorPieceKind::InteriorPartition => "Interior Partition",
            InteriorPieceKind::WoodShelf => "Wooden Shelf",
            InteriorPieceKind::MetalLocker => "Steel Locker",
            InteriorPieceKind::BedFrame => "Bed Frame",
            InteriorPieceKind::WorkTable => "Work Table",
            InteriorPieceKind::KitchenCounter => "Kitchen Counter",
            InteriorPieceKind::StoveHeater => "Stove / Heater",
        }
    }

    pub fn is_structural_floor(self) -> bool {
        matches!(self, InteriorPieceKind::FloorSlab)
    }

    pub fn is_interactable(self) -> bool {
        matches!(
            self,
            InteriorPieceKind::WoodShelf
                | InteriorPieceKind::MetalLocker
                | InteriorPieceKind::BedFrame
                | InteriorPieceKind::WorkTable
                | InteriorPieceKind::KitchenCounter
                | InteriorPieceKind::StoveHeater
        )
    }

    pub fn deconstruct_yield(self) -> &'static [(ItemKind, u32)] {
        match self {
            InteriorPieceKind::FloorSlab => &[(ItemKind::ScrapRock, 2)],
            InteriorPieceKind::WallPanel => &[(ItemKind::Timber, 2), (ItemKind::ScrapRock, 1)],
            InteriorPieceKind::WindowWall => &[(ItemKind::Timber, 1), (ItemKind::GlassVial, 1)],
            InteriorPieceKind::DoorFrame => &[(ItemKind::Timber, 2), (ItemKind::ScrapMetal, 1)],
            InteriorPieceKind::InteriorPartition => &[(ItemKind::Timber, 2)],
            InteriorPieceKind::WoodShelf => &[(ItemKind::Timber, 2)],
            InteriorPieceKind::MetalLocker => &[(ItemKind::ScrapMetal, 2)],
            InteriorPieceKind::BedFrame => &[(ItemKind::Timber, 2), (ItemKind::Cloth, 1)],
            InteriorPieceKind::WorkTable => &[(ItemKind::Timber, 2), (ItemKind::ScrapMetal, 1)],
            InteriorPieceKind::KitchenCounter => &[(ItemKind::Timber, 1), (ItemKind::ScrapMetal, 1)],
            InteriorPieceKind::StoveHeater => &[(ItemKind::ScrapMetal, 3)],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InteriorPiece {
    pub piece_id: u32,
    pub kind: InteriorPieceKind,
    /// Local coordinates relative to the building center on ground plane (`y=0` is foundation top/base).
    pub local_pos: [f32; 3],
    pub size: [f32; 3],
    pub yaw_rad: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuildingInteriorPlan {
    pub width: f32,
    pub depth: f32,
    pub ceiling_h: f32,
    pub doorway_local: [f32; 3],
    pub pieces: Vec<InteriorPiece>,
}

#[inline]
fn make_piece_id(lx: u8, lz: u8, idx: usize) -> u32 {
    (((lx as u32) & 0xFF) << 24) | (((lz as u32) & 0xFF) << 16) | ((idx as u32) & 0xFFFF)
}

/// Generates a modular Project-Zomboid-style hollow walk-in ground floor for the 6 building types.
pub fn generate_building_interior(
    prop_hash: u64,
    kind: PropKind,
    lx: u8,
    lz: u8,
) -> Option<BuildingInteriorPlan> {
    let (width, depth, ceiling_h) = match kind {
        PropKind::EuroTenement => {
            let w = 6.2 + ((prop_hash >> 4) % 3) as f32 * 0.6;
            let d = 5.2 + ((prop_hash >> 6) % 2) as f32 * 0.6;
            (w, d, 3.2)
        }
        PropKind::BrutalistBlock => (7.4, 5.6, 3.2),
        PropKind::AsterholmVilla => (7.4, 6.2, 3.3),
        PropKind::SlumShanty => (4.4, 3.8, 2.8),
        PropKind::OldHouse => (5.2, 4.6, 3.0),
        PropKind::VegabBarracks => (5.6, 4.4, 3.0),
        _ => return None,
    };

    let mut pieces = Vec::new();
    let wall_t = 0.28;
    let hw = width * 0.5;
    let hd = depth * 0.5;
    let floor_top = 0.30;
    let wall_h = ceiling_h - floor_top;
    let wall_cy = floor_top + wall_h * 0.5;

    let mut push = |kind: InteriorPieceKind, local_pos: [f32; 3], size: [f32; 3], yaw_rad: f32| {
        let idx = pieces.len() + 1;
        pieces.push(InteriorPiece {
            piece_id: make_piece_id(lx, lz, idx),
            kind,
            local_pos,
            size,
            yaw_rad,
        });
    };

    // Ground floor slab + entry threshold step on +Z so terrain slope never blocks walk-in entry.
    push(
        InteriorPieceKind::FloorSlab,
        [0.0, 0.15, 0.0],
        [width + 0.30, 0.30, depth + 0.30],
        0.0,
    );
    push(
        InteriorPieceKind::FloorSlab,
        [0.0, 0.12, hd + 0.60],
        [2.2, 0.24, 1.15],
        0.0,
    );

    // Back wall (-Z): split into 2 panels with a window panel in the center.
    let back_side = ((width - 1.8) * 0.5).max(1.0);
    push(
        InteriorPieceKind::WallPanel,
        [-hw + back_side * 0.5, wall_cy, -hd + wall_t * 0.5],
        [back_side, wall_h, wall_t],
        0.0,
    );
    push(
        InteriorPieceKind::WindowWall,
        [0.0, wall_cy, -hd + wall_t * 0.5],
        [(width - 2.0 * back_side).max(1.2), wall_h, wall_t],
        0.0,
    );
    push(
        InteriorPieceKind::WallPanel,
        [hw - back_side * 0.5, wall_cy, -hd + wall_t * 0.5],
        [back_side, wall_h, wall_t],
        0.0,
    );

    // Left (-X) and Right (+X) side walls split into 2 panels each.
    let seg_d = (depth - wall_t * 2.0) * 0.5;
    for (sx, _flip) in [(-hw + wall_t * 0.5, -1.0_f32), (hw - wall_t * 0.5, 1.0)] {
        let back_kind = if matches!(kind, PropKind::SlumShanty) {
            InteriorPieceKind::WallPanel
        } else {
            InteriorPieceKind::WindowWall
        };
        push(
            back_kind,
            [sx, wall_cy, -seg_d * 0.5],
            [wall_t, wall_h, seg_d],
            0.0,
        );
        push(
            InteriorPieceKind::WallPanel,
            [sx, wall_cy, seg_d * 0.5],
            [wall_t, wall_h, seg_d],
            0.0,
        );
    }

    // Front wall (+Z): wide walk-in DoorFrame in center (1.5m wide x 2.35m tall clear opening).
    let door_w = 1.50;
    let wing_w = ((width - door_w) * 0.5).max(0.8);
    push(
        InteriorPieceKind::WindowWall,
        [-hw + wing_w * 0.5, wall_cy, hd - wall_t * 0.5],
        [wing_w, wall_h, wall_t],
        0.0,
    );
    push(
        InteriorPieceKind::DoorFrame,
        [0.0, wall_cy, hd - wall_t * 0.5],
        [door_w, wall_h, wall_t],
        0.0,
    );
    push(
        InteriorPieceKind::WindowWall,
        [hw - wing_w * 0.5, wall_cy, hd - wall_t * 0.5],
        [wing_w, wall_h, wall_t],
        0.0,
    );

    // Interior room partition with a 1.4m internal pass-through on bigger buildings.
    if width >= 5.0 {
        let part_w = (hw - 0.75).max(1.2);
        push(
            InteriorPieceKind::InteriorPartition,
            [-hw + wall_t + part_w * 0.5, wall_cy, -0.25],
            [part_w, wall_h, 0.18],
            0.0,
        );
    }

    // Furniture tucked cleanly against perimeter walls, keeping the central Z aisle to the doorway open.
    match kind {
        PropKind::EuroTenement | PropKind::OldHouse => {
            push(
                InteriorPieceKind::BedFrame,
                [-hw + 1.25, floor_top + 0.34, -hd + 0.90],
                [1.95, 0.68, 1.05],
                0.0,
            );
            push(
                InteriorPieceKind::KitchenCounter,
                [hw - 0.55, floor_top + 0.48, -hd + 1.20],
                [0.72, 0.96, 1.65],
                0.0,
            );
            push(
                InteriorPieceKind::StoveHeater,
                [hw - 0.58, floor_top + 0.55, 0.25],
                [0.76, 1.10, 0.76],
                0.0,
            );
            push(
                InteriorPieceKind::WoodShelf,
                [-hw + 0.45, floor_top + 0.92, 0.85],
                [0.48, 1.84, 1.35],
                0.0,
            );
        }
        PropKind::BrutalistBlock | PropKind::AsterholmVilla => {
            push(
                InteriorPieceKind::BedFrame,
                [-hw + 1.35, floor_top + 0.34, -hd + 0.95],
                [2.05, 0.68, 1.15],
                0.0,
            );
            push(
                InteriorPieceKind::MetalLocker,
                [-hw + 0.50, floor_top + 1.02, 0.85],
                [0.58, 2.04, 1.10],
                0.0,
            );
            push(
                InteriorPieceKind::WorkTable,
                [hw - 0.85, floor_top + 0.44, -hd + 0.85],
                [1.35, 0.88, 0.78],
                0.0,
            );
            push(
                InteriorPieceKind::KitchenCounter,
                [hw - 0.55, floor_top + 0.48, 0.65],
                [0.72, 0.96, 1.50],
                0.0,
            );
            push(
                InteriorPieceKind::StoveHeater,
                [0.0, floor_top + 0.55, -hd + 0.68],
                [0.80, 1.10, 0.76],
                0.0,
            );
        }
        PropKind::VegabBarracks => {
            push(
                InteriorPieceKind::BedFrame,
                [-hw + 1.25, floor_top + 0.34, -hd + 0.85],
                [1.95, 0.68, 1.0],
                0.0,
            );
            push(
                InteriorPieceKind::MetalLocker,
                [hw - 0.52, floor_top + 1.02, -hd + 0.85],
                [0.58, 2.04, 1.05],
                0.0,
            );
            push(
                InteriorPieceKind::WorkTable,
                [hw - 0.82, floor_top + 0.44, 0.55],
                [1.25, 0.88, 0.74],
                0.0,
            );
            push(
                InteriorPieceKind::StoveHeater,
                [-hw + 0.62, floor_top + 0.55, 0.65],
                [0.76, 1.10, 0.76],
                0.0,
            );
        }
        PropKind::SlumShanty => {
            push(
                InteriorPieceKind::BedFrame,
                [-hw + 1.15, floor_top + 0.32, -hd + 0.78],
                [1.80, 0.64, 0.92],
                0.0,
            );
            push(
                InteriorPieceKind::WoodShelf,
                [hw - 0.48, floor_top + 0.88, -hd + 0.95],
                [0.48, 1.76, 1.15],
                0.0,
            );
            push(
                InteriorPieceKind::StoveHeater,
                [hw - 0.56, floor_top + 0.52, 0.45],
                [0.68, 1.04, 0.68],
                0.0,
            );
        }
        _ => {}
    }

    Some(BuildingInteriorPlan {
        width,
        depth,
        ceiling_h,
        doorway_local: [0.0, floor_top + 0.05, hd - 0.9],
        pieces,
    })
}

fn home_label_for_prop(kind: PropKind, hash: u64, face: Face) -> String {
    let unit = (hash % 24) + 1;
    let room = match (hash >> 8) % 3 {
        0 => "A",
        1 => "B",
        _ => "C",
    };
    match kind {
        PropKind::EuroTenement => format!("Flat {unit}{room}, Molstadt Tenement"),
        PropKind::BrutalistBlock => format!("Apt {unit}{room}, Brutalist Block"),
        PropKind::AsterholmVilla => format!("Suite {unit}, Asterholm Pavilion"),
        PropKind::SlumShanty => format!("Lower Third Shanty #{unit}"),
        PropKind::VegabBarracks => match face {
            Face::Chasma => format!("Chasma VEGAB Barracks B-{unit}"),
            _ => format!("VEGAB Crew Quarters #{unit}"),
        },
        PropKind::OldHouse => format!("Fjellvik Timber Cottage #{unit}"),
        _ => "Assigned Quarter".to_string(),
    }
}

/// Finds the closest walk-in building around `(target_x, target_z)` and returns a safe interior
/// spawn position `(wx, wy, wz, home_label)`.
pub fn find_nearest_home_building(
    gen: &WorldGenerator,
    face: Face,
    target_x: f32,
    target_z: f32,
) -> (f32, f32, f32, String) {
    let base_chunk = ChunkCoord::from_world(face, target_x, target_z);
    let mut best: Option<(f32, f32, f32, f32, String)> = None;

    for dz in -3..=3 {
        for dx in -3..=3 {
            let coord = ChunkCoord::new(face, base_chunk.cx + dx, base_chunk.cy + dz);
            let terrain = gen.generate_chunk(coord);
            let (ox, oz) = coord.world_origin();
            for prop in terrain.props {
                if !matches!(
                    prop.kind,
                    PropKind::EuroTenement
                        | PropKind::BrutalistBlock
                        | PropKind::AsterholmVilla
                        | PropKind::SlumShanty
                        | PropKind::OldHouse
                        | PropKind::VegabBarracks
                ) {
                    continue;
                }
                let wx = ox + (prop.lx as f32 + 0.5) * TILE_SIZE + prop.offset_x;
                let wz = oz + (prop.lz as f32 + 0.5) * TILE_SIZE + prop.offset_z;
                let dist_sq = (wx - target_x).powi(2) + (wz - target_z).powi(2);

                let tx = (wx / TILE_SIZE).floor() as i32;
                let tz = (wz / TILE_SIZE).floor() as i32;
                let h = crate::tile_hash(gen.seed, face, tx, tz);
                // Place player just inside the front doorway facing the interior room.
                let spawn_x = wx;
                let spawn_z = wz + 0.35;
                let ground_h = gen.sample_ground_height(face, spawn_x, spawn_z).max(prop.height);
                let spawn_y = ground_h + 0.42;

                if best.as_ref().map(|b| dist_sq < b.0).unwrap_or(true) {
                    let label = home_label_for_prop(prop.kind, h, face);
                    best = Some((dist_sq, spawn_x, spawn_y, spawn_z, label));
                }
            }
        }
    }

    if let Some((_, x, y, z, label)) = best {
        return (x, y, z, label);
    }

    let _ = CHUNK_WORLD_SIZE;
    let y = gen.sample_ground_height(face, target_x, target_z);
    (target_x, y + 0.25, target_z, "Outpost Sleeping Roll".to_string())
}
