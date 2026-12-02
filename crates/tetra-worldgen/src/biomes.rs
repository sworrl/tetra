use noise::{Fbm, NoiseFn, Perlin};
use tetra_core::{Face, RIDGE_BELT_M};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiomeKind {
    ApexAlpine,
    NordicBoreal,
    TuscanHills,
    NevadaBasin,
    OlympusRim,
    ChasmaBadlands,
    PerataWilds,
    NederDepths,
}

impl BiomeKind {
    pub fn label(self) -> &'static str {
        match self {
            BiomeKind::ApexAlpine => "Apex Alpine Glaciers",
            BiomeKind::NordicBoreal => "Nordic Boreal Shield",
            BiomeKind::TuscanHills => "Tuscan Limestone Hills",
            BiomeKind::NevadaBasin => "Nevada-Sonora Mesas",
            BiomeKind::OlympusRim => "Olympus Rim Cordillera",
            BiomeKind::ChasmaBadlands => "Chasma Red Badlands",
            BiomeKind::PerataWilds => "Perata Uncharted Wilds",
            BiomeKind::NederDepths => "Neder Abyssal Shelf",
        }
    }
}

/// Dendritic valley river winding from the northern alpine glaciers past west Molstadt,
/// drying into desert washes south of the Lower Third.
#[inline]
pub fn river_center_x(wz: f32) -> f32 {
    -175.0 + (wz * 0.0018).sin() * 68.0 + (wz * 0.0055).cos() * 22.0
}

#[inline]
pub fn classify_biome(
    face: Face,
    wx: f32,
    wz: f32,
    dist_to_edge_m: f32,
    in_breach_seam: bool,
    macro_noise: f32,
) -> BiomeKind {
    match face {
        Face::Perata => BiomeKind::PerataWilds,
        Face::Neder => BiomeKind::NederDepths,
        Face::Chasma => {
            if !in_breach_seam && dist_to_edge_m < RIDGE_BELT_M * 0.85 {
                BiomeKind::OlympusRim
            } else {
                BiomeKind::ChasmaBadlands
            }
        }
        Face::Innangaard => {
            if !in_breach_seam && dist_to_edge_m < RIDGE_BELT_M * 0.85 {
                return BiomeKind::OlympusRim;
            }
            if wz > 5_400.0 {
                return BiomeKind::ApexAlpine;
            }
            if wz < -850.0 {
                return BiomeKind::NevadaBasin;
            }
            // Mid-valley alternates cleanly between rolling Tuscan hills (west/warm) and Nordic granite shield (east/north)
            let boreal_bias = ((wz - 1_200.0) / 4_000.0).clamp(-0.35, 0.45)
                + (wx / 3_500.0).clamp(-0.25, 0.35)
                + macro_noise * 0.55;
            if boreal_bias > 0.14 {
                BiomeKind::NordicBoreal
            } else {
                BiomeKind::TuscanHills
            }
        }
    }
}

/// Ridged multifractal signal for sharp geological ridges, Apennine crests, and Olympus walls.
#[inline]
pub fn ridged(n: f32) -> f32 {
    let v = 1.0 - n.abs().clamp(0.0, 1.0);
    v * v
}

/// Domain-warped geomorphological elevation before urban grading, quarries, or the Breach Pass.
pub fn sample_geomorphology(
    face: Face,
    wx: f32,
    wz: f32,
    ridge_factor: f32,
    terrain_fbm: &Fbm<Perlin>,
    detail_fbm: &Fbm<Perlin>,
) -> (f32, BiomeKind, bool) {
    // Domain warp eliminates artificial checkerboard grids and produces real drainage ridges
    let warp_x = detail_fbm.get([wx as f64 * 0.04 + 19.0, wz as f64 * 0.04 - 7.0]) as f32 * 45.0;
    let warp_z = detail_fbm.get([wx as f64 * 0.04 - 31.0, wz as f64 * 0.04 + 53.0]) as f32 * 45.0;
    let qx = (wx + warp_x) as f64;
    let qz = (wz + warp_z) as f64;

    let macro_n = terrain_fbm.get([qx * 0.12, qz * 0.12]) as f32;
    let mid_n = terrain_fbm.get([qx * 0.36 + 11.0, qz * 0.36 - 19.0]) as f32;
    let fine_n = detail_fbm.get([wx as f64 * 0.9, wz as f64 * 0.9]) as f32;

    let grav = tetra_core::sample_tetra_gravity(face, wx, wz);
    let biome = classify_biome(face, wx, wz, grav.dist_to_edge_m, grav.in_breach_seam, macro_n);

    // Colossal 480m+ Olympus-Mons-scale tectonic edge cordillera
    let olympus_ridge = if ridge_factor > 0.0 {
        let r_spine = ridged(mid_n) * 0.65 + ridged(fine_n) * 0.35;
        let step = ridge_factor.powf(1.55);
        step * (420.0 + r_spine * 185.0)
    } else {
        0.0
    };

    let mut is_river_channel = false;

    let base_h = match face {
        Face::Chasma => {
            // Colorado-Plateau / Atacama stepped sandstone canyons + sharp horsts
            let mesa_raw = (mid_n * 0.7 + macro_n * 0.5).clamp(-1.0, 1.0);
            let cliff = ((mesa_raw + 0.15) * 4.5).clamp(0.0, 1.0);
            let cliff_s = cliff * cliff * (3.0 - 2.0 * cliff);
            let crag = ridged(macro_n) * 32.0 + ridged(fine_n) * 8.5;
            4.0 + cliff_s * 34.0 + crag + (fine_n * 1.4) + olympus_ridge
        }
        Face::Perata => 26.0 + ridged(macro_n) * 65.0 + mid_n * 18.0 + fine_n * 4.0 + olympus_ridge,
        Face::Neder => -12.0 + macro_n * 18.0 + fine_n * 4.5 + olympus_ridge,
        Face::Innangaard => {
            // Smooth continental gradient upward toward the northern apex
            let apex_rise = (wz / 500.0).clamp(-8.0, 28.0);

            // Tuscan rolling limestone ridges (Italy)
            let tuscan_h = apex_rise
                + (mid_n * 12.0 + macro_n * 9.0)
                + ridged(mid_n * 0.75) * 7.5
                + fine_n * 1.2;

            // Swedish glaciated shield domes & shallow pine lakes
            let dome = (1.0 - (mid_n * mid_n)).clamp(0.0, 1.0) * 16.0;
            let kettle = if macro_n < -0.34 {
                (-0.34 - macro_n) * 26.0
            } else {
                0.0
            };
            let boreal_h = apex_rise + dome + macro_n * 11.0 - kettle + fine_n * 1.5;

            // Nevada/Sonora flat dusty basin with abrupt flat-topped stratified mesas
            let mesa_t = ((mid_n - 0.18) * 5.2).clamp(0.0, 1.0);
            let mesa_step = mesa_t * mesa_t * (3.0 - 2.0 * mesa_t);
            let nevada_h = -2.0 + macro_n * 2.4 + fine_n * 0.45 + mesa_step * 44.0;

            // Alpine convergent apex spurs
            let alpine_h = apex_rise + ridged(mid_n) * 58.0 + ridged(fine_n) * 14.0 + macro_n * 14.0;

            // Smooth spatial weights between biomes so transitions form real mountain passes/piedmonts
            let south_w = ((-700.0 - wz) / 700.0).clamp(0.0, 1.0);
            let north_w = ((wz - 4_800.0) / 1_200.0).clamp(0.0, 1.0);
            let boreal_w = (((wz - 800.0) / 3_600.0 + wx / 4_000.0 + macro_n * 0.5).clamp(0.0, 1.0))
                * (1.0 - south_w)
                * (1.0 - north_w);
            let tuscan_w = ((1.0 - south_w - north_w - boreal_w).max(0.0)).clamp(0.0, 1.0);

            let mut h = tuscan_h * tuscan_w
                + boreal_h * boreal_w
                + nevada_h * south_w
                + alpine_h * north_w
                + olympus_ridge;

            // Incise meandering European valley river north of -950m (outside steep Olympus edge)
            if wz > -950.0 && ridge_factor < 0.12 {
                let rd = (wx - river_center_x(wz)).abs();
                if rd < 34.0 {
                    let bank_t = (1.0 - rd / 34.0).clamp(0.0, 1.0);
                    let smooth_b = bank_t * bank_t * (3.0 - 2.0 * bank_t);
                    let floor_y = -6.8 + (wz / 1200.0).clamp(-1.0, 3.5);
                    h = h * (1.0 - smooth_b * 0.88) + floor_y * (smooth_b * 0.88);
                    if rd < 11.0 {
                        is_river_channel = true;
                    }
                }
            }
            h
        }
    };

    (base_h, biome, is_river_channel)
}
