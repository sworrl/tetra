use tetra_core::{sample_tetra_gravity, try_cross_face_seam, GravitySample, WorldPos};

/// Applies tetrahedral gravity pullback and edge-seam rules to movement.
/// Returns `(next_pos, gravity_sample, crossed_face)`.
pub fn apply_gravity_movement(
    pos: WorldPos,
    wish_dir_xz: (f32, f32),
    base_speed: f32,
    dt: f32,
) -> (WorldPos, GravitySample, bool) {
    let g = sample_tetra_gravity(pos.face, pos.x, pos.z);
    let len = (wish_dir_xz.0 * wish_dir_xz.0 + wish_dir_xz.1 * wish_dir_xz.1).sqrt();
    let (wx, wz) = if len > 1e-4 {
        (wish_dir_xz.0 / len, wish_dir_xz.1 / len)
    } else {
        (0.0, 0.0)
    };

    // Steep slope toward an edge outside the breach tunnel slows climbing and adds pullback.
    let slope_penalty = if g.in_breach_seam {
        0.92
    } else {
        (1.0 - (g.apparent_slope_deg / 65.0) * 0.72).clamp(0.18, 1.0)
    };

    let mut vx = wx * base_speed * slope_penalty;
    let mut vz = wz * base_speed * slope_penalty;

    if !g.in_breach_seam && g.apparent_slope_deg > 38.0 {
        let slide_speed = ((g.apparent_slope_deg - 38.0) / 32.0).clamp(0.0, 1.0) * 7.5;
        vx += g.pullback_xz.0 * slide_speed;
        vz += g.pullback_xz.1 * slide_speed;
    }

    let mut candidate = WorldPos::new(pos.face, pos.x + vx * dt, pos.y, pos.z + vz * dt);

    if let Some(crossed) = try_cross_face_seam(candidate) {
        let new_g = sample_tetra_gravity(crossed.face, crossed.x, crossed.z);
        return (crossed, new_g, true);
    }

    let next_g = sample_tetra_gravity(candidate.face, candidate.x, candidate.z);
    if !next_g.in_breach_seam && next_g.dist_to_edge_m < 2.0 {
        // Hard edge gravity shear prevents leaving the face outside the lore tunnel.
        candidate.x = pos.x + next_g.pullback_xz.0 * 1.5 * dt;
        candidate.z = pos.z + next_g.pullback_xz.1 * 1.5 * dt;
    }

    let final_g = sample_tetra_gravity(candidate.face, candidate.x, candidate.z);
    (candidate, final_g, false)
}
