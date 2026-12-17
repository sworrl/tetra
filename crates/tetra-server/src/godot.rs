//! Read-only HTTP world gateway for the Godot client.
//!
//! Two endpoints, both outside the public status rate limiter:
//! - `GET /api/godot/bootstrap` — world metadata + base spawn anchors with sampled ground height.
//! - `GET /api/godot/chunks/{face}/{cx}/{cy}` — authoritative terrain + persisted delta for a chunk.
//!
//! The response schema is a client contract (`protocol_version: 1`); keep field names stable.

use crate::state::AppState;
use crate::status::PUBLIC_TICK_RATE_HZ;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;
use tetra_core::{
    ChunkCoord, ChunkDelta, Face, RegionChoice, CHUNK_SIZE, CHUNK_WORLD_SIZE, TILE_SIZE,
};
use tetra_worldgen::hydrology::{world_hydrology_summary, ChunkWater, HydrologySummary};
use tetra_worldgen::rail::{rail_for_chunk, RailChunk};
use tetra_worldgen::{ChunkTerrain, WorldGenerator};

/// Version of the `/api/godot/*` response contract.
pub const GODOT_PROTOCOL_VERSION: u32 = 1;

/// Canonical face order advertised in `bootstrap.faces` (and used by the public status page).
const FACE_ORDER: [Face; 4] = [Face::Innangaard, Face::Chasma, Face::Perata, Face::Neder];

/// Base spawn anchors, mirrored from the `match effective_region` in
/// `tetra_sim::roll_character` (`crates/tetra-sim/src/character.rs`). That function then
/// nudges the player to the nearest home building, so this is the *base* anchor, not a
/// guaranteed final character position. Keys are derived from the `RegionChoice` variant
/// names (via serde) so they cannot drift from the sim's region enum.
const SPAWN_ANCHORS: [(RegionChoice, Face, f32, f32); 4] = [
    (RegionChoice::LowerThird, Face::Innangaard, -40.0, -140.0),
    (
        RegionChoice::MolstadtOutskirts,
        Face::Innangaard,
        -40.0,
        70.0,
    ),
    (RegionChoice::RailCorridor, Face::Innangaard, 20.0, 20.0),
    (RegionChoice::ChasmaFrontier, Face::Chasma, 340.0, -36.0),
];

#[derive(Debug, Serialize)]
struct GodotBootstrap {
    protocol_version: u32,
    world_seed: u64,
    tick_hz: u32,
    chunk_size: usize,
    tile_size: f32,
    chunk_world_size: f32,
    faces: Vec<&'static str>,
    spawn_points: BTreeMap<String, GodotSpawnPoint>,
    /// Additive hydrology summary: gravity-head model counts and named wet hotspots.
    hydrology: HydrologySummary,
}

#[derive(Debug, Serialize)]
struct GodotSpawnPoint {
    face: &'static str,
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Debug, Serialize)]
struct GodotChunkResponse {
    protocol_version: u32,
    seed: u64,
    terrain: ChunkTerrain,
    delta: ChunkDelta,
    /// Additive 17x17 water fields aligned to `terrain.heights` (`vz * 17 + vx`).
    water: ChunkWater,
    /// Additive railway/train scene items whose centers lie in this chunk.
    rail: RailChunk,
}

/// Routes of the Godot gateway, without the public CORS / web-dir layers.
/// `build_router` merges these into the public router; tests can mount this directly.
pub fn godot_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/api/godot/bootstrap", get(godot_bootstrap_handler))
        .route(
            "/api/godot/chunks/{face}/{cx}/{cy}",
            get(godot_chunk_handler),
        )
}

/// `RegionChoice` serde variant name, e.g. `LowerThird`, used as the spawn-point object key.
fn region_key(region: RegionChoice) -> String {
    match serde_json::to_value(region) {
        Ok(Value::String(name)) => name,
        _ => unreachable!("RegionChoice is a unit enum and must serialize to a string"),
    }
}

/// Strict canonical face lookup: `Innangaard`, `Chasma`, `Perata`, `Neder` only.
fn parse_face(raw: &str) -> Option<Face> {
    FACE_ORDER
        .into_iter()
        .find(|face| face.display_name() == raw)
}

fn spawn_points(gen: &WorldGenerator) -> BTreeMap<String, GodotSpawnPoint> {
    let mut points = BTreeMap::new();
    for (region, face, x, z) in SPAWN_ANCHORS {
        let y = gen.sample_height(face, x, z);
        points.insert(
            region_key(region),
            GodotSpawnPoint {
                face: face.display_name(),
                x,
                y,
                z,
            },
        );
    }
    points
}

fn json_ok<T: Serialize>(body: &T) -> Response {
    (
        StatusCode::OK,
        [
        // no-transform stops the CDN from gzip/br-encoding JSON. The single-threaded
        // Godot Web HTTP client auto-decompresses the browser body and then fails
        // if Content-Encoding is still present (RESULT_BODY_DECOMPRESS_FAILED).
        (header::CACHE_CONTROL, "no-store, no-transform"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Json(body),
    )
        .into_response()
}

fn error_response(status: StatusCode, error: String) -> Response {
    (
        status,
        [
        (header::CACHE_CONTROL, "no-store, no-transform"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Json(serde_json::json!({ "error": error })),
    )
        .into_response()
}

fn bad_request(error: impl Into<String>) -> Response {
    error_response(StatusCode::BAD_REQUEST, error.into())
}

fn internal_error(error: impl Into<String>) -> Response {
    error_response(StatusCode::INTERNAL_SERVER_ERROR, error.into())
}

/// `GET /api/godot/bootstrap`
pub async fn godot_bootstrap_handler(State(state): State<Arc<AppState>>) -> Response {
    let seed = state.seed;
    // Building the four hydrology atlases and summarizing them is CPU work;
    // keep it off the async worker threads.
    let hydrology = match tokio::task::spawn_blocking(move || {
        world_hydrology_summary(&WorldGenerator::new(seed))
    })
    .await
    {
        Ok(summary) => summary,
        Err(err) => {
            tracing::error!(?err, "godot bootstrap hydrology summary task failed");
            return internal_error("hydrology summary generation failed");
        }
    };
    let body = GodotBootstrap {
        protocol_version: GODOT_PROTOCOL_VERSION,
        world_seed: state.seed,
        tick_hz: PUBLIC_TICK_RATE_HZ,
        chunk_size: CHUNK_SIZE,
        tile_size: TILE_SIZE,
        chunk_world_size: CHUNK_WORLD_SIZE,
        faces: FACE_ORDER.iter().map(|face| face.display_name()).collect(),
        spawn_points: spawn_points(&state.gen),
        hydrology,
    };
    json_ok(&body)
}

/// `GET /api/godot/chunks/{face}/{cx}/{cy}`
///
/// Validation errors are JSON `{"error":"..."}` with HTTP 400 so the client can show a
/// useful message. Terrain generation runs on the blocking pool with its own
/// `WorldGenerator` so the 10 Hz tick loop is not stalled by an initial chunk burst.
pub async fn godot_chunk_handler(
    State(state): State<Arc<AppState>>,
    Path((face_raw, cx_raw, cy_raw)): Path<(String, String, String)>,
) -> Response {
    let Some(face) = parse_face(&face_raw) else {
        return bad_request(format!(
            "unknown face {face_raw:?}; expected one of Innangaard, Chasma, Perata, Neder"
        ));
    };
    let cx = match cx_raw.parse::<i32>() {
        Ok(value) => value,
        Err(_) => {
            return bad_request(format!(
                "invalid chunk x {cx_raw:?}; expected a 32-bit signed integer"
            ))
        }
    };
    let cy = match cy_raw.parse::<i32>() {
        Ok(value) => value,
        Err(_) => {
            return bad_request(format!(
                "invalid chunk y {cy_raw:?}; expected a 32-bit signed integer"
            ))
        }
    };

    let coord = ChunkCoord::new(face, cx, cy);
    let seed = state.seed;

    let terrain_task = tokio::task::spawn_blocking(move || {
        let gen = WorldGenerator::new(seed);
        let (terrain, water) = gen.generate_chunk_with_water(coord);
        let rail = rail_for_chunk(seed, coord);
        (terrain, water, rail)
    });
    // Delta load touches only the in-memory map / SQLite, so it can run alongside generation.
    let (terrain_result, delta_result) = tokio::join!(terrain_task, state.get_or_load_chunk(coord));

    let (terrain, water, rail) = match terrain_result {
        Ok(result) => result,
        Err(err) => {
            tracing::error!(?coord, ?err, "godot chunk terrain generation task failed");
            return internal_error("chunk terrain generation failed");
        }
    };
    let delta = match delta_result {
        Ok(delta) => delta,
        Err(err) => {
            tracing::error!(?coord, %err, "godot chunk delta load failed");
            return internal_error(format!("chunk delta load failed: {err}"));
        }
    };

    let body = GodotChunkResponse {
        protocol_version: GODOT_PROTOCOL_VERSION,
        seed,
        terrain,
        delta,
        water,
        rail,
    };
    json_ok(&body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::PUBLIC_TICK_INTERVAL_MS;
    use crate::ServerConfig;
    use axum::body::{to_bytes, Body};
    use axum::http::{HeaderMap, Request, StatusCode};
    use tetra_core::TerrainDeform;
    use tetra_worldgen::hydrology::{WaterKind, WET_DEPTH_M};
    use tower::ServiceExt;

    /// Deliberately not the default seed: proves bootstrap/chunks read the world meta seed.
    const TEST_SEED: u64 = 0x0123_4567_89ab_cdef;

    /// Independent statement of the spawn anchors the Godot contract expects
    /// (base logic from `tetra_sim::roll_character`); implementation must match this.
    const EXPECTED_SPAWNS: [(&str, &str, f32, f32); 4] = [
        ("LowerThird", "Innangaard", -40.0, -140.0),
        ("MolstadtOutskirts", "Innangaard", -40.0, 70.0),
        ("RailCorridor", "Innangaard", 20.0, 20.0),
        ("ChasmaFrontier", "Chasma", 340.0, -36.0),
    ];

    fn test_state(seed: u64) -> Arc<AppState> {
        let cfg = ServerConfig {
            bind_addr: "127.0.0.1:0".into(),
            world_seed: seed,
            db_path: ":memory:".into(),
            day_time_scale: 3.0,
            dev_mode: true,
            web_dir: None,
            admin_bind_addr: None,
            admin_pubkey_hex: None,
            admin_device_id: None,
        };
        AppState::init(cfg).expect("in-memory test state")
    }

    async fn get_json(app: &Router, uri: &str) -> (StatusCode, HeaderMap, Value) {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("build request"),
            )
            .await
            .expect("router response");
        let status = response.status();
        let headers = response.headers().clone();
        let bytes = to_bytes(response.into_body(), 16 * 1024 * 1024)
            .await
            .expect("read body");
        let value = serde_json::from_slice(&bytes).unwrap_or_else(|err| {
            panic!(
                "expected JSON for {uri} (status {status}), got {err}: {}",
                String::from_utf8_lossy(&bytes)
            )
        });
        (status, headers, value)
    }

    #[test]
    fn face_order_and_region_keys_match_contract_names() {
        assert_eq!(
            FACE_ORDER.map(Face::display_name),
            ["Innangaard", "Chasma", "Perata", "Neder"]
        );
        assert_eq!(region_key(RegionChoice::LowerThird), "LowerThird");
        assert_eq!(
            region_key(RegionChoice::MolstadtOutskirts),
            "MolstadtOutskirts"
        );
        assert_eq!(region_key(RegionChoice::RailCorridor), "RailCorridor");
        assert_eq!(region_key(RegionChoice::ChasmaFrontier), "ChasmaFrontier");
    }

    #[tokio::test]
    async fn bootstrap_exposes_core_metadata_and_sampled_spawn_heights() {
        let state = test_state(TEST_SEED);
        let app = crate::build_router(state.clone());
        let (status, headers, body) = get_json(&app, "/api/godot/bootstrap").await;

        assert_eq!(status, StatusCode::OK);
        assert!(
            headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .starts_with("application/json"),
            "bootstrap must be JSON"
        );
        assert_eq!(
            headers
                .get(header::CACHE_CONTROL)
                .and_then(|v| v.to_str().ok()),
        Some("no-store, no-transform")
        );

        assert_eq!(body["protocol_version"], serde_json::json!(1));
        assert_eq!(
            body["protocol_version"],
            serde_json::json!(GODOT_PROTOCOL_VERSION)
        );
        // Seed comes from the world meta (config on a fresh DB), never a hard-coded constant.
        assert_eq!(body["world_seed"], serde_json::json!(TEST_SEED));
        assert_ne!(body["world_seed"], serde_json::json!(4_207_374u64));

        // tick_hz is the constant that drives the tick loop's interval and sim dt.
        assert_eq!(body["tick_hz"], serde_json::json!(PUBLIC_TICK_RATE_HZ));
        assert_eq!(body["tick_hz"], serde_json::json!(10));
        assert_eq!(PUBLIC_TICK_INTERVAL_MS, 100);
        assert_eq!(1000 / PUBLIC_TICK_RATE_HZ as u64, PUBLIC_TICK_INTERVAL_MS);

        // Metadata constants sourced from tetra-core and pinned to the client contract.
        assert_eq!(body["chunk_size"], serde_json::json!(CHUNK_SIZE));
        assert_eq!(body["chunk_size"], serde_json::json!(16));
        assert_eq!(body["tile_size"], serde_json::json!(TILE_SIZE));
        assert_eq!(body["tile_size"], serde_json::json!(2.0));
        assert_eq!(
            body["chunk_world_size"],
            serde_json::json!(CHUNK_WORLD_SIZE)
        );
        assert_eq!(body["chunk_world_size"], serde_json::json!(32.0));

        let expected_faces: Vec<&str> = FACE_ORDER.iter().map(|f| f.display_name()).collect();
        assert_eq!(body["faces"], serde_json::json!(expected_faces));
        assert_eq!(
            body["faces"],
            serde_json::json!(["Innangaard", "Chasma", "Perata", "Neder"])
        );

        let spawns = body["spawn_points"]
            .as_object()
            .expect("spawn_points must be an object");
        assert_eq!(spawns.len(), EXPECTED_SPAWNS.len());
        for (key, face_name, x, z) in EXPECTED_SPAWNS {
            let point = spawns
                .get(key)
                .unwrap_or_else(|| panic!("bootstrap missing spawn point {key}"));
            assert_eq!(point["face"], serde_json::json!(face_name), "{key}.face");
            assert_eq!(point["x"], serde_json::json!(x), "{key}.x");
            assert_eq!(point["z"], serde_json::json!(z), "{key}.z");

            let face = parse_face(face_name).expect("expected face name is canonical");
            let sampled = state.gen.sample_height(face, x, z);
            let y = point["y"].as_f64().expect("spawn y is a number") as f32;
            assert_eq!(y, sampled, "{key}.y must equal sample_height(face, x, z)");
            // Cross-check against a fresh generator (deterministic, seed-derived).
            assert_eq!(
                sampled,
                WorldGenerator::new(TEST_SEED).sample_height(face, x, z)
            );
        }

        // ---- Additive hydrology summary ----
        let hydrology = &body["hydrology"];
        assert_eq!(hydrology["model"], "tetra-gravity-head-v1");
        assert_eq!(hydrology["resolution"], serde_json::json!(17));
        let counts = hydrology["counts"].as_object().expect("hydrology.counts object");
        assert!(counts["river_cells"].as_u64().unwrap() > 0);
        assert!(counts["lake_cells"].as_u64().unwrap() > 0);
        let per_face = counts["faces"].as_object().expect("hydrology.counts.faces object");
        for face_name in ["Innangaard", "Chasma", "Perata", "Neder"] {
            let face_counts = per_face
                .get(face_name)
                .unwrap_or_else(|| panic!("hydrology.counts.faces missing {face_name}"));
            assert!(
                face_counts["river_cells"].as_u64().unwrap() > 0,
                "{face_name} must have modeled river reaches"
            );
            assert!(
                face_counts["lake_cells"].as_u64().unwrap() > 0,
                "{face_name} must have modeled lakes"
            );
            assert!(face_counts["river_length_m"].as_f64().unwrap() > 0.0);
            assert!(face_counts["lake_area_m2"].as_f64().unwrap() > 0.0);
        }

        let hotspots = hydrology["hotspots"]
            .as_array()
            .expect("hydrology.hotspots array");
        assert!(
            hotspots.len() >= 3,
            "expected named hydrology hotspots, got {hotspots:?}"
        );
        let inna_hotspots: Vec<&Value> = hotspots
            .iter()
            .filter(|h| h["face"] == "Innangaard")
            .collect();
        assert!(
            inna_hotspots.len() >= 3,
            "expected at least three Innangaard hotspots, got {inna_hotspots:?}"
        );
        // Every hotspot must be an actual wet sample of the kind it claims.
        for hotspot in hotspots {
            let name = hotspot["name"].as_str().expect("hotspot.name");
            let kind = hotspot["kind"].as_str().expect("hotspot.kind");
            let face_name = hotspot["face"].as_str().expect("hotspot.face");
            let face = parse_face(face_name).expect("hotspot face is canonical");
            let x = hotspot["x"].as_f64().expect("hotspot.x") as f32;
            let z = hotspot["z"].as_f64().expect("hotspot.z") as f32;
            let sample = state.gen.sample_water(face, x, z);
            assert!(
                sample.depth > WET_DEPTH_M,
                "hotspot {name} at ({x},{z}) is dry: {sample:?}"
            );
            match kind {
                "river" | "stream" => {
                    assert_eq!(sample.kind, WaterKind::River, "hotspot {name} kind");
                    assert!(sample.speed > 0.0, "hotspot {name} has no flow");
                    let mag = (sample.flow_x * sample.flow_x + sample.flow_z * sample.flow_z).sqrt();
                    assert!((mag - sample.speed).abs() < 1e-3, "hotspot {name} velocity == speed");
                }
                "lake" => {
                    assert_eq!(sample.kind, WaterKind::Lake, "hotspot {name} kind");
                    assert_eq!(sample.speed, 0.0, "lake hotspot {name} must be still");
                    assert_eq!(sample.flow_x, 0.0);
                    assert_eq!(sample.flow_z, 0.0);
                }
                other => panic!("unexpected hotspot kind {other}"),
            }
        }
        // At least one flowing river/stream hotspot within ~120 m of Lower Third spawn.
        let (sx, sz) = (-40.0f32, -140.0f32);
        let near = inna_hotspots.iter().find(|h| {
            matches!(h["kind"].as_str(), Some("river" | "stream"))
                && {
                    let x = h["x"].as_f64().unwrap() as f32;
                    let z = h["z"].as_f64().unwrap() as f32;
                    ((x - sx).powi(2) + (z - sz).powi(2)).sqrt() <= 120.5
                }
        });
        assert!(
            near.is_some(),
            "expected a river/stream hotspot within ~120m of Lower Third spawn: {inna_hotspots:?}"
        );
    }

    #[tokio::test]
    async fn chunk_endpoint_returns_authoritative_terrain_and_empty_delta() {
        let state = test_state(TEST_SEED);
        let app = crate::build_router(state.clone());
        let (status, headers, body) = get_json(&app, "/api/godot/chunks/Innangaard/0/0").await;

        assert_eq!(status, StatusCode::OK);
        assert!(
            headers
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .starts_with("application/json"),
            "chunk payload must be JSON"
        );
        assert_eq!(
            headers
                .get(header::CACHE_CONTROL)
                .and_then(|v| v.to_str().ok()),
        Some("no-store, no-transform")
        );
        assert_eq!(body["protocol_version"], serde_json::json!(1));
        assert_eq!(body["seed"], serde_json::json!(TEST_SEED));

        let terrain = &body["terrain"];
        assert_eq!(
            terrain["coord"],
            serde_json::json!({"face": "Innangaard", "cx": 0, "cy": 0})
        );
        let heights = terrain["heights"].as_array().expect("heights array");
        assert_eq!(heights.len(), (CHUNK_SIZE + 1) * (CHUNK_SIZE + 1));
        assert_eq!(heights.len(), 289);
        assert!(heights.iter().all(|h| h.is_number()), "heights are numeric");
        let ground = terrain["ground"].as_array().expect("ground array");
        assert_eq!(ground.len(), CHUNK_SIZE * CHUNK_SIZE);
        assert_eq!(ground.len(), 256);
        assert!(terrain["props"].is_array(), "props array present");

        // The whole terrain payload decodes to exactly what WorldGenerator produces for this
        // seed. (Compare as typed `ChunkTerrain`, not as `serde_json::Value`: direct f32 JSON
        // uses shortest-f32 numbers while `to_value` widens f32 to f64.)
        let coord = ChunkCoord::new(Face::Innangaard, 0, 0);
        let expected = WorldGenerator::new(TEST_SEED).generate_chunk(coord);
        assert_eq!(expected.heights.len(), 289);
        assert_eq!(expected.ground.len(), 256);
        let returned: ChunkTerrain =
            serde_json::from_value(terrain.clone()).expect("terrain deserializes as ChunkTerrain");
        assert_eq!(returned, expected);
        // The state's generator agrees (same seed + algorithm).
        assert_eq!(returned, state.gen.generate_chunk(coord));

        // Untouched chunk: delta is the canonical empty delta from state.get_or_load_chunk.
        assert_eq!(
            body["delta"],
            serde_json::json!({
                "coord": {"face": "Innangaard", "cx": 0, "cy": 0},
                "version": 0,
                "edits": [],
                "height_deltas": [],
                "voxel_ops": [],
                "removed_pieces": []
            })
        );

        // Negative coordinates and another face resolve to their matching chunks.
        let (status, _, neg) = get_json(&app, "/api/godot/chunks/Chasma/-3/-2").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            neg["terrain"]["coord"],
            serde_json::json!({"face": "Chasma", "cx": -3, "cy": -2})
        );
        assert_eq!(
            neg["delta"]["coord"],
            serde_json::json!({"face": "Chasma", "cx": -3, "cy": -2})
        );
        let expected_neg =
            WorldGenerator::new(TEST_SEED).generate_chunk(ChunkCoord::new(Face::Chasma, -3, -2));
        let returned_neg: ChunkTerrain = serde_json::from_value(neg["terrain"].clone())
            .expect("negative-coordinate terrain deserializes as ChunkTerrain");
        assert_eq!(returned_neg, expected_neg);
    }

    #[tokio::test]
    async fn chunk_endpoint_serves_delta_from_authoritative_state() {
        let state = test_state(TEST_SEED);
        let coord = ChunkCoord::new(Face::Innangaard, 1, -2);
        let delta = ChunkDelta {
            coord,
            version: 9,
            edits: vec![],
            height_deltas: vec![TerrainDeform {
                lx: 3,
                lz: 4,
                dh: -0.75,
                dug_rock: true,
            }],
            voxel_ops: vec![],
            removed_pieces: vec![2],
        };
        // Persist through the same store path `state.get_or_load_chunk` falls back to, with
        // the in-memory chunk map initially empty (as after a server restart).
        state.store.save_chunk_delta(&delta).expect("persist delta");
        assert!(state.chunks.read().await.is_empty());

        let app = crate::build_router(state.clone());
        let (status, _, body) = get_json(&app, "/api/godot/chunks/Innangaard/1/-2").await;
        assert_eq!(status, StatusCode::OK);

        let expected_delta = serde_json::to_value(&delta).unwrap();
        assert_eq!(body["delta"], expected_delta);
        assert_eq!(body["delta"]["version"], serde_json::json!(9));
        assert_eq!(body["delta"]["height_deltas"].as_array().unwrap().len(), 1);
        assert_eq!(body["delta"]["removed_pieces"], serde_json::json!([2]));
        // The first GET loaded the delta from storage into the authoritative in-memory map.
        assert_eq!(state.chunks.read().await.get(&coord), Some(&delta));

        // A live edit (newer version in authoritative state) wins on the next request.
        let mut newer = delta.clone();
        newer.version = 10;
        newer.height_deltas[0].dh = -1.25;
        state.chunks.write().await.insert(coord, newer.clone());
        let (status, _, body2) = get_json(&app, "/api/godot/chunks/Innangaard/1/-2").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body2["delta"], serde_json::to_value(&newer).unwrap());

        // Terrain is still freshly generated server-side even when a delta exists.
        let expected_terrain = WorldGenerator::new(TEST_SEED).generate_chunk(coord);
        let returned_terrain: ChunkTerrain = serde_json::from_value(body["terrain"].clone())
            .expect("terrain deserializes as ChunkTerrain");
        assert_eq!(returned_terrain, expected_terrain);
    }

    #[tokio::test]
    async fn chunk_exposes_water_flow_rail_and_seam_consistent_fields() {
        let state = test_state(TEST_SEED);
        let app = crate::build_router(state.clone());
        // Lower Third hotspot chunk: the stream that reaches the pond near spawn.
        let coord = ChunkCoord::new(Face::Innangaard, -1, -8);
        let (status, _, body) = get_json(&app, "/api/godot/chunks/Innangaard/-1/-8").await;
        assert_eq!(status, StatusCode::OK);

        // Exact additive `water` schema: 17x17 arrays aligned to terrain vertices.
        let water = body["water"].as_object().expect("top-level water object");
        let mut keys: Vec<&str> = water.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["depth", "flow_x", "flow_z", "model", "resolution", "speed"],
            "water schema field names must be stable"
        );
        assert_eq!(water["model"], "tetra-gravity-head-v1");
        assert_eq!(water["resolution"], serde_json::json!(17));
        let mut arrays = Vec::new();
        for field in ["depth", "flow_x", "flow_z", "speed"] {
            let arr = water[field]
                .as_array()
                .unwrap_or_else(|| panic!("water.{field} must be an array"));
            assert_eq!(arr.len(), 289, "water.{field} length");
            assert!(
                arr.iter()
                    .all(|v| v.as_f64().map(|x| x.is_finite()).unwrap_or(false)),
                "water.{field} must be finite numbers"
            );
            arrays.push(
                arr.iter()
                    .map(|v| v.as_f64().unwrap() as f32)
                    .collect::<Vec<f32>>(),
            );
        }
        let (depth, flow_x, flow_z, speed) = (&arrays[0], &arrays[1], &arrays[2], &arrays[3]);
        for i in 0..289 {
            assert!(depth[i] >= 0.0, "depth must be nonnegative at {i}");
            assert!(speed[i] >= 0.0, "speed must be nonnegative at {i}");
            assert!(speed[i].is_finite() && flow_x[i].is_finite() && flow_z[i].is_finite());
            if speed[i] == 0.0 {
                assert_eq!(flow_x[i], 0.0, "still/dry sample {i} must have zero flow_x");
                assert_eq!(flow_z[i], 0.0, "still/dry sample {i} must have zero flow_z");
            } else {
                let mag = (flow_x[i] * flow_x[i] + flow_z[i] * flow_z[i]).sqrt();
                assert!(
                    (mag - speed[i]).abs() < 1e-3,
                    "flow vector magnitude must equal speed at {i}: {mag} vs {}",
                    speed[i]
                );
                assert!(depth[i] > WET_DEPTH_M, "flowing sample {i} must be wet");
            }
        }
        let wet_count = depth.iter().filter(|d| **d > WET_DEPTH_M).count();
        let flowing_count = speed.iter().filter(|s| **s > 0.0).count();
        let lake_count = (0..289)
            .filter(|&i| depth[i] > WET_DEPTH_M && speed[i] == 0.0)
            .count();
        assert!(
            wet_count > 20,
            "Lower Third hotspot chunk must contain visible water, got {wet_count} wet vertices"
        );
        assert!(
            flowing_count > 0,
            "Lower Third hotspot chunk must contain flowing river vertices"
        );
        let _ = lake_count;

        // A pond/lake chunk next to the spawn must expose still water (zero flow).
        let (status, _, lake_body) = get_json(&app, "/api/godot/chunks/Innangaard/-2/-5").await;
        assert_eq!(status, StatusCode::OK);
        let lake_water = lake_body["water"].as_object().expect("lake chunk water");
        let lake_arr = |field: &str| -> Vec<f32> {
            lake_water[field]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap() as f32)
                .collect()
        };
        let (lake_depth, lake_speed) = (lake_arr("depth"), lake_arr("speed"));
        let still_wet = (0..289)
            .filter(|&i| lake_depth[i] > WET_DEPTH_M && lake_speed[i] == 0.0)
            .count();
        assert!(
            still_wet > 20,
            "expected a visible still lake/pond near Lower Third, got {still_wet} still-wet vertices"
        );

        // JSON water must equal the typed worldgen API exactly.
        let expected_water = WorldGenerator::new(TEST_SEED).chunk_water(coord);
        let returned_water: tetra_worldgen::hydrology::ChunkWater =
            serde_json::from_value(body["water"].clone()).expect("water deserializes");
        assert_eq!(returned_water, expected_water);
        // Determinism across fresh generators / repeated calls.
        assert_eq!(
            WorldGenerator::new(TEST_SEED).chunk_water(coord),
            state.gen.chunk_water(coord)
        );

        // Height/water consistency and downhill flow on the actual rendered surface.
        let terrain = &body["terrain"];
        let heights: Vec<f32> = terrain["heights"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let mut wet_forward_checks = 0usize;
        let mut flowing_vertices = 0usize;
        for vz in 0..17 {
            for vx in 0..17 {
                let i = vz * 17 + vx;
                if speed[i] <= 0.0 {
                    continue;
                }
                flowing_vertices += 1;
                let (ox, oz) = coord.world_origin();
                let x = ox + vx as f32 * TILE_SIZE;
                let z = oz + vz as f32 * TILE_SIZE;
                let sample = state.gen.sample_water(Face::Innangaard, x, z);
                assert!(sample.is_flowing());
                // Water surface = final terrain vertex + depth.
                assert!(
                    (sample.water_surface - (heights[i] + depth[i])).abs() < 2e-2,
                    "water surface must sit terrain_y + depth at ({vx},{vz})"
                );
                // Effective head = vertical surface + gravity potential.
                assert!(
                    (
                        sample.effective_head
                            - (heights[i] + depth[i]
                                + tetra_worldgen::hydrology::gravity_potential(
                                    Face::Innangaard,
                                    x,
                                    z,
                                ))
                    )
                        .abs()
                        < 5e-2,
                    "effective head must include the tetra gravity potential"
                );
                let ux = flow_x[i] / speed[i];
                let uz = flow_z[i] / speed[i];
                for step in [0.5f32, 1.0, 2.0] {
                    let ahead = state
                        .gen
                        .sample_water(Face::Innangaard, x + ux * step, z + uz * step);
                    if ahead.is_wet() {
                        wet_forward_checks += 1;
                        assert!(
                            ahead.effective_head <= sample.effective_head + 2e-3,
                            "flow climbs downstream at ({x},{z}) step {step}: {:.3} -> {:.3}",
                            sample.effective_head,
                            ahead.effective_head
                        );
                    }
                }
            }
        }
        assert!(flowing_vertices > 0);
        assert!(
            wet_forward_checks > flowing_vertices,
            "expected wet downstream probes to validate flow direction"
        );

        // Water fields match exactly across the shared chunk edge.
        let (status, _, east_body) = get_json(&app, "/api/godot/chunks/Innangaard/0/-8").await;
        assert_eq!(status, StatusCode::OK);
        let east = &east_body["water"];
        for vz in 0..17 {
            let i = vz * 17 + 16;
            let j = vz * 17;
            for field in ["depth", "flow_x", "flow_z", "speed"] {
                let a = water[field][i].as_f64().unwrap() as f32;
                let b = east[field][j].as_f64().unwrap() as f32;
                assert!(
                    (a - b).abs() < 1e-6,
                    "water.{field} seam mismatch at row {vz}: {a} vs {b}"
                );
            }
        }

        // The chunk response also carries the rail/train scene. The near-quarter
        // chunk east of Lower Third contains track, locomotive and wagons.
        let rail_coord = ChunkCoord::new(Face::Innangaard, 1, -5);
        let (status, _, rail_body) = get_json(&app, "/api/godot/chunks/Innangaard/1/-5").await;
        assert_eq!(status, StatusCode::OK);
        let items = rail_body["rail"]["items"]
            .as_array()
            .expect("rail.items array");
        let kinds: Vec<&str> = items.iter().map(|i| i["kind"].as_str().unwrap()).collect();
        assert!(kinds.contains(&"rail_track"), "near-quarter chunk needs track: {kinds:?}");
        assert!(kinds.contains(&"train_loco"), "near-quarter chunk needs a loco: {kinds:?}");
        assert!(kinds.contains(&"train_wagon"), "near-quarter chunk needs wagons: {kinds:?}");
        let expected_rail = tetra_worldgen::rail::rail_for_chunk(TEST_SEED, rail_coord);
        let returned_rail: tetra_worldgen::rail::RailChunk =
            serde_json::from_value(rail_body["rail"].clone()).expect("rail deserializes");
        assert_eq!(returned_rail, expected_rail);
        assert_eq!(
            rail_body["rail"]["track_count"].as_u64().unwrap() as usize,
            returned_rail.track_count as usize
        );
        // Every train car stands on the sampled (final) terrain height.
        for item in &returned_rail.items {
            if item.kind == "train_loco" || item.kind == "train_wagon" {
                let h = WorldGenerator::new(TEST_SEED).sample_height(Face::Innangaard, item.x, item.z);
                assert!(
                    (item.y - h).abs() < 1e-3,
                    "rail item at ({},{}) y={} != sample_height {h}",
                    item.x,
                    item.z,
                    item.y
                );
            }
        }
    }

    #[tokio::test]
    async fn chunk_endpoint_rejects_bad_faces_and_ints_with_json_400() {
        let state = test_state(TEST_SEED);
        let app = crate::build_router(state);

        let cases = [
            "/api/godot/chunks/innangaard/0/0",   // non-canonical case
            "/api/godot/chunks/INNANGAARD/0/0",   // non-canonical case
            "/api/godot/chunks/Atlantis/0/0",     // unknown face
            "/api/godot/chunks/Innangaard/abc/0", // invalid x
            "/api/godot/chunks/Innangaard/0/1.5", // invalid y
            "/api/godot/chunks/Innangaard/999999999999/0", // x out of range
            "/api/godot/chunks/Innangaard/0/-999999999999", // y out of range
        ];
        for uri in cases {
            let (status, headers, body) = get_json(&app, uri).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
            assert!(
                headers
                    .get(header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .starts_with("application/json"),
                "{uri} must report errors as JSON"
            );
            assert_eq!(
                headers
                    .get(header::CACHE_CONTROL)
                    .and_then(|v| v.to_str().ok()),
        Some("no-store, no-transform")
            );
            let object = body
                .as_object()
                .unwrap_or_else(|| panic!("{uri}: error body must be a JSON object, got {body}"));
            let error = object
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| {
                    panic!("{uri}: error body must contain string \"error\", got {body}")
                });
            assert!(!error.is_empty(), "{uri}: error message must not be empty");
            assert_eq!(
                object.len(),
                1,
                "{uri}: error body must be exactly {{\"error\": ...}}"
            );
        }

        // Canonical face names remain accepted after the error cases.
        let (status, _, _) = get_json(&app, "/api/godot/chunks/Perata/0/0").await;
        assert_eq!(status, StatusCode::OK);
        let (status, _, _) = get_json(&app, "/api/godot/chunks/Neder/0/0").await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn chunk_burst_exceeds_status_budget_without_rate_limiting() {
        let state = test_state(TEST_SEED);
        let app = crate::build_router(state);

        // 64 concurrent initial-chunk requests (> the 60 requests / 10 s public status budget).
        let mut tasks = Vec::new();
        for i in 0..64u32 {
            let app = app.clone();
            let face = FACE_ORDER[(i % 4) as usize].display_name();
            let cx = ((i / 4) % 8) as i32 - 4;
            let cy = (i / 32) as i32 - 1;
            let uri = format!("/api/godot/chunks/{face}/{cx}/{cy}");
            tasks.push(tokio::spawn(async move {
                let response = app
                    .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
                    .await
                    .expect("router response");
                assert_eq!(
                    response.status(),
                    StatusCode::OK,
                    "burst chunk request failed"
                );
            }));
        }
        for task in tasks {
            task.await.expect("chunk burst task panicked");
        }

        // Chunk traffic must not have spent the status limiter's 60-request budget.
        let (status, _, _) = get_json(&app, "/api/status").await;
        assert_eq!(
            status,
            StatusCode::OK,
            "chunk burst consumed the /api/status rate-limit budget"
        );
        let (status, _, _) = get_json(&app, "/api/godot/bootstrap").await;
        assert_eq!(status, StatusCode::OK);
    }
}
