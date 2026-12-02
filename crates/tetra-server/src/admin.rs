use crate::state::AppState;
use crate::storage::{CharacterAdminRow, ChunkAdminRow};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Json;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tetra_core::{
    admin_canonical_message, breach_seam_edge_x, sample_tetra_gravity, ChunkCoord, ChunkDelta,
    Face, Season, ServerMsg, WeatherKind, WorldPos, ADMIN_MAX_SKEW_SECS, HEADER_ADMIN_DEVICE,
    HEADER_ADMIN_NONCE, HEADER_ADMIN_SIGNATURE, HEADER_ADMIN_TIMESTAMP, SIM_SECONDS_PER_DAY,
};

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn unix_now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn unauthorized(msg: &'static str) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "status": "error", "message": msg })),
    )
        .into_response()
}

pub fn parse_admin_verifying_key(hex_str: &str) -> Result<VerifyingKey, String> {
    let raw = hex::decode(hex_str.trim()).map_err(|_| "invalid pubkey hex".to_string())?;
    let arr: [u8; 32] = raw
        .try_into()
        .map_err(|_| "pubkey must be 32 bytes".to_string())?;
    VerifyingKey::from_bytes(&arr).map_err(|_| "invalid ed25519 pubkey".to_string())
}

fn require_signed_admin(
    method: &Method,
    path: &str,
    headers: &HeaderMap,
    body: &[u8],
    state: &AppState,
) -> Result<(), Response> {
    let Some(ref expected_device) = state.config.admin_device_id else {
        return Err(unauthorized("Admin device not configured"));
    };
    let Some(ref expected_pubkey_hex) = state.config.admin_pubkey_hex else {
        return Err(unauthorized("Admin pubkey not configured"));
    };
    let Ok(verifying_key) = parse_admin_verifying_key(expected_pubkey_hex) else {
        return Err(unauthorized("Invalid configured admin pubkey"));
    };

    let device = headers
        .get(HEADER_ADMIN_DEVICE)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if device.is_empty() || !constant_time_eq(device.as_bytes(), expected_device.as_bytes()) {
        return Err(unauthorized("Unauthorized admin device"));
    }

    let ts_str = headers
        .get(HEADER_ADMIN_TIMESTAMP)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    let Ok(ts) = ts_str.parse::<i64>() else {
        return Err(unauthorized("Missing or invalid admin timestamp"));
    };
    let now = unix_now_secs();
    if (now - ts).abs() > ADMIN_MAX_SKEW_SECS {
        return Err(unauthorized("Expired admin timestamp"));
    }

    let nonce = headers
        .get(HEADER_ADMIN_NONCE)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if !(16..=64).contains(&nonce.len()) || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(unauthorized("Missing or invalid admin nonce"));
    }

    let sig_hex = headers
        .get(HEADER_ADMIN_SIGNATURE)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    let Ok(sig_raw) = hex::decode(sig_hex) else {
        return Err(unauthorized("Missing or invalid admin signature"));
    };
    let Ok(sig) = Signature::from_slice(&sig_raw) else {
        return Err(unauthorized("Malformed admin signature"));
    };

    let canonical = admin_canonical_message(method.as_str(), path, ts, nonce, body);
    if verifying_key.verify_strict(&canonical, &sig).is_err() {
        return Err(unauthorized("Signature verification failed"));
    }

    let mut nonces = state
        .admin_nonces
        .lock()
        .map_err(|_| unauthorized("Nonce store unavailable"))?;
    nonces.retain(|_, seen_ts| now - *seen_ts <= 65);
    if nonces.contains_key(nonce) {
        return Err(unauthorized("Replayed admin nonce"));
    }
    nonces.insert(nonce.to_string(), ts);

    Ok(())
}

#[derive(Serialize)]
pub struct AdminClockInfo {
    pub tetra_year: u32,
    pub day_of_year: u32,
    pub season: String,
    pub holiday: Option<String>,
    pub time_of_day: f32,
    pub clunk_lights_on: bool,
    pub day_time_scale: f64,
    pub dev_season_override: Option<String>,
}

#[derive(Serialize)]
pub struct AdminOnlinePlayer {
    pub id: String,
    pub name: String,
    pub social_class: String,
    pub saint: String,
    pub level: u32,
    pub face: String,
    pub x: f32,
    pub z: f32,
    pub slope_deg: f32,
    pub health: f32,
    pub hydration_pct: f32,
    pub core_temp_c: f32,
    pub sleep_debt_pct: f32,
    pub radiation_msv: f32,
    pub achronia_stage: u8,
    pub alive: bool,
}

#[derive(Serialize)]
pub struct AdminOverviewResponse {
    pub seed: u64,
    pub dev_mode: bool,
    pub clock: AdminClockInfo,
    pub weather: String,
    pub weather_override: Option<String>,
    pub global_vilhaelmite_pct: f32,
    pub accounts_count: u64,
    pub online_players: Vec<AdminOnlinePlayer>,
    pub characters: Vec<CharacterAdminRow>,
    pub modified_chunks: Vec<ChunkAdminRow>,
}

pub async fn admin_overview_handler(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    if let Err(resp) = require_signed_admin(&method, uri.path(), &headers, &body, &state) {
        return resp;
    }

    let clock = *state.clock.read().await;
    let weather = *state.weather.read().await;
    let global_vilhaelmite_pct = *state.global_vilhaelmite_pct.read().await;
    let accounts_count = state.store.list_accounts_count().unwrap_or(0);
    let characters = state.store.list_characters(100).unwrap_or_default();
    let modified_chunks = state.store.list_modified_chunks().unwrap_or_default();

    let online_players = {
        let guard = state.players.read().await;
        guard
            .values()
            .map(|p| {
                let s = &p.sheet;
                let g = sample_tetra_gravity(s.pos.face, s.pos.x, s.pos.z);
                AdminOnlinePlayer {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    social_class: s.social_class.label().to_string(),
                    saint: s.saint.short_title().to_string(),
                    level: s.level,
                    face: s.pos.face.display_name().to_string(),
                    x: s.pos.x,
                    z: s.pos.z,
                    slope_deg: g.apparent_slope_deg,
                    health: s.metabolism.health,
                    hydration_pct: s.metabolism.hydration_pct(),
                    core_temp_c: s.metabolism.core_temp_c,
                    sleep_debt_pct: s.metabolism.sleep_debt_pct,
                    radiation_msv: s.metabolism.radiation_msv,
                    achronia_stage: s.metabolism.achronia_stage,
                    alive: s.metabolism.alive,
                }
            })
            .collect()
    };

    Json(AdminOverviewResponse {
        seed: state.seed,
        dev_mode: state.config.dev_mode,
        clock: AdminClockInfo {
            tetra_year: clock.tetra_year(),
            day_of_year: clock.day_of_year() + 1,
            season: clock.season().label().to_string(),
            holiday: clock.holiday().label().map(|s| s.to_string()),
            time_of_day: clock.time_of_day(),
            clunk_lights_on: clock.clunk_lights_on(),
            day_time_scale: clock.config.day_time_scale,
            dev_season_override: clock.dev_season_override.map(|s| s.label().to_string()),
        },
        global_vilhaelmite_pct,
        weather: weather.effective_kind().label().to_string(),
        weather_override: weather.dev_override.map(|w| w.label().to_string()),
        accounts_count,
        online_players,
        characters,
        modified_chunks,
    })
    .into_response()
}

#[derive(Deserialize)]
pub struct AdminClockRequest {
    pub season_override: Option<String>,
    pub weather_override: Option<String>,
    pub day_time_scale: Option<f64>,
    pub advance_days: Option<f64>,
    pub global_vilhaelmite_pct: Option<f32>,
}

pub async fn admin_clock_handler(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    if let Err(resp) = require_signed_admin(&method, uri.path(), &headers, &body, &state) {
        return resp;
    }
    let Ok(req) = serde_json::from_slice::<AdminClockRequest>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": "Invalid JSON body" })),
        )
            .into_response();
    };

    let mut notes = Vec::new();
    {
        let mut clock = state.clock.write().await;
        if let Some(ref mode) = req.season_override {
            match mode.to_ascii_lowercase().as_str() {
                "bloom" => {
                    clock.dev_season_override = Some(Season::Bloom);
                    notes.push("Season forced to Bloom".to_string());
                }
                "morker" => {
                    clock.dev_season_override = Some(Season::Morker);
                    notes.push("Season forced to Morker".to_string());
                }
                "auto" => {
                    clock.dev_season_override = None;
                    notes.push("Season set to natural calendar".to_string());
                }
                _ => {}
            }
        }
        if let Some(scale) = req.day_time_scale {
            if scale.is_finite() && (0.0..=10_000.0).contains(&scale) {
                clock.config.day_time_scale = scale;
                notes.push(format!("Time scale set to {scale:.1}x"));
            }
        }
        if let Some(days) = req.advance_days {
            if days.is_finite() && days > 0.0 && days <= 3650.0 {
                clock.elapsed_sim_seconds += days * SIM_SECONDS_PER_DAY;
                notes.push(format!("Advanced calendar by {days:.1} Tetra days"));
            }
        }
    }

    if let Some(pct) = req.global_vilhaelmite_pct {
        if pct.is_finite() {
            let mut g = state.global_vilhaelmite_pct.write().await;
            *g = pct.clamp(0.0, 100.0);
            notes.push(format!("Vilhaelmite reserve set to {:.1}%", *g));
        }
    }

    if let Some(ref wmode) = req.weather_override {
        let mut w = state.weather.write().await;
        match wmode.to_ascii_lowercase().as_str() {
            "auto" => {
                w.dev_override = None;
                notes.push("Weather set to natural cycle".into());
            }
            "blisteringclear" => {
                w.dev_override = Some(WeatherKind::BlisteringClear);
                notes.push("Weather forced to Blistering Clear".into());
            }
            "smogbreak" => {
                w.dev_override = Some(WeatherKind::SmogBreak);
                notes.push("Weather forced to Smog Cloud Break".into());
            }
            "wildfirehaze" => {
                w.dev_override = Some(WeatherKind::WildfireHaze);
                notes.push("Weather forced to Wildfire Haze".into());
            }
            "drystorm" => {
                w.dev_override = Some(WeatherKind::DryStorm);
                notes.push("Weather forced to Dry Lightning Storm".into());
            }
            "deadcalmdark" => {
                w.dev_override = Some(WeatherKind::DeadCalmDark);
                notes.push("Weather forced to Dead Calm Dark".into());
            }
            "coldmist" => {
                w.dev_override = Some(WeatherKind::ColdMist);
                notes.push("Weather forced to Cold Mist".into());
            }
            "chasmadust" => {
                w.dev_override = Some(WeatherKind::ChasmaDust);
                notes.push("Weather forced to Chasma Dust Squall".into());
            }
            "mountainsnow" => {
                w.dev_override = Some(WeatherKind::MountainSnow);
                notes.push("Weather forced to Mountain Snow".into());
            }
            _ => {}
        }
    }

    state.persist_world_meta().await;
    if !notes.is_empty() {
        state
            .broadcast(ServerMsg::SystemLog {
                message: format!("[ADMIN] {}", notes.join("; ")),
            })
            .await;
    }

    Json(serde_json::json!({ "status": "ok", "notes": notes })).into_response()
}

#[derive(Deserialize)]
pub struct AdminBroadcastRequest {
    pub message: String,
}

pub async fn admin_broadcast_handler(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    if let Err(resp) = require_signed_admin(&method, uri.path(), &headers, &body, &state) {
        return resp;
    }
    let Ok(req) = serde_json::from_slice::<AdminBroadcastRequest>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": "Invalid JSON body" })),
        )
            .into_response();
    };
    let msg = req.message.trim();
    if msg.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": "Empty message" })),
        )
            .into_response();
    }
    state
        .broadcast(ServerMsg::SystemLog {
            message: format!("[TTV / ADMIN] {msg}"),
        })
        .await;
    Json(serde_json::json!({ "status": "ok" })).into_response()
}

#[derive(Deserialize)]
pub struct AdminPlayerActionRequest {
    pub player_id: String,
    pub action: String,
    pub face: Option<Face>,
    pub x: Option<f32>,
    pub z: Option<f32>,
}

pub async fn admin_player_action_handler(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    if let Err(resp) = require_signed_admin(&method, uri.path(), &headers, &body, &state) {
        return resp;
    }
    let Ok(req) = serde_json::from_slice::<AdminPlayerActionRequest>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": "Invalid JSON body" })),
        )
            .into_response();
    };

    match req.action.as_str() {
        "heal" => {
            let sync = {
                let mut players = state.players.write().await;
                let Some(p) = players.get_mut(&req.player_id) else {
                    return (
                        StatusCode::NOT_FOUND,
                        Json(serde_json::json!({ "status": "error", "message": "Player not online" })),
                    )
                        .into_response();
                };
                p.sheet.metabolism = tetra_core::Metabolism::healthy();
                p.sheet.cause_of_death = None;
                let _ = state.store.save_character(&p.sheet);
                (p.tx.clone(), p.sheet.clone())
            };
            let _ = sync.0.send(ServerMsg::CharacterSync {
                character: sync.1,
                log_messages: vec!["[ADMIN] Medical triage restored full vitals.".into()],
            });
            Json(serde_json::json!({ "status": "ok" })).into_response()
        }
        "teleport" => {
            let sync = {
                let mut players = state.players.write().await;
                let Some(p) = players.get_mut(&req.player_id) else {
                    return (
                        StatusCode::NOT_FOUND,
                        Json(serde_json::json!({ "status": "error", "message": "Player not online" })),
                    )
                        .into_response();
                };
                let face = req.face.unwrap_or(Face::Innangaard);
                let tx = req.x.unwrap_or(breach_seam_edge_x(0.0) - 90.0);
                let tz = req.z.unwrap_or(0.0);
                let ty = state.gen.sample_ground_height(face, tx, tz);
                p.sheet.pos = WorldPos::new(face, tx, ty, tz);
                let _ = state.store.save_character(&p.sheet);
                (p.tx.clone(), p.sheet.clone())
            };
            let npcs = state.npc_snapshots().await;
            let _ = sync.0.send(ServerMsg::Welcome {
                seed: state.seed,
                character: sync.1,
                clock: *state.clock.read().await,
                global_vilhaelmite_pct: *state.global_vilhaelmite_pct.read().await,
                dev_mode: state.config.dev_mode,
                weather: *state.weather.read().await,
                npcs,
            });
            Json(serde_json::json!({ "status": "ok" })).into_response()
        }
        "kick" => {
            let removed = {
                let mut players = state.players.write().await;
                players.remove(&req.player_id)
            };
            if let Some(p) = removed {
                let _ = state.store.save_character(&p.sheet);
                let _ = p.tx.send(ServerMsg::Error {
                    message: "Disconnected by server administrator.".into(),
                });
                Json(serde_json::json!({ "status": "ok" })).into_response()
            } else {
                (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({ "status": "error", "message": "Player not online" })),
                )
                    .into_response()
            }
        }
        _ => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": "Unknown action" })),
        )
            .into_response(),
    }
}

#[derive(Deserialize)]
pub struct AdminChunkResetRequest {
    pub face: String,
    pub cx: i32,
    pub cy: i32,
}

pub async fn admin_chunk_reset_handler(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    if let Err(resp) = require_signed_admin(&method, uri.path(), &headers, &body, &state) {
        return resp;
    }
    let Ok(req) = serde_json::from_slice::<AdminChunkResetRequest>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": "Invalid JSON body" })),
        )
            .into_response();
    };

    let face = match req.face.to_ascii_lowercase().as_str() {
        "innangaard" => Face::Innangaard,
        "chasma" => Face::Chasma,
        "perata" => Face::Perata,
        "neder" => Face::Neder,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "status": "error", "message": "Unknown face" })),
            )
                .into_response();
        }
    };
    let coord = ChunkCoord::new(face, req.cx, req.cy);
    {
        let mut chunks = state.chunks.write().await;
        chunks.remove(&coord);
    }
    let _ = state.store.delete_chunk_delta(coord);
    state
        .broadcast(ServerMsg::ChunkSync {
            delta: ChunkDelta::empty(coord),
        })
        .await;
    Json(serde_json::json!({ "status": "ok" })).into_response()
}

pub async fn admin_export_db_handler(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
    body: Bytes,
) -> Response {
    if let Err(resp) = require_signed_admin(&method, uri.path(), &headers, &body, &state) {
        return resp;
    }
    match state.store.snapshot_db_bytes() {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (
                    header::CONTENT_DISPOSITION,
                    "attachment; filename=\"tetra-backup.db\"",
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "status": "error", "message": e })),
        )
            .into_response(),
    }
}
