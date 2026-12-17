//! Gravity-aware, deterministic hydrology for Tetra.
//!
//! The model is called `tetra-gravity-head-v1`. It builds one endorheic drainage
//! atlas per `(seed, face)` from the *real* pre-hydrology terrain generator and
//! `tetra_core::sample_tetra_gravity`, then refines the atlas to the 2 m chunk
//! vertex grid.
//!
//! # Effective hydraulic head
//!
//! On a face the apparent gravity has a horizontal pullback `pullback_xz`
//! (toward the face centroid, which is the low point of the face's gravity
//! well) and an apparent tilt. The gravitational potential per unit mass,
//! expressed in metres of head, is
//!
//! ```text
//! V(x, z) = -(pullback_x * x + pullback_z * z) / cos(tilt)     (outside the breach seam)
//! H(x, z) = terrain_height(x, z) + V(x, z)
//! ```
//!
//! Outside the Innangaard <-> Chasma breach seam this is algebraically
//! `|p|^2 / r_inscribed`: on perfectly flat ground `H` is a bowl whose minimum
//! is the face centroid, so flat ground drains toward the centroid and every
//! ridge sheds water away from itself. Inside the seam
//! `sample_tetra_gravity` suppresses the pullback (the excavated tunnel has
//! almost vertical local gravity). Using that zero directly would open a
//! multi-kilometre potential hole in the ridge, so hydrology uses the
//! analytic continuation `|p|^2 / r_inscribed` there: the effective head stays
//! continuous across the seam. The breach corridor is therefore a deep
//! topographic notch that drains toward the face's terminal basin rather than
//! a cross-face conduit (see `CROSS_FACE_ROUTING` below).
//!
//! # Routing
//!
//! 1. Sample `H` on a world-aligned 10 m atlas covering the whole face.
//! 2. Priority-flood from the face's global minimum computes the filled head
//!    `fill >= H`. Cells with `fill - H > LAKE_FILL_EPS` are lake beds.
//! 3. The terminal sink (the global minimum) is raised by
//!    `TERMINAL_LAKE_DEPTH_M` and the connected sub-level basin is flooded, so
//!    the major river ends in a real terminal lake instead of vanishing into a
//!    single point. Formal urban districts (Molstadt grid/plaza, The Peak,
//!    Asterholm, VEGAB rail yard, Fjellvik, Chasma compounds) are drained:
//!    lakes are suppressed there so buildings are not flooded, while the
//!    Lower Third slums' lowlands are allowed to pond.
//! 4. Non-lake cells route by D8 steepest descent of the effective head
//!    (ties fall back to the priority-flood parent, so the graph is acyclic).
//!    Drainage area accumulates in reverse flood order. Flow terminates at
//!    lakes: lakes are sinks, not pass-through cells.
//! 5. Coarse cells with drainage area >= `RIVER_MIN_AREA_M2` become directed
//!    river reaches. Each reach is a segment from the cell centre to its
//!    downstream cell with linearly interpolated head (strictly decreasing
//!    along the reach). Half-width and channel depth grow with the square root
//!    of drainage area.
//! 6. At the 2 m chunk vertex `(x, z)` the renderer-facing field is:
//!    - lakes: water surface head = bilinear interpolated lake fill; vertical
//!      surface = head - V(x,z); bed is carved only if needed to guarantee
//!      `LAKE_MIN_DEPTH_M`, so terrain noise makes natural deeper pools.
//!    - rivers: nearest reach within its half-width; surface head is the
//!      linearly interpolated coarse reach head; the bed is carved to the
//!      parabolic channel profile (deeper in natural dips).
//!    - dry: zeros.
//!
//! The water-surface effective head (`water_surface + V`) is what decreases
//! along `(flow_x, flow_z)`. Because gravity is tilted on a face, the
//! *vertical* water surface of a river approaching the gravity well can rise
//! toward the centroid even while its effective head falls; that is expected
//! for an equipotential surface in the apparent gravity field.
//!
//! # Approximations / limitations
//!
//! * Single-face, endorheic routing. Every face drains to its own terminal
//!   lake; edges are divides. The Innangaard<->Chasma breach corridor is not a
//!   cross-face conduit (`CROSS_FACE_ROUTING = false`) because the seam's
//!   suppressed-tilt potential discontinuity would otherwise become a
//!   multi-kilometre-deep artificial lake; the corridor is instead a
//!   topographic notch that drains inbound.
//! * The 10 m atlas is a coarse approximation of the 2 m terrain. Reach
//!   centre-lines follow 10 m D8 paths and are refined only by the 2 m channel
//!   profile/carving, not re-routed at 2 m. Fine 8 m terrain noise is treated
//!   as bed roughness/pools, exactly as a channel bathymetry would.
//! * The gravity potential is the exact face-plane potential implied by
//!   `sample_tetra_gravity` (no extra scaling), with the seam continuation
//!   described above. It is not a full 3D tetrahedral potential solver.
//! * Water is a static equilibrium model (no time evolution, evaporation or
//!   precipitation). It is intended to be authoritative terrain water data,
//!   not a transient fluid simulation.

use crate::districts::classify_district;
use crate::{DistrictKind, WorldGenerator};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};
use std::sync::{Arc, Mutex, OnceLock};
use tetra_core::{
    sample_tetra_gravity, ChunkCoord, Face, CHUNK_SIZE, TETRA_FACE_RADIUS_M, TILE_SIZE,
};

/// Stable water model identifier, mirrored in chunk `water.model` and the
/// bootstrap `hydrology.model` summary.
pub const WATER_MODEL: &str = "tetra-gravity-head-v1";
/// Vertices per side of the chunk heightfield/water grid (17 x 17 at 2 m).
pub const WATER_RESOLUTION: usize = CHUNK_SIZE + 1;
/// Whether the Innangaard <-> Chasma breach corridor routes water between
/// faces. Deliberately `false` in v1; see the module docs.
pub const CROSS_FACE_ROUTING: bool = false;

/// Atlas cell size in metres.
pub const ATLAS_CELL_M: f32 = 10.0;
const ATLAS_X_MIN: f32 = -10_400.0;
const ATLAS_Z_MIN: f32 = -6_000.0;
const ATLAS_COLS: usize = 2081;
const ATLAS_ROWS: usize = 1801;

const SEGMENT_CELL_M: f32 = 64.0;
const SEGMENT_BUCKET_COLS: usize = 326;
const SEGMENT_BUCKET_ROWS: usize = 282;

/// A depression must be at least this many metres of head below its spill
/// level to count as a lake cell rather than a damp hollow.
pub const LAKE_FILL_EPS_M: f32 = 0.03;
/// Flood the global sink by this much head to create a terminal lake at the
/// mouth of the face's main river.
pub const TERMINAL_LAKE_DEPTH_M: f32 = 1.25;
/// Minimum rendered depth inside a lake polygon (metres, vertical).
pub const LAKE_MIN_DEPTH_M: f32 = 0.07;
/// Bilinear lake-mask weight at/above which a 2 m vertex is lake.
pub const LAKE_MASK_MIN: f32 = 0.45;
/// Minimum upstream drainage area for a rendered river/stream.
pub const RIVER_MIN_AREA_M2: f32 = 400_000.0;
/// Minimum depth at which a sample is considered wet water (matches Godot's
/// ~0.04 m threshold with a small margin).
pub const WET_DEPTH_M: f32 = 0.04;
const RIVER_MIN_HALF_WIDTH_M: f32 = 1.8;
const RIVER_MAX_HALF_WIDTH_M: f32 = 8.5;
const RIVER_MIN_DEPTH_M: f32 = 0.35;
const RIVER_MAX_DEPTH_M: f32 = 2.2;
const RIVER_MIN_SPEED_MPS: f32 = 0.18;
const RIVER_MAX_SPEED_MPS: f32 = 2.6;
/// Radius at which a flowing river sample looks for a lower wet water-surface
/// head (2 m D8 refinement of the coarse reach tangent).
const FLOW_LOOKAHEAD_M: f32 = 1.0;
/// Man-made corridors whose graded rail/road bed should stay dry and uncarved.
/// Rail/road heights still come from `sample_height`; hydrology leaves those
/// cells untouched so trains/tracks keep their graded bed.
const PROTECT_RAIL_AND_ROAD: bool = true;

// ---------------------------------------------------------------------------
// Public water data types
// ---------------------------------------------------------------------------

/// What kind of water a sample belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaterKind {
    Dry,
    River,
    Lake,
}

/// Hydrology fields at one world position (chunk vertex or arbitrary probe).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaterSample {
    /// Vertical water depth above final terrain, metres, >= 0.
    pub depth: f32,
    /// Horizontal surface velocity x component, m/s (0 in lakes/dry).
    pub flow_x: f32,
    /// Horizontal surface velocity z component, m/s (0 in lakes/dry).
    pub flow_z: f32,
    /// Speed magnitude, m/s (0 in lakes/dry).
    pub speed: f32,
    /// Metres removed from the pre-hydrology terrain at this point (>= 0).
    pub carve: f32,
    /// Vertical elevation of the water surface (`final_terrain + depth`), NaN
    /// when dry.
    pub water_surface: f32,
    /// Effective hydraulic head of the water surface (`water_surface + V`),
    /// NaN when dry. This is the quantity that decreases along flow.
    pub effective_head: f32,
    pub kind: WaterKind,
}

impl WaterSample {
    pub const DRY: WaterSample = WaterSample {
        depth: 0.0,
        flow_x: 0.0,
        flow_z: 0.0,
        speed: 0.0,
        carve: 0.0,
        water_surface: f32::NAN,
        effective_head: f32::NAN,
        kind: WaterKind::Dry,
    };

    #[inline]
    pub fn is_wet(&self) -> bool {
        self.depth > WET_DEPTH_M
    }

    /// Whether this sample has a rendered flowing current.
    #[inline]
    pub fn is_flowing(&self) -> bool {
        self.kind == WaterKind::River && self.speed > 0.0 && self.depth > WET_DEPTH_M
    }
}

/// Additive per-chunk water payload; the gateway serializes this as the
/// top-level `water` object. Arrays are length 289 (`17 * 17`) and aligned to
/// the heightfield vertex grid, index `vz * 17 + vx`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkWater {
    pub model: String,
    pub resolution: usize,
    pub depth: Vec<f32>,
    pub flow_x: Vec<f32>,
    pub flow_z: Vec<f32>,
    pub speed: Vec<f32>,
}

impl ChunkWater {
    pub fn empty() -> Self {
        let n = WATER_RESOLUTION * WATER_RESOLUTION;
        Self {
            model: WATER_MODEL.to_string(),
            resolution: WATER_RESOLUTION,
            depth: vec![0.0; n],
            flow_x: vec![0.0; n],
            flow_z: vec![0.0; n],
            speed: vec![0.0; n],
        }
    }

    #[inline]
    pub fn index(vx: usize, vz: usize) -> usize {
        vz * WATER_RESOLUTION + vx
    }
}

/// A named hydrological feature for bootstrap screenshots and maps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HydrologyHotspot {
    pub name: String,
    /// `"river"`, `"stream"` or `"lake"`.
    pub kind: String,
    pub face: String,
    pub x: f32,
    pub z: f32,
}

/// Per-face atlas counts (10 m cells).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceHydrologyCounts {
    pub river_cells: usize,
    pub river_length_m: f32,
    pub lake_cells: usize,
    pub lake_area_m2: f32,
    pub max_lake_depth_m: f32,
    pub max_drainage_area_m2: f32,
    pub terminal_x: f32,
    pub terminal_z: f32,
}

/// Bootstrap `hydrology.counts`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HydrologyCounts {
    pub river_cells: usize,
    pub river_length_m: f32,
    pub lake_cells: usize,
    pub lake_area_m2: f32,
    pub faces: BTreeMap<String, FaceHydrologyCounts>,
}

/// Bootstrap `hydrology` summary. `model` and `resolution` mirror the chunk
/// payload; `counts` covers all four faces at atlas resolution; `hotspots`
/// are actual wet river/stream/lake sample points.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HydrologySummary {
    pub model: String,
    pub resolution: usize,
    pub counts: HydrologyCounts,
    pub hotspots: Vec<HydrologyHotspot>,
}

// ---------------------------------------------------------------------------
// Effective head helpers
// ---------------------------------------------------------------------------

/// Inradius used by the gravity model (`TETRA_FACE_RADIUS_M / sqrt(2)`).
#[inline]
fn inradius_m() -> f32 {
    TETRA_FACE_RADIUS_M / std::f32::consts::SQRT_2
}

/// Gravity potential in metres of effective head at `(face, x, z)`.
///
/// Outside the breach seam this uses the pullback and apparent tilt returned by
/// `sample_tetra_gravity`; inside the seam (where the sample's pullback is
/// zeroed) it uses the analytic continuation so `H = height + V` stays
/// continuous. See the module docs.
#[inline]
pub fn gravity_potential(face: Face, x: f32, z: f32) -> f32 {
    let g = sample_tetra_gravity(face, x, z);
    let r2 = x * x + z * z;
    if g.in_breach_seam || r2 < 1e-8 {
        r2 / inradius_m()
    } else {
        let c = g.apparent_slope_deg.to_radians().cos().max(0.05);
        -(g.pullback_xz.0 * x + g.pullback_xz.1 * z) / c
    }
}

/// Effective hydraulic head of the *pre-hydrology* terrain at a point:
/// `base_height(face, x, z) + gravity_potential(face, x, z)`.
pub fn base_effective_head(gen: &WorldGenerator, face: Face, x: f32, z: f32) -> f32 {
    gen.base_height(face, x, z) + gravity_potential(face, x, z)
}

/// Steepest-descent unit direction of the gravity-only effective head on a
/// perfectly flat plane at `(face, x, z)`: i.e. the horizontal pullback toward
/// the face centroid. Returns `(0, 0)` at the exact centroid. This is the
/// direction a flat, frictionless surface would drain; tests use it as the
/// gravity-only synthetic case.
pub fn gravity_drain_direction(face: Face, x: f32, z: f32) -> (f32, f32) {
    let eps = 2.0f32;
    let gx = (gravity_potential(face, x + eps, z) - gravity_potential(face, x - eps, z))
        / (2.0 * eps);
    let gz = (gravity_potential(face, x, z + eps) - gravity_potential(face, x, z - eps))
        / (2.0 * eps);
    let len = (gx * gx + gz * gz).sqrt();
    if len < 1e-9 {
        (0.0, 0.0)
    } else {
        (-gx / len, -gz / len)
    }
}

// ---------------------------------------------------------------------------
// Atlas storage / cache
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct RiverSegment {
    ax: f32,
    az: f32,
    bx: f32,
    bz: f32,
    inv_len2: f32,
    head_a: f32,
    head_b: f32,
    slope: f32,
    half_width: f32,
    depth_center: f32,
    acc_m2: f32,
}

#[derive(Debug, Clone, Copy)]
struct LakeBody {
    area_m2: f32,
    cells: usize,
    /// Deepest cell of the body: guaranteed to be wet lake water.
    x: f32,
    z: f32,
    max_depth_m: f32,
    inflow_m2: f32,
    terminal: bool,
}

#[derive(Debug, Clone, Copy)]
struct FaceHydrologyStats {
    river_cells: usize,
    river_length_m: f32,
    lake_cells: usize,
    lake_area_m2: f32,
    max_lake_depth_m: f32,
    max_drainage_area_m2: f32,
    terminal_x: f32,
    terminal_z: f32,
}

#[derive(Debug, Clone, Copy)]
struct RiverHit {
    head: f32,
    dir_x: f32,
    dir_z: f32,
    slope: f32,
    dist: f32,
    half_width: f32,
    depth_center: f32,
}

pub struct HydrologyAtlas {
    /// Filled head field: lake surface head on lake cells, base effective head
    /// on all other valid cells; NaN outside the face.
    fill: Vec<f32>,
    /// 1 for lake cells, 0 for non-lake valid cells (ignored where fill is NaN).
    lake: Vec<u8>,
    segments: Vec<RiverSegment>,
    /// Flat 64 m bucket index over segment ids (for nearest-reach lookup).
    buckets: Vec<Vec<u32>>,
    lakes: Vec<LakeBody>,
    stats: FaceHydrologyStats,
}

#[inline]
fn cell_center_x(i: usize) -> f32 {
    ATLAS_X_MIN + (i as f32 + 0.5) * ATLAS_CELL_M
}
#[inline]
fn cell_center_z(j: usize) -> f32 {
    ATLAS_Z_MIN + (j as f32 + 0.5) * ATLAS_CELL_M
}

#[inline]
fn atlas_index(i: usize, j: usize) -> usize {
    j * ATLAS_COLS + i
}

#[inline]
fn inside_face(x: f32, z: f32) -> bool {
    let d_south = z + TETRA_FACE_RADIUS_M;
    let d_ne = TETRA_FACE_RADIUS_M - (0.866_025_4 * x + 0.5 * z);
    let d_nw = TETRA_FACE_RADIUS_M - (-0.866_025_4 * x + 0.5 * z);
    d_south > 0.0 && d_ne > 0.0 && d_nw > 0.0
}

static ATLAS_REGISTRY: OnceLock<Mutex<HashMapCache>> = OnceLock::new();
type AtlasCell = Arc<OnceLock<Arc<HydrologyAtlas>>>;
type HashMapCache = std::collections::HashMap<(u64, Face), AtlasCell>;
const MAX_CACHED_ATLASES: usize = 12;

fn atlas_registry() -> &'static Mutex<HashMapCache> {
    ATLAS_REGISTRY.get_or_init(|| Mutex::new(std::collections::HashMap::new()))
}

/// Returns the cached hydrology atlas for `(seed, face)`, building it on first
/// use. The cache is global (not per `WorldGenerator`), so the one
/// `WorldGenerator` created per gateway request shares a single atlas build.
pub fn atlas_for(seed: u64, face: Face) -> Arc<HydrologyAtlas> {
    let cell = {
        let mut guard = atlas_registry().lock().expect("hydrology atlas registry poisoned");
        if !guard.contains_key(&(seed, face)) && guard.len() >= MAX_CACHED_ATLASES {
            // Drop registry references that nobody else is currently using.
            guard.retain(|_, c| Arc::strong_count(c) > 1);
            if guard.len() >= MAX_CACHED_ATLASES {
                guard.clear();
            }
        }
        guard
            .entry((seed, face))
            .or_insert_with(|| Arc::new(OnceLock::new()))
            .clone()
    };
    cell.get_or_init(|| Arc::new(build_atlas(seed, face)))
        .clone()
}

// ---------------------------------------------------------------------------
// Atlas construction
// ---------------------------------------------------------------------------

#[derive(Copy, Clone)]
struct HeapItem {
    f: f32,
    idx: u32,
}
impl PartialEq for HeapItem {
    fn eq(&self, other: &Self) -> bool {
        self.f == other.f && self.idx == other.idx
    }
}
impl Eq for HeapItem {}
impl PartialOrd for HeapItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for HeapItem {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap by (fill, idx): reversed float compare, deterministic idx tie-break.
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| other.idx.cmp(&self.idx))
    }
}

const NEIGHBORS: [(isize, isize); 8] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
];

/// Formal urban districts where lakes are suppressed (drained/embanked).
fn lake_suppressed(face: Face, district: DistrictKind) -> bool {
    match face {
        Face::Innangaard => matches!(
            district,
            DistrictKind::ThePeak
                | DistrictKind::AsterholmCouncil
                | DistrictKind::MolstadtPlaza
                | DistrictKind::MolstadtGrid
                | DistrictKind::VegabRailYard
                | DistrictKind::FjellvikOutpost
                | DistrictKind::BreakthroughPass
        ),
        Face::Chasma => matches!(
            district,
            DistrictKind::ChasmaCompound | DistrictKind::BreakthroughPass
        ),
        Face::Perata | Face::Neder => false,
    }
}

/// Analytic channel geometry from drainage area.
#[inline]
fn channel_geometry(acc_m2: f32) -> (f32, f32) {
    let km2 = (acc_m2 / 1_000_000.0).max(0.0);
    let hw = (RIVER_MIN_HALF_WIDTH_M + 2.3 * km2.sqrt()).clamp(RIVER_MIN_HALF_WIDTH_M, RIVER_MAX_HALF_WIDTH_M);
    let depth = (RIVER_MIN_DEPTH_M + 0.38 * km2.sqrt()).clamp(RIVER_MIN_DEPTH_M, RIVER_MAX_DEPTH_M);
    (hw, depth)
}

fn sample_rows(seed: u64, face: Face) -> Vec<f32> {
    let total = ATLAS_COLS * ATLAS_ROWS;
    let mut h0 = vec![f32::NAN; total];
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, 16);
    let rows_per_chunk = ATLAS_ROWS.div_ceil(threads);
    let chunk_len = rows_per_chunk * ATLAS_COLS;
    std::thread::scope(|scope| {
        for (chunk_idx, chunk) in h0.chunks_mut(chunk_len).enumerate() {
            let row_start = chunk_idx * rows_per_chunk;
            if row_start >= ATLAS_ROWS {
                break;
            }
            let rows_here = chunk.len() / ATLAS_COLS;
            scope.spawn(move || {
                let generator = WorldGenerator::new(seed);
                for local_j in 0..rows_here {
                    let j = row_start + local_j;
                    let z = cell_center_z(j);
                    for i in 0..ATLAS_COLS {
                        let x = cell_center_x(i);
                        if !inside_face(x, z) {
                            continue;
                        }
                        let base = generator.base_height(face, x, z);
                        chunk[local_j * ATLAS_COLS + i] = base + gravity_potential(face, x, z);
                    }
                }
            });
        }
    });
    h0
}

fn build_atlas(seed: u64, face: Face) -> HydrologyAtlas {
    let timing = std::env::var_os("TETRA_HYDRO_TIMING").is_some();
    let t_build = std::time::Instant::now();
    let n = ATLAS_COLS * ATLAS_ROWS;
    let h0 = sample_rows(seed, face);
    if timing {
        eprintln!("[hydro {face:?}] sample_rows: {:?}", t_build.elapsed());
    }
    let valid_count = h0.iter().filter(|v| v.is_finite()).count();

    // --- Priority flood from the face's global minimum (endorheic face). ---
    let mut start = usize::MAX;
    let mut min_h = f32::INFINITY;
    for (idx, &h) in h0.iter().enumerate() {
        if h.is_finite() && h < min_h {
            min_h = h;
            start = idx;
        }
    }
    let mut fill = vec![f32::NAN; n];
    let mut parent = vec![u32::MAX; n];
    let mut order: Vec<u32> = Vec::with_capacity(valid_count);
    let mut heap: BinaryHeap<HeapItem> = BinaryHeap::with_capacity(valid_count / 4 + 16);
    fill[start] = h0[start];
    heap.push(HeapItem {
        f: h0[start],
        idx: start as u32,
    });
    while let Some(item) = heap.pop() {
        let cur = item.idx as usize;
        order.push(item.idx);
        let ci = cur % ATLAS_COLS;
        let cj = cur / ATLAS_COLS;
        for &(di, dj) in &NEIGHBORS {
            let ni = ci as isize + di;
            let nj = cj as isize + dj;
            if ni < 0 || nj < 0 || ni >= ATLAS_COLS as isize || nj >= ATLAS_ROWS as isize {
                continue;
            }
            let nidx = nj as usize * ATLAS_COLS + ni as usize;
            if !h0[nidx].is_finite() || fill[nidx].is_finite() {
                continue;
            }
            let f = h0[nidx].max(item.f);
            fill[nidx] = f;
            parent[nidx] = item.idx;
            heap.push(HeapItem {
                f,
                idx: nidx as u32,
            });
        }
    }
    debug_assert_eq!(order.len(), valid_count, "priority flood must reach the whole face");
    if timing {
        eprintln!("[hydro {face:?}] flood: {:?}", t_build.elapsed());
    }

    // --- Lake cells from filled head. ---
    let mut lake = vec![0u8; n];
    for idx in 0..n {
        if h0[idx].is_finite() && fill[idx] - h0[idx] > LAKE_FILL_EPS_M {
            lake[idx] = 1;
        }
    }

    // --- Raise the terminal sink into a lake basin. ---
    let terminal_surface = h0[start] + TERMINAL_LAKE_DEPTH_M;
    let mut stack = vec![start];
    if terminal_surface > fill[start] {
        fill[start] = terminal_surface;
    }
    lake[start] = 1;
    while let Some(cur) = stack.pop() {
        let ci = cur % ATLAS_COLS;
        let cj = cur / ATLAS_COLS;
        for &(di, dj) in &NEIGHBORS {
            let ni = ci as isize + di;
            let nj = cj as isize + dj;
            if ni < 0 || nj < 0 || ni >= ATLAS_COLS as isize || nj >= ATLAS_ROWS as isize {
                continue;
            }
            let nidx = nj as usize * ATLAS_COLS + ni as usize;
            if !h0[nidx].is_finite() || lake[nidx] == 1 {
                continue;
            }
            if h0[nidx] < terminal_surface {
                lake[nidx] = 1;
                if fill[nidx] < terminal_surface {
                    fill[nidx] = terminal_surface;
                }
                stack.push(nidx);
            }
        }
    }

    // --- Suppress lakes in drained formal urban districts. ---
    for idx in 0..n {
        if lake[idx] == 0 {
            continue;
        }
        let i = idx % ATLAS_COLS;
        let j = idx / ATLAS_COLS;
        let x = cell_center_x(i);
        let z = cell_center_z(j);
        let g = sample_tetra_gravity(face, x, z);
        let base = h0[idx] - gravity_potential(face, x, z);
        let district = classify_district(face, x, z, base, g.dist_to_edge_m, g.in_breach_seam);
        if lake_suppressed(face, district) && idx != start {
            lake[idx] = 0;
            fill[idx] = h0[idx];
        }
    }

    // --- D8 downstream pointers on non-lake cells. ---
    let mut downstream = vec![u32::MAX; n];
    for idx in 0..n {
        if !h0[idx].is_finite() || lake[idx] == 1 {
            continue;
        }
        let ci = idx % ATLAS_COLS;
        let cj = idx / ATLAS_COLS;
        let mut best = usize::MAX;
        let mut best_h = h0[idx] - 1e-4;
        for &(di, dj) in &NEIGHBORS {
            let ni = ci as isize + di;
            let nj = cj as isize + dj;
            if ni < 0 || nj < 0 || ni >= ATLAS_COLS as isize || nj >= ATLAS_ROWS as isize {
                continue;
            }
            let nidx = nj as usize * ATLAS_COLS + ni as usize;
            if !h0[nidx].is_finite() || fill[nidx] > fill[idx] + 1e-3 {
                continue;
            }
            if h0[nidx] < best_h {
                best_h = h0[nidx];
                best = nidx;
            }
        }
        if best == usize::MAX {
            best = parent[idx] as usize;
        }
        downstream[idx] = best as u32;
    }

    // --- Extend lake surfaces into upstream cells that sit below the lake
    // surface (they are under water even though the raw D8 step was downhill). ---
    for &idx_u in order.iter().rev() {
        let idx = idx_u as usize;
        if h0[idx].is_finite() && lake[idx] == 0 {
            let d = downstream[idx] as usize;
            if d != u32::MAX as usize && lake[d] == 1 && h0[idx] < fill[d] - 1e-3 {
                lake[idx] = 1;
                fill[idx] = fill[d];
            }
        }
    }

    // --- Drainage accumulation (lakes terminate flow). ---
    let cell_area = ATLAS_CELL_M * ATLAS_CELL_M;
    let mut acc = vec![0.0f32; n];
    for idx in 0..n {
        if h0[idx].is_finite() {
            acc[idx] = 1.0;
        }
    }
    for &idx_u in order.iter().rev() {
        let idx = idx_u as usize;
        if lake[idx] == 1 {
            continue;
        }
        let d = downstream[idx] as usize;
        if d != u32::MAX as usize {
            acc[d] += acc[idx];
        }
    }
    if timing {
        eprintln!("[hydro {face:?}] routing+lakes: {:?}", t_build.elapsed());
    }

    // --- Build directed river reaches for cells above the area threshold. ---
    let mut segments: Vec<RiverSegment> = Vec::new();
    let mut buckets: Vec<Vec<u32>> = vec![Vec::new(); SEGMENT_BUCKET_COLS * SEGMENT_BUCKET_ROWS];
    let mut river_cells = 0usize;
    let mut river_length = 0.0f32;
    let mut max_acc = 0.0f32;
    for idx in 0..n {
        if !h0[idx].is_finite() {
            continue;
        }
        let acc_m2 = acc[idx] * cell_area;
        if acc_m2 > max_acc {
            max_acc = acc_m2;
        }
        if lake[idx] == 1 || acc_m2 < RIVER_MIN_AREA_M2 {
            continue;
        }
        let d = downstream[idx] as usize;
        if d == u32::MAX as usize || !h0[d].is_finite() {
            continue;
        }
        let ci = idx % ATLAS_COLS;
        let cj = idx / ATLAS_COLS;
        let di = d % ATLAS_COLS;
        let dj = d / ATLAS_COLS;
        let ax = cell_center_x(ci);
        let az = cell_center_z(cj);
        let bx = cell_center_x(di);
        let bz = cell_center_z(dj);
        let dx = bx - ax;
        let dz = bz - az;
        let len2 = dx * dx + dz * dz;
        if len2 < 1e-6 {
            continue;
        }
        let len = len2.sqrt();
        let head_a = h0[idx];
        let head_b = if lake[d] == 1 {
            // Meet the lake surface without ever climbing.
            fill[d].min(head_a - 1e-3)
        } else {
            h0[d]
        };
        let slope = ((head_a - head_b) / len).max(0.0);
        let (half_width, depth_center) = channel_geometry(acc_m2);
        let seg_id = segments.len() as u32;
        segments.push(RiverSegment {
            ax,
            az,
            bx,
            bz,
            inv_len2: 1.0 / len2,
            head_a,
            head_b,
            slope,
            half_width,
            depth_center,
            acc_m2,
        });
        river_cells += 1;
        river_length += len;
        // Insert into every 64 m bucket the reach (plus half-width) touches.
        let min_bx = ((ax.min(bx) - half_width - ATLAS_X_MIN) / SEGMENT_CELL_M).floor() as isize;
        let max_bx = ((ax.max(bx) + half_width - ATLAS_X_MIN) / SEGMENT_CELL_M).floor() as isize;
        let min_bz = ((az.min(bz) - half_width - ATLAS_Z_MIN) / SEGMENT_CELL_M).floor() as isize;
        let max_bz = ((az.max(bz) + half_width - ATLAS_Z_MIN) / SEGMENT_CELL_M).floor() as isize;
        for bzj in min_bz.max(0)..=max_bz.min(SEGMENT_BUCKET_ROWS as isize - 1) {
            for bxi in min_bx.max(0)..=max_bx.min(SEGMENT_BUCKET_COLS as isize - 1) {
                buckets[bzj as usize * SEGMENT_BUCKET_COLS + bxi as usize].push(seg_id);
            }
        }
    }

    // --- Lake bodies (connected components) for hotspots and stats. ---
    let mut visited = vec![false; n];
    let mut lakes: Vec<LakeBody> = Vec::new();
    let mut lake_cells_total = 0usize;
    let mut max_lake_depth = 0.0f32;
    for idx in 0..n {
        if lake[idx] == 0 || visited[idx] {
            continue;
        }
        let mut stack = vec![idx];
        visited[idx] = true;
        let mut cells = 0usize;
        let mut best_depth = -1.0f32;
        let mut best_x = 0.0f32;
        let mut best_z = 0.0f32;
        let mut first_x = 0.0f32;
        let mut first_z = 0.0f32;
        let mut inflow = 0.0f32;
        let mut has_terminal = false;
        while let Some(cur) = stack.pop() {
            cells += 1;
            let depth = fill[cur] - h0[cur];
            let i = cur % ATLAS_COLS;
            let j = cur / ATLAS_COLS;
            let cx = cell_center_x(i);
            let cz = cell_center_z(j);
            if cells == 1 {
                first_x = cx;
                first_z = cz;
            }
            // Pick the deepest cell that is not inside a protected rail/road
            // corridor, so the hotspot really is rendered wet water.
            if depth > best_depth && !corridor_protected(face, cx, cz) {
                best_depth = depth;
                best_x = cx;
                best_z = cz;
            }
            if cur == start {
                has_terminal = true;
            }
            inflow = inflow.max(acc[cur] * cell_area);
            let ci = cur % ATLAS_COLS;
            let cj = cur / ATLAS_COLS;
            for &(di, dj) in &NEIGHBORS[..4] {
                let ni = ci as isize + di;
                let nj = cj as isize + dj;
                if ni < 0 || nj < 0 || ni >= ATLAS_COLS as isize || nj >= ATLAS_ROWS as isize {
                    continue;
                }
                let nidx = nj as usize * ATLAS_COLS + ni as usize;
                if lake[nidx] == 1 && !visited[nidx] {
                    visited[nidx] = true;
                    stack.push(nidx);
                }
            }
        }
        lake_cells_total += cells;
        max_lake_depth = max_lake_depth.max(best_depth);
        if best_depth < 0.0 {
            // Every cell of this body lies in a protected corridor; keep a
            // valid coordinate (summary selection will verify wetness).
            best_x = first_x;
            best_z = first_z;
            best_depth = 0.0;
        }
        lakes.push(LakeBody {
            area_m2: cells as f32 * cell_area,
            cells,
            x: best_x,
            z: best_z,
            max_depth_m: best_depth.max(0.0),
            inflow_m2: inflow,
            terminal: has_terminal,
        });
    }
    lakes.sort_by(|a, b| {
        b.area_m2
            .total_cmp(&a.area_m2)
            .then_with(|| b.inflow_m2.total_cmp(&a.inflow_m2))
            .then_with(|| a.x.total_cmp(&b.x))
            .then_with(|| a.z.total_cmp(&b.z))
    });

    let stats = FaceHydrologyStats {
        river_cells,
        river_length_m: river_length,
        lake_cells: lake_cells_total,
        lake_area_m2: lake_cells_total as f32 * cell_area,
        max_lake_depth_m: max_lake_depth,
        max_drainage_area_m2: max_acc,
        terminal_x: cell_center_x(start % ATLAS_COLS),
        terminal_z: cell_center_z(start / ATLAS_COLS),
    };

    // `h0` and `acc` are only needed while building; `fill` doubles as the
    // lookup field (lake surface on lake cells, head on non-lake cells).
    drop(h0);
    drop(acc);
    if timing {
        eprintln!("[hydro {face:?}] segments+lakes: {:?}", t_build.elapsed());
    }

    HydrologyAtlas {
        fill,
        lake,
        segments,
        buckets,
        lakes,
        stats,
    }
}

// ---------------------------------------------------------------------------
// Atlas queries
// ---------------------------------------------------------------------------

impl HydrologyAtlas {
    #[inline]
    fn sample_lake(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        let fx = ((x - ATLAS_X_MIN) / ATLAS_CELL_M - 0.5).clamp(0.0, (ATLAS_COLS - 1) as f32);
        let fz = ((z - ATLAS_Z_MIN) / ATLAS_CELL_M - 0.5).clamp(0.0, (ATLAS_ROWS - 1) as f32);
        let i0 = (fx.floor() as usize).min(ATLAS_COLS - 2);
        let j0 = (fz.floor() as usize).min(ATLAS_ROWS - 2);
        let tx = fx - i0 as f32;
        let tz = fz - j0 as f32;
        let idxs = [
            (atlas_index(i0, j0), (1.0 - tx) * (1.0 - tz)),
            (atlas_index(i0 + 1, j0), tx * (1.0 - tz)),
            (atlas_index(i0, j0 + 1), (1.0 - tx) * tz),
            (atlas_index(i0 + 1, j0 + 1), tx * tz),
        ];
        let mut valid_w = 0.0f32;
        let mut lake_w = 0.0f32;
        let mut fill_sum = 0.0f32;
        for (idx, w) in idxs {
            if !self.fill[idx].is_finite() {
                continue;
            }
            valid_w += w;
            if self.lake[idx] == 1 {
                lake_w += w;
                fill_sum += w * self.fill[idx];
            }
        }
        if valid_w <= 1e-6 || lake_w <= 1e-6 {
            return None;
        }
        let frac = (lake_w / valid_w).clamp(0.0, 1.0);
        let fill_head = fill_sum / lake_w;
        Some((fill_head, frac))
    }

    #[inline]
    fn nearest_river(&self, x: f32, z: f32) -> Option<RiverHit> {
        let bgx = ((x - ATLAS_X_MIN) / SEGMENT_CELL_M).floor() as isize;
        let bgz = ((z - ATLAS_Z_MIN) / SEGMENT_CELL_M).floor() as isize;
        if bgx < -1 || bgz < -1 || bgx > SEGMENT_BUCKET_COLS as isize || bgz > SEGMENT_BUCKET_ROWS as isize {
            return None;
        }
        let mut best: Option<(f32, RiverHit)> = None;
        for bzj in (bgz - 1).max(0)..=(bgz + 1).min(SEGMENT_BUCKET_ROWS as isize - 1) {
            for bxi in (bgx - 1).max(0)..=(bgx + 1).min(SEGMENT_BUCKET_COLS as isize - 1) {
                for &sid in &self.buckets[bzj as usize * SEGMENT_BUCKET_COLS + bxi as usize] {
                    let seg = &self.segments[sid as usize];
                    let dx = seg.bx - seg.ax;
                    let dz = seg.bz - seg.az;
                    let t = (((x - seg.ax) * dx + (z - seg.az) * dz) * seg.inv_len2).clamp(0.0, 1.0);
                    let px = seg.ax + dx * t;
                    let pz = seg.az + dz * t;
                    let ddx = x - px;
                    let ddz = z - pz;
                    let dist = (ddx * ddx + ddz * ddz).sqrt();
                    if dist > seg.half_width {
                        continue;
                    }
                    let score = dist / seg.half_width;
                    if best.map_or(true, |(s, _)| score < s - 1e-6) {
                        let len = (dx * dx + dz * dz).sqrt().max(1e-6);
                        best = Some((
                            score,
                            RiverHit {
                                head: seg.head_a + (seg.head_b - seg.head_a) * t,
                                dir_x: dx / len,
                                dir_z: dz / len,
                                slope: seg.slope,
                                dist,
                                half_width: seg.half_width,
                                depth_center: seg.depth_center,
                            },
                        ));
                    }
                }
            }
        }
        best.map(|(_, hit)| hit)
    }

    /// Effective head of rendered, definitely-wet water at a point, if any.
    /// Used only for the 1 m steepest-descent lookahead of river flow.
    #[inline]
    fn wet_surface_head(&self, x: f32, z: f32) -> Option<f32> {
        if let Some((fill, frac)) = self.sample_lake(x, z) {
            if frac >= LAKE_MASK_MIN + 0.05 {
                return Some(fill);
            }
        }
        // Only probe river points well enough inside the band that the
        // channel profile guarantees depth > WET_DEPTH_M.
        self.nearest_river(x, z)
            .filter(|hit| hit.dist <= hit.half_width * 0.92)
            .map(|hit| hit.head)
    }
}

// ---------------------------------------------------------------------------
// 2 m refinement
// ---------------------------------------------------------------------------

fn corridor_protected(face: Face, x: f32, z: f32) -> bool {
    if !PROTECT_RAIL_AND_ROAD {
        return false;
    }
    // Only the graded rail/road beds are protected; ordinary Lower Third lanes
    // (which double as drainage channels) are not, so the slum stream can run.
    match face {
        Face::Innangaard => {
            let grav = sample_tetra_gravity(face, x, z);
            if grav.ridge_factor >= 0.18 {
                return false;
            }
            (x - WorldGenerator::rail_center_x(z)).abs() < 3.8
                || (x - WorldGenerator::road_center_x(z)).abs() < 4.6
                || (x > 48.0 && z.abs() < 5.5)
        }
        Face::Chasma => {
            // The Breakthrough Pass rail/haul corridor on the Chasma side.
            x > tetra_core::breach_seam_edge_x(0.0) - tetra_core::RIDGE_BELT_M - 120.0
                && z.abs() < 6.0
        }
        Face::Perata | Face::Neder => false,
    }
}

/// Evaluate hydrology at a world point, given the pre-hydrology base height.
/// This is the single source of truth for both chunk `water` arrays and
/// `sample_height` carving, so heights and depths are always consistent.
pub(crate) fn evaluate(
    atlas: &HydrologyAtlas,
    face: Face,
    x: f32,
    z: f32,
    base_height: f32,
) -> WaterSample {
    if !inside_face(x, z) {
        // The tetrahedron face ends at its edges; do not clamp edge water into
        // chunks that straddle the triangle boundary.
        return WaterSample::DRY;
    }
    let v = gravity_potential(face, x, z);
    let protected = corridor_protected(face, x, z);

    // Lakes are sinks: velocity is exactly zero.
    if !protected {
        if let Some((fill_head, frac)) = atlas.sample_lake(x, z) {
            if frac >= LAKE_MASK_MIN {
            let surface = fill_head - v;
            let natural = surface - base_height;
            let carve = (LAKE_MIN_DEPTH_M - natural).max(0.0);
            let depth = natural + carve;
            let final_h = base_height - carve;
            let water_surface = final_h + depth;
            return WaterSample {
                depth,
                flow_x: 0.0,
                flow_z: 0.0,
                speed: 0.0,
                carve,
                water_surface,
                effective_head: water_surface + v,
                kind: WaterKind::Lake,
            };
            }
        }
    }

    // Rivers/streams: nearest reach inside its half-width.
    if let Some(hit) = atlas.nearest_river(x, z) {
        if !protected {
            let surface = hit.head - v;
            let natural = surface - base_height;
            let ratio = (hit.dist / hit.half_width).clamp(0.0, 1.0);
            let profile = hit.depth_center * (1.0 - ratio * ratio);
            let carve = (profile - natural).max(0.0);
            let depth = natural + carve; // == max(natural, profile)
            if depth >= WET_DEPTH_M {
                let final_h = base_height - carve;
                let water_surface = final_h + depth;
                let speed = (0.9 * (2.0 * 9.81 * hit.slope.max(0.0) * depth).sqrt())
                    .clamp(RIVER_MIN_SPEED_MPS, RIVER_MAX_SPEED_MPS);
                // Refine the 10 m reach tangent to a 1 m D8 steepest-descent
                // direction on the rendered water-surface head field. This
                // prevents stepping across a reach-junction seam from climbing
                // the surface, and gives flow that follows the actual local
                // surface incline rather than only the coarse reach axis.
                let mut dir_x = hit.dir_x;
                let mut dir_z = hit.dir_z;
                let mut best_head = hit.head - 1e-4;
                let mut best: Option<(f32, f32)> = None;
                let mut best_one: Option<((f32, f32), f32)> = None;
                for &(ux, uz) in &[
                    (1.0f32, 0.0f32),
                    (-1.0, 0.0),
                    (0.0, 1.0),
                    (0.0, -1.0),
                    (0.707_106_8, 0.707_106_8),
                    (-0.707_106_8, 0.707_106_8),
                    (0.707_106_8, -0.707_106_8),
                    (-0.707_106_8, -0.707_106_8),
                ] {
                    if let Some(h) = atlas
                        .wet_surface_head(x + ux * FLOW_LOOKAHEAD_M, z + uz * FLOW_LOOKAHEAD_M)
                    {
                        if h < best_head {
                            best_head = h;
                            best = Some((ux, uz));
                        }
                        if best_one.map_or(true, |(_, h0)| h < h0) {
                            best_one = Some(((ux, uz), h));
                        }
                    }
                }
                // Prefer a direction that is downhill at both 1 m and 2 m, so
                // the flow vector stays monotone for finite renderer/test
                // steps as well as for the infinitesimal limit.
                let mut best_both: Option<((f32, f32), f32)> = None;
                for &(ux, uz) in &[
                    (1.0f32, 0.0f32),
                    (-1.0, 0.0),
                    (0.0, 1.0),
                    (0.0, -1.0),
                    (0.707_106_8, 0.707_106_8),
                    (-0.707_106_8, 0.707_106_8),
                    (0.707_106_8, -0.707_106_8),
                    (-0.707_106_8, -0.707_106_8),
                ] {
                    let h1 = atlas.wet_surface_head(
                        x + ux * FLOW_LOOKAHEAD_M,
                        z + uz * FLOW_LOOKAHEAD_M,
                    );
                    let h2 = atlas.wet_surface_head(
                        x + ux * FLOW_LOOKAHEAD_M * 2.0,
                        z + uz * FLOW_LOOKAHEAD_M * 2.0,
                    );
                    if let (Some(a), Some(b)) = (h1, h2) {
                        if a < hit.head - 1e-4 && b < hit.head - 1e-4 {
                            if best_both.map_or(true, |(_, h0)| b < h0) {
                                best_both = Some(((ux, uz), b));
                            }
                        }
                    }
                }
                if let Some(((ux, uz), _)) = best_both {
                    best = Some((ux, uz));
                } else if best.is_none() {
                    best = best_one.map(|(d, _)| d);
                }
                if let Some((ux, uz)) = best {
                    let len = (ux * ux + uz * uz).sqrt().max(1e-6);
                    dir_x = ux / len;
                    dir_z = uz / len;
                }
                return WaterSample {
                    depth,
                    flow_x: dir_x * speed,
                    flow_z: dir_z * speed,
                    speed,
                    carve,
                    water_surface,
                    effective_head: water_surface + v,
                    kind: WaterKind::River,
                };
            }
            // A wet-looking carve smaller than the wet threshold: keep the
            // shallow bed carve consistent with the final terrain but report
            // it as dry (no flow).
            if carve > 0.0 {
                return WaterSample {
                    depth,
                    flow_x: 0.0,
                    flow_z: 0.0,
                    speed: 0.0,
                    carve,
                    water_surface: base_height - carve + depth,
                    effective_head: base_height - carve + depth + v,
                    kind: WaterKind::Dry,
                };
            }
        }
    }

    WaterSample::DRY
}

/// Build a chunk's `water` object from the generator (17 x 17 at 2 m).
pub(crate) fn chunk_water(gen: &WorldGenerator, coord: ChunkCoord) -> ChunkWater {
    let (ox, oz) = coord.world_origin();
    let mut water = ChunkWater::empty();
    for vz in 0..WATER_RESOLUTION {
        for vx in 0..WATER_RESOLUTION {
            let wx = ox + vx as f32 * TILE_SIZE;
            let wz = oz + vz as f32 * TILE_SIZE;
            let s = gen.sample_water(coord.face, wx, wz);
            let idx = ChunkWater::index(vx, vz);
            water.depth[idx] = s.depth.max(0.0);
            water.flow_x[idx] = s.flow_x;
            water.flow_z[idx] = s.flow_z;
            water.speed[idx] = s.speed;
        }
    }
    water
}

// ---------------------------------------------------------------------------
// Bootstrap summary and hotspots
// ---------------------------------------------------------------------------

const LOWER_THIRD_SPAWN: (f32, f32) = (-40.0, -140.0);
const LOWER_THIRD_HOTSPOT_RADIUS_M: f32 = 120.0;

fn face_counts(stats: &FaceHydrologyStats) -> FaceHydrologyCounts {
    FaceHydrologyCounts {
        river_cells: stats.river_cells,
        river_length_m: stats.river_length_m,
        lake_cells: stats.lake_cells,
        lake_area_m2: stats.lake_area_m2,
        max_lake_depth_m: stats.max_lake_depth_m,
        max_drainage_area_m2: stats.max_drainage_area_m2,
        terminal_x: stats.terminal_x,
        terminal_z: stats.terminal_z,
    }
}

#[derive(Clone)]
struct RiverPoint {
    x: f32,
    z: f32,
    acc_m2: f32,
    dist_to_spawn: f32,
}

/// Candidate river sample points on a face that actually evaluate as wet,
/// flowing river water.
fn wet_river_points(
    gen: &WorldGenerator,
    face: Face,
    atlas: &HydrologyAtlas,
    spawn: Option<(f32, f32)>,
) -> Vec<RiverPoint> {
    let mut seg_order: Vec<usize> = (0..atlas.segments.len()).collect();
    seg_order.sort_by(|&a, &b| {
        atlas.segments[b]
            .acc_m2
            .total_cmp(&atlas.segments[a].acc_m2)
            .then_with(|| a.cmp(&b))
    });
    let mut out = Vec::new();
    for sid in seg_order {
        let seg = &atlas.segments[sid];
        let mut found = false;
        for &t in &[0.5f32, 0.35, 0.65, 0.2, 0.8, 0.1, 0.9, 0.02, 0.98] {
            let dx = seg.bx - seg.ax;
            let dz = seg.bz - seg.az;
            let len = (dx * dx + dz * dz).sqrt().max(1e-6);
            let (nx, nz) = (-dz / len, dx / len);
            // The centreline can lie on a protected road/rail bed while the
            // wet channel is visible alongside it, so probe lateral offsets too.
            for &lat in &[0.0f32, 0.55, -0.55, 0.85, -0.85] {
                let x = seg.ax + dx * t + nx * lat * seg.half_width;
                let z = seg.az + dz * t + nz * lat * seg.half_width;
                let s = gen.sample_water(face, x, z);
                if s.kind == WaterKind::River && s.is_flowing() {
                    let dist_to_spawn = spawn
                        .map(|(sx, sz)| ((x - sx).powi(2) + (z - sz).powi(2)).sqrt())
                        .unwrap_or(f32::INFINITY);
                    out.push(RiverPoint {
                        x,
                        z,
                        acc_m2: seg.acc_m2,
                        dist_to_spawn,
                    });
                    found = true;
                    break;
                }
            }
            if found {
                break;
            }
        }
        let _ = found;
    }
    out
}

/// Find the nearest actually-rendered wet, flowing river/stream sample within
/// `radius` metres of `(cx, cz)`, scanning the 2 m chunk vertex grid. Returns
/// `Some((distance, x, z))`. Used to pick the Lower Third screenshot hotspot
/// even when a channel runs beside a protected road/rail bed.
pub fn nearest_flowing_water(
    gen: &WorldGenerator,
    face: Face,
    cx: f32,
    cz: f32,
    radius: f32,
) -> Option<(f32, f32, f32)> {
    let x0 = ((cx - radius) / 2.0).floor() as i32 * 2;
    let x1 = ((cx + radius) / 2.0).ceil() as i32 * 2;
    let z0 = ((cz - radius) / 2.0).floor() as i32 * 2;
    let z1 = ((cz + radius) / 2.0).ceil() as i32 * 2;
    let mut best: Option<(f32, f32, f32)> = None;
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            let d = (((x as f32) - cx).powi(2) + ((z as f32) - cz).powi(2)).sqrt();
            if d <= radius && best.map_or(true, |(bd, _, _)| d < bd) {
                let s = gen.sample_water(face, x as f32, z as f32);
                if s.depth > WET_DEPTH_M && s.speed > 0.0 && s.kind == WaterKind::River {
                    best = Some((d, x as f32, z as f32));
                }
            }
            x += 2;
        }
        z += 2;
    }
    best
}

/// Among rendered wet, flowing river/stream samples within `radius` metres of
/// `(cx, cz)`, pick the deepest one (ties: nearest). Used to place a visually
/// substantial Lower Third screenshot hotspot while keeping it within ~120 m of
/// the spawn. Returns `Some((depth, distance, x, z))`.
pub fn deepest_flowing_water_near(
    gen: &WorldGenerator,
    face: Face,
    cx: f32,
    cz: f32,
    radius: f32,
) -> Option<(f32, f32, f32, f32)> {
    let x0 = (((cx - radius) / 2.0).floor() as i32) * 2;
    let x1 = (((cx + radius) / 2.0).ceil() as i32) * 2;
    let z0 = (((cz - radius) / 2.0).floor() as i32) * 2;
    let z1 = (((cz + radius) / 2.0).ceil() as i32) * 2;
    let mut best: Option<(f32, f32, f32, f32)> = None;
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            let d = (((x as f32) - cx).powi(2) + ((z as f32) - cz).powi(2)).sqrt();
            if d <= radius {
                let s = gen.sample_water(face, x as f32, z as f32);
                if s.depth > WET_DEPTH_M && s.speed > 0.0 && s.kind == WaterKind::River {
                    let better = match best {
                        None => true,
                        Some((bd, bd_dist, _, _)) => {
                            s.depth > bd + 1e-4 || ((s.depth - bd).abs() <= 1e-4 && d < bd_dist)
                        }
                    };
                    if better {
                        best = Some((s.depth, d, x as f32, z as f32));
                    }
                }
            }
            x += 2;
        }
        z += 2;
    }
    best
}

fn push_hotspot(
    hotspots: &mut Vec<HydrologyHotspot>,
    name: &str,
    kind: &str,
    face: Face,
    x: f32,
    z: f32,
) {
    // Never duplicate a named feature at essentially the same point/kind.
    let duplicate = hotspots.iter().any(|h| {
        h.face == face.display_name()
            && h.kind == kind
            && ((h.x - x).powi(2) + (h.z - z).powi(2)).sqrt() < 12.0
    });
    if duplicate {
        return;
    }
    hotspots.push(HydrologyHotspot {
        name: name.to_string(),
        kind: kind.to_string(),
        face: face.display_name().to_string(),
        x,
        z,
    });
}

fn river_kind(acc_m2: f32) -> &'static str {
    if acc_m2 >= 2_000_000.0 {
        "river"
    } else {
        "stream"
    }
}

/// Build the bootstrap hydrology summary. All four face atlases are built (in
/// parallel on first call) so counts and hotspots cover the whole tetrahedron.
pub fn world_hydrology_summary(gen: &WorldGenerator) -> HydrologySummary {
    let seed = gen.seed;
    let faces = [Face::Innangaard, Face::Chasma, Face::Perata, Face::Neder];
    // Build face atlases one at a time. Each build temporarily needs several
    // full-face grids (~37 MB per f32 grid before the compact result is
    // reduced); building all four in parallel peaks far above the production
    // container's memory limit and triggers the OOM killer during bootstrap.
    // Sequential construction keeps the same deterministic output while
    // bounding peak memory to one face.
    let atlases: Vec<(Face, Arc<HydrologyAtlas>)> = faces
        .into_iter()
        .map(|face| (face, atlas_for(seed, face)))
        .collect();

    let mut counts = HydrologyCounts {
        river_cells: 0,
        river_length_m: 0.0,
        lake_cells: 0,
        lake_area_m2: 0.0,
        faces: BTreeMap::new(),
    };
    for (face, atlas) in &atlases {
        counts.river_cells += atlas.stats.river_cells;
        counts.river_length_m += atlas.stats.river_length_m;
        counts.lake_cells += atlas.stats.lake_cells;
        counts.lake_area_m2 += atlas.stats.lake_area_m2;
        counts
            .faces
            .insert(face.display_name().to_string(), face_counts(&atlas.stats));
    }

    let mut hotspots: Vec<HydrologyHotspot> = Vec::new();

    // ---- Innangaard: at least three hotspots, including a river/stream
    // within ~120 m of the Lower Third spawn for screenshots. ----
    let inna = atlases[0].1.clone();
    let spawn = Some(LOWER_THIRD_SPAWN);
    let inna_rivers = wet_river_points(gen, Face::Innangaard, &inna, spawn);

    // 1) A substantial wet flowing sample within ~120 m of the Lower Third
    // spawn, scanning actual rendered water on the 2 m grid (works even when
    // the reach centreline coincides with a protected road/rail bed). Prefer
    // the deepest sample within 120 m; if none, fall back to the nearest one.
    let deepest_scan = deepest_flowing_water_near(
        gen,
        Face::Innangaard,
        LOWER_THIRD_SPAWN.0,
        LOWER_THIRD_SPAWN.1,
        LOWER_THIRD_HOTSPOT_RADIUS_M,
    );
    let nearest_scan = match deepest_scan {
        Some((_, d, x, z)) => Some((d, x, z)),
        None => nearest_flowing_water(
            gen,
            Face::Innangaard,
            LOWER_THIRD_SPAWN.0,
            LOWER_THIRD_SPAWN.1,
            126.0,
        ),
    };
    let nearest = inna_rivers
        .iter()
        .min_by(|a, b| a.dist_to_spawn.total_cmp(&b.dist_to_spawn))
        .cloned();
    if let Some((d, x, z)) = nearest_scan {
        let name = if d <= LOWER_THIRD_HOTSPOT_RADIUS_M {
            "Lower Third Slagwater Run"
        } else {
            "Lower Third West Channel"
        };
        push_hotspot(&mut hotspots, name, "stream", Face::Innangaard, x, z);
    } else if let Some(p) = &nearest {
        let name = if p.dist_to_spawn <= LOWER_THIRD_HOTSPOT_RADIUS_M {
            "Lower Third Slagwater Run"
        } else {
            "Lower Third West Channel"
        };
        push_hotspot(
            &mut hotspots,
            name,
            river_kind(p.acc_m2),
            Face::Innangaard,
            p.x,
            p.z,
        );
    }
    // 2) The face's highest-drainage river reach.
    if let Some(p) = inna_rivers.first() {
        push_hotspot(
            &mut hotspots,
            "Innangaard Great River",
            river_kind(p.acc_m2),
            Face::Innangaard,
            p.x,
            p.z,
        );
    }
    // 3) The largest Innangaard lake, then a second lake if available.
    let inna_lakes: Vec<&LakeBody> = inna
        .lakes
        .iter()
        .filter(|b| {
            b.cells >= 3
                && b.max_depth_m >= 0.15
                && gen.sample_water(Face::Innangaard, b.x, b.z).kind == WaterKind::Lake
        })
        .collect();
    if let Some(l) = inna_lakes.first() {
        push_hotspot(
            &mut hotspots,
            "Molstadt East Millpond",
            "lake",
            Face::Innangaard,
            l.x,
            l.z,
        );
    }
    if let Some(l) = inna_lakes.get(1) {
        let d = ((l.x - LOWER_THIRD_SPAWN.0).powi(2) + (l.z - LOWER_THIRD_SPAWN.1).powi(2)).sqrt();
        let name = if d <= 300.0 {
            "Lower Third Basin"
        } else {
            "Innangaard Basin"
        };
        push_hotspot(
            &mut hotspots,
            name,
            "lake",
            Face::Innangaard,
            l.x,
            l.z,
        );
    }
    // The terminal sink of the face's main river (largest inflow basin).
    if let Some(l) = inna.lakes.iter().find(|b| {
        b.terminal && gen.sample_water(Face::Innangaard, b.x, b.z).kind == WaterKind::Lake
    }) {
        push_hotspot(
            &mut hotspots,
            "Innangaard Terminal Basin",
            "lake",
            Face::Innangaard,
            l.x,
            l.z,
        );
    }
    // Guarantee three distinct named Innangaard features even on odd seeds.
    if hotspots.iter().filter(|h| h.face == "Innangaard").count() < 3 {
        for p in inna_rivers.iter().skip(1).take(3) {
            let n = hotspots.len() + 1;
            push_hotspot(
                &mut hotspots,
                &format!("Innangaard Tributary {n}"),
                river_kind(p.acc_m2),
                Face::Innangaard,
                p.x,
                p.z,
            );
        }
        for l in inna_lakes.iter().skip(2).take(3) {
            let n = hotspots.len() + 1;
            push_hotspot(
                &mut hotspots,
                &format!("Innangaard Tarn {n}"),
                "lake",
                Face::Innangaard,
                l.x,
                l.z,
            );
        }
    }

    // ---- Other faces: one river reach and the largest lake when present. ----
    for (face, atlas) in atlases.iter().skip(1) {
        let rivers = wet_river_points(gen, *face, atlas, None);
        let (river_name, lake_name) = match face {
            Face::Chasma => ("Chasma Red Wash", "Chasma Saltpan"),
            Face::Perata => ("Perata Wild Run", "Perata Tarn"),
            Face::Neder => ("Neder Abyssal Rill", "Neder Deep Sink"),
            Face::Innangaard => ("Innangaard River", "Innangaard Lake"),
        };
        if let Some(p) = rivers.first() {
            push_hotspot(
                &mut hotspots,
                river_name,
                river_kind(p.acc_m2),
                *face,
                p.x,
                p.z,
            );
        }
        if let Some(l) = atlas.lakes.iter().find(|b| {
            b.cells >= 3
                && b.max_depth_m >= 0.15
                && gen.sample_water(*face, b.x, b.z).kind == WaterKind::Lake
        }) {
            push_hotspot(&mut hotspots, lake_name, "lake", *face, l.x, l.z);
        }
    }

    HydrologySummary {
        model: WATER_MODEL.to_string(),
        resolution: WATER_RESOLUTION,
        counts,
        hotspots,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gravity_potential_is_continuous_through_breach_seam_and_bowls_to_centroid() {
        // Flat-ground gravity potential must increase away from the centroid.
        let a = gravity_potential(Face::Innangaard, 100.0, 0.0);
        let b = gravity_potential(Face::Innangaard, 400.0, 0.0);
        assert!(a > 0.0 && b > a, "expected gravity well: V(100)={a}, V(400)={b}");
        let c = gravity_potential(Face::Innangaard, 0.0, 0.0);
        assert!(c.abs() < 1e-6);

        // Inside the seam the sample's pullback is zero; our continuation equals
        // the analytic raw potential, so V stays continuous into the corridor.
        let seam_x = tetra_core::breach_seam_edge_x(0.0) - 50.0;
        let inside = gravity_potential(Face::Innangaard, seam_x, 20.0);
        let expect = (seam_x * seam_x + 20.0 * 20.0) / inradius_m();
        assert!((inside - expect).abs() < 0.5, "inside={inside}, expect={expect}");
        assert!(inside > 1000.0, "seam continuation must not be a potential hole");
    }

    #[test]
    fn channel_geometry_grows_with_drainage_area() {
        let (hw0, d0) = channel_geometry(RIVER_MIN_AREA_M2);
        let (hw1, d1) = channel_geometry(9_000_000.0);
        assert!(hw0 >= RIVER_MIN_HALF_WIDTH_M && hw1 > hw0);
        assert!(d0 >= RIVER_MIN_DEPTH_M && d1 > d0);
        assert!(hw1 <= RIVER_MAX_HALF_WIDTH_M && d1 <= RIVER_MAX_DEPTH_M);
    }
}
