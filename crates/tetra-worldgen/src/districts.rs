use crate::{biomes::classify_biome, tile_hash, BiomeKind, PropKind, WorldProp};
use noise::{Fbm, NoiseFn, Perlin};
use tetra_core::{
    breach_seam_edge_x, sample_tetra_gravity, ChunkCoord, Face, BREACH_SEAM_HALF_WIDTH_Z,
    CHUNK_SIZE, RIDGE_BELT_M, TILE_SIZE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistrictKind {
    ThePeak,
    AsterholmCouncil,
    MolstadtPlaza,
    MolstadtGrid,
    LowerThirdSlums,
    VegabRailYard,
    FjellvikOutpost,
    BreakthroughPass,
    DesertHighway,
    BorealRidge,
    OlympusEdgeWall,
    ChasmaCompound,
    ChasmaWasteland,
    PerataUnexplored,
    NederAbyss,
}

impl DistrictKind {
    pub fn label(self) -> &'static str {
        match self {
            DistrictKind::ThePeak => "The Peak",
            DistrictKind::AsterholmCouncil => "Asterholm Council",
            DistrictKind::MolstadtPlaza => "Molstadt Plaza",
            DistrictKind::MolstadtGrid => "Molstadt Grid",
            DistrictKind::LowerThirdSlums => "Lower Third Slums",
            DistrictKind::VegabRailYard => "VEGAB Rail Yard",
            DistrictKind::FjellvikOutpost => "Fjellvik Outpost",
            DistrictKind::BreakthroughPass => "Breakthrough Pass",
            DistrictKind::DesertHighway => "Desert Highway",
            DistrictKind::BorealRidge => "Boreal Ridge",
            DistrictKind::OlympusEdgeWall => "Olympus Edge Wall",
            DistrictKind::ChasmaCompound => "Chasma Compound",
            DistrictKind::ChasmaWasteland => "Chasma Wasteland",
            DistrictKind::PerataUnexplored => "Perata Unexplored",
            DistrictKind::NederAbyss => "Neder Abyss",
        }
    }
}

pub const PEAK_CENTER: (f32, f32) = (0.0, 9_400.0);
pub const PEAK_RADIUS: f32 = 180.0;

pub const FJELLVIK_SPIRE_CENTER: (f32, f32) = (880.0, 180.0);
pub const FJELLVIK_SPIRE_RADIUS: f32 = 28.0;
pub const FJELLVIK_QUARRY_RADIUS: f32 = 88.0;

#[inline]
pub fn road_center_x(wz: f32) -> f32 {
    (wz * 0.0022).sin() * 48.0 + (wz * 0.011).sin() * 10.0
}

#[inline]
pub fn rail_center_x(wz: f32) -> f32 {
    58.0 + (wz * 0.004).cos() * 6.0
}

pub fn chasma_compound_anchors() -> &'static [(f32, f32)] {
    &[
        (6_720.0, -32.0),
        (5_400.0, 620.0),
        (3_600.0, -980.0),
        (1_800.0, 420.0),
        (340.0, -36.0),
    ]
}

#[inline]
pub fn fjellvik_dist(wx: f32, wz: f32) -> f32 {
    ((wx - FJELLVIK_SPIRE_CENTER.0).powi(2) + (wz - FJELLVIK_SPIRE_CENTER.1).powi(2)).sqrt()
}

pub fn classify_district(
    face: Face,
    wx: f32,
    wz: f32,
    h: f32,
    dist_to_edge_m: f32,
    in_breach_seam: bool,
) -> DistrictKind {
    match face {
        Face::Perata => DistrictKind::PerataUnexplored,
        Face::Neder => DistrictKind::NederAbyss,
        Face::Chasma => {
            if in_breach_seam
                || (wx > 4_800.0
                    && dist_to_edge_m < RIDGE_BELT_M + 120.0
                    && wz.abs() < BREACH_SEAM_HALF_WIDTH_Z + 48.0)
            {
                return DistrictKind::BreakthroughPass;
            }
            if dist_to_edge_m < RIDGE_BELT_M * 0.85 {
                return DistrictKind::OlympusEdgeWall;
            }
            for &(ax, az) in chasma_compound_anchors() {
                if ((wx - ax).powi(2) + (wz - az).powi(2)).sqrt() < 32.0 {
                    return DistrictKind::ChasmaCompound;
                }
            }
            DistrictKind::ChasmaWasteland
        }
        Face::Innangaard => {
            if in_breach_seam
                || (wx > 4_800.0
                    && dist_to_edge_m < RIDGE_BELT_M + 120.0
                    && wz.abs() < BREACH_SEAM_HALF_WIDTH_Z + 48.0)
            {
                return DistrictKind::BreakthroughPass;
            }
            let peak_d =
                ((wx - PEAK_CENTER.0).powi(2) + (wz - PEAK_CENTER.1).powi(2)).sqrt();
            if peak_d < PEAK_RADIUS {
                return DistrictKind::ThePeak;
            }
            if dist_to_edge_m < RIDGE_BELT_M * 0.85 {
                return DistrictKind::OlympusEdgeWall;
            }
            if (-360.0..=360.0).contains(&wx) && (4_600.0..=5_400.0).contains(&wz) {
                return DistrictKind::AsterholmCouncil;
            }
            if (wx * wx + (wz - 32.0).powi(2)).sqrt() < 24.0 {
                return DistrictKind::MolstadtPlaza;
            }
            if (wx - rail_center_x(wz)).abs() < 11.5
                || ((wx - 58.0).abs() < 24.0 && (wz - 12.0).abs() < 30.0)
            {
                return DistrictKind::VegabRailYard;
            }
            if fjellvik_dist(wx, wz) < FJELLVIK_QUARRY_RADIUS {
                return DistrictKind::FjellvikOutpost;
            }
            if (-140.0..=44.0).contains(&wx) && (-24.0..=380.0).contains(&wz) {
                return DistrictKind::MolstadtGrid;
            }
            if (-145.0..=40.0).contains(&wx) && (-680.0..=-44.0).contains(&wz) {
                return DistrictKind::LowerThirdSlums;
            }
            if h > 22.0 || wz > 1_200.0 {
                DistrictKind::BorealRidge
            } else {
                DistrictKind::DesertHighway
            }
        }
    }
}

pub fn is_street_or_rail(face: Face, wx: f32, wz: f32) -> bool {
    match face {
        Face::Chasma => {
            if wx > breach_seam_edge_x(0.0) - RIDGE_BELT_M - 120.0 && wz.abs() < 6.0 {
                return true;
            }
            for &(ax, az) in chasma_compound_anchors() {
                if (wx - ax).abs() < 3.6 && (wz - az).abs() < 28.0 {
                    return true;
                }
            }
            false
        }
        Face::Innangaard => {
            let f_dist = fjellvik_dist(wx, wz);
            if f_dist < FJELLVIK_QUARRY_RADIUS {
                // Spire crown avenue & west cable-car gantry approach only
                return (f_dist <= FJELLVIK_SPIRE_RADIUS - 2.0
                    && (wz - FJELLVIK_SPIRE_CENTER.1).abs() < 3.4)
                    || (wx < FJELLVIK_SPIRE_CENTER.0 - 70.0
                        && (wz - FJELLVIK_SPIRE_CENTER.1).abs() < 3.8);
            }
            if wx > 48.0 && wz.abs() < 5.5 {
                return true; // East VEGAB rail/haul corridor to Breakthrough Pass
            }
            if (wx - road_center_x(wz)).abs() < 4.8 {
                return true;
            }
            if (wx - rail_center_x(wz)).abs() < 4.6 {
                return true;
            }
            if (wx * wx + (wz - 32.0).powi(2)).sqrt() < 20.0 {
                return true;
            }
            // The Peak central courtyard & gate avenue
            let peak_d =
                ((wx - PEAK_CENTER.0).powi(2) + (wz - PEAK_CENTER.1).powi(2)).sqrt();
            if peak_d < 36.0 || (peak_d < PEAK_RADIUS && wx.abs() < 5.5 && wz < PEAK_CENTER.1) {
                return true;
            }
            // Asterholm boulevards every 32m
            if (-360.0..=360.0).contains(&wx) && (4_600.0..=5_400.0).contains(&wz) {
                let gx = (wx + 360.0).rem_euclid(32.0);
                let gz = (wz - 4_600.0).rem_euclid(32.0);
                if gx < 6.0 || gz < 6.0 {
                    return true;
                }
            }
            // Orthogonal Molstadt street grid every 28m
            if (-140.0..=44.0).contains(&wx) && (-24.0..=380.0).contains(&wz) {
                let gx = (wx + 140.0).rem_euclid(28.0);
                let gz = (wz + 20.0).rem_euclid(28.0);
                if gx < 5.4 || gz < 5.4 {
                    return true;
                }
            }
            // Lower Third Slums drainage lanes
            if (-145.0..=40.0).contains(&wx) && (-680.0..=-44.0).contains(&wz) {
                if (wx + 24.0).abs() < 3.8 || (wz + 120.0).rem_euclid(32.0) < 4.4 {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

pub fn generate_structured_props(
    seed: u64,
    coord: ChunkCoord,
    terrain_heights: &[f32],
    terrain_ground: &[crate::GroundKind],
    terrain_fbm: &Fbm<Perlin>,
) -> Vec<WorldProp> {
    let (ox, oz) = coord.world_origin();
    let side = CHUNK_SIZE + 1;
    let mut props = Vec::new();

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let g_kind = terrain_ground[lz * CHUNK_SIZE + lx];
            if g_kind == crate::GroundKind::Water {
                continue;
            }

            let wx = ox + (lx as f32 + 0.5) * TILE_SIZE;
            let wz = oz + (lz as f32 + 0.5) * TILE_SIZE;
            let h = (terrain_heights[lz * side + lx]
                + terrain_heights[lz * side + lx + 1]
                + terrain_heights[(lz + 1) * side + lx]
                + terrain_heights[(lz + 1) * side + lx + 1])
                * 0.25;

            let grav = sample_tetra_gravity(coord.face, wx, wz);
            let district = classify_district(
                coord.face,
                wx,
                wz,
                h,
                grav.dist_to_edge_m,
                grav.in_breach_seam,
            );
            let macro_n = terrain_fbm.get([wx as f64 * 0.12, wz as f64 * 0.12]) as f32;
            let biome = classify_biome(
                coord.face,
                wx,
                wz,
                grav.dist_to_edge_m,
                grav.in_breach_seam,
                macro_n,
            );

            let tx = (wx / TILE_SIZE).floor() as i32;
            let tz = (wz / TILE_SIZE).floor() as i32;
            let hash = tile_hash(seed, coord.face, tx, tz);
            let roll = (hash >> 16) % 1000;
            let on_street = is_street_or_rail(coord.face, wx, wz);

            match district {
                DistrictKind::ThePeak => {
                    let peak_d =
                        ((wx - PEAK_CENTER.0).powi(2) + (wz - PEAK_CENTER.1).powi(2)).sqrt();
                    if !on_street
                        && peak_d >= 42.0
                        && peak_d <= PEAK_RADIUS - 14.0
                        && tx.rem_euclid(7) == 3
                        && tz.rem_euclid(7) == 3
                    {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::AsterholmVilla,
                        });
                    } else if on_street
                        && (peak_d - 32.0).abs() < 1.5
                        && (tx + tz).rem_euclid(8) == 0
                    {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::Streetlamp,
                        });
                    }
                }
                DistrictKind::AsterholmCouncil => {
                    // TTV broadcast tower overlooking Asterholm Council plaza
                    if tx == 18 && tz == 2465 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::TtvTower,
                        });
                    } else if on_street {
                        let gx = (wx + 360.0).rem_euclid(32.0);
                        if (gx - 0.9).abs() < 1.1 && tz.rem_euclid(8) == 0 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::Streetlamp,
                            });
                        }
                    } else if tx.rem_euclid(7) == 3 && tz.rem_euclid(7) == 3 {
                        if roll < 860 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::AsterholmVilla,
                            });
                        } else {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::WaterPump,
                            });
                        }
                    }
                }
                DistrictKind::MolstadtPlaza => {
                    if tx == 0 && tz == 16 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::WaterPump,
                        });
                    } else if (tx == -7 || tx == 7) && (tz == 9 || tz == 23) {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::Streetlamp,
                        });
                    }
                }
                DistrictKind::MolstadtGrid => {
                    // Forn Fem five-spired cathedral on the north-west edge of Molstadt Plaza
                    if tx == -5 && tz == 27 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::FornFemChurch,
                        });
                    } else if on_street {
                        let gx = (wx + 140.0).rem_euclid(28.0);
                        if (gx - 0.8).abs() < 1.1 && tz.rem_euclid(8) == 0 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::Streetlamp,
                            });
                        }
                    } else if tx.rem_euclid(6) == 3 && tz.rem_euclid(6) == 3 {
                        if (wx - (-9.0)).abs() < 14.0 && (wz - 55.0).abs() < 14.0 {
                            continue;
                        }
                        let kind = if roll < 520 {
                            PropKind::EuroTenement
                        } else if roll < 840 {
                            PropKind::BrutalistBlock
                        } else if roll < 910 {
                            PropKind::WaterPump
                        } else {
                            continue;
                        };
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind,
                        });
                    }
                }
                DistrictKind::LowerThirdSlums => {
                    if on_street {
                        if (wx + 21.0).abs() < 1.1 && tz.rem_euclid(14) == 0 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::Streetlamp,
                            });
                        }
                    } else if tx.rem_euclid(5) == 2 && tz.rem_euclid(5) == 2 {
                        if roll < 580 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::SlumShanty,
                            });
                        } else if roll < 650 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::WaterPump,
                            });
                        }
                    }
                }
                DistrictKind::VegabRailYard => {
                    let rail_d = (wx - rail_center_x(wz)).abs();
                    if rail_d < 1.1 && tz.rem_euclid(2) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::RailTrackSegment,
                        });
                    } else if (wx - (rail_center_x(wz) + 7.0)).abs() < 1.1 && tz.rem_euclid(10) == 2 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::VegabTrainCar,
                        });
                    } else if !on_street
                        && wx > rail_center_x(wz) + 11.0
                        && tx.rem_euclid(6) == 1
                        && tz.rem_euclid(8) == 2
                    {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::VegabBarracks,
                        });
                    } else if (rail_d - 4.6).abs() < 1.1 && tz.rem_euclid(12) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::Streetlamp,
                        });
                    }
                }
                DistrictKind::FjellvikOutpost => {
                    let f_dist = fjellvik_dist(wx, wz);
                    // Cable car pylons at West Rim (794, 180) and Spire West (852, 180)
                    if (tx == 397 || tx == 426) && tz == 90 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::CableCarPylon,
                        });
                    } else if f_dist <= FJELLVIK_SPIRE_RADIUS - 3.0
                        && !on_street
                        && tx.rem_euclid(5) == 2
                        && tz.rem_euclid(5) == 2
                    {
                        if roll < 760 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::OldHouse,
                            });
                        } else {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::WaterPump,
                            });
                        }
                    } else if f_dist <= FJELLVIK_SPIRE_RADIUS - 3.0 && on_street && tx.rem_euclid(6) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::Streetlamp,
                        });
                    } else if (68.0..=86.0).contains(&f_dist)
                        && tx.rem_euclid(14) == 0
                        && tz.rem_euclid(14) == 0
                    {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::MiningDerrick,
                        });
                    }
                }
                DistrictKind::BreakthroughPass => {
                    if wz.abs() < 1.1 && tx.rem_euclid(2) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::RailTrackSegment,
                        });
                    } else if (wz.abs() - 12.0).abs() < 1.2 && tx.rem_euclid(10) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::Streetlamp,
                        });
                    }
                }
                DistrictKind::DesertHighway | DistrictKind::BorealRidge => {
                    let road_d = (wx - road_center_x(wz)).abs();
                    if coord.face == Face::Innangaard && wx > 62.0 && wz.abs() < 1.1 && tx.rem_euclid(2) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::RailTrackSegment,
                        });
                    } else if coord.face == Face::Innangaard && (road_d - 5.4).abs() < 1.1 && tz.rem_euclid(12) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::PowerPole,
                        });
                    } else if coord.face == Face::Innangaard && (road_d - 4.4).abs() < 1.0 && tz.rem_euclid(44) == 12 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::RoadSign,
                        });
                    } else if !on_street && road_d > 10.0 && tx.rem_euclid(5) == 0 && tz.rem_euclid(5) == 0 {
                        let outside_urban_ring = (wx < -170.0 || wx > 95.0 || wz < -710.0 || wz > 410.0)
                            && (wx.abs() > 390.0 || wz < 4_550.0 || wz > 5_450.0);
                        if outside_urban_ring && (road_d - 16.0).abs() < 4.0 && roll < 130 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::OldHouse,
                            });
                        } else {
                            match biome {
                                BiomeKind::TuscanHills => {
                                    if roll < 220 {
                                        props.push(WorldProp {
                                            lx: lx as u8,
                                            lz: lz as u8,
                                            offset_x: 0.25,
                                            offset_z: -0.25,
                                            height: h,
                                            kind: PropKind::CypressTree,
                                        });
                                    } else if roll < 280 {
                                        props.push(WorldProp {
                                            lx: lx as u8,
                                            lz: lz as u8,
                                            offset_x: 0.0,
                                            offset_z: 0.0,
                                            height: h,
                                            kind: PropKind::Boulder,
                                        });
                                    }
                                }
                                BiomeKind::NordicBoreal | BiomeKind::ApexAlpine => {
                                    if roll < 420 {
                                        props.push(WorldProp {
                                            lx: lx as u8,
                                            lz: lz as u8,
                                            offset_x: 0.25,
                                            offset_z: -0.25,
                                            height: h,
                                            kind: PropKind::PineTree,
                                        });
                                    } else if roll < 520 {
                                        props.push(WorldProp {
                                            lx: lx as u8,
                                            lz: lz as u8,
                                            offset_x: 0.0,
                                            offset_z: 0.0,
                                            height: h,
                                            kind: PropKind::Boulder,
                                        });
                                    }
                                }
                                _ => {
                                    if roll < 80 {
                                        props.push(WorldProp {
                                            lx: lx as u8,
                                            lz: lz as u8,
                                            offset_x: 0.4,
                                            offset_z: -0.3,
                                            height: h,
                                            kind: PropKind::DryTree,
                                        });
                                    } else if roll < 165 {
                                        props.push(WorldProp {
                                            lx: lx as u8,
                                            lz: lz as u8,
                                            offset_x: -0.3,
                                            offset_z: 0.4,
                                            height: h,
                                            kind: PropKind::Boulder,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                DistrictKind::OlympusEdgeWall => {
                    if !on_street && g_kind == crate::GroundKind::MountainRock && tx.rem_euclid(5) == 1 && tz.rem_euclid(5) == 1 {
                        if roll == 777 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::VilhaelmiteNode,
                            });
                        } else if roll < 250 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::Boulder,
                            });
                        }
                    }
                }
                DistrictKind::ChasmaCompound => {
                    if !on_street && tx.rem_euclid(6) == 2 && tz.rem_euclid(6) == 2 {
                        if roll < 280 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::MiningDerrick,
                            });
                        } else if roll < 820 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::VegabBarracks,
                            });
                        }
                    } else if on_street && tz.rem_euclid(8) == 0 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::Streetlamp,
                        });
                    }
                }
                DistrictKind::ChasmaWasteland => {
                    if on_street {
                        continue;
                    }
                    let vein_n = terrain_fbm.get([wx as f64 * 0.04, wz as f64 * 0.04]) as f32;
                    if tx.rem_euclid(5) == 1 && tz.rem_euclid(5) == 1 {
                        if vein_n > 0.30 && roll < 130 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::VilhaelmiteNode,
                            });
                        } else if roll < 240 {
                            props.push(WorldProp {
                                lx: lx as u8,
                                lz: lz as u8,
                                offset_x: 0.0,
                                offset_z: 0.0,
                                height: h,
                                kind: PropKind::Boulder,
                            });
                        }
                    }
                }
                DistrictKind::PerataUnexplored | DistrictKind::NederAbyss => {
                    if tx.rem_euclid(6) == 0 && tz.rem_euclid(6) == 0 && roll < 240 {
                        props.push(WorldProp {
                            lx: lx as u8,
                            lz: lz as u8,
                            offset_x: 0.0,
                            offset_z: 0.0,
                            height: h,
                            kind: PropKind::Boulder,
                        });
                    }
                }
            }
        }
    }

    props
}
