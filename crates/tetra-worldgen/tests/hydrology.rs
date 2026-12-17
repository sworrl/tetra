//! End-to-end invariants for the `tetra-gravity-head-v1` hydrology model.
//!
//! These tests run against the real terrain generator and the real tetrahedral
//! gravity field. They cover the chunk `water` contract, visible water near
//! Lower Third, effective-head monotonicity, lake sinks, seam consistency,
//! determinism, multi-seed safety and the gravity-only flat-plane synthetic.

use std::collections::HashMap;
use std::time::Instant;
use tetra_core::{ChunkCoord, Face, CHUNK_SIZE};
use tetra_worldgen::hydrology::{
    deepest_flowing_water_near, gravity_drain_direction, gravity_potential, nearest_flowing_water,
    world_hydrology_summary, ChunkWater, HydrologySummary, WaterKind,
    WATER_MODEL, WATER_RESOLUTION, WET_DEPTH_M,
};
use tetra_worldgen::{GroundKind, WorldGenerator};

const SEED: u64 = 4_207_374;
const ALT_SEED: u64 = 0x0123_4567_89ab_cdef;
const LOWER_THIRD: (f32, f32) = (-40.0, -140.0);
/// 11 x 11 chunk square around the Lower Third spawn: x -192..160, z -256..96.
const INITIAL_CX: std::ops::RangeInclusive<i32> = -6..=4;
const INITIAL_CY: std::ops::RangeInclusive<i32> = -8..=2;

fn dist_to_lower_third(x: f32, z: f32) -> f32 {
    ((x - LOWER_THIRD.0).powi(2) + (z - LOWER_THIRD.1).powi(2)).sqrt()
}

fn all_faces() -> [Face; 4] {
    [Face::Innangaard, Face::Chasma, Face::Perata, Face::Neder]
}

fn assert_valid_chunk_water(water: &ChunkWater) {
    assert_eq!(water.model, WATER_MODEL);
    assert_eq!(water.resolution, 17);
    assert_eq!(water.resolution, WATER_RESOLUTION);
    for field in [&water.depth, &water.flow_x, &water.flow_z, &water.speed] {
        assert_eq!(field.len(), 17 * 17);
        assert!(
            field.iter().all(|v| v.is_finite()),
            "chunk water fields must be finite"
        );
    }
    for i in 0..17 * 17 {
        assert!(water.depth[i] >= 0.0, "depth must be nonnegative at {i}");
        assert!(water.speed[i] >= 0.0);
        if water.speed[i] == 0.0 {
            assert_eq!(water.flow_x[i], 0.0, "still/dry sample {i} must have flow_x = 0");
            assert_eq!(water.flow_z[i], 0.0, "still/dry sample {i} must have flow_z = 0");
        } else {
            assert!(
                water.depth[i] > WET_DEPTH_M,
                "flowing sample {i} must be wet"
            );
            let mag = (water.flow_x[i] * water.flow_x[i] + water.flow_z[i] * water.flow_z[i]).sqrt();
            assert!(
                (mag - water.speed[i]).abs() < 1e-3,
                "flow vector magnitude must equal speed at {i}: {mag} vs {}",
                water.speed[i]
            );
        }
    }
}

#[test]
fn chunk_water_contract_determinism_and_height_consistency() {
    let gen = WorldGenerator::new(SEED);
    let fresh = WorldGenerator::new(SEED);

    let lake_coord = ChunkCoord::new(Face::Innangaard, -2, -5);
    let stream_coord = ChunkCoord::new(Face::Innangaard, -1, -8);
    for coord in [
        lake_coord,
        stream_coord,
        ChunkCoord::new(Face::Chasma, 0, 0),
        ChunkCoord::new(Face::Perata, 0, 0),
        ChunkCoord::new(Face::Neder, 0, 0),
    ] {
        let (terrain, water) = gen.generate_chunk_with_water(coord);
        assert_valid_chunk_water(&water);
        // Typed API vs separate calls: same cached atlas, same result.
        assert_eq!(water, gen.chunk_water(coord));
        assert_eq!(water, fresh.chunk_water(coord));
        // `generate_chunk` (terrain only) must stay byte-identical to the
        // terrain half of `generate_chunk_with_water`.
        assert_eq!(terrain, fresh.generate_chunk(coord));
        assert_eq!(terrain.heights.len(), 289);
        assert_eq!(terrain.ground.len(), 256);

        // Height/water consistency: sample_height = base terrain minus carve;
        // water surface = final terrain vertex + depth, and effective head is
        // the effective water surface plus the tetra gravity potential.
        let (ox, oz) = coord.world_origin();
        for vz in 0..17 {
            for vx in 0..17 {
                let i = vz * 17 + vx;
                let (wx, wz) = (ox + vx as f32 * 2.0, oz + vz as f32 * 2.0);
                let h = gen.sample_height(coord.face, wx, wz);
                assert_eq!(h, terrain.heights[i], "heightfield must match sample_height");
                let s = gen.sample_water(coord.face, wx, wz);
                if water.depth[i] > 0.0 {
                    assert!(s.water_surface.is_finite());
                    assert!(
                        (s.water_surface - (h + water.depth[i])).abs() < 2e-2,
                        "water surface must sit at terrain_y + depth at ({wx},{wz})"
                    );
                    assert!(
                        (s.effective_head - (h + water.depth[i] + gravity_potential(coord.face, wx, wz)))
                            .abs()
                            < 5e-2,
                        "effective head must include the tetra gravity potential"
                    );
                } else {
                    assert_eq!(s.kind, WaterKind::Dry);
                    assert!(s.water_surface.is_nan());
                }
            }
        }
        // The generated ground array must actually mark hydrology water.
        if coord == lake_coord {
            let wet_ground = terrain
                .ground
                .iter()
                .filter(|g| **g == GroundKind::Water)
                .count();
            assert!(wet_ground > 10, "lake chunk should have Water ground tiles, got {wet_ground}");
        }
    }

    // Lower Third lake chunk: visible still water.
    let (_, lake_water) = gen.generate_chunk_with_water(lake_coord);
    let lake_still = (0..289)
        .filter(|&i| lake_water.depth[i] > WET_DEPTH_M && lake_water.speed[i] == 0.0)
        .count();
    assert!(lake_still > 20, "expected visible Lower Third pond/lake, got {lake_still} vertices");
    let lake_wet = lake_water.depth.iter().filter(|d| **d > WET_DEPTH_M).count();
    assert!(lake_wet >= lake_still);

    // Lower Third stream chunk: visible flowing water.
    let (_, stream_water) = gen.generate_chunk_with_water(stream_coord);
    let stream_flowing = stream_water.speed.iter().filter(|s| **s > 0.0).count();
    assert!(
        stream_flowing > 0,
        "expected flowing river/stream vertices in Lower Third hotspot chunk"
    );
    for i in 0..289 {
        if stream_water.speed[i] > 0.0 {
            assert!(stream_water.depth[i] > WET_DEPTH_M);
            assert!(stream_water.speed[i] >= 0.18 && stream_water.speed[i] <= 2.6 + 1e-4);
        }
    }

    // Seam exactness on the shared edge between the stream chunk and its
    // eastern neighbour: both chunks sample the same world vertices.
    let (_, east_water) = gen.generate_chunk_with_water(ChunkCoord::new(Face::Innangaard, 0, -8));
    for vz in 0..17 {
        let a = vz * 17 + 16;
        let b = vz * 17;
        for (an, bn) in [
            (&stream_water.depth, &east_water.depth),
            (&stream_water.flow_x, &east_water.flow_x),
            (&stream_water.flow_z, &east_water.flow_z),
            (&stream_water.speed, &east_water.speed),
        ] {
            assert!(
                (an[a] - bn[b]).abs() < 1e-6,
                "chunk edge water mismatch at row {vz}: {} vs {}",
                an[a],
                bn[b]
            );
        }
    }
}

#[test]
fn hotspots_cover_all_faces_and_lower_third_river() {
    let gen = WorldGenerator::new(SEED);
    let summary: HydrologySummary = world_hydrology_summary(&gen);
    assert_eq!(summary.model, WATER_MODEL);
    assert_eq!(summary.resolution, 17);

    // Counts: every face has modeled river reaches and lakes (no all-zero face).
    for face in all_faces() {
        let name = face.display_name();
        let c = summary
            .counts
            .faces
            .get(name)
            .unwrap_or_else(|| panic!("missing counts for {name}"));
        assert!(c.river_cells > 100, "{name} must have real river reaches: {c:?}");
        assert!(c.river_length_m > 1_000.0, "{name} river length: {c:?}");
        assert!(c.lake_cells > 10, "{name} must have modeled lakes: {c:?}");
        assert!(c.lake_area_m2 > 1_000.0, "{name} lake area: {c:?}");
        assert!(c.max_lake_depth_m > 0.1 && c.max_lake_depth_m.is_finite());
        assert!(c.max_drainage_area_m2 > 1_000_000.0, "{name} drainage: {c:?}");
    }
    assert!(summary.counts.river_cells >= 4 * 100);
    assert!(summary.counts.lake_cells >= 4 * 10);

    // At least three named Innangaard hotspots, all actually wet and of the
    // claimed kind.
    let inna: Vec<_> = summary
        .hotspots
        .iter()
        .filter(|h| h.face == "Innangaard")
        .collect();
    assert!(inna.len() >= 3, "expected >=3 Innangaard hotspots, got {inna:?}");
    for hotspot in &summary.hotspots {
        let face = all_faces()
            .into_iter()
            .find(|f| f.display_name() == hotspot.face)
            .expect("hotspot face must be canonical");
        let s = gen.sample_water(face, hotspot.x, hotspot.z);
        assert!(
            s.depth > WET_DEPTH_M,
            "hotspot {} at ({}, {}) is dry: {s:?}",
            hotspot.name,
            hotspot.x,
            hotspot.z
        );
        match hotspot.kind.as_str() {
            "river" | "stream" => {
                assert_eq!(s.kind, WaterKind::River, "{}", hotspot.name);
                assert!(s.is_flowing(), "{} must be flowing", hotspot.name);
                let mag = (s.flow_x * s.flow_x + s.flow_z * s.flow_z).sqrt();
                assert!((mag - s.speed).abs() < 1e-3);
            }
            "lake" => {
                assert_eq!(s.kind, WaterKind::Lake, "{}", hotspot.name);
                assert_eq!(s.speed, 0.0, "{} is a lake and must be still", hotspot.name);
                assert_eq!(s.flow_x, 0.0);
                assert_eq!(s.flow_z, 0.0);
            }
            other => panic!("unexpected hotspot kind {other}"),
        }
    }

    // A flowing river/stream hotspot within ~120 m of the Lower Third spawn.
    let near_river = inna.iter().find(|h| {
        matches!(h.kind.as_str(), "river" | "stream") && dist_to_lower_third(h.x, h.z) <= 120.5
    });
    let near_river = near_river.unwrap_or_else(|| {
        panic!("no river/stream hotspot within ~120m of Lower Third spawn: {inna:?}")
    });
    let s = gen.sample_water(Face::Innangaard, near_river.x, near_river.z);
    assert!(s.is_flowing());
    assert!(
        dist_to_lower_third(near_river.x, near_river.z) <= 120.5,
        "hotspot too far: {}",
        near_river.name
    );

    // Direct scan of actual rendered water around the spawn: both a flowing
    // stream and a still lake/pond exist within ~120 m.
    let deepest_near = deepest_flowing_water_near(
        &gen,
        Face::Innangaard,
        LOWER_THIRD.0,
        LOWER_THIRD.1,
        120.5,
    );
    assert!(
        deepest_near.is_some(),
        "expected visible flowing water within ~120m of Lower Third spawn"
    );
    let mut lake_within_120 = 0usize;
    let mut flowing_within_120 = 0usize;
    for iz in -60..=60 {
        for ix in -60..=60 {
            let x = LOWER_THIRD.0 + ix as f32 * 2.0;
            let z = LOWER_THIRD.1 + iz as f32 * 2.0;
            if dist_to_lower_third(x, z) > 120.5 {
                continue;
            }
            let s = gen.sample_water(Face::Innangaard, x, z);
            if s.depth > WET_DEPTH_M {
                if s.speed > 0.0 {
                    flowing_within_120 += 1;
                } else {
                    lake_within_120 += 1;
                }
            }
        }
    }
    assert!(flowing_within_120 > 3, "expected flowing water near spawn, got {flowing_within_120}");
    assert!(lake_within_120 > 20, "expected a still lake/pond near spawn, got {lake_within_120}");

    // Each face's hotspot chunk really carries wet water via the chunk API.
    for face in all_faces() {
        let river_hotspot = summary
            .hotspots
            .iter()
            .find(|h| h.face == face.display_name() && matches!(h.kind.as_str(), "river" | "stream"))
            .unwrap_or_else(|| panic!("missing river hotspot on {}", face.display_name()));
        let coord = ChunkCoord::from_world(face, river_hotspot.x, river_hotspot.z);
        let water = gen.chunk_water(coord);
        assert_valid_chunk_water(&water);
        let flowing = water.speed.iter().filter(|s| **s > 0.0).count();
        assert!(
            flowing > 0,
            "{} river hotspot chunk {:?} has no flowing vertices in chunk water",
            face.display_name(),
            coord
        );
        let lake_hotspot = summary
            .hotspots
            .iter()
            .find(|h| h.face == face.display_name() && h.kind == "lake")
            .unwrap_or_else(|| panic!("missing lake hotspot on {}", face.display_name()));
        let lcoord = ChunkCoord::from_world(face, lake_hotspot.x, lake_hotspot.z);
        let lwater = gen.chunk_water(lcoord);
        assert_valid_chunk_water(&lwater);
        let still = lwater
            .depth
            .iter()
            .zip(lwater.speed.iter())
            .filter(|(d, s)| **d > WET_DEPTH_M && **s == 0.0)
            .count();
        assert!(
            still > 0,
            "{} lake hotspot chunk {:?} has no still wet vertices in chunk water",
            face.display_name(),
            lcoord
        );
    }
}

#[test]
fn flow_descends_effective_head_and_lakes_are_still_sinks_across_121_chunks() {
    let gen = WorldGenerator::new(SEED);
    // One warm-up call builds the shared atlas; then time the 121-chunk burst.
    let _ = gen.chunk_water(ChunkCoord::new(Face::Innangaard, 0, 0));
    let started = Instant::now();
    let mut chunks: HashMap<(i32, i32), ChunkWater> = HashMap::new();
    for cz in INITIAL_CY {
        for cx in INITIAL_CX {
            let coord = ChunkCoord::new(Face::Innangaard, cx, cz);
            let water = gen.chunk_water(coord);
            assert_valid_chunk_water(&water);
            chunks.insert((cx, cz), water);
        }
    }
    let elapsed = started.elapsed();
    println!("121 chunks (atlas warm): {:.3} s", elapsed.as_secs_f64());
    assert_eq!(chunks.len(), 121);

    // Chunk edges must match exactly for all water fields.
    let mut pairs = 0usize;
    let mut max_diff = 0.0f32;
    for ((cx, cy), w) in &chunks {
        if let Some(east) = chunks.get(&(cx + 1, *cy)) {
            for vz in 0..17 {
                let a = vz * 17 + 16;
                let b = vz * 17;
                for (av, bv) in [
                    (w.depth[a], east.depth[b]),
                    (w.flow_x[a], east.flow_x[b]),
                    (w.flow_z[a], east.flow_z[b]),
                    (w.speed[a], east.speed[b]),
                ] {
                    max_diff = max_diff.max((av - bv).abs());
                }
            }
            pairs += 1;
        }
        if let Some(north) = chunks.get(&(*cx, cy + 1)) {
            for vx in 0..17 {
                let a = 16 * 17 + vx;
                let b = vx;
                for (av, bv) in [
                    (w.depth[a], north.depth[b]),
                    (w.flow_x[a], north.flow_x[b]),
                    (w.flow_z[a], north.flow_z[b]),
                    (w.speed[a], north.speed[b]),
                ] {
                    max_diff = max_diff.max((av - bv).abs());
                }
            }
            pairs += 1;
        }
    }
    assert!(pairs >= 200, "expected many adjacent chunk pairs, got {pairs}");
    assert!(
        max_diff <= 1e-6,
        "chunk edge water fields must match neighbours exactly, max diff {max_diff}"
    );

    // Flow monotonicity on the actual rendered surface and lake stillness.
    let mut flowing_vertices = 0usize;
    let mut forward_checks = 0usize;
    let mut max_rise = 0.0f32;
    let mut lake_vertices = 0usize;
    let mut wet_vertices = 0usize;
    let mut lake_max_depth = 0.0f32;
    let mut max_speed = 0.0f32;
    for cz in INITIAL_CY {
        for cx in INITIAL_CX {
            let coord = ChunkCoord::new(Face::Innangaard, cx, cz);
            let (ox, oz) = coord.world_origin();
            let w = &chunks[&(cx, cz)];
            for vz in 0..=CHUNK_SIZE {
                for vx in 0..=CHUNK_SIZE {
                    let i = vz * 17 + vx;
                    if w.depth[i] <= WET_DEPTH_M {
                        continue;
                    }
                    wet_vertices += 1;
                    let x = ox + vx as f32 * 2.0;
                    let z = oz + vz as f32 * 2.0;
                    let s = gen.sample_water(Face::Innangaard, x, z);
                    assert!(s.water_surface.is_finite() && s.effective_head.is_finite());
                    if w.speed[i] == 0.0 {
                        // Still water must be lake (a sink), never a stopped river.
                        assert_eq!(s.kind, WaterKind::Lake, "still wet sample at ({x},{z}) is not a lake");
                        assert_eq!(s.speed, 0.0);
                        assert_eq!(s.flow_x, 0.0);
                        assert_eq!(s.flow_z, 0.0);
                        lake_vertices += 1;
                        lake_max_depth = lake_max_depth.max(w.depth[i]);
                        assert!(
                            w.depth[i] >= 0.069,
                            "lake depth should respect LAKE_MIN_DEPTH: {}",
                            w.depth[i]
                        );
                    } else {
                        flowing_vertices += 1;
                        max_speed = max_speed.max(s.speed);
                        assert_eq!(s.kind, WaterKind::River);
                        assert!(s.is_flowing());
                        let ux = w.flow_x[i] / w.speed[i];
                        let uz = w.flow_z[i] / w.speed[i];
                        for step in [0.5f32, 1.0, 2.0] {
                            let ahead = gen.sample_water(Face::Innangaard, x + ux * step, z + uz * step);
                            if ahead.is_wet() {
                                forward_checks += 1;
                                let rise = ahead.effective_head - s.effective_head;
                                max_rise = max_rise.max(rise);
                                assert!(
                                    rise <= 2e-3,
                                    "flow climbs downstream at ({x},{z}) step {step}: {:.4} -> {:.4} (rise {rise:+.4})",
                                    s.effective_head,
                                    ahead.effective_head
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "initial area: wet={wet_vertices} flowing={flowing_vertices} lake={lake_vertices} wet_forward_checks={forward_checks} max_rise={max_rise:.4} max_speed={max_speed:.2} lake_max_depth={lake_max_depth:.2}"
    );
    assert!(wet_vertices > 2_000, "expected visible water across the 121 chunks, got {wet_vertices}");
    assert!(flowing_vertices > 300, "expected rivers/streams across the 121 chunks, got {flowing_vertices}");
    assert!(lake_vertices > 1_000, "expected lakes/ponds across the 121 chunks, got {lake_vertices}");
    assert!(forward_checks > flowing_vertices, "expected wet downstream probes");
    assert!(max_speed > 0.0 && max_speed <= 2.6 + 1e-4);
    assert!(lake_max_depth > 0.5, "expected non-trivial lake depth near Lower Third");
}

#[test]
fn gravity_only_flat_plane_drains_toward_face_centroid() {
    // Synthetic gravity-only case: H_flat(x,z) = 100 + V(x,z). V comes from the
    // real tetrahedral gravity pullback (with the continuous breach-seam
    // continuation). On a perfectly flat plane the only gradient is gravity, so
    // steepest descent must walk toward the face centroid (0,0) and H must drop.
    for face in all_faces() {
        for &(sx, sz) in &[
            (900.0f32, 700.0f32),
            (-1500.0, 500.0),
            (300.0, 2400.0),
            (-3600.0, -2200.0),
            (200.0, -800.0),
            (2500.0, -300.0),
        ] {
            // Skip points outside this face's triangle (only inside the face).
            let inside = sz > -6000.0
                && 6000.0 - (0.866_025_4 * sx + 0.5 * sz) > 0.0
                && 6000.0 - (-0.866_025_4 * sx + 0.5 * sz) > 0.0;
            if !inside {
                continue;
            }
            let r0 = (sx * sx + sz * sz).sqrt();
            let radial = (-sx / r0, -sz / r0);
            let dir = gravity_drain_direction(face, sx, sz);
            let dot = dir.0 * radial.0 + dir.1 * radial.1;
            assert!(
                dot > 0.995,
                "{face:?} flat-plane gravity descent at ({sx},{sz}) should point at centroid, dir={dir:?} dot={dot}"
            );
            // Follow the synthetic flat-plane descent and require monotone
            // radius decrease and head decrease all the way into the basin.
            let mut x = sx;
            let mut z = sz;
            let mut prev_h = 100.0 + gravity_potential(face, x, z);
            let mut steps = 0usize;
            while (x * x + z * z).sqrt() > 15.0 && steps < 20_000 {
                let d = gravity_drain_direction(face, x, z);
                let r = (x * x + z * z).sqrt();
                if r < 1e-6 {
                    break;
                }
                let nx = d.0 * 5.0 + x;
                let nz = d.1 * 5.0 + z;
                let new_r = (nx * nx + nz * nz).sqrt();
                // Allow the 5 m step to pass the centroid; otherwise the radius
                // must shrink (descent toward the low point of the gravity well).
                if new_r < r {
                    let nh = 100.0 + gravity_potential(face, nx, nz);
                    assert!(
                        nh <= prev_h + 1e-2,
                        "{face:?} flat head climbed during gravity descent at ({x},{z}): {prev_h} -> {nh}"
                    );
                    prev_h = nh;
                    x = nx;
                    z = nz;
                } else {
                    // Within one step of the centroid; shrink directly onto it.
                    x *= 0.5;
                    z *= 0.5;
                }
                steps += 1;
            }
            let r_end = (x * x + z * z).sqrt();
            assert!(
                r_end < 20.0,
                "{face:?} gravity-only descent from ({sx},{sz}) did not reach the face centroid: r_end={r_end} after {steps} steps"
            );
            assert!(
                100.0 + gravity_potential(face, x, z) < 100.0 + gravity_potential(face, sx, sz),
                "{face:?} effective head must drop toward centroid"
            );
        }
    }

    // At the exact centroid the potential is zero and flat-ground flow is
    // stationary; the bowl is symmetric around it.
    for face in all_faces() {
        assert!(gravity_potential(face, 0.0, 0.0).abs() < 1e-6);
        assert_eq!(gravity_drain_direction(face, 0.0, 0.0), (0.0, 0.0));
        for &(x, z) in &[(100.0f32, 0.0f32), (0.0, 100.0), (-100.0, 0.0), (0.0, -100.0)] {
            assert!(gravity_potential(face, x, z) > 0.0);
            let dir = gravity_drain_direction(face, x, z);
            let r = (x * x + z * z).sqrt();
            assert!(dir.0 * (-x / r) + dir.1 * (-z / r) > 0.99);
        }
    }

}

#[test]
fn multiple_seeds_are_deterministic_and_cache_scoped() {
    let gen = WorldGenerator::new(SEED);
    let coord = ChunkCoord::new(Face::Innangaard, -1, -8);
    let default_water = gen.chunk_water(coord);

    // Same seed built through two fresh generators / repeated calls is identical.
    assert_eq!(default_water, WorldGenerator::new(SEED).chunk_water(coord));
    assert_eq!(
        world_hydrology_summary(&WorldGenerator::new(SEED)),
        world_hydrology_summary(&gen)
    );
    assert_eq!(nearest_flowing_water(&gen, Face::Innangaard, LOWER_THIRD.0, LOWER_THIRD.1, 126.0),
               nearest_flowing_water(&WorldGenerator::new(SEED), Face::Innangaard, LOWER_THIRD.0, LOWER_THIRD.1, 126.0));

    // A second seed gets its own atlas (cache keyed by seed+face), different
    // water, and still has a real flowing stream near the Lower Third spawn.
    let alt = WorldGenerator::new(ALT_SEED);
    let alt_water = alt.chunk_water(coord);
    assert_valid_chunk_water(&alt_water);
    assert_ne!(
        default_water, alt_water,
        "a different seed must not reuse the default seed's water atlas"
    );
    let alt_near = nearest_flowing_water(&alt, Face::Innangaard, LOWER_THIRD.0, LOWER_THIRD.1, 126.0)
        .expect("alternate seed must have flowing water near Lower Third");
    assert!(
        alt_near.0 <= 120.5,
        "alternate seed nearest flowing water is {:.1} m from spawn",
        alt_near.0
    );
    let alt_sample = alt.sample_water(Face::Innangaard, alt_near.1, alt_near.2);
    assert!(alt_sample.is_flowing());
    assert_eq!(
        alt.sample_water(Face::Innangaard, alt_near.1, alt_near.2),
        WorldGenerator::new(ALT_SEED).sample_water(Face::Innangaard, alt_near.1, alt_near.2)
    );
    // Back to the default seed: the cached atlas still yields the same values.
    assert_eq!(WorldGenerator::new(SEED).chunk_water(coord), default_water);
    let alt_summary = world_hydrology_summary(&alt);
    assert_eq!(alt_summary.model, WATER_MODEL);
    let alt_hotspots: Vec<_> = alt_summary
        .hotspots
        .iter()
        .filter(|h| h.face == "Innangaard" && matches!(h.kind.as_str(), "river" | "stream"))
        .collect();
    assert!(alt_hotspots.iter().any(|h| dist_to_lower_third(h.x, h.z) <= 120.5));
}
