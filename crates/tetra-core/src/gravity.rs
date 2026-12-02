use crate::coords::{Face, WorldPos};
use serde::{Deserialize, Serialize};
use std::f32::consts::SQRT_2;

/// Inradius from face centroid to each of the 3 equilateral edges in 1:1 play meters.
/// - South wide base (`z = -6000m`) spans `20,784.6m` across (Lower Third -> Nevada/Mexico desert).
/// - North affluent apex converges sharply to a point at `(0, +12000m)` (`The Peak` enclave).
pub const TETRA_FACE_RADIUS_M: f32 = 6_000.0;

/// Width of the Olympic-scale perimeter mountain belt rising along non-breach edges.
pub const RIDGE_BELT_M: f32 = 850.0;

/// Half-width of the MEGAB/VEGAB geological fluke tunnel seam between Innangaard and Chasma.
pub const BREACH_SEAM_HALF_WIDTH_Z: f32 = 34.0;

/// X coordinate along the NE (`Innangaard <-> Chasma`) triangular edge at a given `z`.
#[inline]
pub fn breach_seam_edge_x(z: f32) -> f32 {
    (TETRA_FACE_RADIUS_M - 0.5 * z) / 0.866_025_4
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GravitySample {
    pub effective_g: f32,
    pub apparent_slope_deg: f32,
    pub pullback_xz: (f32, f32),
    /// Normalized 3D gravity vector pulling toward the tetrahedron's core.
    pub gravity_dir: [f32; 3],
    /// 0.0 in the valley basin, rising to 1.0 at the Olympus-Mons-scale edge mountain ridges.
    pub ridge_factor: f32,
    pub dist_to_edge_m: f32,
    pub nearest_face: Face,
    pub in_breach_seam: bool,
}

fn adjacent_faces(face: Face) -> (Face, Face, Face) {
    // (South wide base, Northeast slope, Northwest slope)
    match face {
        Face::Innangaard => (Face::Neder, Face::Chasma, Face::Perata),
        Face::Chasma => (Face::Neder, Face::Innangaard, Face::Perata),
        Face::Perata => (Face::Neder, Face::Innangaard, Face::Chasma),
        Face::Neder => (Face::Innangaard, Face::Chasma, Face::Perata),
    }
}

/// Evaluates realistic tetrahedral gravity at `(face, x, z)` with Apex North (`+Z`) and
/// wide working-class/desert base South (`-Z`).
/// Mass pulls toward the tetrahedron's core `(0, -r_inscribed, 0)`, tilting the apparent
/// vertical steeply toward edge ridges (~54.7 deg at edge midpoints, ~70.5 deg at vertices),
/// except inside the excavated Innangaard <-> Chasma geological fluke tunnel seam.
pub fn sample_tetra_gravity(face: Face, x: f32, z: f32) -> GravitySample {
    let e = TETRA_FACE_RADIUS_M;
    let r_inscribed = e / SQRT_2;

    // Equilateral triangle centered at (0, 0), apex at (0, +2E), base at z = -E.
    let d_south = z + e;
    let d_ne = e - (0.866_025_4 * x + 0.5 * z);
    let d_nw = e - (-0.866_025_4 * x + 0.5 * z);

    let (south_f, ne_f, nw_f) = adjacent_faces(face);
    let (dist_to_edge_m, nearest_face) = if d_south <= d_ne && d_south <= d_nw {
        (d_south, south_f)
    } else if d_ne <= d_nw {
        (d_ne, ne_f)
    } else {
        (d_nw, nw_f)
    };

    let in_breach_seam = matches!(face, Face::Innangaard | Face::Chasma)
        && d_ne <= 160.0
        && z.abs() <= BREACH_SEAM_HALF_WIDTH_Z;

    let dist_center = (x * x + z * z).sqrt();
    let raw_tilt_rad = (dist_center / r_inscribed).atan();
    let mut apparent_slope_deg = raw_tilt_rad.to_degrees();

    if in_breach_seam {
        apparent_slope_deg = apparent_slope_deg.min(8.0);
    }

    let eff_tilt = apparent_slope_deg.to_radians();
    let effective_g = (1.0 / (1.0 + (dist_center / (r_inscribed * 2.5)).powi(2))).clamp(0.76, 1.0);

    let pullback_xz = if dist_center > 0.01 && !in_breach_seam {
        let mag = eff_tilt.sin();
        (-x / dist_center * mag, -z / dist_center * mag)
    } else {
        (0.0, 0.0)
    };

    let raw_dir = if dist_center > 0.01 {
        let down = -eff_tilt.cos();
        let pull = eff_tilt.sin();
        let nx = -x / dist_center * pull;
        let nz = -z / dist_center * pull;
        let len = (nx * nx + down * down + nz * nz).sqrt().max(1e-5);
        [nx / len, down / len, nz / len]
    } else {
        [0.0, -1.0, 0.0]
    };

    let ridge_factor = if in_breach_seam || dist_to_edge_m >= RIDGE_BELT_M {
        0.0
    } else {
        ((RIDGE_BELT_M - dist_to_edge_m) / RIDGE_BELT_M).clamp(0.0, 1.0)
    };

    GravitySample {
        effective_g,
        apparent_slope_deg,
        pullback_xz,
        gravity_dir: raw_dir,
        ridge_factor,
        dist_to_edge_m,
        nearest_face,
        in_breach_seam,
    }
}

/// Checks if a player inside the Innangaard <-> Chasma geological fluke tunnel crossed the seam.
/// All non-breach edges (Perata, Neder, and non-tunnel cliffs) return `None`.
pub fn try_cross_face_seam(pos: WorldPos) -> Option<WorldPos> {
    let g = sample_tetra_gravity(pos.face, pos.x, pos.z);
    if !g.in_breach_seam || g.dist_to_edge_m > 4.5 {
        return None;
    }
    let next_face = match pos.face {
        Face::Innangaard => Face::Chasma,
        Face::Chasma => Face::Innangaard,
        _ => return None,
    };
    Some(WorldPos::new(
        next_face,
        breach_seam_edge_x(pos.z) - 22.0,
        pos.y,
        pos.z,
    ))
}
