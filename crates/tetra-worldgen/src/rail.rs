//! Continuous VEGAB mainline railway and coupled freight consists.
//!
//! The legacy procedural props emitted tile-quantized [`crate::PropKind::RailTrackSegment`]
//! and [`crate::PropKind::VegabTrainCar`] items from `districts.rs`. That approach placed
//! joints only on alternating 2 m tiles (`x = 61/63`), left rails with their local long axis
//! along X while the line runs along Z, and scattered train cars 7 m apart with 13 m holes.
//! This module replaces them with an analytic, world-space rail scene:
//!
//! * **One continuous mainline** following [`crate::districts::rail_center_x`] on
//!   [`RAIL_FACE`] (`Innangaard`), sampled every [`TRACK_SAMPLE_STEP_M`] = 1.9 m along Z.
//!   The arc length between samples is at most 1.901 m because `|dx/dz| <= 0.024`.
//!   Segments are [`TRACK_SEGMENT_LENGTH_M`] = 2.2 m long, so every joint overlaps its
//!   neighbour by 0.3 m, including across 32 m chunk seams. A track centre is emitted by
//!   exactly one chunk: the chunk containing `(x, z)`.
//! * **Coupled trains**: two deterministic consists built from a locomotive followed by
//!   wagons on the very same centreline, all cars sharing one `consist_id`, sequential
//!   `car_index` values, a common `car_count`, and a uniform centre-to-centre pitch of
//!   [`CAR_PITCH_M`] = 8.2 m (`WAGON_LENGTH_M + COUPLER_GAP_M`). No car is offset sideways.
//!
//! # Coordinate and rotation conventions
//!
//! * World space matches [`ChunkCoord`]: **+X east, +Z north, +Y up**. Every coordinate in
//!   [`RailItem`] is a world-space centre (`x`, `y`, `z`); Godot can receive the values
//!   directly, no chunk-local conversion required. An item is listed only in the chunk
//!   that contains its centre; geometry (track overlap, wagon bodies) may extend into the
//!   neighbouring chunk.
//! * `y` is the rail/train **base** height, sampled with
//!   [`WorldGenerator::sample_height`] at the item centre, so it follows the graded rail
//!   bed (and whatever hydrology/terrain carving the generator currently applies).
//! * Meshes are authored with their long axis on **local +X**, origin at the bottom centre.
//!   `yaw_deg` is intended for Godot's `rotation.y`. A Y rotation by `yaw` maps local +X
//!   onto world `(cos(yaw), 0, -sin(yaw))`; therefore for a unit route tangent `(tx, tz)`:
//!
//!   ```text
//!   yaw_deg = atan2(-tz, tx).to_degrees()
//!   ```
//!
//!   The mainline runs roughly toward +Z, so its yaw is about **-90 degrees**, not 0.
//!   [`yaw_deg_for_tangent`] implements the formula and the tests verify the round trip
//!   plus agreement with the analytic tangent and with chords between adjacent centres.
//! * `length` is the design length along local +X: [`TRACK_SEGMENT_LENGTH_M`] for tracks
//!   (slightly longer than the 1.9 m sample pitch so joints overlap) and the car body
//!   length ([`LOCOMOTIVE_LENGTH_M`] / [`WAGON_LENGTH_M`]) for trains.
//! * `kind` is [`KIND_TRACK`], [`KIND_LOCO`] or [`KIND_WAGON`]. Tracks carry
//!   `consist_id = ""`, `car_index = -1`, `car_count = 0`. Trains carry a non-empty
//!   `consist_id`, `car_index` in `0..car_count`, and `car_count` equal to the consist size
//!   (locomotive included; index 0 is always the locomotive).
//!
//! # Extent and placement
//!
//! The mainline covers `z` in [`MAINLINE_Z_MIN`]..=[`MAINLINE_Z_MAX`] (-2048 m to 4400 m),
//! which spans the Lower Third / rail yard and the valley approaches without climbing the
//! gated Peak or the ridge belts. Centers run from -2047.05 m to 4399.65 m
//! ([`mainline_track_center_z_range`]). Other faces return an empty [`RailChunk`]. The
//! mainline stays inside `x` in 52..=64 m and its sample grid is phased by half a step so
//! no center lands exactly on the `x == 64` chunk boundary: only chunks with `cx == 1`
//! receive items.
//!
//! Consist placement is fixed and stable for screenshots:
//!
//! | consist id | cars | z (centre) | x |
//! |---|---|---|---|
//! | [`NEAR_QUARTER_CONSIST_ID`] | loco + 4 wagons = 5 | -158.0 .. -125.2 | ~62.84 .. 63.26 |
//! | [`YARD_CONSIST_ID`] | loco + 3 wagons = 4 | 16.0 .. 40.6 | ~63.92 .. 63.99 |
//!
//! Only the base heights (`y`) depend on `seed` (through terrain sampling); x/z/yaw and
//! consist layout are analytic and identical for every seed. `rail_for_chunk` is O(track
//! samples in the chunk + cars in consists near the chunk) and performs no global search.

use crate::districts::rail_center_x;
use crate::{WorldGenerator, CHUNK_WORLD_SIZE};
use serde::{Deserialize, Serialize};
use tetra_core::{ChunkCoord, Face};

/// The VEGAB mainline lives on this face. All other faces get an empty [`RailChunk`].
pub const RAIL_FACE: Face = Face::Innangaard;

/// Southern end of the generated mainline (world Z).
pub const MAINLINE_Z_MIN: f32 = -2048.0;
/// Northern end of the generated mainline (world Z).
pub const MAINLINE_Z_MAX: f32 = 4400.0;
/// Analytic x bounds of `rail_center_x(z) = 58 + 6 * cos(0.004 z)`; kept for chunk culling.
pub const MAINLINE_X_MIN: f32 = 52.0;
pub const MAINLINE_X_MAX: f32 = 64.0;

/// Track centre spacing along world Z. The arc length per step is at most 1.901 m (< 2 m).
pub const TRACK_SAMPLE_STEP_M: f32 = 1.9;
/// Phase of the global track grid inside `[MAINLINE_Z_MIN, MAINLINE_Z_MIN + step)`.
/// Half a step keeps the sample nearest `z = 0` off the exact `x = 64` chunk boundary (the
/// centerline's eastern extreme); every mainline center therefore lies strictly inside
/// chunk column `cx == 1`, and the 32 m chunk seams never coincide with a sample.
pub const TRACK_GRID_PHASE_M: f32 = 0.5 * TRACK_SAMPLE_STEP_M;
/// Track segment design length along local +X. Longer than the sample step so joints overlap.
pub const TRACK_SEGMENT_LENGTH_M: f32 = 2.2;
/// Overlap between consecutive track segments along the route (`2.2 - 1.9 = 0.3 m`).
pub const TRACK_OVERLAP_M: f32 = TRACK_SEGMENT_LENGTH_M - TRACK_SAMPLE_STEP_M;

/// Locomotive body length along local +X.
pub const LOCOMOTIVE_LENGTH_M: f32 = 7.8;
/// Wagon body length along local +X.
pub const WAGON_LENGTH_M: f32 = 7.4;
/// Nominal coupler gap used to derive the uniform centre-to-centre pitch.
pub const COUPLER_GAP_M: f32 = 0.8;
/// Uniform centre-to-centre distance between consecutive cars of a consist.
/// Equal to `WAGON_LENGTH_M + COUPLER_GAP_M`, so wagon-to-wagon body gap is exactly 0.8 m
/// and locomotive-to-wagon body gap is 0.6 m (locomotive is 0.4 m longer than a wagon).
pub const CAR_PITCH_M: f32 = WAGON_LENGTH_M + COUPLER_GAP_M;

/// `RailItem::kind` for a track segment.
pub const KIND_TRACK: &str = "rail_track";
/// `RailItem::kind` for a locomotive (always `car_index == 0`).
pub const KIND_LOCO: &str = "train_loco";
/// `RailItem::kind` for a coupled wagon (`car_index >= 1`).
pub const KIND_WAGON: &str = "train_wagon";

/// Stable id of the discoverable freight consist east of Lower Third / the RecloySo Quarter.
pub const NEAR_QUARTER_CONSIST_ID: &str = "freight-lower-third";
/// Stable id of the freight consist at the VEGAB rail yard / station.
pub const YARD_CONSIST_ID: &str = "yard-freight";

/// One serializable rail/train scene item in world space.
///
/// See the module docs for axis, yaw, `length`, and train index semantics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RailItem {
    /// `"rail_track"`, `"train_loco"`, or `"train_wagon"`.
    pub kind: String,
    /// World-space center X (m).
    pub x: f32,
    /// World-space rail/train base height at `(x, z)` (m); sampled from the terrain generator.
    pub y: f32,
    /// World-space center Z (m).
    pub z: f32,
    /// Godot `rotation.y` in degrees; mesh local +X points along the route tangent.
    /// `yaw_deg = atan2(-tz, tx).to_degrees()` for unit tangent `(tx, tz)`.
    pub yaw_deg: f32,
    /// Design length along local +X (m): track segment length or car body length.
    pub length: f32,
    /// Train only: stable consist id. Empty string for tracks (and for ungrouped items).
    pub consist_id: String,
    /// Train only: 0-based position in the consist (0 is the locomotive). `-1` for tracks.
    pub car_index: i32,
    /// Train only: number of cars in the consist. `0` for tracks.
    pub car_count: i32,
}

/// Per-chunk rail/train scene. `items` holds every track segment and train car whose
/// **center** lies in the chunk, in world coordinates; see the module docs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RailChunk {
    /// Track segments first (ascending `z`), then train cars (consist order, `car_index`).
    pub items: Vec<RailItem>,
    /// Number of `rail_track` items in `items` (summary; equals the count in `items`).
    pub track_count: u32,
    /// Number of train cars in `items` (summary; equals the count in `items`).
    pub train_count: u32,
    /// Ids of the consists with at least one car in this chunk, in [`CONSISTS`] order.
    pub consist_ids: Vec<String>,
}

/// A deterministic train consist definition. Positions are independent of `seed`; only the
/// sampled base heights depend on the seed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsistSpec {
    /// Stable `consist_id` written onto every car.
    pub id: &'static str,
    /// `"freight"` for now; reserved for future passenger/other consists.
    pub role: &'static str,
    /// World-space Z of the locomotive center (car index 0). Wagons follow toward +Z.
    pub loco_z: f32,
    /// Number of wagons coupled behind the locomotive.
    pub wagon_count: u32,
}

impl ConsistSpec {
    /// Total number of cars, locomotive included.
    pub fn car_count(&self) -> u32 {
        1 + self.wagon_count
    }

    /// World-space Z of the last car center.
    pub fn last_car_z(&self) -> f32 {
        self.loco_z + self.wagon_count as f32 * CAR_PITCH_M
    }
}

/// Both consists, ordered as they are emitted per chunk. The near-quarter freight sits east
/// of the Lower Third / RecloySo Quarter; the second is at the rail yard / station.
pub const CONSISTS: &[ConsistSpec] = &[
    ConsistSpec {
        id: NEAR_QUARTER_CONSIST_ID,
        role: "freight",
        loco_z: -158.0,
        wagon_count: 4,
    },
    ConsistSpec {
        id: YARD_CONSIST_ID,
        role: "freight",
        loco_z: 16.0,
        wagon_count: 3,
    },
];

/// All train consists generated on the mainline (two: near-quarter freight + yard freight).
#[inline]
pub fn train_consists() -> &'static [ConsistSpec] {
    CONSISTS
}

/// Mainline centerline x at world Z (`58 + 6 cos(0.004 z)`).
#[inline]
pub fn centerline_x(z: f32) -> f32 {
    rail_center_x(z)
}

/// Analytic derivative `dx/dz` of the centerline: `-0.024 sin(0.004 z)`.
/// This is the derivative of `rail_center_x`; a test checks it against finite differences.
#[inline]
pub fn centerline_dx_dz(z: f32) -> f32 {
    -0.024 * (0.004 * z).sin()
}

/// Unit tangent `(tx, tz)` of the mainline at world Z, pointing toward increasing Z
/// (the direction in which `car_index` increases).
#[inline]
pub fn centerline_tangent(z: f32) -> (f32, f32) {
    let dx = centerline_dx_dz(z);
    let inv = 1.0 / (1.0 + dx * dx).sqrt();
    (dx * inv, inv)
}

/// Godot `rotation.y` (degrees) that maps a local +X mesh axis onto `(tx, tz)`.
#[inline]
pub fn yaw_deg_for_tangent(tx: f32, tz: f32) -> f32 {
    (-tz).atan2(tx).to_degrees()
}

/// Mainline heading at world Z as Godot `rotation.y` degrees (about -90 for this route).
#[inline]
pub fn yaw_deg_at_z(z: f32) -> f32 {
    let (tx, tz) = centerline_tangent(z);
    yaw_deg_for_tangent(tx, tz)
}

/// World-space center of the mainline at Z (x from [`centerline_x`], z unchanged).
#[inline]
pub fn centerline_point(z: f32) -> (f32, f32) {
    (centerline_x(z), z)
}

/// Build all cars of one consist in `car_index` order, wherever they fall.
///
/// Tracks and trains are both sampled from the same [`centerline_x`] function, so every car
/// center lies exactly on the mainline (`|x - rail_center_x(z)| == 0`, no lateral offset).
/// This is O(car count) and is useful for bootstrap summaries and tests.
pub fn consist_cars(seed: u64, spec: &ConsistSpec) -> Vec<RailItem> {
    let gen = WorldGenerator::new(seed);
    consist_cars_with(&gen, spec)
}

fn consist_cars_with(gen: &WorldGenerator, spec: &ConsistSpec) -> Vec<RailItem> {
    let total = spec.car_count();
    let mut out = Vec::with_capacity(total as usize);
    for index in 0..total {
        let z = spec.loco_z + index as f32 * CAR_PITCH_M;
        let x = centerline_x(z);
        let y = gen.sample_height(RAIL_FACE, x, z);
        let is_loco = index == 0;
        out.push(RailItem {
            kind: if is_loco { KIND_LOCO } else { KIND_WAGON }.to_string(),
            x,
            y,
            z,
            yaw_deg: yaw_deg_at_z(z),
            length: if is_loco {
                LOCOMOTIVE_LENGTH_M
            } else {
                WAGON_LENGTH_M
            },
            consist_id: spec.id.to_string(),
            car_index: index as i32,
            car_count: total as i32,
        });
    }
    out
}

/// World-space Z of global track sample `k`: `MAINLINE_Z_MIN + TRACK_GRID_PHASE_M + k*step`.
#[inline]
pub fn track_center_z(k: i64) -> f32 {
    MAINLINE_Z_MIN + TRACK_GRID_PHASE_M + k as f32 * TRACK_SAMPLE_STEP_M
}

/// Largest track sample index; `z = track_center_z(k)`.
#[inline]
fn max_track_index() -> i64 {
    ((MAINLINE_Z_MAX - MAINLINE_Z_MIN - TRACK_GRID_PHASE_M) / TRACK_SAMPLE_STEP_M).floor() as i64
}

/// Inclusive `(first, last)` world-Z of mainline track centers (`-2047.05, 4399.65`).
#[inline]
pub fn mainline_track_center_z_range() -> (f32, f32) {
    (track_center_z(0), track_center_z(max_track_index()))
}

/// Number of mainline track segments generated over the declared range (3394).
#[inline]
pub fn mainline_track_center_count() -> usize {
    (max_track_index() + 1) as usize
}

/// Inclusive range of global sample indices that can possibly belong to `coord`.
/// Deliberately a superset; exact ownership is checked with [`ChunkCoord::from_world`].
fn candidate_track_indices(coord: ChunkCoord) -> (i64, i64) {
    let (_, oz) = coord.world_origin();
    let grid_start = MAINLINE_Z_MIN + TRACK_GRID_PHASE_M;
    let lo = (((oz - grid_start) / TRACK_SAMPLE_STEP_M).floor() as i64 - 1).max(0);
    let hi = (((oz + CHUNK_WORLD_SIZE - grid_start) / TRACK_SAMPLE_STEP_M).ceil() as i64 + 1)
        .min(max_track_index());
    (lo, hi)
}

#[inline]
fn chunk_of(x: f32, z: f32) -> ChunkCoord {
    ChunkCoord::from_world(RAIL_FACE, x, z)
}

/// True when `coord` can contain at least one track center or train car center.
/// Pure AABB culling, used as a cheap early-out in [`rail_for_chunk`].
#[inline]
pub fn chunk_may_contain_rail(coord: ChunkCoord) -> bool {
    if coord.face != RAIL_FACE {
        return false;
    }
    let (ox, oz) = coord.world_origin();
    let (cx_overlaps, cz_overlaps) = (
        ox + CHUNK_WORLD_SIZE > MAINLINE_X_MIN && ox <= MAINLINE_X_MAX,
        oz + CHUNK_WORLD_SIZE > MAINLINE_Z_MIN && oz <= MAINLINE_Z_MAX,
    );
    cx_overlaps && cz_overlaps
}

/// Serializable rail/train scene for one chunk (world-space coordinates; see module docs).
///
/// `coord.face` must be [`RAIL_FACE`] (`Innangaard`) to receive items; every other face
/// returns an empty [`RailChunk`]. Items are ordered: track segments ascending in `z`, then
/// train cars in [`CONSISTS`] order (ascending `car_index` within a consist). No item is
/// duplicated across chunks: an item is emitted only by `ChunkCoord::from_world(face, x, z)`.
pub fn rail_for_chunk(seed: u64, coord: ChunkCoord) -> RailChunk {
    let mut chunk = RailChunk::default();
    if !chunk_may_contain_rail(coord) {
        return chunk;
    }

    let gen = WorldGenerator::new(seed);

    // --- Mainline track segments -------------------------------------------------------
    let (k_lo, k_hi) = candidate_track_indices(coord);
    for k in k_lo..=k_hi {
        let z = track_center_z(k);
        let x = centerline_x(z);
        if chunk_of(x, z) != coord {
            continue;
        }
        let y = gen.sample_height(RAIL_FACE, x, z);
        chunk.items.push(RailItem {
            kind: KIND_TRACK.to_string(),
            x,
            y,
            z,
            yaw_deg: yaw_deg_at_z(z),
            length: TRACK_SEGMENT_LENGTH_M,
            consist_id: String::new(),
            car_index: -1,
            car_count: 0,
        });
        chunk.track_count += 1;
    }

    // --- Coupled train consists --------------------------------------------------------
    let (_, oz) = coord.world_origin();
    let oz_end = oz + CHUNK_WORLD_SIZE;
    for spec in CONSISTS {
        // Only sample cars for chunks overlapping the consist's center range (+ margin).
        let first_z = spec.loco_z;
        let last_z = spec.last_car_z();
        if oz_end <= first_z || oz > last_z {
            continue;
        }
        let cars = consist_cars_with(&gen, spec);
        let mut any = false;
        for car in cars {
            if chunk_of(car.x, car.z) != coord {
                continue;
            }
            chunk.items.push(car);
            chunk.train_count += 1;
            any = true;
        }
        if any {
            chunk.consist_ids.push(spec.id.to_string());
        }
    }

    chunk
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PropKind, CHUNK_WORLD_SIZE};
    use std::collections::{BTreeMap, BTreeSet};

    /// Default world seed used by the server and the rest of worldgen's tests.
    const SEED: u64 = 4_207_374;

    /// Chunk rows covered by this test corridor: z in -704..128. This includes the whole
    /// Lower Third (z -680..-44), the near-quarter consist, and the yard consist (z 16..41).
    const CORRIDOR_CY_MIN: i32 = -22;
    const CORRIDOR_CY_MAX: i32 = 3;
    /// Mainline x lives in chunks cx 1 (and possibly 2 for a center exactly on x=64).
    const CORRIDOR_CX_MIN: i32 = 0;
    const CORRIDOR_CX_MAX: i32 = 3;

    fn corridor_chunks() -> Vec<ChunkCoord> {
        let mut out = Vec::new();
        for cy in CORRIDOR_CY_MIN..=CORRIDOR_CY_MAX {
            for cx in CORRIDOR_CX_MIN..=CORRIDOR_CX_MAX {
                out.push(ChunkCoord::new(RAIL_FACE, cx, cy));
            }
        }
        out
    }

    fn corridor_items(seed: u64) -> Vec<(ChunkCoord, RailItem)> {
        let mut out = Vec::new();
        for coord in corridor_chunks() {
            for item in rail_for_chunk(seed, coord).items {
                out.push((coord, item));
            }
        }
        out
    }

    fn track_only(seed: u64) -> Vec<RailItem> {
        corridor_items(seed)
            .into_iter()
            .map(|(_, item)| item)
            .filter(|item| item.kind == KIND_TRACK)
            .collect()
    }

    fn angle_diff_deg(a: f32, b: f32) -> f32 {
        let mut d = (a - b) % 360.0;
        if d > 180.0 {
            d -= 360.0;
        } else if d < -180.0 {
            d += 360.0;
        }
        d.abs()
    }

    fn heading_from_chord(a: &RailItem, b: &RailItem) -> f32 {
        yaw_deg_for_tangent(b.x - a.x, b.z - a.z)
    }

    fn assert_serde<T: serde::Serialize + for<'de> serde::Deserialize<'de>>() {}

    #[test]
    fn rail_chunk_and_item_are_serializable() {
        assert_serde::<RailChunk>();
        assert_serde::<RailItem>();
        // Default gives an empty, valid scene (used for non-rail faces and empty chunks).
        let empty = RailChunk::default();
        assert!(empty.items.is_empty());
        assert_eq!(empty.track_count, 0);
        assert_eq!(empty.train_count, 0);
        assert!(empty.consist_ids.is_empty());
    }

    #[test]
    fn yaw_convention_maps_local_x_onto_route_tangent() {
        // Godot Y-rotation convention: (1,0,0) -> (cos yaw, 0, -sin yaw).
        for z in [-2048.0_f32, -680.0, -324.3, -140.0, 0.0, 16.0, 123.4, 1200.0, 4400.0] {
            let yaw = yaw_deg_at_z(z);
            let yaw_rad = yaw.to_radians();
            let mapped = (yaw_rad.cos(), -yaw_rad.sin());
            let (tx, tz) = centerline_tangent(z);
            assert!(
                (mapped.0 - tx).abs() < 1e-5 && (mapped.1 - tz).abs() < 1e-5,
                "yaw {yaw} at z={z} maps local +X to {mapped:?}, expected tangent ({tx}, {tz})"
            );
            // The mainline runs north-ish, so its yaw is near -90 deg (never the old 0 deg).
            assert!(yaw > -100.0 && yaw < -80.0, "unexpected mainline yaw {yaw} at z={z}");
        }
        // At z=-140 the route is leaning slightly east, so its heading is about -89.27 deg.
        assert!((yaw_deg_at_z(-140.0) - (-89.27)).abs() < 0.1);
    }

    #[test]
    fn analytic_tangent_matches_centerline_derivative() {
        for z in [-2000.0_f32, -680.0, -140.0, 0.0, 50.0, 900.0, 4300.0] {
            // Large enough that f32 cancellation in rail_center_x does not dominate the
            // finite difference, small enough that the truncation error is negligible.
            let h = 0.5_f32;
            let finite = (centerline_x(z + h) - centerline_x(z - h)) / (2.0 * h);
            let analytic = centerline_dx_dz(z);
            assert!(
                (finite - analytic).abs() < 1e-4,
                "derivative mismatch at z={z}: finite={finite}, analytic={analytic}"
            );
            let (tx, tz) = centerline_tangent(z);
            let expected_norm = (finite * finite + 1.0).sqrt();
            assert!((tx - finite / expected_norm).abs() < 1e-4);
            assert!((tz - 1.0 / expected_norm).abs() < 1e-4);
            // Tangent points toward +z.
            assert!(tz > 0.99);
        }
    }

    #[test]
    fn track_centers_follow_centerline_and_are_continuous() {
        let gen = WorldGenerator::new(SEED);
        let mut tracks = track_only(SEED);
        tracks.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap());
        assert!(tracks.len() > 400, "expected a long continuous mainline, got {}", tracks.len());

        for item in &tracks {
            assert_eq!(item.kind, KIND_TRACK);
            assert_eq!(item.consist_id, "");
            assert_eq!(item.car_index, -1);
            assert_eq!(item.car_count, 0);
            assert_eq!(item.length, TRACK_SEGMENT_LENGTH_M);
            assert!((item.x - centerline_x(item.z)).abs() < 1e-5, "track x off centerline");
            let expected_y = gen.sample_height(RAIL_FACE, item.x, item.z);
            assert!(
                (item.y - expected_y).abs() < 1e-4,
                "track y={} != sample_height {} at z={}",
                item.y,
                expected_y,
                item.z
            );
            // yaw equals the exact tangent yaw at the center (re-checked via tangent mapping).
            let yaw = item.yaw_deg.to_radians();
            let (tx, tz) = centerline_tangent(item.z);
            assert!((yaw.cos() - tx).abs() < 1e-5 && (-yaw.sin() - tz).abs() < 1e-5);
            // Every center sits on the global 1.9 m sample grid (phased by half a step).
            let grid_pos =
                (item.z - MAINLINE_Z_MIN - TRACK_GRID_PHASE_M) / TRACK_SAMPLE_STEP_M;
            assert!((grid_pos - grid_pos.round()).abs() < 1e-3, "off-grid track z={}", item.z);
        }

        for pair in tracks.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let dz = b.z - a.z;
            let dx = b.x - a.x;
            let chord = (dx * dx + dz * dz).sqrt();
            assert!(dz > 0.0, "track centers must ascend in z");
            assert!(
                chord <= 2.2 && chord > 1.8,
                "adjacent track centers {:.3} m apart at z={}..{}",
                chord,
                a.z,
                b.z
            );
            assert!(
                (dz - TRACK_SAMPLE_STEP_M).abs() < 0.01,
                "track z spacing {} != {}",
                dz,
                TRACK_SAMPLE_STEP_M
            );
            // Segments overlap so the rendered rail cannot gap at the joint.
            assert!(chord < TRACK_SEGMENT_LENGTH_M, "track centers do not overlap");
            // Heading follows the tangent/chord: chord yaw agrees with both endpoint yaws.
            let chord_yaw = heading_from_chord(a, b);
            assert!(
                angle_diff_deg(chord_yaw, a.yaw_deg) < 0.1,
                "chord yaw {chord_yaw} vs center yaw {} at z={}",
                a.yaw_deg,
                a.z
            );
            assert!(angle_diff_deg(chord_yaw, b.yaw_deg) < 0.1);
            // Smoothness: heading changes only a few hundredths of a degree per 1.9 m.
            assert!(
                angle_diff_deg(a.yaw_deg, b.yaw_deg) < 0.05,
                "heading kink between z={} and z={}",
                a.z,
                b.z
            );
            // Terrain-following base height is continuous between samples.
            assert!(
                (b.y - a.y).abs() < 0.1,
                "track base height jumps {:.3} m at z={}",
                b.y - a.y,
                b.z
            );
            // The chord's midpoint lies on the analytic centerline (smooth curved polyline).
            let mid_z = 0.5 * (a.z + b.z);
            let mid_dx = 0.5 * (a.x + b.x) - centerline_x(mid_z);
            assert!(mid_dx.abs() < 1e-3, "chord midpoint off centerline by {mid_dx}");
        }
    }

    #[test]
    fn track_segments_hinge_and_align_across_chunk_seams() {
        let mut seams_checked = 0;
        for cy in CORRIDOR_CY_MIN..CORRIDOR_CY_MAX {
            let south = ChunkCoord::new(RAIL_FACE, 1, cy);
            let north = ChunkCoord::new(RAIL_FACE, 1, cy + 1);
            let a = rail_for_chunk(SEED, south);
            let b = rail_for_chunk(SEED, north);
            let a_tracks: Vec<&RailItem> = a.items.iter().filter(|i| i.kind == KIND_TRACK).collect();
            let b_tracks: Vec<&RailItem> = b.items.iter().filter(|i| i.kind == KIND_TRACK).collect();
            assert!(!a_tracks.is_empty(), "chunk {south:?} has no track");
            assert!(!b_tracks.is_empty(), "chunk {north:?} has no track");
            // All mainline centers are strictly inside chunk column cx == 1 (the phased grid
            // keeps the rail's eastern extreme off the x=64 chunk boundary).
            assert!(a_tracks.iter().all(|i| i.x < 64.0));
            assert!(b_tracks.iter().all(|i| i.x < 64.0));

            let boundary_z = (cy + 1) as f32 * CHUNK_WORLD_SIZE;
            let (last, first) = (a_tracks[a_tracks.len() - 1], b_tracks[0]);

            // Ownership and half-open seam placement: south's last is strictly below the
            // boundary, north's first is at/above it.
            assert_eq!(chunk_of(last.x, last.z), south);
            assert_eq!(chunk_of(first.x, first.z), north);
            assert!(last.z < boundary_z && first.z >= boundary_z);
            // Both centers hug the seam closely enough that the overlapping geometry crosses it.
            assert!(last.z > boundary_z - 2.2, "last south track too far from seam");
            assert!(first.z < boundary_z + 2.2, "first north track too far from seam");

            // No gap: the centers across the seam are one normal sample step apart.
            let dz = first.z - last.z;
            let dx = first.x - last.x;
            let chord = (dx * dx + dz * dz).sqrt();
            assert!(chord <= 2.2 && chord > 1.8, "gap across seam {cy}: {chord} m");
            assert!((dz - TRACK_SAMPLE_STEP_M).abs() < 0.01);

            // Heading matches the chord across the seam, so the join is not kinked.
            let chord_yaw = heading_from_chord(last, first);
            assert!(angle_diff_deg(chord_yaw, last.yaw_deg) < 0.1);
            assert!(angle_diff_deg(chord_yaw, first.yaw_deg) < 0.1);

            // Projected onto z, the two segments actually overlap across the boundary.
            let tz_a = centerline_tangent(last.z).1;
            let tz_b = centerline_tangent(first.z).1;
            let tip_a = last.z + 0.5 * last.length * tz_a;
            let tip_b = first.z - 0.5 * first.length * tz_b;
            let overlap = tip_a - tip_b;
            assert!(
                overlap > 0.25 && overlap < 0.35,
                "seam {cy}: track overlap {overlap} m (expected ~0.3)"
            );
            // Because the pair overlaps, at least one of the two segments must cross the
            // boundary; together they cover the seam with no gap.
            assert!(
                tip_a >= boundary_z || tip_b <= boundary_z,
                "seam {cy}: neither track segment reaches the chunk boundary"
            );
            assert!(tip_a > tip_b, "seam {cy}: segments do not overlap");

            // Extrapolating either segment's tangent to the boundary lands on the centerline.
            let extrapolate = |item: &RailItem, to_z: f32| {
                let (tx, tz) = centerline_tangent(item.z);
                item.x + (tx / tz) * (to_z - item.z)
            };
            let x_at_boundary = centerline_x(boundary_z);
            assert!(
                (extrapolate(last, boundary_z) - x_at_boundary).abs() < 0.002,
                "south seam extrapolation misses centerline at z={boundary_z}"
            );
            assert!(
                (extrapolate(first, boundary_z) - x_at_boundary).abs() < 0.002,
                "north seam extrapolation misses centerline at z={boundary_z}"
            );
            // The two extrapolations agree with each other to within 4 mm at the seam.
            assert!(
                (extrapolate(last, boundary_z) - extrapolate(first, boundary_z)).abs() < 0.004,
                "seam {cy}: tracks do not line up"
            );
            seams_checked += 1;
        }
        assert!(seams_checked >= 20);
    }

    #[test]
    fn track_centers_belong_to_exactly_one_chunk() {
        // Corridor: every center appears once, owned by the chunk that contains it.
        let mut seen: BTreeMap<i64, ChunkCoord> = BTreeMap::new();
        for (coord, item) in corridor_items(SEED) {
            assert_eq!(
                chunk_of(item.x, item.z),
                coord,
                "item {item:?} listed in chunk {coord:?} that does not contain its center"
            );
            if item.kind == KIND_TRACK {
                assert!(chunk_may_contain_rail(coord));
                let key = (item.z * 1000.0).round() as i64;
                assert!(
                    seen.insert(key, coord).is_none(),
                    "duplicate track segment at z={} across chunks",
                    item.z
                );
            }
        }
        assert!(seen.len() > 400);
        // The corridor contains consecutive grid samples only (no hidden drop-outs).
        let keys: Vec<i64> = seen.keys().copied().collect();
        for pair in keys.windows(2) {
            let delta = (pair[1] - pair[0]) as f32 / 1000.0;
            assert!((delta - TRACK_SAMPLE_STEP_M).abs() < 0.002, "track sample missing: {delta}");
        }

        // Every track grid sample over the whole declared mainline lands in exactly one of
        // the chunks that claim to overlap the rail corridor. This is the full-mainline
        // uniqueness/exhaustiveness check; per-chunk calls are cheap and independent.
        let mut full_tracks: BTreeMap<i64, ChunkCoord> = BTreeMap::new();
        let mut full_cars: BTreeMap<(String, i32), ChunkCoord> = BTreeMap::new();
        let mut calls = 0usize;
        for cy in -65..=138 {
            for cx in [1, 2] {
                let coord = ChunkCoord::new(RAIL_FACE, cx, cy);
                if !chunk_may_contain_rail(coord) {
                    continue;
                }
                calls += 1;
                let chunk = rail_for_chunk(SEED, coord);
                assert_eq!(
                    chunk.items.len(),
                    chunk.track_count as usize + chunk.train_count as usize
                );
                assert_eq!(
                    chunk.track_count as usize,
                    chunk.items.iter().filter(|i| i.kind == KIND_TRACK).count()
                );
                assert_eq!(
                    chunk.train_count as usize,
                    chunk.items.iter().filter(|i| i.kind != KIND_TRACK).count()
                );
                assert!(!chunk.consist_ids.iter().any(|id| id.is_empty()));
                for item in &chunk.items {
                    assert_eq!(chunk_of(item.x, item.z), coord);
                    assert!(
                        (item.x - centerline_x(item.z)).abs() < 1e-5,
                        "rail item off centerline"
                    );
                    let key = (item.z * 1000.0).round() as i64;
                    if item.kind == KIND_TRACK {
                        assert!(
                            full_tracks.insert(key, coord).is_none(),
                            "duplicate track center at z={} across chunks",
                            item.z
                        );
                    } else {
                        let train_key = (item.consist_id.clone(), item.car_index);
                        assert!(
                            full_cars.insert(train_key, coord).is_none(),
                            "duplicate train car {:?} across chunks",
                            (item.consist_id.clone(), item.car_index)
                        );
                    }
                }
            }
        }
        assert!(calls > 200, "expected to visit most mainline chunks, visited {calls}");
        let expected_track_samples = (max_track_index() + 1) as usize;
        assert_eq!(
            full_tracks.len(),
            expected_track_samples,
            "track sample count mismatch: chunks hold {}, grid has {expected_track_samples}",
            full_tracks.len()
        );
        // Track centers cover the declared range end to end (no missing tail).
        assert_eq!(
            *full_tracks.keys().next().unwrap(),
            (track_center_z(0) * 1000.0).round() as i64
        );
        let expected_last_z = track_center_z(max_track_index());
        assert_eq!(*full_tracks.keys().next_back().unwrap(), (expected_last_z * 1000.0).round() as i64);
        assert!(track_center_z(0) > MAINLINE_Z_MIN && track_center_z(0) < MAINLINE_Z_MIN + 2.0);
        assert!(expected_last_z < MAINLINE_Z_MAX);
        // Every mainline center lives in the cx == 1 column; cx == 2 and others are empty.
        assert!(full_tracks.values().all(|c| c.cx == 1));
        for (cx, cy) in [(0, -65), (0, -5), (2, -65), (2, 0), (2, 138), (3, -5), (4, 50)] {
            assert!(
                rail_for_chunk(SEED, ChunkCoord::new(RAIL_FACE, cx, cy)).items.is_empty(),
                "unexpected rails in chunk column cx={cx}"
            );
        }
        // Every car of both consists is exported by exactly one chunk somewhere on the line.
        let expected_cars: usize = CONSISTS.iter().map(|s| s.car_count() as usize).sum();
        assert_eq!(full_cars.len(), expected_cars);

        // Chunks outside the mainline's x/z footprint are empty for rail.
        assert!(rail_for_chunk(SEED, ChunkCoord::new(RAIL_FACE, 0, -5)).items.is_empty());
        assert!(rail_for_chunk(SEED, ChunkCoord::new(RAIL_FACE, 3, -5)).items.is_empty());
        assert!(rail_for_chunk(SEED, ChunkCoord::new(RAIL_FACE, 1, -65)).items.is_empty());
        assert!(rail_for_chunk(SEED, ChunkCoord::new(RAIL_FACE, 1, 138)).items.is_empty());
        // Non-Innangaard faces never receive rail items.
        for face in [Face::Chasma, Face::Perata, Face::Neder] {
            for cx in [-1, 0, 1, 2] {
                assert!(rail_for_chunk(SEED, ChunkCoord::new(face, cx, -5)).items.is_empty());
            }
        }
    }

    #[test]
    fn trains_are_coherent_coupled_consists() {
        let gen = WorldGenerator::new(SEED);
        let specs = train_consists();
        assert!(specs.len() >= 2, "expected at least two consists");
        let mut ids = BTreeSet::new();
        let mut all_cars: Vec<RailItem> = Vec::new();
        let mut total_cars = 0usize;

        for spec in specs {
            assert!(ids.insert(spec.id), "duplicate consist id {}", spec.id);
            let cars = consist_cars(SEED, spec);
            let total = spec.car_count() as usize;
            assert_eq!(cars.len(), total);
            assert!(total >= 3, "consist {} is implausibly short", spec.id);
            total_cars += total;

            let mut prev: Option<&RailItem> = None;
            for (i, car) in cars.iter().enumerate() {
                assert_eq!(car.consist_id, spec.id);
                assert_eq!(car.car_index, i as i32);
                assert_eq!(car.car_count, total as i32);
                assert_eq!(
                    car.kind,
                    if i == 0 { KIND_LOCO } else { KIND_WAGON },
                    "car {i} of {} has wrong kind",
                    spec.id
                );
                assert_eq!(
                    car.length,
                    if i == 0 { LOCOMOTIVE_LENGTH_M } else { WAGON_LENGTH_M }
                );
                // Every car is on the same mainline centerline: no sideways offset, no
                // parallel track, exact tangent yaw, base height sampled at the center.
                assert!(
                    (car.x - centerline_x(car.z)).abs() < 1e-5,
                    "car {i} of {} is off the centerline (x={}, rail x={})",
                    spec.id,
                    car.x,
                    centerline_x(car.z)
                );
                assert!(
                    (car.x - centerline_x(car.z)).abs() < 1e-2,
                    "car must sit on centerline within cm"
                );
                let expected_y = gen.sample_height(RAIL_FACE, car.x, car.z);
                assert!((car.y - expected_y).abs() < 1e-4, "car base height off terrain");
                assert!(
                    (car.yaw_deg - yaw_deg_at_z(car.z)).abs() < 1e-4,
                    "car yaw does not follow the tangent"
                );
                // Cars advance in order along +z on the 8.2 m pitch.
                let expected_z = spec.loco_z + i as f32 * CAR_PITCH_M;
                assert!(
                    (car.z - expected_z).abs() < 1e-4,
                    "car {i} z={} expected {expected_z}",
                    car.z
                );

                if let Some(p) = prev {
                    let dist = ((car.x - p.x).powi(2) + (car.z - p.z).powi(2)).sqrt();
                    // Center-to-center pitch = car length + coupler gap (8.2 m); the tiny
                    // excess over 8.2 is the arc/chord difference on the gentle curve.
                    assert!(
                        (dist - CAR_PITCH_M).abs() < 0.02,
                        "consist {} car {}..{} pitch {dist} != {CAR_PITCH_M}",
                        spec.id,
                        i - 1,
                        i
                    );
                    let gap = dist - 0.5 * (p.length + car.length);
                    assert!(
                        (0.55..=0.81).contains(&gap),
                        "consist {} car {}..{} body gap {gap} m is not a tight coupler",
                        spec.id,
                        i - 1,
                        i
                    );
                    // No overlap: clear distance between body ends is positive and the
                    // center spacing is at least the longer body length.
                    assert!(gap > 0.0, "cars overlap in {}", spec.id);
                    assert!(
                        dist >= p.length.max(car.length) - 1e-3,
                        "cars overlap along local X in {}",
                        spec.id
                    );
                    // Coupled cars share the route heading: heading change per car is tiny
                    // and the chord heading matches both car yaws.
                    let chord_yaw = heading_from_chord(p, car);
                    assert!(angle_diff_deg(chord_yaw, p.yaw_deg) < 0.1);
                    assert!(angle_diff_deg(chord_yaw, car.yaw_deg) < 0.1);
                    assert!(angle_diff_deg(p.yaw_deg, car.yaw_deg) < 0.1);
                }
                prev = Some(car);
            }
            all_cars.extend(cars);
        }
        assert_eq!(all_cars.len(), total_cars);

        // Different consists never overlap or share cars.
        for (i, a) in all_cars.iter().enumerate() {
            for b in all_cars.iter().skip(i + 1) {
                let same_consist = a.consist_id == b.consist_id;
                let dist = ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt();
                if same_consist {
                    // All cars within a consist are distinct (pitch > 0).
                    assert!(dist > 0.1);
                } else {
                    let needed = 0.5 * (a.length + b.length) + 1.0;
                    assert!(
                        dist > needed,
                        "consists {} and {} overlap: cars {dist} m apart (need {needed})",
                        a.consist_id,
                        b.consist_id
                    );
                }
            }
        }
    }

    #[test]
    fn near_quarter_and_yard_consists_are_placed_and_chunked() {
        let specs = train_consists();
        let near_spec = specs
            .iter()
            .find(|s| s.id == NEAR_QUARTER_CONSIST_ID)
            .expect("near-quarter consist definition");
        let near = consist_cars(SEED, near_spec);
        assert!(
            (4..=5).contains(&near.len()),
            "near-quarter consist must have 4-5 cars, got {}",
            near.len()
        );
        assert_eq!(near_spec.role, "freight");
        assert_eq!(near[0].kind, KIND_LOCO);
        assert!(near[1..].iter().all(|c| c.kind == KIND_WAGON));

        // The whole near-quarter train sits just east of the Lower Third slums
        // (which spans x -145..40, z -680..-44) and close to the (-40, -140) spawn.
        let spawn = (-40.0_f32, -140.0_f32);
        let mut nearest = f32::INFINITY;
        for car in &near {
            assert!(car.x > 60.0 && car.x < 66.0, "near-quarter train x={} is not at rail x~63", car.x);
            assert!(car.z > -180.0 && car.z <= -100.0, "near-quarter train z={} out of range", car.z);
            // Outside the Lower Third building footprint (east of x=40).
            assert!(
                !((-145.0..=40.0).contains(&car.x) && (-680.0..=-44.0).contains(&car.z)),
                "near-quarter train car {car:?} intrudes into the Lower Third footprint"
            );
            assert!(car.z > -680.0 && car.z < -44.0, "consist should run alongside Lower Third");
            let d = ((car.x - spawn.0).powi(2) + (car.z - spawn.1).powi(2)).sqrt();
            nearest = nearest.min(d);
        }
        assert!(
            nearest < 150.0,
            "nearest near-quarter car is {nearest} m from the (-40,-140) spawn"
        );
        // Center x/z range for screenshots: ~62.84..63.26, -158..-125.2.
        let xmin = near.iter().map(|c| c.x).fold(f32::INFINITY, f32::min);
        let xmax = near.iter().map(|c| c.x).fold(f32::NEG_INFINITY, f32::max);
        let zmin = near.iter().map(|c| c.z).fold(f32::INFINITY, f32::min);
        let zmax = near.iter().map(|c| c.z).fold(f32::NEG_INFINITY, f32::max);
        assert!((xmin - 62.84).abs() < 0.1 && (xmax - 63.26).abs() < 0.1, "near x range {xmin}..{xmax}");
        assert!((zmin - (-158.0)).abs() < 0.01 && (zmax - (-125.2)).abs() < 0.01, "near z range {zmin}..{zmax}");

        // At least one further consist sits at the yard/station (z 8..60, rail x ~63.9).
        let yard = specs
            .iter()
            .filter(|s| s.id != NEAR_QUARTER_CONSIST_ID)
            .find(|s| {
                let cars = consist_cars(SEED, s);
                !cars.is_empty()
                    && cars.iter().all(|c| c.z > 8.0 && c.z < 60.0 && c.x > 60.0 && c.x < 66.0)
            })
            .expect("expected a second consist at the VEGAB rail yard/station");
        assert_eq!(yard.id, YARD_CONSIST_ID);
        let yard_cars = consist_cars(SEED, yard);
        assert_eq!(yard_cars.len(), 4);
        assert_eq!(yard_cars[0].kind, KIND_LOCO);
        assert!((yard_cars[0].z - 16.0).abs() < 0.01);

        // Chunk emission: every car is listed in exactly the chunk containing its center,
        // in all-car form (no omissions/duplicates), and its chunks also hold mainline track.
        let mut expected: BTreeMap<(String, i32), RailItem> = BTreeMap::new();
        for spec in specs {
            for car in consist_cars(SEED, spec) {
                assert!(expected.insert((car.consist_id.clone(), car.car_index), car).is_none());
            }
        }
        let mut touched: BTreeSet<ChunkCoord> = BTreeSet::new();
        for car in expected.values() {
            touched.insert(chunk_of(car.x, car.z));
        }
        let mut seen: BTreeMap<(String, i32), RailItem> = BTreeMap::new();
        for coord in &touched {
            let chunk = rail_for_chunk(SEED, *coord);
            assert!(
                chunk.track_count > 0,
                "train chunk {coord:?} has no mainline track to sit on"
            );
            assert_eq!(
                chunk.items.len(),
                chunk.track_count as usize + chunk.train_count as usize
            );
            for item in chunk.items.iter().filter(|i| i.kind != KIND_TRACK) {
                assert_eq!(
                    chunk_of(item.x, item.z),
                    *coord,
                    "train car emitted in wrong chunk {coord:?}"
                );
                assert!(
                    seen.insert((item.consist_id.clone(), item.car_index), item.clone()).is_none(),
                    "train car emitted in more than one chunk"
                );
            }
        }
        assert_eq!(seen.len(), expected.len(), "some train cars were not emitted by any chunk");
        for (key, car) in &expected {
            let emitted = seen.get(key).unwrap_or_else(|| panic!("missing car {key:?}"));
            assert_eq!(emitted, car);
        }
        for coord in &touched {
            let chunk = rail_for_chunk(SEED, *coord);
            for id in &chunk.consist_ids {
                assert!(chunk.items.iter().any(|i| i.consist_id == *id));
            }
        }

        // Near-quarter chunk breakdown: chunk (1,-5) and (1,-4) hold all 5 cars, with mainline
        // track, and no other chunk in the corridor reports the near-quarter consist.
        let chunk_a = ChunkCoord::new(RAIL_FACE, 1, -5);
        let chunk_b = ChunkCoord::new(RAIL_FACE, 1, -4);
        let mut near_in_chunks = 0usize;
        for coord in corridor_chunks() {
            let chunk = rail_for_chunk(SEED, coord);
            let count = chunk
                .items
                .iter()
                .filter(|i| i.consist_id == NEAR_QUARTER_CONSIST_ID)
                .count();
            if coord == chunk_a || coord == chunk_b {
                assert!(count > 0, "expected near-quarter cars in {coord:?}");
                assert!(chunk.consist_ids.iter().any(|id| id == NEAR_QUARTER_CONSIST_ID));
            } else {
                assert_eq!(count, 0, "near-quarter car leaked into {coord:?}");
            }
            near_in_chunks += count;
        }
        assert_eq!(near_in_chunks, near.len());

        // Yard cars live in chunks (1,0) and (1,1).
        let yard_a = rail_for_chunk(SEED, ChunkCoord::new(RAIL_FACE, 1, 0));
        let yard_b = rail_for_chunk(SEED, ChunkCoord::new(RAIL_FACE, 1, 1));
        let yard_in_chunks = yard_a
            .items
            .iter()
            .chain(yard_b.items.iter())
            .filter(|i| i.consist_id == YARD_CONSIST_ID)
            .count();
        assert_eq!(yard_in_chunks, yard_cars.len());
    }

    #[test]
    fn rail_scene_is_deterministic_and_only_heights_depend_on_seed() {
        let coords = [
            ChunkCoord::new(RAIL_FACE, 1, -5),
            ChunkCoord::new(RAIL_FACE, 1, -4),
            ChunkCoord::new(RAIL_FACE, 1, 0),
            ChunkCoord::new(RAIL_FACE, 1, 1),
            ChunkCoord::new(RAIL_FACE, 1, -22),
            ChunkCoord::new(RAIL_FACE, 1, 3),
            ChunkCoord::new(RAIL_FACE, 2, -5),
        ];
        for coord in coords {
            let a = rail_for_chunk(SEED, coord);
            let b = rail_for_chunk(SEED, coord);
            assert_eq!(a, b, "rail_for_chunk is not deterministic for {coord:?}");
            let c = rail_for_chunk(SEED ^ 0xdead_beef, coord);
            assert_eq!(a.items.len(), c.items.len(), "seed changed scene item count");
            assert_eq!(a.track_count, c.track_count);
            assert_eq!(a.train_count, c.train_count);
            assert_eq!(a.consist_ids, c.consist_ids);
            for (x, y) in a.items.iter().zip(c.items.iter()) {
                assert_eq!(x.kind, y.kind);
                assert_eq!(x.consist_id, y.consist_id);
                assert_eq!(x.car_index, y.car_index);
                assert_eq!(x.car_count, y.car_count);
                assert_eq!(x.length, y.length);
                assert!((x.x - y.x).abs() < 1e-6, "x must not depend on seed");
                assert!((x.z - y.z).abs() < 1e-6, "z must not depend on seed");
                assert!((x.yaw_deg - y.yaw_deg).abs() < 1e-5, "yaw must not depend on seed");
            }
        }
    }

    #[test]
    fn legacy_rail_and_train_props_are_not_emitted() {
        let gen = WorldGenerator::new(SEED);
        // Rail corridor, yard and quarter chunks: legacy track/car props used to appear here.
        let sample: &[(i32, i32)] = &[
            (0, -5),
            (0, -4),
            (1, -6),
            (1, -5),
            (1, -4),
            (1, -3),
            (2, -5),
            (1, -1),
            (1, 0),
            (1, 1),
            (2, 0),
            (1, 2),
            (0, 1),
        ];
        let mut non_rail_props = 0usize;
        for &(cx, cy) in sample {
            let coord = ChunkCoord::new(RAIL_FACE, cx, cy);
            let chunk = gen.generate_chunk(coord);
            for p in &chunk.props {
                assert!(
                    p.kind != PropKind::RailTrackSegment,
                    "legacy RailTrackSegment prop emitted in {coord:?}"
                );
                assert!(
                    p.kind != PropKind::VegabTrainCar,
                    "legacy VegabTrainCar prop emitted in {coord:?}"
                );
                non_rail_props += 1;
            }
        }
        // The rail yard branch still emits its unrelated street lamps / barracks.
        assert!(
            non_rail_props > 0,
            "expected unrelated props to survive the legacy rail/train removal"
        );
    }
}
