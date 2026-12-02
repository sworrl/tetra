use crate::WorldGenerator;
use noise::NoiseFn;
use tetra_core::{Face, VoxelOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrataKind {
    Topsoil,
    SubsoilClay,
    SandstoneSlate,
    DeepBasalt,
    ChasmaRedShale,
    BuriedVilhaelmite,
}

/// Evaluates the 3D volumetric Signed Distance Field at `(face, wx, wy, wz)`.
/// Negative values = solid terrain/rock; Positive values = open air / carved tunnels.
pub fn sample_world_sdf(
    gen: &WorldGenerator,
    face: Face,
    wx: f32,
    wy: f32,
    wz: f32,
    ops: &[VoxelOp],
) -> (f32, StrataKind) {
    let h = gen.sample_height(face, wx, wz);
    let mut sdf = wy - h;

    let depth = h - wy;

    // Terraria / Starbound deep subterranean caverns (only well beneath surface)
    if depth > 6.5 {
        let cave_val = gen
            .cave_fbm
            .get([wx as f64 * 0.045, wy as f64 * 0.065, wz as f64 * 0.045]) as f32;
        if cave_val > 0.34 {
            let carve = (cave_val - 0.34) * 9.0;
            sdf = sdf.max(carve);
        }
    }

    // Determine geological rock strata & buried Vilhaelmite veins
    let pocket_val = gen
        .cave_fbm
        .get([wx as f64 * 0.08 + 77.0, wy as f64 * 0.08, wz as f64 * 0.08 - 51.0])
        as f32;

    let strata = match face {
        Face::Chasma => {
            if depth >= 2.0 && pocket_val > 0.32 {
                StrataKind::BuriedVilhaelmite
            } else if depth < 2.2 {
                StrataKind::ChasmaRedShale
            } else {
                StrataKind::DeepBasalt
            }
        }
        _ => {
            if depth >= 4.5 && pocket_val > 0.42 {
                StrataKind::BuriedVilhaelmite
            } else if depth < 1.4 {
                StrataKind::Topsoil
            } else if depth < 3.8 {
                StrataKind::SubsoilClay
            } else if depth < 8.5 {
                StrataKind::SandstoneSlate
            } else {
                StrataKind::DeepBasalt
            }
        }
    };

    // Apply 3D volumetric player edits (carved caves/shafts & built mounds/ramps)
    for op in ops {
        let dx = wx - op.x;
        let dy = wy - op.y;
        let dz = wz - op.z;
        let dist_sq = dx * dx + dy * dy + dz * dz;
        let max_r = op.radius + 1.5;
        if dist_sq > max_r * max_r {
            continue;
        }
        let d = dist_sq.sqrt() - op.radius;
        if op.strength < 0.0 {
            // Subtract sphere smoothly: inside air (-d > 0) wins over solid (sdf < 0)
            sdf = sdf.max(-d);
        } else if op.strength > 0.0 {
            // Union solid mound: inside sphere (d < 0) becomes solid even above air
            sdf = sdf.min(d);
        }
    }

    (sdf, strata)
}

/// Outward normalized surface normal computed via central finite differences.
pub fn sample_sdf_gradient(
    gen: &WorldGenerator,
    face: Face,
    wx: f32,
    wy: f32,
    wz: f32,
    ops: &[VoxelOp],
) -> [f32; 3] {
    let e = 0.25f32;
    let gx = sample_world_sdf(gen, face, wx + e, wy, wz, ops).0
        - sample_world_sdf(gen, face, wx - e, wy, wz, ops).0;
    let gy = sample_world_sdf(gen, face, wx, wy + e, wz, ops).0
        - sample_world_sdf(gen, face, wx, wy - e, wz, ops).0;
    let gz = sample_world_sdf(gen, face, wx, wy, wz + e, ops).0
        - sample_world_sdf(gen, face, wx, wy, wz - e, ops).0;
    let len = (gx * gx + gy * gy + gz * gz).sqrt();
    if len > 1e-5 {
        [gx / len, gy / len, gz / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}
