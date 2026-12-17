//! Public-contract tests for the continuous rail/train scene consumed by the Godot gateway.
//!
//! These tests only use `tetra_worldgen`'s public API (the same surface the gateway and any
//! external consumer sees): `rail_for_chunk`, `consist_cars`, `train_consists`, the constants
//! and the serializable `RailChunk` / `RailItem` types.

use std::collections::{BTreeMap, BTreeSet};
use tetra_core::{ChunkCoord, Face};
use tetra_worldgen::rail::{
    centerline_tangent, centerline_x, consist_cars, rail_for_chunk, train_consists, yaw_deg_at_z,
    yaw_deg_for_tangent, RailChunk, RailItem, CAR_PITCH_M, KIND_LOCO, KIND_TRACK, KIND_WAGON,
    NEAR_QUARTER_CONSIST_ID, YARD_CONSIST_ID,
};
use tetra_worldgen::{PropKind, WorldGenerator};

const SEED: u64 = 4_207_374;
const FACE: Face = Face::Innangaard;

fn corridor_chunks() -> Vec<ChunkCoord> {
    let mut out = Vec::new();
    // z in -704..128 across the rail corridor; includes Lower Third, the near-quarter train
    // and the yard train, and crosses 20 chunk seams.
    for cy in -22..=3 {
        for cx in 1..=2 {
            out.push(ChunkCoord::new(FACE, cx, cy));
        }
    }
    out
}

fn angle_delta(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    } else if d < -180.0 {
        d += 360.0;
    }
    d.abs()
}

/// Godot `rotation.y` round trip: local +X maps to `(cos yaw, 0, -sin yaw)`; must equal the
/// analytic unit tangent of the route at the item's z.
fn assert_yaw_matches_tangent(item: &RailItem) {
    let rad = item.yaw_deg.to_radians();
    let mapped = (rad.cos(), -rad.sin());
    let tangent = centerline_tangent(item.z);
    assert!(
        (mapped.0 - tangent.0).abs() < 1e-4 && (mapped.1 - tangent.1).abs() < 1e-4,
        "item {:?} yaw {} does not map local +X to tangent {:?}",
        item.kind,
        item.yaw_deg,
        tangent
    );
    assert!((item.yaw_deg - yaw_deg_at_z(item.z)).abs() < 1e-4);
}

#[test]
fn near_quarter_freight_is_a_coupled_train_on_the_mainline() {
    assert_eq!(NEAR_QUARTER_CONSIST_ID, "freight-lower-third");
    assert_eq!(YARD_CONSIST_ID, "yard-freight");

    let specs = train_consists();
    assert!(specs.len() >= 2, "expected at least two consists on the mainline");
    let near = specs
        .iter()
        .find(|s| s.id == NEAR_QUARTER_CONSIST_ID)
        .expect("near-quarter consist exists");
    let cars = consist_cars(SEED, near);
    assert!(
        (4..=5).contains(&cars.len()),
        "near-quarter freight must be 4-5 cars, got {}",
        cars.len()
    );
    assert_eq!(cars[0].kind, KIND_LOCO);
    assert!(cars[1..].iter().all(|c| c.kind == KIND_WAGON));
    assert_eq!(cars[0].consist_id, NEAR_QUARTER_CONSIST_ID);
    for (i, car) in cars.iter().enumerate() {
        assert_eq!(car.car_index, i as i32);
        assert_eq!(car.car_count, cars.len() as i32);
        // On the mainline centerline: no x offset, no second parallel track.
        assert!((car.x - centerline_x(car.z)).abs() < 1e-5, "car {i} is off the mainline");
        assert_yaw_matches_tangent(car);
        // Discoverable near the Lower Third / RecloySo Quarter spawn (-40, -140), east of
        // the x=40 building footprint edge.
        let d = ((car.x + 40.0).powi(2) + (car.z + 140.0).powi(2)).sqrt();
        assert!(d < 150.0, "near-quarter car {i} is {d} m from spawn");
        assert!(car.x > 40.0, "car must not sit in the Lower Third footprint");
    }
    // Coupled in order along the route: uniform center-to-center pitch 8.2 m, 0.6-0.8 m
    // clear body gaps, no overlaps.
    for pair in cars.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        assert!(b.z > a.z, "cars must be ordered along +z");
        let dist = ((b.x - a.x).powi(2) + (b.z - a.z).powi(2)).sqrt();
        assert!(
            (dist - CAR_PITCH_M).abs() < 0.02,
            "center-to-center pitch {dist} != {CAR_PITCH_M}"
        );
        let gap = dist - 0.5 * (a.length + b.length);
        assert!(gap > 0.55 && gap < 0.81, "coupler gap {gap} m is not tight");
        assert!(dist >= a.length.max(b.length));
        let chord_yaw = yaw_deg_for_tangent(b.x - a.x, b.z - a.z);
        assert!(angle_delta(chord_yaw, a.yaw_deg) < 0.1);
        assert!(angle_delta(chord_yaw, b.yaw_deg) < 0.1);
    }
    // Center-to-center z range for screenshots: -158.0 .. -125.2 (x ~62.84 .. 63.26).
    assert!((cars[0].z + 158.0).abs() < 0.01);
    assert!((cars[cars.len() - 1].z + 125.2).abs() < 0.01);
    assert!(cars.iter().all(|c| c.z > -680.0 && c.z < -44.0), "train alongside Lower Third");
}

#[test]
fn at_least_two_consists_all_on_the_same_mainline() {
    let gen = WorldGenerator::new(SEED);
    let specs = train_consists();
    assert!(specs.len() >= 2);
    let mut total = 0usize;
    let mut ids = BTreeSet::new();
    let mut all: Vec<RailItem> = Vec::new();
    for spec in specs {
        assert!(ids.insert(spec.id), "consist ids must be unique");
        let cars = consist_cars(SEED, spec);
        assert_eq!(cars.len(), spec.car_count() as usize);
        assert_eq!(cars[0].kind, KIND_LOCO);
        assert_eq!(cars[0].car_index, 0);
        for (i, car) in cars.iter().enumerate() {
            assert_eq!(car.kind, if i == 0 { KIND_LOCO } else { KIND_WAGON });
            assert_eq!(car.car_count, cars.len() as i32);
            assert!((car.x - centerline_x(car.z)).abs() < 1e-5);
            assert!(
                (car.y - gen.sample_height(FACE, car.x, car.z)).abs() < 1e-4,
                "car base height must be the sampled rail bed height"
            );
            assert_yaw_matches_tangent(car);
        }
        total += cars.len();
        all.extend(cars);
    }
    assert_eq!(all.len(), total);
    assert!(ids.contains(NEAR_QUARTER_CONSIST_ID));
    assert!(ids.contains(YARD_CONSIST_ID));
    // At least one consist at the yard/station (z 8..60, x~63.9), distinct from near-quarter.
    let yard = specs.iter().find(|s| s.id == YARD_CONSIST_ID).unwrap();
    let yard_cars = consist_cars(SEED, yard);
    assert!(yard_cars.len() >= 3);
    assert!(yard_cars
        .iter()
        .all(|c| c.z > 8.0 && c.z < 60.0 && c.x > 60.0 && c.x < 66.0));
    // Different consists never overlap.
    for (i, a) in all.iter().enumerate() {
        for b in all.iter().skip(i + 1) {
            let dist = ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt();
            if a.consist_id == b.consist_id {
                assert!(dist > 0.1);
            } else {
                assert!(dist > 0.5 * (a.length + b.length) + 1.0, "consists overlap");
            }
        }
    }
}

#[test]
fn chunk_scene_is_continuous_owns_items_once_and_covers_the_quarter() {
    let gen = WorldGenerator::new(SEED);
    let mut tracks: Vec<RailItem> = Vec::new();
    let mut cars: BTreeMap<(String, i32), RailItem> = BTreeMap::new();
    let mut track_keys = BTreeSet::new();
    let mut track_chunks = BTreeSet::new();
    let mut near_car_count = 0usize;

    for coord in corridor_chunks() {
        let chunk: RailChunk = rail_for_chunk(SEED, coord);
        // Deterministic repeated call.
        assert_eq!(chunk, rail_for_chunk(SEED, coord), "rail_for_chunk not deterministic");
        assert_eq!(
            chunk.items.len(),
            chunk.track_count as usize + chunk.train_count as usize,
            "summary counts must match items"
        );
        assert_eq!(
            chunk.track_count as usize,
            chunk.items.iter().filter(|i| i.kind == KIND_TRACK).count()
        );
        assert_eq!(
            chunk.train_count as usize,
            chunk.items.iter().filter(|i| i.kind != KIND_TRACK).count()
        );
        assert!(chunk.consist_ids.iter().all(|id| !id.is_empty()));

        for item in &chunk.items {
            // World-space center belongs to the chunk that emitted it (no duplicates).
            assert_eq!(
                ChunkCoord::from_world(FACE, item.x, item.z),
                coord,
                "item {:?} emitted by wrong chunk {coord:?}",
                (item.kind.clone(), item.z)
            );
            assert!((item.x - centerline_x(item.z)).abs() < 1e-5);
            assert_yaw_matches_tangent(item);
            let expected_y = gen.sample_height(FACE, item.x, item.z);
            assert!(
                (item.y - expected_y).abs() < 1e-4,
                "item base y must equal sample_height at its center"
            );
            if item.kind == KIND_TRACK {
                assert_eq!(item.consist_id, "");
                assert_eq!(item.car_index, -1);
                assert_eq!(item.car_count, 0);
                assert!(track_keys.insert((item.z * 1000.0).round() as i64));
                track_chunks.insert(coord);
                tracks.push(item.clone());
            } else {
                assert!(item.car_index >= 0 && item.car_count >= 2);
                assert!(item.car_index < item.car_count);
                let key = (item.consist_id.clone(), item.car_index);
                assert!(cars.insert(key, item.clone()).is_none(), "duplicate car across chunks");
                if item.consist_id == NEAR_QUARTER_CONSIST_ID {
                    near_car_count += 1;
                }
            }
        }
    }

    // Mainline track continuity through the corridor.
    tracks.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap());
    assert!(tracks.len() > 400);
    for pair in tracks.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let chord = ((b.x - a.x).powi(2) + (b.z - a.z).powi(2)).sqrt();
        assert!(chord > 1.8 && chord <= 2.2, "track spacing {chord} m");
        assert!(chord < a.length, "adjacent track segments must overlap");
        let chord_yaw = yaw_deg_for_tangent(b.x - a.x, b.z - a.z);
        assert!(angle_delta(chord_yaw, a.yaw_deg) < 0.1);
        assert!(angle_delta(chord_yaw, b.yaw_deg) < 0.1);
    }
    // Every chunk row in the corridor has mainline track in chunk column cx=1; the rail is
    // phased to stay strictly inside cx=1 (it never rounds onto the x=64 seam).
    assert_eq!(
        track_chunks.len(),
        corridor_chunks().iter().filter(|c| c.cx == 1).count()
    );
    assert!(track_chunks.iter().all(|c| c.cx == 1));
    assert!(tracks.iter().all(|t| t.x < 64.0));

    // All 9 cars of the two consists appear exactly once across the corridor chunks.
    let expected_cars: usize = train_consists().iter().map(|s| s.car_count() as usize).sum();
    assert_eq!(cars.len(), expected_cars);
    assert_eq!(near_car_count, 5, "near-quarter consist must have 5 cars in chunks");
    // Near-quarter cars live in chunks (1,-5) and (1,-4) and nowhere else.
    for cy in -22..=3 {
        let chunk = rail_for_chunk(SEED, ChunkCoord::new(FACE, 1, cy));
        let count = chunk
            .items
            .iter()
            .filter(|i| i.consist_id == NEAR_QUARTER_CONSIST_ID)
            .count();
        if cy == -5 || cy == -4 {
            assert!(count > 0, "near-quarter cars missing in chunk (1,{cy})");
        } else {
            assert_eq!(count, 0, "near-quarter cars leaked into chunk (1,{cy})");
        }
    }
    // Chunks outside the corridor are empty for non-Innangaard faces, and no stale props.
    for face in [Face::Chasma, Face::Perata, Face::Neder] {
        assert!(rail_for_chunk(SEED, ChunkCoord::new(face, 1, -5)).items.is_empty());
    }
}

#[test]
fn legacy_rail_and_train_props_are_gone_from_generated_chunks() {
    let gen = WorldGenerator::new(SEED);
    // Sample chunks across the rail yard, near-quarter corridor and Lower Third edge.
    let sample = [
        (0, -5),
        (1, -6),
        (1, -5),
        (1, -4),
        (1, -3),
        (2, -5),
        (1, 0),
        (1, 1),
    ];
    let mut saw_other_prop = false;
    for (cx, cy) in sample {
        let coord = ChunkCoord::new(FACE, cx, cy);
        let chunk = gen.generate_chunk(coord);
        for prop in &chunk.props {
            assert!(
                prop.kind != PropKind::RailTrackSegment,
                "legacy RailTrackSegment emitted in {coord:?}"
            );
            assert!(
                prop.kind != PropKind::VegabTrainCar,
                "legacy VegabTrainCar emitted in {coord:?}"
            );
            saw_other_prop = true;
        }
    }
    assert!(saw_other_prop, "unrelated props should still be emitted in the corridor");
}
