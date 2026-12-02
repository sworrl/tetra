use tetra_core::Face;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiationSource {
    pub x: f32,
    pub z: f32,
    pub strength_msv_hr: f32,
    pub radius_m: f32,
}

/// Computes silent environmental + pocket Vilhaelmite radiation dose rate in mSv/hr.
pub fn sample_radiation_msv_hr(
    face: Face,
    pos_x: f32,
    pos_z: f32,
    sources: &[RadiationSource],
    carried_raw_vilhaelmite: u32,
) -> f32 {
    let mut dose = match face {
        Face::Chasma => 3.5,
        _ => 0.05,
    };
    dose += carried_raw_vilhaelmite as f32 * 2.2;

    for s in sources {
        let dx = s.x - pos_x;
        let dz = s.z - pos_z;
        let dist = (dx * dx + dz * dz).sqrt();
        if dist <= s.radius_m {
            dose += s.strength_msv_hr / (1.0 + (dist / 2.5).powi(2));
        }
    }
    dose
}
