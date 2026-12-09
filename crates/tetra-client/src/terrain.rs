use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;
use fast_surface_nets::ndshape::{RuntimeShape, Shape};
use fast_surface_nets::{surface_nets, SurfaceNetsBuffer};
use std::collections::{HashMap, HashSet};
use tetra_core::{
    breach_seam_edge_x, BlueprintTarget, ChunkCoord, ChunkDelta, Face, StructureKind, VoxelOp,
    CHUNK_SIZE, TILE_SIZE,
};
use tetra_sim::{step_water_chunk, WaterChunk};
use tetra_worldgen::{
    generate_building_interior, road_center_x, sample_world_sdf, tile_hash, BiomeKind,
    ChunkTerrain, GroundKind, InteriorPieceKind, PropKind, StrataKind, WorldGenerator,
    FJELLVIK_SPIRE_CENTER, PEAK_CENTER,
};

use crate::deform::{
    build_deformable_box_mesh, BuildingStructuralRoot, BuildingUpperSection, DeformableBody,
};
use crate::models::ModelAssets;
use tetra_sim::{BuildingSupportSolver, StructMaterial};

pub const VOXEL_XZ: f32 = TILE_SIZE;
pub const VOXEL_Y: f32 = 1.5;

#[derive(Component)]
pub struct ChunkEntity(#[allow(dead_code)] pub ChunkCoord);

#[derive(Component)]
pub struct ChunkPropsEntity;

#[derive(Component)]
pub struct WaterMeshMarker;

#[derive(Component)]
pub struct ClunkLight;

#[derive(Component)]
pub struct ClunkLampBeam;

#[derive(Component)]
pub struct MacroLandmarkRoot {
    pub face: Face,
}

#[derive(Component, Clone)]
pub struct InteriorPieceTag {
    pub coord: ChunkCoord,
    pub piece_id: u32,
    pub kind: InteriorPieceKind,
}

#[derive(Component)]
pub struct HingedDoor {
    pub open: bool,
    pub angle: f32,
    pub target_angle: f32,
}

pub fn animate_hinged_doors(time: Res<Time>, mut q_doors: Query<(&mut HingedDoor, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut door, mut tf) in &mut q_doors {
        if (door.angle - door.target_angle).abs() > 0.002 {
            door.angle += (door.target_angle - door.angle) * (dt * 9.0).min(1.0);
            tf.rotation = Quat::from_rotation_y(door.angle);
        }
    }
}

#[derive(Resource, Default)]
pub struct PendingPieceRemovals(pub Vec<(ChunkCoord, u32)>);

#[derive(Resource, Default)]
pub struct ChunkRegistry {
    pub loaded: HashMap<ChunkCoord, Entity>,
    pub prop_entities: HashMap<ChunkCoord, Entity>,
    pub deltas: HashMap<ChunkCoord, ChunkDelta>,
    pub terrain_cache: HashMap<ChunkCoord, ChunkTerrain>,
    pub water: HashMap<ChunkCoord, WaterChunk>,
    pub water_entities: HashMap<ChunkCoord, Entity>,
    pub dirty: HashSet<ChunkCoord>,
    pub water_timer: f32,
}

pub fn collect_nearby_voxel_ops(
    deltas: &HashMap<ChunkCoord, ChunkDelta>,
    face: Face,
    wx: f32,
    wz: f32,
) -> Vec<VoxelOp> {
    let cc = ChunkCoord::from_world(face, wx, wz);
    let mut ops = Vec::new();
    for n in cc.neighbors_radius(1) {
        if let Some(d) = deltas.get(&n) {
            ops.extend_from_slice(&d.voxel_ops);
        }
    }
    ops
}

fn surface_color(
    gen: &WorldGenerator,
    face: Face,
    wx: f32,
    wy: f32,
    wz: f32,
    normal_y: f32,
    g: GroundKind,
) -> [f32; 4] {
    let biome = gen.sample_biome(face, wx, wz);
    let strata_band = (wy * 0.65).sin() * 0.032;

    // High alpine & Olympus Rim snow caps above 110m
    if face == Face::Innangaard && wy > 110.0 {
        let snow_blend = ((wy - 110.0) / 55.0).clamp(0.0, 0.85);
        let rock = [0.24, 0.25, 0.28];
        let snow = [0.76, 0.80, 0.84];
        return [
            rock[0] * (1.0 - snow_blend) + snow[0] * snow_blend,
            rock[1] * (1.0 - snow_blend) + snow[1] * snow_blend,
            rock[2] * (1.0 - snow_blend) + snow[2] * snow_blend,
            1.0,
        ];
    }

    // Steep geomorphological cliff strata exposure (Tuscan limestone, Nevada sandstone, Chasma red-rock)
    if normal_y < 0.76 {
        return match biome {
            BiomeKind::ChasmaBadlands | BiomeKind::NederDepths => [
                (0.42 + strata_band).clamp(0.0, 1.0),
                (0.18 + strata_band * 0.5).clamp(0.0, 1.0),
                0.13,
                1.0,
            ],
            BiomeKind::NevadaBasin => [
                (0.46 + strata_band * 1.3).clamp(0.0, 1.0),
                (0.32 + strata_band * 0.9).clamp(0.0, 1.0),
                0.22,
                1.0,
            ],
            BiomeKind::TuscanHills => [
                (0.42 + strata_band * 0.8).clamp(0.0, 1.0),
                (0.38 + strata_band * 0.7).clamp(0.0, 1.0),
                0.32,
                1.0,
            ],
            _ => [
                (0.24 + strata_band).clamp(0.0, 1.0),
                (0.25 + strata_band).clamp(0.0, 1.0),
                0.28,
                1.0,
            ],
        };
    }

    // Main highway asphalt ribbon with subtle weathered ochre centerline
    if face == Face::Innangaard && g == GroundKind::DryRoad {
        let road_d = (wx - road_center_x(wz)).abs();
        if road_d < 3.6 {
            if road_d < 0.28 && ((wz * 0.45).floor() as i32).rem_euclid(3) == 0 {
                return [0.62, 0.48, 0.22, 1.0];
            }
            return [0.15, 0.15, 0.17, 1.0];
        }
        return match biome {
            BiomeKind::NevadaBasin => [0.44, 0.36, 0.25, 1.0],
            _ => [0.35, 0.32, 0.27, 1.0],
        };
    }

    match g {
        GroundKind::GrassValley => match biome {
            BiomeKind::TuscanHills => {
                let patch = ((wx * 0.025).sin() * (wz * 0.025).cos()) * 0.5 + 0.5;
                [
                    0.34 * patch + 0.26 * (1.0 - patch),
                    0.32 * patch + 0.29 * (1.0 - patch),
                    0.18 * patch + 0.17 * (1.0 - patch),
                    1.0,
                ]
            }
            BiomeKind::NordicBoreal | BiomeKind::ApexAlpine => {
                let patch = ((wx * 0.03).sin() * (wz * 0.03).cos()) * 0.5 + 0.5;
                [
                    0.19 * patch + 0.15 * (1.0 - patch),
                    0.26 * patch + 0.22 * (1.0 - patch),
                    0.17 * patch + 0.14 * (1.0 - patch),
                    1.0,
                ]
            }
            _ => [0.36, 0.31, 0.22, 1.0],
        },
        GroundKind::DryRoad => [0.35, 0.32, 0.26, 1.0],
        GroundKind::Cobble => [0.36, 0.35, 0.33, 1.0],
        GroundKind::SlumMud => [0.19, 0.16, 0.13, 1.0],
        GroundKind::MountainRock => [0.24, 0.25, 0.28, 1.0],
        GroundKind::ChasmaShale => [
            (0.44 + strata_band).clamp(0.0, 1.0),
            (0.19 + strata_band * 0.5).clamp(0.0, 1.0),
            0.13,
            1.0,
        ],
        GroundKind::RailBed => [0.17, 0.16, 0.16, 1.0],
        GroundKind::Water => [0.06, 0.10, 0.13, 1.0],
    }
}

fn strata_color(s: StrataKind) -> [f32; 4] {
    match s {
        StrataKind::Topsoil => [0.22, 0.20, 0.15, 1.0],
        StrataKind::SubsoilClay => [0.28, 0.21, 0.15, 1.0],
        StrataKind::SandstoneSlate => [0.29, 0.26, 0.22, 1.0],
        StrataKind::DeepBasalt => [0.14, 0.15, 0.17, 1.0],
        StrataKind::ChasmaRedShale => [0.38, 0.17, 0.12, 1.0],
        StrataKind::BuriedVilhaelmite => [0.12, 0.42, 0.42, 1.0],
    }
}

fn build_voxel_chunk_mesh(
    gen: &WorldGenerator,
    terrain: &ChunkTerrain,
    all_deltas: &HashMap<ChunkCoord, ChunkDelta>,
) -> Option<Mesh> {
    let (ox, oz) = terrain.coord.world_origin();
    let face = terrain.coord.face;

    let mut ops: Vec<VoxelOp> = Vec::new();
    for n_cc in terrain.coord.neighbors_radius(1) {
        if let Some(d) = all_deltas.get(&n_cc) {
            ops.extend_from_slice(&d.voxel_ops);
        }
    }

    let mut min_h = f32::INFINITY;
    let mut max_h = f32::NEG_INFINITY;
    for &h in &terrain.heights {
        min_h = min_h.min(h);
        max_h = max_h.max(h);
    }
    for g in 0..=(CHUNK_SIZE + 1) {
        let f = g as f32 * VOXEL_XZ;
        for (wx, wz) in [
            (ox + f, oz + (CHUNK_SIZE + 1) as f32 * VOXEL_XZ),
            (ox + (CHUNK_SIZE + 1) as f32 * VOXEL_XZ, oz + f),
        ] {
            let h = gen.sample_height(face, wx, wz);
            min_h = min_h.min(h);
            max_h = max_h.max(h);
        }
    }
    for op in &ops {
        if op.x >= ox - 6.0 && op.x <= ox + 38.0 && op.z >= oz - 6.0 && op.z <= oz + 38.0 {
            min_h = min_h.min(op.y - op.radius - 3.0);
            max_h = max_h.max(op.y + op.radius + 3.0);
        }
    }

    let y_start = ((min_h - 14.0) / VOXEL_Y).floor() as i32;
    let y_end = ((max_h + 14.0) / VOXEL_Y).ceil() as i32;
    let ny = (y_end - y_start + 1).clamp(24, 150) as u32;
    let y_min = y_start as f32 * VOXEL_Y;

    let nx = CHUNK_SIZE as u32 + 2;
    let nz = CHUNK_SIZE as u32 + 2;
    let shape = RuntimeShape::<u32, 3>::new([nx, ny, nz]);
    let mut sdf = vec![0.0f32; shape.size() as usize];

    for gz in 0..nz {
        let wz = oz + gz as f32 * VOXEL_XZ;
        for gy in 0..ny {
            let wy = y_min + gy as f32 * VOXEL_Y;
            for gx in 0..nx {
                let wx = ox + gx as f32 * VOXEL_XZ;
                let (val, _) = sample_world_sdf(gen, face, wx, wy, wz, &ops);
                let idx = shape.linearize([gx, gy, gz]) as usize;
                sdf[idx] = val;
            }
        }
    }

    let mut buffer = SurfaceNetsBuffer::default();
    surface_nets(&sdf, &shape, [0, 0, 0], [nx - 1, ny - 1, nz - 1], &mut buffer);
    if buffer.indices.is_empty() || buffer.positions.is_empty() {
        return None;
    }

    let mut positions = Vec::with_capacity(buffer.positions.len());
    let mut normals = Vec::with_capacity(buffer.normals.len());
    let mut uvs = Vec::with_capacity(buffer.positions.len());
    let mut colors = Vec::with_capacity(buffer.positions.len());

    for (p, n) in buffer.positions.iter().zip(buffer.normals.iter()) {
        let wx = ox + p[0] * VOXEL_XZ;
        let wy = y_min + p[1] * VOXEL_Y;
        let wz = oz + p[2] * VOXEL_XZ;
        positions.push([wx, wy, wz]);

        let wn = Vec3::new(n[0] / VOXEL_XZ, n[1] / VOXEL_Y, n[2] / VOXEL_XZ).normalize_or_zero();
        normals.push([wn.x, wn.y, wn.z]);
        uvs.push([wx * 0.25, wz * 0.25]);

        let surf_h = gen.sample_height(face, wx, wz);
        let (_, strata) = sample_world_sdf(gen, face, wx, wy, wz, &ops);
        let col = if (wy - surf_h).abs() < 1.4 {
            let g = gen.sample_ground(face, wx, wz, surf_h);
            surface_color(gen, face, wx, wy, wz, wn.y, g)
        } else {
            strata_color(strata)
        };
        colors.push(col);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(buffer.indices));
    let _ = mesh.generate_tangents();
    Some(mesh)
}

fn build_water_mesh(
    water: &WaterChunk,
    terrain: &ChunkTerrain,
    delta: Option<&ChunkDelta>,
) -> Option<Mesh> {
    let (ox, oz) = water.coord.world_origin();
    let side = CHUNK_SIZE + 1;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let d = water.depth_at(lx, lz);
            if d < 0.03 {
                continue;
            }
            let h00 = terrain.heights[lz * side + lx];
            let h10 = terrain.heights[lz * side + lx + 1];
            let h01 = terrain.heights[(lz + 1) * side + lx];
            let h11 = terrain.heights[(lz + 1) * side + lx + 1];
            let dh = delta
                .map(|del| del.height_offset_at(lx as u8, lz as u8))
                .unwrap_or(0.0);
            let sy = (h00 + h10 + h01 + h11) * 0.25 + dh + d;

            let x0 = ox + lx as f32 * TILE_SIZE;
            let x1 = x0 + TILE_SIZE;
            let z0 = oz + lz as f32 * TILE_SIZE;
            let z1 = z0 + TILE_SIZE;

            let base = positions.len() as u32;
            positions.extend_from_slice(&[[x0, sy, z0], [x1, sy, z0], [x0, sy, z1], [x1, sy, z1]]);
            normals.extend_from_slice(&[[0.0, 1.0, 0.0]; 4]);
            uvs.extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]);
            indices.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
        }
    }

    if positions.is_empty() {
        return None;
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    Some(mesh)
}

fn spawn_building_box(
    parent: &mut ChildBuilder,
    mat: Handle<StandardMaterial>,
    mesh: Handle<Mesh>,
    center: Vec3,
    rot: Quat,
    size: Vec3,
    solid: bool,
) {
    let mut ec = parent.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        Transform::from_translation(center)
            .with_rotation(rot)
            .with_scale(size),
    ));
    if solid {
        ec.insert((
            RigidBody::Static,
            Collider::cuboid(1.0, 1.0, 1.0),
        ));
    }
}

struct GroundFloorBuildResult {
    ceil_h: f32,
    width: f32,
    depth: f32,
    solver: BuildingSupportSolver,
    ground_pieces: Vec<(u32, Entity)>,
    interior_light: Option<Entity>,
}

fn spawn_deformable_box_on_entity(
    ec: &mut EntityCommands,
    meshes: &mut Assets<Mesh>,
    mat: Handle<StandardMaterial>,
    size: Vec3,
    struct_mat: StructMaterial,
    fracturable: bool,
) {
    let subdiv = if cfg!(target_arch = "wasm32") { 2 } else { 3 };
    let mesh = build_deformable_box_mesh(size, subdiv);
    ec.insert((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(mat),
        RigidBody::Static,
        Collider::cuboid(size.x, size.y, size.z),
        DeformableBody::new(size, struct_mat, fracturable),
    ));
}

fn spawn_interior_ground_floor(
    parent: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    assets: &ModelAssets,
    coord: ChunkCoord,
    kind: PropKind,
    pos: Vec3,
    rot: Quat,
    prop_hash: u64,
    lx: u8,
    lz: u8,
    delta: Option<&ChunkDelta>,
    wall_mat: Handle<StandardMaterial>,
    wall_struct_mat: StructMaterial,
) -> Option<GroundFloorBuildResult> {
    let plan = generate_building_interior(prop_hash, kind, lx, lz)?;
    let ceil_h = plan.ceiling_h;

    // Soft interior lamp so room layout & doorways read clearly at any hour (native only for WebGL2 FPS)
    #[cfg(not(target_arch = "wasm32"))]
    let interior_light = Some(
        parent
            .spawn((
                PointLight {
                    color: Color::srgb(0.98, 0.78, 0.48),
                    intensity: 42_000.0,
                    range: 9.5,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(pos + Vec3::new(0.0, ceil_h - 0.35, 0.0)),
            ))
            .id(),
    );
    #[cfg(target_arch = "wasm32")]
    let interior_light = None;

    let mut solver = BuildingSupportSolver::default();
    let mut ground_pieces = Vec::new();

    for piece in &plan.pieces {
        let is_bearing = matches!(
            piece.kind,
            InteriorPieceKind::WallPanel
                | InteriorPieceKind::WindowWall
                | InteriorPieceKind::DoorFrame
                | InteriorPieceKind::InteriorPartition
        );
        if is_bearing {
            let weight = if piece.kind == InteriorPieceKind::InteriorPartition {
                0.7
            } else {
                1.0
            };
            solver.register_support(
                piece.piece_id,
                piece.local_pos[0],
                piece.local_pos[2],
                piece.size[0],
                piece.size[2],
                weight,
            );
        }

        if delta.map(|d| d.is_piece_removed(piece.piece_id)).unwrap_or(false) {
            if is_bearing {
                solver.set_piece_intact(piece.piece_id, false);
            }
            continue;
        }
        let p_rot = rot * Quat::from_rotation_y(piece.yaw_rad);
        let p_pos = pos + rot * Vec3::from_array(piece.local_pos);
        let sz = Vec3::from_array(piece.size);

        let mut ec = parent.spawn((
            InteriorPieceTag {
                coord,
                piece_id: piece.piece_id,
                kind: piece.kind,
            },
            Transform::from_translation(p_pos).with_rotation(p_rot),
            Visibility::Inherited,
        ));

        match piece.kind {
            InteriorPieceKind::FloorSlab => {
                ec.with_children(|p| {
                    spawn_building_box(
                        p,
                        assets.concrete_mat.clone(),
                        assets.unit_cube.clone(),
                        Vec3::ZERO,
                        Quat::IDENTITY,
                        sz,
                        true,
                    );
                });
            }
            InteriorPieceKind::WallPanel | InteriorPieceKind::InteriorPartition => {
                let (mat, sm) = if piece.kind == InteriorPieceKind::InteriorPartition {
                    (assets.timber_mat.clone(), StructMaterial::Timber)
                } else {
                    (wall_mat.clone(), wall_struct_mat)
                };
                spawn_deformable_box_on_entity(&mut ec, meshes, mat, sz, sm, true);
            }
            InteriorPieceKind::WindowWall => {
                // Lower wall sill on the piece entity itself so denting/knock-loose affects the whole panel
                let sill_sz = Vec3::new(sz.x, sz.y * 0.42, sz.z);
                spawn_deformable_box_on_entity(
                    &mut ec,
                    meshes,
                    wall_mat.clone(),
                    sill_sz,
                    wall_struct_mat,
                    true,
                );
                ec.with_children(|p| {
                    spawn_building_box(
                        p,
                        wall_mat.clone(),
                        assets.unit_cube.clone(),
                        Vec3::new(0.0, sz.y * 0.52, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(sz.x, sz.y * 0.30, sz.z),
                        true,
                    );
                    spawn_building_box(
                        p,
                        assets.glass_curtain_mat.clone(),
                        assets.unit_cube.clone(),
                        Vec3::new(0.0, sz.y * 0.24, 0.0),
                        Quat::IDENTITY,
                        Vec3::new((sz.x - 0.14).max(0.4), sz.y * 0.30, (sz.z * 0.35).max(0.06)),
                        true,
                    );
                });
                ec.insert(Transform::from_translation(
                    p_pos - Vec3::Y * (sz.y * 0.28),
                )
                .with_rotation(p_rot));
            }
            InteriorPieceKind::DoorFrame => {
                // Lintel header at top on piece entity + open 1.30m x 2.35m doorway jambs as children
                let lintel_h = (sz.y - 2.35).max(0.28);
                let lintel_sz = Vec3::new(sz.x, lintel_h, sz.z + 0.04);
                let jamb_w = 0.10;
                let half_span = (sz.x * 0.5 - jamb_w * 0.5).max(0.2);
                spawn_deformable_box_on_entity(
                    &mut ec,
                    meshes,
                    wall_mat.clone(),
                    lintel_sz,
                    wall_struct_mat,
                    true,
                );
                ec.insert(
                    Transform::from_translation(
                        p_pos + Vec3::Y * (sz.y * 0.5 - lintel_h * 0.5),
                    )
                    .with_rotation(p_rot),
                );
                ec.with_children(|p| {
                    let drop_y = -(sz.y * 0.5 - lintel_h * 0.5);
                    spawn_building_box(
                        p,
                        assets.timber_mat.clone(),
                        assets.unit_cube.clone(),
                        Vec3::new(-half_span, drop_y, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(jamb_w, sz.y, sz.z + 0.04),
                        true,
                    );
                    spawn_building_box(
                        p,
                        assets.timber_mat.clone(),
                        assets.unit_cube.clone(),
                        Vec3::new(half_span, drop_y, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(jamb_w, sz.y, sz.z + 0.04),
                        true,
                    );
                    let door_w = (sz.x - jamb_w * 2.0 - 0.04).max(0.92);
                    let door_h = 2.26;
                    let pivot_x = -half_span + jamb_w * 0.5;
                    let pivot_y = drop_y - sz.y * 0.5 + door_h * 0.5;
                    p.spawn((
                        HingedDoor {
                            open: false,
                            angle: 0.0,
                            target_angle: 0.0,
                        },
                        Transform::from_xyz(pivot_x, pivot_y, 0.0),
                        Visibility::default(),
                    ))
                    .with_children(|door_p| {
                        spawn_building_box(
                            door_p,
                            assets.terracotta_mat.clone(),
                            assets.unit_cube.clone(),
                            Vec3::new(door_w * 0.5, 0.0, 0.0),
                            Quat::IDENTITY,
                            Vec3::new(door_w, door_h, 0.08),
                            true,
                        );
                    });
                });
            }
            InteriorPieceKind::WoodShelf | InteriorPieceKind::WorkTable | InteriorPieceKind::KitchenCounter => {
                spawn_deformable_box_on_entity(
                    &mut ec,
                    meshes,
                    assets.timber_mat.clone(),
                    sz,
                    StructMaterial::Timber,
                    true,
                );
            }
            InteriorPieceKind::MetalLocker => {
                spawn_deformable_box_on_entity(
                    &mut ec,
                    meshes,
                    assets.vegab_steel_mat.clone(),
                    sz,
                    StructMaterial::Steel,
                    true,
                );
            }
            InteriorPieceKind::BedFrame => {
                spawn_deformable_box_on_entity(
                    &mut ec,
                    meshes,
                    assets.timber_mat.clone(),
                    Vec3::new(sz.x, sz.y * 0.65, sz.z),
                    StructMaterial::Timber,
                    true,
                );
                ec.with_children(|p| {
                    spawn_building_box(
                        p,
                        assets.terracotta_mat.clone(),
                        assets.unit_cube.clone(),
                        Vec3::new(0.0, sz.y * 0.36, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(sz.x * 0.94, sz.y * 0.36, sz.z * 0.90),
                        false,
                    );
                });
            }
            InteriorPieceKind::StoveHeater => {
                spawn_deformable_box_on_entity(
                    &mut ec,
                    meshes,
                    assets.dark_iron_mat.clone(),
                    sz,
                    StructMaterial::Steel,
                    true,
                );
                ec.with_children(|p| {
                    spawn_building_box(
                        p,
                        assets.lantern_glow_mat.clone(),
                        assets.unit_cube.clone(),
                        Vec3::new(0.0, -0.06, sz.z * 0.48),
                        Quat::IDENTITY,
                        Vec3::new(sz.x * 0.45, sz.y * 0.25, 0.06),
                        false,
                    );
                });
            }
        }

        if piece.kind != InteriorPieceKind::FloorSlab {
            ground_pieces.push((piece.piece_id, ec.id()));
        }
    }

    Some(GroundFloorBuildResult {
        ceil_h,
        width: plan.width,
        depth: plan.depth,
        solver,
        ground_pieces,
        interior_light,
    })
}

fn spawn_collapsible_upper_bays(
    parent: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    face: Face,
    origin: Vec3,
    rot: Quat,
    gf: GroundFloorBuildResult,
    bays: Vec<(Vec3, Vec3, StructMaterial, Handle<StandardMaterial>)>,
) {
    let mut upper_sections = Vec::with_capacity(bays.len());
    parent
        .spawn((
            Transform::from_translation(origin).with_rotation(rot),
            Visibility::Inherited,
        ))
        .with_children(|root_p| {
            let subdiv = if cfg!(target_arch = "wasm32") { 2 } else { 3 };
            for (local_pos, size, struct_mat, mat_handle) in bays {
                let mesh = build_deformable_box_mesh(size, subdiv);
                let sec_ent = root_p
                    .spawn((
                        BuildingUpperSection {
                            base_local_pos: local_pos,
                            size,
                            material: struct_mat,
                            mat_handle: mat_handle.clone(),
                        },
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(mat_handle),
                        RigidBody::Static,
                        Collider::cuboid(size.x, size.y, size.z),
                        DeformableBody::new(size, struct_mat, true),
                        Transform::from_translation(local_pos),
                    ))
                    .id();
                upper_sections.push(sec_ent);
            }
        })
        .insert(BuildingStructuralRoot {
            face,
            origin,
            rot,
            width: gf.width,
            depth: gf.depth,
            solver: gf.solver,
            collapsed: false,
            upper_sections,
            ground_pieces: gf.ground_pieces,
            interior_light: gf.interior_light,
            check_timer: 0.0,
        });
}

fn spawn_prop_3d(
    parent: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    assets: &ModelAssets,
    coord: ChunkCoord,
    lx: u8,
    lz: u8,
    kind: PropKind,
    pos: Vec3,
    prop_hash: u64,
    face: Face,
    delta: Option<&ChunkDelta>,
) {
    let cardinal_rot = Quat::from_rotation_y((((prop_hash >> 3) % 4) as f32) * std::f32::consts::FRAC_PI_2);
    let yaw = ((prop_hash & 0xff) as f32 / 255.0) * std::f32::consts::TAU;
    let scale_var = 0.85 + (((prop_hash >> 8) & 0xff) as f32 / 255.0) * 0.52;
    let rot_y = Quat::from_rotation_y(yaw);

    match kind {
        PropKind::PineTree => {
            let h = scale_var * 1.35;
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 1.5 * h, 0.0))
                    .with_rotation(rot_y)
                    .with_scale(Vec3::new(0.42, 3.0 * h, 0.42)),
            ));
            for (dy, r, ch) in [(2.9, 2.3, 3.2), (4.6, 1.7, 2.6), (6.0, 1.05, 2.0)] {
                parent.spawn((
                    Mesh3d(assets.cone_mesh.clone()),
                    MeshMaterial3d(assets.foliage_mat.clone()),
                    Transform::from_translation(pos + Vec3::new(0.0, dy * h, 0.0))
                        .with_rotation(rot_y)
                        .with_scale(Vec3::new(r * scale_var, ch * h, r * scale_var)),
                ));
            }
        }
        PropKind::CypressTree => {
            // Tall slender Mediterranean / Tuscan cypress spire
            let h = scale_var * 1.5;
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 1.2 * h, 0.0))
                    .with_scale(Vec3::new(0.28, 2.4 * h, 0.28)),
            ));
            parent.spawn((
                Mesh3d(assets.cone_mesh.clone()),
                MeshMaterial3d(assets.cypress_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 4.8 * h, 0.0))
                    .with_rotation(rot_y)
                    .with_scale(Vec3::new(1.35 * scale_var, 7.6 * h, 1.35 * scale_var)),
            ));
        }
        PropKind::DryTree => {
            let h = scale_var;
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 1.5 * h, 0.0))
                    .with_rotation(rot_y)
                    .with_scale(Vec3::new(0.28, 3.0 * h, 0.28)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.38, 2.25 * h, 0.0))
                    .with_rotation(rot_y * Quat::from_rotation_z(-0.75))
                    .with_scale(Vec3::new(0.14, 1.3 * h, 0.14)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                Transform::from_translation(pos + Vec3::new(-0.30, 1.9 * h, 0.15))
                    .with_rotation(rot_y * Quat::from_rotation_z(0.62))
                    .with_scale(Vec3::new(0.12, 1.0 * h, 0.12)),
            ));
        }
        PropKind::Boulder => {
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.rock_mat.clone()),
                RigidBody::Static,
                Collider::cuboid(1.0, 1.0, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 0.45 * scale_var, 0.0))
                    .with_rotation(rot_y * Quat::from_euler(EulerRot::YXZ, 0.3, 0.25, 0.18))
                    .with_scale(Vec3::new(1.6 * scale_var, 0.98 * scale_var, 1.25 * scale_var)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.rock_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.6 * scale_var, 0.25 * scale_var, -0.35))
                    .with_rotation(rot_y * Quat::from_rotation_x(0.4))
                    .with_scale(Vec3::splat(0.65 * scale_var)),
            ));
        }
        PropKind::Streetlamp => {
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 2.6, 0.0))
                    .with_scale(Vec3::new(0.20, 5.2, 0.20)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.45, 5.15, 0.0))
                    .with_scale(Vec3::new(1.0, 0.16, 0.28)),
            ));
            parent.spawn((
                Mesh3d(assets.sphere_mesh.clone()),
                MeshMaterial3d(assets.lantern_glow_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.85, 5.0, 0.0))
                    .with_scale(Vec3::splat(0.28)),
            ));
            parent.spawn((
                ClunkLampBeam,
                Mesh3d(assets.light_cone.clone()),
                MeshMaterial3d(assets.light_cone_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.85, 2.55, 0.0))
                    .with_scale(Vec3::new(2.2, 4.9, 2.2)),
                Visibility::Hidden,
            ));
            #[cfg(not(target_arch = "wasm32"))]
            parent.spawn((
                ClunkLight,
                SpotLight {
                    color: Color::srgb(0.96, 0.72, 0.38),
                    intensity: 0.0,
                    range: 25.0,
                    outer_angle: 0.65,
                    inner_angle: 0.28,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(pos + Vec3::new(0.85, 4.92, 0.0))
                    .looking_at(pos + Vec3::new(0.85, 0.0, 0.0), Vec3::Z),
            ));
        }
        PropKind::VilhaelmiteNode => {
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.rock_mat.clone()),
                RigidBody::Static,
                Collider::cuboid(1.0, 1.0, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 0.38, 0.0))
                    .with_rotation(rot_y)
                    .with_scale(Vec3::new(1.65, 0.78, 1.35)),
            ));
            for (dx, dz, h, tilt) in [
                (-0.24, 0.10, 0.85, 0.30),
                (0.28, -0.18, 0.70, -0.35),
                (0.06, 0.22, 1.05, 0.14),
            ] {
                parent.spawn((
                    Mesh3d(assets.cone_mesh.clone()),
                    MeshMaterial3d(assets.vilhaelmite_mat.clone()),
                    Transform::from_translation(pos + Vec3::new(dx, 0.55 + h * 0.28, dz))
                        .with_rotation(rot_y * Quat::from_rotation_z(tilt))
                        .with_scale(Vec3::new(0.30, h, 0.30)),
                ));
            }
            #[cfg(not(target_arch = "wasm32"))]
            parent.spawn((
                PointLight {
                    color: Color::srgb(0.20, 0.62, 0.60),
                    intensity: 14_000.0,
                    range: 6.5,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(pos + Vec3::new(0.0, 1.0, 0.0)),
            ));
        }
        PropKind::EuroTenement => {
            // Sweden + Italy stucco apartment house with hollow walk-in Zomboid ground floor
            // and modular collapsible upper bays
            let stories = 3 + ((prop_hash >> 12) % 3) as usize;
            let wall_mat = match (prop_hash >> 2) % 3 {
                0 => assets.euro_ochre_mat.clone(),
                1 => assets.euro_sage_mat.clone(),
                _ => assets.euro_rose_mat.clone(),
            };
            if let Some(gf) = spawn_interior_ground_floor(
                parent,
                meshes,
                assets,
                coord,
                kind,
                pos,
                cardinal_rot,
                prop_hash,
                lx,
                lz,
                delta,
                wall_mat.clone(),
                StructMaterial::StuccoBrick,
            ) {
                let mut bays = Vec::new();
                // Clean concrete ceiling soffit (fixes window-texture underside)
                bays.push((
                    Vec3::new(0.0, gf.ceil_h + 0.14, 0.0),
                    Vec3::new(gf.width + 0.16, 0.28, gf.depth + 0.16),
                    StructMaterial::Concrete,
                    assets.concrete_mat.clone(),
                ));
                let bay_w = gf.width * 0.5;
                for s in 1..stories {
                    let cy = gf.ceil_h + 0.28 + (s as f32 - 0.5) * 3.0;
                    for sx in [-bay_w * 0.5, bay_w * 0.5] {
                        bays.push((
                            Vec3::new(sx, cy, 0.0),
                            Vec3::new(bay_w, 3.0, gf.depth),
                            StructMaterial::StuccoBrick,
                            wall_mat.clone(),
                        ));
                    }
                    bays.push((
                        Vec3::new(0.0, cy - 1.35, gf.depth * 0.5 + 0.35),
                        Vec3::new(2.6, 0.24, 0.7),
                        StructMaterial::Steel,
                        assets.dark_iron_mat.clone(),
                    ));
                }
                let roof_y = gf.ceil_h + 0.28 + (stories as f32 - 1.0) * 3.0;
                bays.push((
                    Vec3::new(0.0, roof_y + 0.55, 0.0),
                    Vec3::new(gf.width * 1.06, 1.1, gf.depth * 1.06),
                    StructMaterial::Timber,
                    assets.terracotta_mat.clone(),
                ));
                spawn_collapsible_upper_bays(
                    parent,
                    meshes,
                    face,
                    pos,
                    cardinal_rot,
                    gf,
                    bays,
                );
            }
        }
        PropKind::BrutalistBlock => {
            // Berlin raw-concrete contradictory block with hollow walk-in ground unit
            let stories = 4 + ((prop_hash >> 10) % 4) as usize;
            if let Some(gf) = spawn_interior_ground_floor(
                parent,
                meshes,
                assets,
                coord,
                kind,
                pos,
                cardinal_rot,
                prop_hash,
                lx,
                lz,
                delta,
                assets.brutalist_facade_mat.clone(),
                StructMaterial::Concrete,
            ) {
                let mut bays = Vec::new();
                bays.push((
                    Vec3::new(0.0, gf.ceil_h + 0.15, 0.0),
                    Vec3::new(gf.width + 0.14, 0.30, gf.depth + 0.14),
                    StructMaterial::Concrete,
                    assets.concrete_mat.clone(),
                ));
                let bay_w = gf.width * 0.5;
                for s in 1..stories {
                    let cy = gf.ceil_h + 0.30 + (s as f32 - 0.5) * 3.0;
                    for sx in [-bay_w * 0.5, bay_w * 0.5] {
                        bays.push((
                            Vec3::new(sx, cy, 0.0),
                            Vec3::new(bay_w, 3.0, gf.depth),
                            StructMaterial::Concrete,
                            assets.brutalist_facade_mat.clone(),
                        ));
                    }
                }
                let roof_y = gf.ceil_h + 0.30 + (stories as f32 - 1.0) * 3.0;
                bays.push((
                    Vec3::new(-1.0, roof_y + 0.65, 0.0),
                    Vec3::new(2.8, 1.3, 2.4),
                    StructMaterial::Steel,
                    assets.rust_tin_mat.clone(),
                ));
                spawn_collapsible_upper_bays(
                    parent,
                    meshes,
                    face,
                    pos,
                    cardinal_rot,
                    gf,
                    bays,
                );
            }
        }
        PropKind::AsterholmVilla => {
            // Upper-third white limestone + reflective glass council pavilion with walk-in foyer
            let stories = 2 + ((prop_hash >> 12) % 2) as usize;
            if let Some(gf) = spawn_interior_ground_floor(
                parent,
                meshes,
                assets,
                coord,
                kind,
                pos,
                cardinal_rot,
                prop_hash,
                lx,
                lz,
                delta,
                assets.asterholm_marble_mat.clone(),
                StructMaterial::Concrete,
            ) {
                let mut bays = Vec::new();
                bays.push((
                    Vec3::new(0.0, gf.ceil_h + 0.14, 0.0),
                    Vec3::new(gf.width + 0.18, 0.28, gf.depth + 0.18),
                    StructMaterial::Concrete,
                    assets.asterholm_marble_mat.clone(),
                ));
                let bay_w = gf.width * 0.5;
                for s in 1..=stories {
                    let cy = gf.ceil_h + 0.28 + (s as f32 - 0.5) * 2.8;
                    for sx in [-bay_w * 0.5, bay_w * 0.5] {
                        bays.push((
                            Vec3::new(sx, cy, 0.0),
                            Vec3::new(bay_w, 2.8, gf.depth),
                            StructMaterial::Concrete,
                            assets.asterholm_marble_mat.clone(),
                        ));
                    }
                }
                let roof_y = gf.ceil_h + 0.28 + stories as f32 * 2.8;
                bays.push((
                    Vec3::new(0.0, roof_y + 0.24, 0.0),
                    Vec3::new(8.2, 0.48, 7.0),
                    StructMaterial::Concrete,
                    assets.asterholm_marble_mat.clone(),
                ));
                spawn_collapsible_upper_bays(
                    parent,
                    meshes,
                    face,
                    pos,
                    cardinal_rot,
                    gf,
                    bays,
                );
            }
        }
        PropKind::SlumShanty => {
            // Walk-in corrugated iron + weathered timber dwelling with collapsible tin roof
            if let Some(gf) = spawn_interior_ground_floor(
                parent,
                meshes,
                assets,
                coord,
                kind,
                pos,
                cardinal_rot,
                prop_hash,
                lx,
                lz,
                delta,
                assets.rust_tin_mat.clone(),
                StructMaterial::ScrapSheet,
            ) {
                let bays = vec![(
                    Vec3::new(0.0, gf.ceil_h + 0.12, 0.0),
                    Vec3::new(gf.width + 0.4, 0.22, gf.depth + 0.4),
                    StructMaterial::ScrapSheet,
                    assets.timber_mat.clone(),
                )];
                spawn_collapsible_upper_bays(
                    parent,
                    meshes,
                    face,
                    pos,
                    cardinal_rot,
                    gf,
                    bays,
                );
            }
        }
        PropKind::FornFemChurch => {
            // Mölstadt five-spired cathedral honoring Milena, Phobos, Vlad, Valeda & The Fifth
            spawn_building_box(
                parent,
                assets.concrete_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.5, 0.0),
                Quat::IDENTITY,
                Vec3::new(11.4, 1.0, 13.4),
                true,
            );
            spawn_building_box(
                parent,
                assets.plaster_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 5.2, 0.0),
                Quat::IDENTITY,
                Vec3::new(9.6, 8.4, 11.4),
                true,
            );
            // Four corner Saint towers + central Fifth Spire (26m)
            for (sx, sz, h) in [
                (-4.0, -4.4, 15.0),
                (4.0, -4.4, 15.0),
                (-4.0, 4.4, 16.5),
                (4.0, 4.4, 16.5),
                (0.0, 0.0, 26.0),
            ] {
                parent.spawn((
                    Mesh3d(assets.unit_cube.clone()),
                    MeshMaterial3d(assets.concrete_mat.clone()),
                    Transform::from_translation(pos + Vec3::new(sx, h * 0.5, sz))
                        .with_scale(Vec3::new(2.0, h, 2.0)),
                ));
                parent.spawn((
                    Mesh3d(assets.cone_mesh.clone()),
                    MeshMaterial3d(assets.terracotta_mat.clone()),
                    Transform::from_translation(pos + Vec3::new(sx, h + 2.2, sz))
                        .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4))
                        .with_scale(Vec3::new(2.4, 4.4, 2.4)),
                ));
            }
            parent.spawn((
                Mesh3d(assets.sphere_mesh.clone()),
                MeshMaterial3d(assets.lantern_glow_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 30.8, 0.0))
                    .with_scale(Vec3::splat(0.65)),
            ));
        }
        PropKind::TtvTower => {
            // TTV national analog broadcast mast overlooking Asterholm
            spawn_building_box(
                parent,
                assets.concrete_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 2.2, 0.0),
                Quat::IDENTITY,
                Vec3::new(5.6, 4.4, 5.6),
                true,
            );
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 21.0, 0.0))
                    .with_scale(Vec3::new(1.1, 36.0, 1.1)),
            ));
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.asterholm_marble_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 27.5, 0.0))
                    .with_scale(Vec3::new(3.8, 1.4, 3.8)),
            ));
            parent.spawn((
                Mesh3d(assets.sphere_mesh.clone()),
                MeshMaterial3d(assets.red_beacon_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 39.4, 0.0))
                    .with_scale(Vec3::splat(0.65)),
            ));
        }
        PropKind::RailTrackSegment => {
            // North-South on Innangaard rail corridor, East-West along east haul spur & Breakthrough Pass
            let yaw_rad = if (pos.x > 70.0 && pos.z.abs() < 12.0) || face == Face::Chasma {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
            let track_rot = Quat::from_rotation_y(yaw_rad);
            for tz in [-1.5, -0.5, 0.5, 1.5] {
                parent.spawn((
                    Mesh3d(assets.unit_cube.clone()),
                    MeshMaterial3d(assets.timber_mat.clone()),
                    Transform::from_translation(pos + track_rot * Vec3::new(0.0, 0.08, tz))
                        .with_rotation(track_rot)
                        .with_scale(Vec3::new(2.8, 0.14, 0.24)),
                ));
            }
            for rx in [-0.9, 0.9] {
                parent.spawn((
                    Mesh3d(assets.unit_cube.clone()),
                    MeshMaterial3d(assets.dark_iron_mat.clone()),
                    Transform::from_translation(pos + track_rot * Vec3::new(rx, 0.20, 0.0))
                        .with_rotation(track_rot)
                        .with_scale(Vec3::new(0.16, 0.16, 4.0)),
                ));
            }
        }
        PropKind::VegabTrainCar => {
            // Parked VEGAB Vilhälmite freight hopper
            spawn_building_box(
                parent,
                assets.dark_iron_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.55, 0.0),
                Quat::IDENTITY,
                Vec3::new(2.7, 0.65, 6.8),
                true,
            );
            spawn_building_box(
                parent,
                assets.vegab_steel_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 1.75, 0.0),
                Quat::IDENTITY,
                Vec3::new(2.6, 1.9, 6.4),
                false,
            );
            parent.spawn((
                Mesh3d(assets.cone_mesh.clone()),
                MeshMaterial3d(assets.vilhaelmite_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 2.85, 0.0))
                    .with_scale(Vec3::new(1.8, 0.9, 4.6)),
            ));
        }
        PropKind::MiningDerrick => {
            // Towering VEGAB headframe / oil-rig mining derrick (18m)
            for (sx, sz, tilt_x, tilt_z) in [
                (-1.5, -1.5, 0.12, -0.12),
                (1.5, -1.5, 0.12, 0.12),
                (-1.5, 1.5, -0.12, -0.12),
                (1.5, 1.5, -0.12, 0.12),
            ] {
                parent.spawn((
                    Mesh3d(assets.pole_cyl.clone()),
                    MeshMaterial3d(assets.dark_iron_mat.clone()),
                    RigidBody::Static,
                    Collider::cylinder(0.5, 1.0),
                    Transform::from_translation(pos + Vec3::new(sx * 0.65, 9.0, sz * 0.65))
                        .with_rotation(Quat::from_euler(EulerRot::XYZ, tilt_x, 0.0, tilt_z))
                        .with_scale(Vec3::new(0.32, 18.0, 0.32)),
                ));
            }
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.vegab_steel_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 16.5, 0.0))
                    .with_scale(Vec3::new(2.8, 1.6, 2.8)),
            ));
            parent.spawn((
                Mesh3d(assets.sphere_mesh.clone()),
                MeshMaterial3d(assets.red_beacon_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 18.0, 0.0))
                    .with_scale(Vec3::splat(0.5)),
            ));
        }
        PropKind::CableCarPylon => {
            // 13m steel A-frame gantry supporting Fjellvik cableway
            for sz in [-1.4, 1.4] {
                parent.spawn((
                    Mesh3d(assets.pole_cyl.clone()),
                    MeshMaterial3d(assets.dark_iron_mat.clone()),
                    RigidBody::Static,
                    Collider::cylinder(0.5, 1.0),
                    Transform::from_translation(pos + Vec3::new(0.0, 6.2, sz))
                        .with_scale(Vec3::new(0.32, 12.4, 0.32)),
                ));
            }
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.vegab_steel_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 12.2, 0.0))
                    .with_scale(Vec3::new(1.4, 0.55, 4.2)),
            ));
        }
        PropKind::PowerPole => {
            // Highway wooden power pole marching along long empty road stretches
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 4.5, 0.0))
                    .with_scale(Vec3::new(0.24, 9.0, 0.24)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 8.4, 0.0))
                    .with_scale(Vec3::new(2.4, 0.18, 0.20)),
            ));
        }
        PropKind::OldHouse => {
            // Walk-in weathered Nordic wood-and-plaster waystation / Fjellvik cottage
            if let Some(gf) = spawn_interior_ground_floor(
                parent,
                meshes,
                assets,
                coord,
                kind,
                pos,
                cardinal_rot,
                prop_hash,
                lx,
                lz,
                delta,
                assets.plaster_mat.clone(),
                StructMaterial::Timber,
            ) {
                let bays = vec![(
                    Vec3::new(0.0, gf.ceil_h + 0.45, 0.0),
                    Vec3::new(gf.width + 0.5, 0.90, gf.depth + 0.5),
                    StructMaterial::Timber,
                    assets.terracotta_mat.clone(),
                )];
                spawn_collapsible_upper_bays(
                    parent,
                    meshes,
                    face,
                    pos,
                    cardinal_rot,
                    gf,
                    bays,
                );
            }
        }
        PropKind::VegabBarracks => {
            // Walk-in VEGAB modular mining dormitory with collapsible steel deck
            if let Some(gf) = spawn_interior_ground_floor(
                parent,
                meshes,
                assets,
                coord,
                kind,
                pos,
                cardinal_rot,
                prop_hash,
                lx,
                lz,
                delta,
                assets.vegab_steel_mat.clone(),
                StructMaterial::Steel,
            ) {
                let bays = vec![(
                    Vec3::new(0.0, gf.ceil_h + 0.16, 0.0),
                    Vec3::new(gf.width + 0.3, 0.32, gf.depth + 0.3),
                    StructMaterial::Steel,
                    assets.vegab_steel_mat.clone(),
                )];
                spawn_collapsible_upper_bays(
                    parent,
                    meshes,
                    face,
                    pos,
                    cardinal_rot,
                    gf,
                    bays,
                );
            }
        }
        PropKind::RoadSign => {
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 1.0, 0.0))
                    .with_scale(Vec3::new(0.11, 2.0, 0.11)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.rust_tin_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 1.85, 0.0))
                    .with_rotation(Quat::from_rotation_y(0.12))
                    .with_scale(Vec3::new(0.85, 0.58, 0.06)),
            ));
        }
        PropKind::WaterPump => {
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 0.7, 0.0))
                    .with_scale(Vec3::new(0.32, 1.4, 0.32)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.3, 1.05, 0.0))
                    .with_scale(Vec3::new(0.55, 0.14, 0.14)),
            ));
        }
    }
}

fn spawn_structure_3d(
    parent: &mut ChildBuilder,
    assets: &ModelAssets,
    kind: &StructureKind,
    pos: Vec3,
) {
    match kind {
        StructureKind::LanternPost => {
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                RigidBody::Static,
                Collider::cylinder(0.5, 1.0),
                Transform::from_translation(pos + Vec3::new(0.0, 1.4, 0.0))
                    .with_scale(Vec3::new(0.20, 2.8, 0.20)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.4, 2.6, 0.0))
                    .with_scale(Vec3::new(0.9, 0.16, 0.16)),
            ));
            parent.spawn((
                Mesh3d(assets.sphere_mesh.clone()),
                MeshMaterial3d(assets.lantern_glow_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.75, 2.25, 0.0))
                    .with_scale(Vec3::splat(0.30)),
            ));
            parent.spawn((
                PointLight {
                    color: Color::srgb(0.98, 0.72, 0.36),
                    intensity: 220_000.0,
                    range: 20.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(pos + Vec3::new(0.75, 2.2, 0.0)),
            ));
        }
        StructureKind::BlackoutShelter => {
            spawn_building_box(
                parent,
                assets.rust_tin_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 1.2, 0.0),
                Quat::IDENTITY,
                Vec3::new(3.2, 2.4, 3.0),
                true,
            );
            parent.spawn((
                Mesh3d(assets.cone_mesh.clone()),
                MeshMaterial3d(assets.timber_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 2.9, 0.0))
                    .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4))
                    .with_scale(Vec3::new(3.4, 1.2, 3.4)),
            ));
        }
        StructureKind::VilhaelmiteGenerator { active, .. } => {
            spawn_building_box(
                parent,
                assets.dark_iron_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.85, 0.0),
                Quat::IDENTITY,
                Vec3::new(1.8, 1.5, 1.2),
                true,
            );
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                Transform::from_translation(pos + Vec3::new(-0.5, 2.0, 0.0))
                    .with_scale(Vec3::new(0.24, 1.2, 0.24)),
            ));
            parent.spawn((
                Mesh3d(assets.sphere_mesh.clone()),
                MeshMaterial3d(assets.vilhaelmite_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 0.9, 0.62))
                    .with_scale(Vec3::splat(0.28)),
            ));
            if *active {
                parent.spawn((
                    PointLight {
                        color: Color::srgb(0.25, 0.72, 0.68),
                        intensity: 140_000.0,
                        range: 18.0,
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(pos + Vec3::new(0.0, 1.4, 0.8)),
                ));
            }
        }
        StructureKind::Blueprint {
            target,
            added,
            required,
            yaw_deg,
        } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            let pct = ((*added as f32) / (*required as f32).max(1.0)).clamp(0.15, 1.0);
            let full_scale = match target {
                BlueprintTarget::Foundation => Vec3::new(3.2, 0.45, 3.2),
                BlueprintTarget::Wall => Vec3::new(3.2, 2.6, 0.35),
                BlueprintTarget::DoorFrame => Vec3::new(3.2, 2.6, 0.35),
                BlueprintTarget::WindowWall => Vec3::new(3.2, 2.6, 0.35),
                BlueprintTarget::WoodShelf => Vec3::new(1.3, 1.85, 0.48),
                BlueprintTarget::MetalLocker => Vec3::new(1.1, 2.0, 0.58),
                BlueprintTarget::BedFrame => Vec3::new(1.95, 0.68, 1.05),
                BlueprintTarget::WorkTable => Vec3::new(1.35, 0.88, 0.78),
                BlueprintTarget::LanternPost => Vec3::new(0.55, 2.8, 0.55),
                BlueprintTarget::BlackoutShelter => Vec3::new(3.2, 2.4, 3.0),
                BlueprintTarget::VilhaelmiteGenerator => Vec3::new(1.8, 1.6, 1.2),
                BlueprintTarget::AutoMiner => Vec3::new(2.8, 3.0, 2.8),
                BlueprintTarget::OreRefinery => Vec3::new(4.2, 3.6, 3.4),
            };
            let cur_h = full_scale.y * pct;
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.blueprint_frame_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, cur_h * 0.5, 0.0))
                    .with_rotation(rot)
                    .with_scale(Vec3::new(full_scale.x, cur_h, full_scale.z)),
            ));
        }
        StructureKind::ModularFoundation { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.concrete_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.22, 0.0),
                rot,
                Vec3::new(3.2, 0.45, 3.2),
                true,
            );
        }
        StructureKind::ModularWall { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.timber_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 1.3, 0.0),
                rot,
                Vec3::new(3.2, 2.6, 0.35),
                true,
            );
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.concrete_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 0.35, 0.0))
                    .with_rotation(rot)
                    .with_scale(Vec3::new(3.24, 0.70, 0.42)),
            ));
        }
        StructureKind::ModularDoorFrame { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            for sx in [-0.95f32, 0.95] {
                spawn_building_box(
                    parent,
                    assets.timber_mat.clone(),
                    assets.unit_cube.clone(),
                    pos + rot * Vec3::new(sx, 1.3, 0.0),
                    rot,
                    Vec3::new(0.85, 2.6, 0.32),
                    true,
                );
            }
            spawn_building_box(
                parent,
                assets.timber_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 2.45, 0.0),
                rot,
                Vec3::new(3.2, 0.35, 0.34),
                true,
            );
        }
        StructureKind::ModularWindowWall { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.timber_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.55, 0.0),
                rot,
                Vec3::new(3.2, 1.1, 0.34),
                true,
            );
            spawn_building_box(
                parent,
                assets.glass_curtain_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 1.55, 0.0),
                rot,
                Vec3::new(3.1, 0.9, 0.14),
                true,
            );
            spawn_building_box(
                parent,
                assets.timber_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 2.3, 0.0),
                rot,
                Vec3::new(3.2, 0.6, 0.34),
                true,
            );
        }
        StructureKind::WoodShelf { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.timber_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.92, 0.0),
                rot,
                Vec3::new(1.3, 1.85, 0.48),
                true,
            );
        }
        StructureKind::MetalLocker { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.vegab_steel_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 1.0, 0.0),
                rot,
                Vec3::new(1.1, 2.0, 0.58),
                true,
            );
        }
        StructureKind::BedFrame { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.timber_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.34, 0.0),
                rot,
                Vec3::new(1.95, 0.68, 1.05),
                true,
            );
        }
        StructureKind::WorkTable { yaw_deg } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.timber_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.44, 0.0),
                rot,
                Vec3::new(1.35, 0.88, 0.78),
                true,
            );
        }
        StructureKind::AutoMiner {
            active, yaw_deg, ..
        } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            for (sx, sz) in [(-1.05, -1.05), (1.05, -1.05), (0.0, 1.15)] {
                parent.spawn((
                    Mesh3d(assets.pole_cyl.clone()),
                    MeshMaterial3d(assets.dark_iron_mat.clone()),
                    Transform::from_translation(pos + rot * Vec3::new(sx, 0.9, sz))
                        .with_scale(Vec3::new(0.24, 1.8, 0.24)),
                ));
            }
            spawn_building_box(
                parent,
                assets.vegab_steel_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 1.85, 0.0),
                rot,
                Vec3::new(2.2, 0.9, 2.2),
                true,
            );
            parent.spawn((
                Mesh3d(assets.cone_mesh.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 0.75, 0.0))
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::PI))
                    .with_scale(Vec3::new(0.75, 1.5, 0.75)),
            ));
            parent.spawn((
                Mesh3d(assets.sphere_mesh.clone()),
                MeshMaterial3d(if *active {
                    assets.vilhaelmite_mat.clone()
                } else {
                    assets.dark_iron_mat.clone()
                }),
                Transform::from_translation(pos + Vec3::new(0.0, 2.55, 0.0))
                    .with_scale(Vec3::splat(0.36)),
            ));
            if *active {
                parent.spawn((
                    PointLight {
                        color: Color::srgb(0.28, 0.78, 0.72),
                        intensity: 65_000.0,
                        range: 12.0,
                        shadows_enabled: false,
                        ..default()
                    },
                    Transform::from_translation(pos + Vec3::new(0.0, 2.7, 0.0)),
                ));
            }
        }
        StructureKind::OreRefinery { yaw_deg, .. } => {
            let rot = Quat::from_rotation_y((*yaw_deg as f32).to_radians());
            spawn_building_box(
                parent,
                assets.concrete_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 0.25, 0.0),
                rot,
                Vec3::new(4.3, 0.5, 3.5),
                true,
            );
            spawn_building_box(
                parent,
                assets.vegab_steel_mat.clone(),
                assets.unit_cube.clone(),
                pos + Vec3::new(0.0, 1.65, 0.0),
                rot,
                Vec3::new(3.8, 2.4, 2.8),
                true,
            );
            parent.spawn((
                Mesh3d(assets.pole_cyl.clone()),
                MeshMaterial3d(assets.dark_iron_mat.clone()),
                Transform::from_translation(pos + rot * Vec3::new(-1.1, 3.2, -0.7))
                    .with_scale(Vec3::new(0.55, 3.2, 0.55)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.lantern_glow_mat.clone()),
                Transform::from_translation(pos + rot * Vec3::new(0.7, 1.15, 1.42))
                    .with_rotation(rot)
                    .with_scale(Vec3::new(1.1, 0.45, 0.08)),
            ));
            parent.spawn((
                PointLight {
                    color: Color::srgb(0.95, 0.54, 0.24),
                    intensity: 110_000.0,
                    range: 16.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::from_translation(pos + rot * Vec3::new(0.7, 1.3, 2.0)),
            ));
        }
        StructureKind::CorpseMarker { .. } => {
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.corpse_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 0.8, 0.0))
                    .with_scale(Vec3::new(0.18, 1.6, 0.18)),
            ));
            parent.spawn((
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.corpse_mat.clone()),
                Transform::from_translation(pos + Vec3::new(0.0, 1.25, 0.0))
                    .with_scale(Vec3::new(0.85, 0.18, 0.18)),
            ));
        }
        StructureKind::DugPit | StructureKind::MinedVilhaelmite => {}
    }
}

/// Spawns persistent horizon landmarks (The Peak Tower, Fjellvik Cableway, distant Olympus Mons silhouettes)
/// and toggles their visibility by active face.
pub fn spawn_and_sync_macro_landmarks(
    mut commands: Commands,
    assets: Res<ModelAssets>,
    gen_res: Res<crate::WorldGenRes>,
    player_state: Res<crate::LocalPlayerState>,
    mut spawned: Local<bool>,
    mut q_roots: Query<(&MacroLandmarkRoot, &mut Visibility)>,
) {
    let active_face = player_state.sheet.pos.face;

    if !*spawned {
        *spawned = true;
        commands
            .spawn((
                MacroLandmarkRoot {
                    face: Face::Innangaard,
                },
                Transform::default(),
                Visibility::Visible,
            ))
            .with_children(|parent| {
                // 1) The Peak 1% Futuristic Tower inside northern apex (0, 9400)
                let py = gen_res.0.sample_height(Face::Innangaard, PEAK_CENTER.0, PEAK_CENTER.1);
                let peak_base = Vec3::new(PEAK_CENTER.0, py, PEAK_CENTER.1);
                spawn_building_box(
                    parent,
                    assets.asterholm_marble_mat.clone(),
                    assets.unit_cube.clone(),
                    peak_base + Vec3::new(0.0, 3.0, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(34.0, 6.0, 34.0),
                    true,
                );
                spawn_building_box(
                    parent,
                    assets.asterholm_marble_mat.clone(),
                    assets.unit_cube.clone(),
                    peak_base + Vec3::new(0.0, 32.0, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(22.0, 52.0, 22.0),
                    true,
                );
                spawn_building_box(
                    parent,
                    assets.glass_curtain_mat.clone(),
                    assets.unit_cube.clone(),
                    peak_base + Vec3::new(0.0, 96.0, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(15.0, 76.0, 15.0),
                    false,
                );
                spawn_building_box(
                    parent,
                    assets.asterholm_marble_mat.clone(),
                    assets.unit_cube.clone(),
                    peak_base + Vec3::new(0.0, 156.0, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(8.5, 44.0, 8.5),
                    false,
                );
                parent.spawn((
                    Mesh3d(assets.pole_cyl.clone()),
                    MeshMaterial3d(assets.dark_iron_mat.clone()),
                    Transform::from_translation(peak_base + Vec3::new(0.0, 196.0, 0.0))
                        .with_scale(Vec3::new(0.7, 36.0, 0.7)),
                ));
                parent.spawn((
                    Mesh3d(assets.sphere_mesh.clone()),
                    MeshMaterial3d(assets.red_beacon_mat.clone()),
                    Transform::from_translation(peak_base + Vec3::new(0.0, 214.5, 0.0))
                        .with_scale(Vec3::splat(2.2)),
                ));

                // Perimeter Peak wall ring (gated enclave leaving South Gate open)
                for seg in 0..24 {
                    let ang = (seg as f32 / 24.0) * std::f32::consts::TAU;
                    if (ang - std::f32::consts::FRAC_PI_2).abs() < 0.22 {
                        continue; // South Gate entry
                    }
                    let wx = PEAK_CENTER.0 + ang.cos() * 172.0;
                    let wz = PEAK_CENTER.1 - ang.sin() * 172.0;
                    let wy = gen_res.0.sample_height(Face::Innangaard, wx, wz);
                    parent.spawn((
                        Mesh3d(assets.unit_cube.clone()),
                        MeshMaterial3d(assets.concrete_mat.clone()),
                        Transform::from_translation(Vec3::new(wx, wy + 3.2, wz))
                            .with_rotation(Quat::from_rotation_y(-ang + std::f32::consts::FRAC_PI_2))
                            .with_scale(Vec3::new(42.0, 6.4, 1.8)),
                    ));
                }

                // 2) Fjellvik Cable Car Span: West Rim (794, 24, 180) -> Spire Landing (852, 24, 180)
                let fj_y = 24.0f32;
                let fj_z = FJELLVIK_SPIRE_CENTER.1;
                spawn_building_box(
                    parent,
                    assets.dark_iron_mat.clone(),
                    assets.unit_cube.clone(),
                    Vec3::new(823.0, fj_y - 0.15, fj_z),
                    Quat::IDENTITY,
                    Vec3::new(60.0, 0.5, 3.6),
                    true,
                );
                for rail_z in [fj_z - 1.65, fj_z + 1.65] {
                    parent.spawn((
                        Mesh3d(assets.unit_cube.clone()),
                        MeshMaterial3d(assets.vegab_steel_mat.clone()),
                        Transform::from_translation(Vec3::new(823.0, fj_y + 0.85, rail_z))
                            .with_scale(Vec3::new(60.0, 0.16, 0.14)),
                    ));
                }
                for cab_z in [fj_z - 0.9, fj_z + 0.9] {
                    parent.spawn((
                        Mesh3d(assets.unit_cube.clone()),
                        MeshMaterial3d(assets.dark_iron_mat.clone()),
                        Transform::from_translation(Vec3::new(823.0, fj_y + 12.0, cab_z))
                            .with_scale(Vec3::new(59.0, 0.16, 0.16)),
                    ));
                }
                parent.spawn((
                    Mesh3d(assets.pole_cyl.clone()),
                    MeshMaterial3d(assets.dark_iron_mat.clone()),
                    Transform::from_translation(Vec3::new(823.0, fj_y + 9.0, fj_z))
                        .with_scale(Vec3::new(0.20, 6.0, 0.20)),
                ));
                parent.spawn((
                    Mesh3d(assets.unit_cube.clone()),
                    MeshMaterial3d(assets.vegab_steel_mat.clone()),
                    Transform::from_translation(Vec3::new(823.0, fj_y + 4.8, fj_z))
                        .with_scale(Vec3::new(4.2, 2.8, 2.7)),
                ));
                parent.spawn((
                    Mesh3d(assets.unit_cube.clone()),
                    MeshMaterial3d(assets.window_glow_mat.clone()),
                    Transform::from_translation(Vec3::new(823.0, fj_y + 5.0, fj_z))
                        .with_scale(Vec3::new(4.3, 1.1, 2.76)),
                ));

                // 3) Distant 1:1 Olympus Mons Horizon Cordillera along the apex-north triangular edges
                let horizon_pts: &[(f32, f32, f32)] = &[
                    (0.0, 12_250.0, 680.0),
                    (-1_900.0, 9_200.0, 560.0),
                    (1_900.0, 9_200.0, 560.0),
                    (-3_900.0, 5_600.0, 520.0),
                    (3_900.0, 5_600.0, 520.0),
                    (-5_600.0, 2_700.0, 490.0),
                    (5_600.0, 2_700.0, 490.0),
                    (-7_100.0, 0.0, 480.0),
                    (breach_seam_edge_x(-900.0) + 250.0, -900.0, 490.0),
                    (-8_600.0, -2_800.0, 460.0),
                    (8_600.0, -2_800.0, 460.0),
                    (-6_200.0, -6_250.0, 450.0),
                    (0.0, -6_250.0, 470.0),
                    (6_200.0, -6_250.0, 450.0),
                ];
                for (i, &(mx, mz, mh)) in horizon_pts.iter().enumerate() {
                    parent.spawn((
                        Mesh3d(assets.cone_mesh.clone()),
                        MeshMaterial3d(assets.rock_mat.clone()),
                        Transform::from_translation(Vec3::new(mx, mh * 0.45, mz))
                            .with_rotation(Quat::from_rotation_y(i as f32 * 0.7))
                            .with_scale(Vec3::new(1_200.0, mh, 1_200.0)),
                    ));
                }

                // 4) Municipal Bloom/Morker Countdown Clock Monoliths (Molstadt Plaza & Lower Third)
                for &(cx, cz) in &[(0.0f32, 1_450.0f32), (0.0f32, -2_400.0f32)] {
                    let cy = gen_res.0.sample_height(Face::Innangaard, cx, cz);
                    let base = Vec3::new(cx, cy, cz);
                    spawn_building_box(
                        parent,
                        assets.concrete_mat.clone(),
                        assets.unit_cube.clone(),
                        base + Vec3::new(0.0, 2.0, 0.0),
                        Quat::IDENTITY,
                        Vec3::new(1.15, 4.0, 1.15),
                        true,
                    );
                    parent.spawn((
                        Mesh3d(assets.unit_cube.clone()),
                        MeshMaterial3d(assets.lantern_glow_mat.clone()),
                        Transform::from_translation(base + Vec3::new(0.0, 3.25, 0.60))
                            .with_scale(Vec3::new(0.86, 0.62, 0.08)),
                    ));
                    parent.spawn((
                        PointLight {
                            color: Color::srgb(0.96, 0.62, 0.24),
                            intensity: 85_000.0,
                            range: 18.0,
                            shadows_enabled: false,
                            ..default()
                        },
                        Transform::from_translation(base + Vec3::new(0.0, 3.3, 1.1)),
                    ));
                }
            });
    }

    for (root, mut vis) in &mut q_roots {
        *vis = if root.face == active_face {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

pub fn stream_chunks_and_water(
    mut commands: Commands,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<ModelAssets>,
    mut registry: ResMut<ChunkRegistry>,
    gen_res: Res<crate::WorldGenRes>,
    world_state: Res<crate::ClientWorldState>,
    player_state: Res<crate::LocalPlayerState>,
) {
    let center = player_state.sheet.pos.chunk_coord();
    let radius = if cfg!(target_arch = "wasm32") { 2 } else { 3 };
    let max_new = if cfg!(target_arch = "wasm32") { 1 } else { 4 };
    let wanted: HashSet<ChunkCoord> = center.neighbors_radius(radius).into_iter().collect();

    // Unload chunks outside the active grid
    let existing: Vec<ChunkCoord> = registry.loaded.keys().copied().collect();
    for c in existing {
        if !wanted.contains(&c) {
            if let Some(ent) = registry.loaded.remove(&c) {
                commands.entity(ent).despawn_recursive();
            }
            if let Some(pent) = registry.prop_entities.remove(&c) {
                commands.entity(pent).despawn_recursive();
            }
            if let Some(went) = registry.water_entities.remove(&c) {
                commands.entity(went).despawn_recursive();
            }
            registry.water.remove(&c);
            registry.terrain_cache.remove(&c);
        }
    }

    let dirty_set: HashSet<ChunkCoord> = registry.dirty.drain().collect();

    // Sort wanted chunks closest-first so immediate surroundings load before far ring
    let mut ordered: Vec<ChunkCoord> = wanted.iter().copied().collect();
    ordered.sort_by_key(|c| (c.cx - center.cx).abs().max((c.cy - center.cy).abs()));

    let mut new_builds = 0usize;
    for c in ordered {
        let is_dirty = dirty_set.contains(&c);
        let already_loaded = registry.loaded.contains_key(&c);
        if already_loaded && !is_dirty {
            continue;
        }
        if !is_dirty && new_builds >= max_new {
            continue;
        }
        if !already_loaded {
            new_builds += 1;
        }

        let delta = registry.deltas.get(&c).cloned();
        let terrain = gen_res.0.generate_chunk(c);
        registry.terrain_cache.insert(c, terrain.clone());

        if !registry.water.contains_key(&c) {
            registry
                .water
                .insert(c, WaterChunk::init_from_terrain(&terrain, delta.as_ref()));
        }

        if let Some(mesh) = build_voxel_chunk_mesh(&gen_res.0, &terrain, &registry.deltas) {
            let collider = Collider::trimesh_from_mesh(&mesh);
            let mesh_handle = meshes.add(mesh);

            if let Some(&existing_ent) = registry.loaded.get(&c) {
                let mut ec = commands.entity(existing_ent);
                ec.insert(Mesh3d(mesh_handle));
                if let Some(coll) = collider {
                    ec.insert(coll);
                }
            } else {
                let mut ec = commands.spawn((
                    ChunkEntity(c),
                    RigidBody::Static,
                    Mesh3d(mesh_handle),
                    MeshMaterial3d(assets.ground_mat.clone()),
                    Transform::default(),
                ));
                if let Some(coll) = collider {
                    ec.insert(coll);
                }
                let ent = ec.id();
                registry.loaded.insert(c, ent);
            }
        }

        if let Some(old_props) = registry.prop_entities.remove(&c) {
            commands.entity(old_props).despawn_recursive();
        }
        let prop_ent = commands
            .spawn((ChunkPropsEntity, Transform::default(), Visibility::default()))
            .with_children(|parent| {
                for prop in &terrain.props {
                    let is_mined = delta
                        .as_ref()
                        .map(|d| {
                            d.edits.iter().any(|e| {
                                e.lx == prop.lx
                                    && e.lz == prop.lz
                                    && matches!(e.kind, StructureKind::MinedVilhaelmite)
                            })
                        })
                        .unwrap_or(false);
                    if is_mined && prop.kind == PropKind::VilhaelmiteNode {
                        continue;
                    }
                    let (wx, wz) = c.tile_world_center(prop.lx, prop.lz);
                    let px = wx + prop.offset_x;
                    let pz = wz + prop.offset_z;
                    let dh = delta
                        .as_ref()
                        .map(|d| d.height_offset_at(prop.lx, prop.lz))
                        .unwrap_or(0.0);
                    let py = prop.height + dh;
                    let h = tile_hash(
                        gen_res.0.seed,
                        c.face,
                        (wx / TILE_SIZE).floor() as i32,
                        (wz / TILE_SIZE).floor() as i32,
                    );
                    spawn_prop_3d(
                        parent,
                        &mut meshes,
                        &assets,
                        c,
                        prop.lx,
                        prop.lz,
                        prop.kind,
                        Vec3::new(px, py, pz),
                        h,
                        c.face,
                        delta.as_ref(),
                    );
                }

                if let Some(ref d) = delta {
                    for edit in &d.edits {
                        let (wx, wz) = c.tile_world_center(edit.lx, edit.lz);
                        let py = gen_res.0.sample_ground_height(c.face, wx, wz)
                            + d.height_offset_at(edit.lx, edit.lz);
                        spawn_structure_3d(parent, &assets, &edit.kind, Vec3::new(wx, py, wz));
                    }
                }
            })
            .id();
        registry.prop_entities.insert(c, prop_ent);
    }

    // Step cellular water simulation periodically and refresh water meshes (skip dry chunks when dry)
    let water_interval = if cfg!(target_arch = "wasm32") { 1.25 } else { 0.35 };
    registry.water_timer += time.delta_secs();
    if registry.water_timer >= water_interval {
        let step_dt = registry.water_timer.min(0.5);
        registry.water_timer = 0.0;
        let weather = world_state.weather.effective_kind();
        let season = world_state.clock.season();
        let is_precip = weather.precipitation_rate() > 0.0;

        let reg = &mut *registry;
        for c in wanted {
            if !reg.loaded.contains_key(&c) {
                continue;
            }
            let Some(terrain) = reg.terrain_cache.get(&c) else {
                continue;
            };
            let delta = reg.deltas.get(&c);
            if let Some(wchunk) = reg.water.get_mut(&c) {
                if !is_precip
                    && !reg.water_entities.contains_key(&c)
                    && !wchunk.depths.iter().any(|&d| d > 0.015)
                {
                    continue;
                }
                step_water_chunk(wchunk, terrain, delta, weather, season, step_dt);
                if let Some(old_ent) = reg.water_entities.remove(&c) {
                    commands.entity(old_ent).despawn_recursive();
                }
                if let Some(wmesh) = build_water_mesh(wchunk, terrain, delta) {
                    let went = commands
                        .spawn((
                            WaterMeshMarker,
                            Mesh3d(meshes.add(wmesh)),
                            MeshMaterial3d(assets.water_mat.clone()),
                            Transform::default(),
                        ))
                        .id();
                    reg.water_entities.insert(c, went);
                }
            }
        }
    }
}

pub fn apply_pending_piece_removals(
    mut commands: Commands,
    mut pending: ResMut<PendingPieceRemovals>,
    q_pieces: Query<(Entity, &InteriorPieceTag)>,
) {
    if pending.0.is_empty() {
        return;
    }
    let removals: Vec<(ChunkCoord, u32)> = pending.0.drain(..).collect();
    for (ent, tag) in &q_pieces {
        if removals.contains(&(tag.coord, tag.piece_id)) {
            commands.entity(ent).despawn_recursive();
        }
    }
}
