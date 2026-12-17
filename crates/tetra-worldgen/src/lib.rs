pub mod biomes;
pub mod districts;
pub mod hydrology;
pub mod interiors;
pub mod rail;
pub mod sdf;

pub use biomes::*;
pub use districts::*;
pub use interiors::*;
pub use sdf::*;

use noise::{Fbm, MultiFractal, NoiseFn, Perlin};
use serde::{Deserialize, Serialize};
use tetra_core::{
    breach_seam_edge_x, sample_tetra_gravity, ChunkCoord, Face, BREACH_SEAM_HALF_WIDTH_Z,
    CHUNK_SIZE, CHUNK_WORLD_SIZE, RIDGE_BELT_M, TILE_SIZE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroundKind {
    GrassValley,
    DryRoad,
    Cobble,
    SlumMud,
    MountainRock,
    ChasmaShale,
    RailBed,
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PropKind {
    PineTree,
    CypressTree,
    DryTree,
    Boulder,
    Streetlamp,
    VilhaelmiteNode,
    OldHouse,
    EuroTenement,
    BrutalistBlock,
    AsterholmVilla,
    SlumShanty,
    FornFemChurch,
    TtvTower,
    RailTrackSegment,
    VegabTrainCar,
    MiningDerrick,
    CableCarPylon,
    PowerPole,
    VegabBarracks,
    RoadSign,
    WaterPump,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldProp {
    pub lx: u8,
    pub lz: u8,
    pub offset_x: f32,
    pub offset_z: f32,
    pub height: f32,
    pub kind: PropKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkTerrain {
    pub coord: ChunkCoord,
    /// `(CHUNK_SIZE + 1) * (CHUNK_SIZE + 1)` grid of corner heights in meters.
    pub heights: Vec<f32>,
    /// `CHUNK_SIZE * CHUNK_SIZE` ground tiles.
    pub ground: Vec<GroundKind>,
    pub props: Vec<WorldProp>,
}

impl ChunkTerrain {
    pub fn vertex_index(vx: usize, vz: usize) -> usize {
        vz * (CHUNK_SIZE + 1) + vx
    }

    pub fn tile_index(lx: usize, lz: usize) -> usize {
        lz * CHUNK_SIZE + lx
    }
}

pub struct WorldGenerator {
    pub seed: u64,
    pub(crate) terrain_fbm: Fbm<Perlin>,
    pub(crate) detail_fbm: Fbm<Perlin>,
    pub(crate) cave_fbm: Fbm<Perlin>,
}

impl WorldGenerator {
    pub fn new(seed: u64) -> Self {
        let low = (seed & 0xffff_ffff) as u32;
        let high = ((seed >> 32) & 0xffff_ffff) as u32 ^ 0x9e37_79b9;
        let cave_seed = low ^ 0x517c_c1b7;
        let terrain_fbm = Fbm::<Perlin>::new(low).set_octaves(4).set_frequency(0.008);
        let detail_fbm = Fbm::<Perlin>::new(high).set_octaves(3).set_frequency(0.035);
        let cave_fbm = Fbm::<Perlin>::new(cave_seed).set_octaves(3).set_frequency(0.6);
        Self {
            seed,
            terrain_fbm,
            detail_fbm,
            cave_fbm,
        }
    }

    #[inline]
    pub fn road_center_x(wz: f32) -> f32 {
        districts::road_center_x(wz)
    }

    #[inline]
    pub fn rail_center_x(wz: f32) -> f32 {
        districts::rail_center_x(wz)
    }

    pub fn sample_biome(&self, face: Face, wx: f32, wz: f32) -> BiomeKind {
        let grav = sample_tetra_gravity(face, wx, wz);
        let macro_n = self.terrain_fbm.get([wx as f64 * 0.12, wz as f64 * 0.12]) as f32;
        classify_biome(
            face,
            wx,
            wz,
            grav.dist_to_edge_m,
            grav.in_breach_seam,
            macro_n,
        )
    }

    /// Pre-hydrology terrain: all of the original geomorphology, urban
    /// grading, quarry and breach-pass shaping, before any river/lake bed
    /// incision. `sample_height` is this minus the hydrology carve.
    pub(crate) fn base_height(&self, face: Face, wx: f32, wz: f32) -> f32 {
        let grav = sample_tetra_gravity(face, wx, wz);
        let (mut h, _, _) = sample_geomorphology(
            face,
            wx,
            wz,
            grav.ridge_factor,
            &self.terrain_fbm,
            &self.detail_fbm,
        );

        match face {
            Face::Innangaard => {
                // Flatten main north-south highway & VEGAB rail bed
                let road_dist = (wx - Self::road_center_x(wz)).abs();
                if road_dist < 8.5 && grav.ridge_factor < 0.18 {
                    let t = 1.0 - (road_dist / 8.5);
                    let flat_h = (wz / 500.0).clamp(-6.0, 26.0) + 1.5;
                    h = h * (1.0 - t * 0.85) + flat_h * (t * 0.85);
                }

                let rail_dist = (wx - Self::rail_center_x(wz)).abs();
                if rail_dist < 7.5 && grav.ridge_factor < 0.18 {
                    let t = 1.0 - (rail_dist / 7.5);
                    let rail_h = (wz / 500.0).clamp(-4.0, 26.0) + 1.8;
                    h = h * (1.0 - t * 0.90) + rail_h * (t * 0.90);
                }

                // Flatten Molstadt Plaza & central grid so buildings sit level above floodplain
                let plaza_d = (wx * wx + (wz - 32.0).powi(2)).sqrt();
                if plaza_d < 46.0 {
                    let blend = (1.0 - plaza_d / 46.0).clamp(0.0, 1.0);
                    h = h * (1.0 - blend * 0.84) + 2.4 * (blend * 0.84);
                } else if (-148.0..=52.0).contains(&wx) && (-32.0..=388.0).contains(&wz) {
                    let ex = ((wx + 148.0).min(52.0 - wx) / 18.0).clamp(0.0, 1.0);
                    let ez = ((wz + 32.0).min(388.0 - wz) / 18.0).clamp(0.0, 1.0);
                    let blend = ex.min(ez) * 0.72;
                    h = h * (1.0 - blend) + 2.4 * blend;
                }

                // Gently terrace Asterholm Capital plateau in Upper Third (~22m)
                if (-370.0..=370.0).contains(&wx) && (4_590.0..=5_410.0).contains(&wz) {
                    let ex = ((wx + 370.0).min(370.0 - wx) / 28.0).clamp(0.0, 1.0);
                    let ez = ((wz - 4_590.0).min(5_410.0 - wz) / 28.0).clamp(0.0, 1.0);
                    let blend = ex.min(ez) * 0.85;
                    h = h * (1.0 - blend) + 22.0 * blend;
                }

                // Elevate The Peak 1% gated acropolis inside converging northern tip (~44m)
                let peak_d =
                    ((wx - PEAK_CENTER.0).powi(2) + (wz - PEAK_CENTER.1).powi(2)).sqrt();
                if peak_d < PEAK_RADIUS + 24.0 {
                    let t = (1.0 - (peak_d - (PEAK_RADIUS - 24.0)).max(0.0) / 48.0).clamp(0.0, 1.0);
                    let smooth = t * t * (3.0 - 2.0 * t);
                    h = h * (1.0 - smooth * 0.90) + 44.0 * (smooth * 0.90);
                }

                // Fjellvik Rock Spire (24m) surrounded by VEGAB's deep excavated mine pit (-22m)
                let fj_d = fjellvik_dist(wx, wz);
                if fj_d <= FJELLVIK_QUARRY_RADIUS {
                    if fj_d <= FJELLVIK_SPIRE_RADIUS {
                        h = 24.0;
                    } else if fj_d <= FJELLVIK_SPIRE_RADIUS + 6.0 {
                        let t = (fj_d - FJELLVIK_SPIRE_RADIUS) / 6.0;
                        let s = t * t * (3.0 - 2.0 * t);
                        h = 24.0 * (1.0 - s) + (-22.0) * s;
                    } else if fj_d <= 72.0 {
                        let bench = ((fj_d - (FJELLVIK_SPIRE_RADIUS + 6.0)) / 9.5).floor() * 2.4;
                        h = -22.0 + bench;
                    } else {
                        let t = (fj_d - 72.0) / (FJELLVIK_QUARRY_RADIUS - 72.0);
                        let s = t * t * (3.0 - 2.0 * t);
                        h = (-11.0) * (1.0 - s) + h * s;
                    }
                }

                // Carve deep canyon & MEGAB/VEGAB Breakthrough Pass straight through NE edge ridge
                if wx > 4_800.0
                    && grav.dist_to_edge_m < RIDGE_BELT_M + 120.0
                    && wz.abs() < BREACH_SEAM_HALF_WIDTH_Z + 48.0
                {
                    let z_blend = (1.0 - (wz.abs() / (BREACH_SEAM_HALF_WIDTH_Z + 48.0)))
                        .clamp(0.0, 1.0);
                    let smooth_z = z_blend * z_blend * (3.0 - 2.0 * z_blend);
                    h = h * (1.0 - smooth_z * 0.95) + 4.5 * (smooth_z * 0.95);
                }
                h
            }
            Face::Chasma => {
                for &(ax, az) in chasma_compound_anchors() {
                    let cd = ((wx - ax).powi(2) + (wz - az).powi(2)).sqrt();
                    if cd < 30.0 {
                        let blend = (1.0 - (cd - 18.0).max(0.0) / 12.0).clamp(0.0, 1.0);
                        h = h * (1.0 - blend * 0.85) + 6.0 * (blend * 0.85);
                    }
                }
                if wx > 4_800.0
                    && grav.dist_to_edge_m < RIDGE_BELT_M + 120.0
                    && wz.abs() < BREACH_SEAM_HALF_WIDTH_Z + 48.0
                {
                    let z_blend = (1.0 - (wz.abs() / (BREACH_SEAM_HALF_WIDTH_Z + 48.0)))
                        .clamp(0.0, 1.0);
                    let smooth_z = z_blend * z_blend * (3.0 - 2.0 * z_blend);
                    h = h * (1.0 - smooth_z * 0.95) + 4.5 * (smooth_z * 0.95);
                }
                h
            }
            Face::Perata | Face::Neder => h,
        }
    }

    /// Final rendered terrain height: pre-hydrology terrain minus the carved
    /// river/lake bed. Always consistent with `sample_water` (the water surface
    /// is `sample_height + water.depth`).
    pub fn sample_height(&self, face: Face, wx: f32, wz: f32) -> f32 {
        let base = self.base_height(face, wx, wz);
        let atlas = hydrology::atlas_for(self.seed, face);
        let sample = hydrology::evaluate(&atlas, face, wx, wz, base);
        base - sample.carve
    }

    /// Hydrology sample at a world position: depth, surface flow velocity,
    /// water-surface effective head and the bed carve. Deterministic for a seed
    /// and shared across all `WorldGenerator` instances.
    pub fn sample_water(&self, face: Face, wx: f32, wz: f32) -> hydrology::WaterSample {
        let base = self.base_height(face, wx, wz);
        let atlas = hydrology::atlas_for(self.seed, face);
        hydrology::evaluate(&atlas, face, wx, wz, base)
    }

    pub fn sample_ground_height(&self, face: Face, wx: f32, wz: f32) -> f32 {
        self.sample_height(face, wx, wz)
    }

    pub fn sample_ground(&self, face: Face, wx: f32, wz: f32, h: f32) -> GroundKind {
        let water = self.sample_water(face, wx, wz);
        let wet = water.depth > 0.08;
        let grav = sample_tetra_gravity(face, wx, wz);
        let district =
            classify_district(face, wx, wz, h, grav.dist_to_edge_m, grav.in_breach_seam);
        let biome = self.sample_biome(face, wx, wz);

        match face {
            Face::Chasma => {
                if wet {
                    GroundKind::Water
                } else if (wx > breach_seam_edge_x(0.0) - RIDGE_BELT_M - 120.0 && wz.abs() < 6.0)
                    || district == DistrictKind::ChasmaCompound
                {
                    GroundKind::RailBed
                } else if h > 42.0 || district == DistrictKind::OlympusEdgeWall {
                    GroundKind::MountainRock
                } else {
                    GroundKind::ChasmaShale
                }
            }
            Face::Perata => {
                if wet {
                    GroundKind::Water
                } else {
                    GroundKind::MountainRock
                }
            }
            Face::Neder => {
                if wet {
                    GroundKind::Water
                } else {
                    GroundKind::ChasmaShale
                }
            }
            Face::Innangaard => {
                if wet {
                    return GroundKind::Water;
                }
                if district == DistrictKind::BreakthroughPass {
                    return if wz.abs() < 5.5 {
                        GroundKind::RailBed
                    } else {
                        GroundKind::MountainRock
                    };
                }
                if district == DistrictKind::OlympusEdgeWall || h > 56.0 {
                    return GroundKind::MountainRock;
                }
                if (wx - Self::rail_center_x(wz)).abs() < 3.6
                    || (wx > 60.0 && wz.abs() < 4.0)
                {
                    return GroundKind::RailBed;
                }
                if (wx - Self::road_center_x(wz)).abs() < 4.4 {
                    return GroundKind::DryRoad;
                }
                match district {
                    DistrictKind::ThePeak | DistrictKind::AsterholmCouncil => {
                        if is_street_or_rail(face, wx, wz) {
                            GroundKind::Cobble
                        } else {
                            GroundKind::DryRoad
                        }
                    }
                    DistrictKind::MolstadtPlaza | DistrictKind::MolstadtGrid => {
                        if is_street_or_rail(face, wx, wz) {
                            GroundKind::Cobble
                        } else {
                            GroundKind::DryRoad
                        }
                    }
                    DistrictKind::VegabRailYard => GroundKind::RailBed,
                    DistrictKind::LowerThirdSlums => GroundKind::SlumMud,
                    DistrictKind::FjellvikOutpost => {
                        if fjellvik_dist(wx, wz) <= FJELLVIK_SPIRE_RADIUS + 0.5 {
                            GroundKind::Cobble
                        } else {
                            GroundKind::MountainRock
                        }
                    }
                    _ => match biome {
                        BiomeKind::NevadaBasin => GroundKind::DryRoad,
                        BiomeKind::ApexAlpine | BiomeKind::OlympusRim => GroundKind::MountainRock,
                        _ => GroundKind::GrassValley,
                    },
                }
            }
        }
    }

    pub fn generate_chunk(&self, coord: ChunkCoord) -> ChunkTerrain {
        let (ox, oz) = coord.world_origin();
        let side = CHUNK_SIZE + 1;
        let mut heights = Vec::with_capacity(side * side);

        for vz in 0..side {
            for vx in 0..side {
                let wx = ox + vx as f32 * TILE_SIZE;
                let wz = oz + vz as f32 * TILE_SIZE;
                heights.push(self.sample_height(coord.face, wx, wz));
            }
        }

        let mut ground = Vec::with_capacity(CHUNK_SIZE * CHUNK_SIZE);
        for lz in 0..CHUNK_SIZE {
            for lx in 0..CHUNK_SIZE {
                let wx = ox + (lx as f32 + 0.5) * TILE_SIZE;
                let wz = oz + (lz as f32 + 0.5) * TILE_SIZE;
                let h = self.sample_height(coord.face, wx, wz);
                ground.push(self.sample_ground(coord.face, wx, wz, h));
            }
        }

        let props =
            districts::generate_structured_props(self.seed, coord, &heights, &ground, &self.terrain_fbm);

        ChunkTerrain {
            coord,
            heights,
            ground,
            props,
        }
    }

    /// Water payload for one chunk: 17x17 arrays (`vz * 17 + vx`) aligned to the
    /// chunk heightfield vertex grid at 2 m spacing.
    pub fn chunk_water(&self, coord: ChunkCoord) -> hydrology::ChunkWater {
        hydrology::chunk_water(self, coord)
    }

    /// Terrain + water in one call, reusing the same cached hydrology atlas.
    pub fn generate_chunk_with_water(
        &self,
        coord: ChunkCoord,
    ) -> (ChunkTerrain, hydrology::ChunkWater) {
        let terrain = self.generate_chunk(coord);
        let water = self.chunk_water(coord);
        (terrain, water)
    }

    pub fn chunk_world_size(&self) -> f32 {
        CHUNK_WORLD_SIZE
    }
}

pub fn tile_hash(seed: u64, face: Face, x: i32, z: i32) -> u64 {
    let mut v = seed
        ^ ((face as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
        ^ ((x as i64 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9))
        ^ ((z as i64 as u64).wrapping_mul(0x94d0_49bb_1331_11eb));
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^ (v >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_is_deterministic() {
        let a = WorldGenerator::new(4207374);
        let b = WorldGenerator::new(4207374);
        let c0 = ChunkCoord::new(Face::Innangaard, 0, 0);
        assert_eq!(a.generate_chunk(c0), b.generate_chunk(c0));
    }

    #[test]
    fn adjacent_chunk_seams_match_exactly() {
        let gen = WorldGenerator::new(4207374);
        let c00 = gen.generate_chunk(ChunkCoord::new(Face::Innangaard, 0, 0));
        let c10 = gen.generate_chunk(ChunkCoord::new(Face::Innangaard, 1, 0));
        let c01 = gen.generate_chunk(ChunkCoord::new(Face::Innangaard, 0, 1));

        for vz in 0..=CHUNK_SIZE {
            let h_east = c00.heights[ChunkTerrain::vertex_index(CHUNK_SIZE, vz)];
            let h_west = c10.heights[ChunkTerrain::vertex_index(0, vz)];
            assert!((h_east - h_west).abs() < 1e-6);
        }

        for vx in 0..=CHUNK_SIZE {
            let h_south = c00.heights[ChunkTerrain::vertex_index(vx, CHUNK_SIZE)];
            let h_north = c01.heights[ChunkTerrain::vertex_index(vx, 0)];
            assert!((h_south - h_north).abs() < 1e-6);
        }
    }

    #[test]
    fn innangaard_vilhaelmite_is_scarce_on_surface() {
        let gen = WorldGenerator::new(4207374);
        for cz in -2..=2 {
            for cx in -2..=2 {
                let chunk = gen.generate_chunk(ChunkCoord::new(Face::Innangaard, cx, cz));
                for p in &chunk.props {
                    if p.kind == PropKind::VilhaelmiteNode {
                        let idx = ChunkTerrain::tile_index(p.lx as usize, p.lz as usize);
                        assert_eq!(chunk.ground[idx], GroundKind::MountainRock);
                    }
                }
            }
        }
    }

    #[test]
    fn olympus_mons_edge_ridges_and_breakthrough_pass() {
        let gen = WorldGenerator::new(4207374);
        let valley = gen.sample_height(Face::Innangaard, 0.0, 0.0);
        let ridge_x = breach_seam_edge_x(600.0) - 20.0;
        let ridge = gen.sample_height(Face::Innangaard, ridge_x, 600.0);
        let pass_x = breach_seam_edge_x(0.0) - 20.0;
        let pass = gen.sample_height(Face::Innangaard, pass_x, 0.0);
        assert!(
            ridge > valley + 320.0,
            "expected colossal 1:1 Olympus-Mons-scale ridge, got ridge={ridge}, valley={valley}"
        );
        assert!(
            pass < 30.0,
            "expected Breakthrough Pass carved cleanly through ridge, got {pass}"
        );
    }

    #[test]
    fn biomes_vary_across_north_south_triangle() {
        let gen = WorldGenerator::new(4207374);
        assert_eq!(gen.sample_biome(Face::Innangaard, 0.0, 8800.0), BiomeKind::ApexAlpine);
        assert_eq!(gen.sample_biome(Face::Innangaard, 1800.0, -3500.0), BiomeKind::NevadaBasin);
        assert_eq!(gen.sample_biome(Face::Chasma, 1200.0, 0.0), BiomeKind::ChasmaBadlands);
    }

    #[test]
    fn molstadt_plaza_and_roads_have_no_overlapping_clutter() {
        let gen = WorldGenerator::new(4207374);
        let is_building = |k: PropKind| {
            matches!(
                k,
                PropKind::OldHouse
                    | PropKind::EuroTenement
                    | PropKind::BrutalistBlock
                    | PropKind::AsterholmVilla
                    | PropKind::SlumShanty
                    | PropKind::VegabBarracks
                    | PropKind::FornFemChurch
            )
        };
        for cz in -3..=10 {
            for cx in -3..=3 {
                let chunk = gen.generate_chunk(ChunkCoord::new(Face::Innangaard, cx, cz));
                for (i, a) in chunk.props.iter().enumerate() {
                    if is_building(a.kind) {
                        let (ax, az) = chunk.coord.tile_world_center(a.lx, a.lz);
                        assert!(
                            !districts::is_street_or_rail(Face::Innangaard, ax, az),
                            "building spawned on street/rail at ({ax}, {az})"
                        );
                        for (j, b) in chunk.props.iter().enumerate() {
                            if i != j && is_building(b.kind) {
                                let (bx, bz) = chunk.coord.tile_world_center(b.lx, b.lz);
                                let d = ((ax - bx).powi(2) + (az - bz).powi(2)).sqrt();
                                assert!(d >= 7.5, "overlapping buildings at distance {d}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn fjellvik_spire_rises_above_excavated_quarry_pit() {
        let gen = WorldGenerator::new(4207374);
        let spire = gen.sample_height(Face::Innangaard, 880.0, 180.0);
        let quarry_pit = gen.sample_height(Face::Innangaard, 835.0, 180.0);
        assert!(
            spire > quarry_pit + 35.0,
            "expected Fjellvik spire to sit atop rock pillar above mine pit, got spire={spire}, pit={quarry_pit}"
        );
    }

    #[test]
    fn sdf_carve_tunnel_and_raise_mound_integrity() {
        let gen = WorldGenerator::new(4207374);
        let surf_h = gen.sample_height(Face::Innangaard, 10.0, 10.0);
        let carve = tetra_core::VoxelOp {
            x: 10.0,
            y: surf_h - 3.0,
            z: 10.0,
            radius: 2.0,
            strength: -1.0,
        };
        let (inside_tunnel, _) = sample_world_sdf(&gen, Face::Innangaard, 10.0, surf_h - 3.0, 10.0, &[carve]);
        assert!(inside_tunnel > 0.5, "carved tunnel center should be open air");

        let mound = tetra_core::VoxelOp {
            x: 20.0,
            y: surf_h + 1.5,
            z: 20.0,
            radius: 2.0,
            strength: 1.0,
        };
        let (inside_mound, _) = sample_world_sdf(&gen, Face::Innangaard, 20.0, surf_h + 1.5, 20.0, &[mound]);
        let (above_mound, _) = sample_world_sdf(&gen, Face::Innangaard, 20.0, surf_h + 4.5, 20.0, &[mound]);
        assert!(inside_mound < -0.5, "raised mound interior must be solid");
        assert!(above_mound > 0.5, "above raised mound must be air");
    }

    #[test]
    fn building_interiors_have_walkable_doorway_and_unique_pieces() {
        use std::collections::HashSet;
        for kind in [
            PropKind::EuroTenement,
            PropKind::BrutalistBlock,
            PropKind::AsterholmVilla,
            PropKind::SlumShanty,
            PropKind::OldHouse,
            PropKind::VegabBarracks,
        ] {
            let plan = generate_building_interior(0xdead_beef, kind, 4, 9)
                .expect("walk-in building plan");
            let mut ids = HashSet::new();
            let mut has_door = false;
            let mut has_floor = false;
            for piece in &plan.pieces {
                assert!(ids.insert(piece.piece_id), "duplicate piece_id {}", piece.piece_id);
                if piece.kind == InteriorPieceKind::DoorFrame {
                    has_door = true;
                    assert!(piece.size[0] >= 1.4, "doorway width too narrow: {}", piece.size[0]);
                }
                if piece.kind == InteriorPieceKind::FloorSlab {
                    has_floor = true;
                }
            }
            assert!(has_door, "missing front DoorFrame on {kind:?}");
            assert!(has_floor, "missing FloorSlab on {kind:?}");
        }
    }
}
