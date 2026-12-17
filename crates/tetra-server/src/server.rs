use crate::admin::{
    admin_broadcast_handler, admin_chunk_reset_handler, admin_clock_handler,
    admin_export_db_handler, admin_overview_handler, admin_player_action_handler,
};
use crate::state::{AppState, ConnectedPlayer};
use crate::status::{
    extract_client_ip, refresh_public_status, unix_now_secs, PUBLIC_TICK_INTERVAL_MS,
};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Extension, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tetra_core::{
    sample_tetra_gravity, try_cross_face_seam, ActivityLevel, ChunkCoord, ChunkDelta, ChunkEdit,
    ClientMsg, Face, ItemKind, ServerMsg, StructureKind, CHUNK_SIZE,
};
use tetra_sim::{
    advance_blueprint_or_collect, apply_edit, apply_terrain_deform, apply_voxel_op, craft_recipe,
    deconstruct_interior_piece, disengage_npc, engage_npc, evaluate_npc_option,
    npc_dialogue_options, relieve_metabolism, roll_character, sample_radiation_msv_hr,
    step_metabolism, step_npcs, tick_industrial_automation, use_item, EnvironmentSample,
    RadiationSource,
};
use tetra_worldgen::{tile_hash, PropKind};
use tokio::sync::mpsc;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    seed: u64,
    season: &'static str,
    day: u32,
    online_players: usize,
    global_vilhaelmite_pct: f32,
}

#[derive(Deserialize)]
struct AuthLoginRequest {
    account_id: String,
    auth_key_hex: String,
    handle: String,
}

#[derive(Serialize)]
struct AuthLoginResponse {
    status: &'static str,
    account_id: String,
    created: bool,
    session_token: String,
}

pub fn build_router(state: Arc<AppState>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin([
            HeaderValue::from_static("https://tetra.falcontechnix.com"),
            HeaderValue::from_static("https://falcontechnix.com"),
            HeaderValue::from_static("http://localhost:8080"),
            HeaderValue::from_static("http://127.0.0.1:8080"),
        ])
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([header::CONTENT_TYPE]);

    let mut app = Router::new()
        .route("/health", get(health_handler))
        .route("/api/status", get(public_status_handler))
        .route("/api/auth/login", post(auth_login_handler))
        .route("/ws", get(ws_handler))
        .merge(crate::godot::godot_router())
        .with_state(state.clone())
        .layer(cors);

    if let Some(ref web_dir) = state.config.web_dir {
        if Path::new(web_dir).exists() {
            app = app
                .fallback_service(ServeDir::new(web_dir))
                .layer(SetResponseHeaderLayer::overriding(
                    header::HeaderName::from_static("cross-origin-opener-policy"),
                    HeaderValue::from_static("same-origin"),
                ))
                .layer(SetResponseHeaderLayer::overriding(
                    header::HeaderName::from_static("cross-origin-embedder-policy"),
                    HeaderValue::from_static("require-corp"),
                ));
        }
    }

    app
}

/// Private admin-only router bound strictly to an internal interface (never public `0.0.0.0:8080`).
/// Has zero CORS headers and requires Ed25519 device signatures on every endpoint.
pub fn build_admin_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/api/admin/overview", get(admin_overview_handler))
        .route("/api/admin/clock", post(admin_clock_handler))
        .route("/api/admin/broadcast", post(admin_broadcast_handler))
        .route("/api/admin/player/action", post(admin_player_action_handler))
        .route("/api/admin/chunk/reset", post(admin_chunk_reset_handler))
        .route("/api/admin/export-db", get(admin_export_db_handler))
        .with_state(state)
}

fn rate_limited_response() -> Response {
    (
        StatusCode::TOO_MANY_REQUESTS,
        [
            (header::RETRY_AFTER, "5"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Json(serde_json::json!({
            "status": "error",
            "message": "Rate limit exceeded"
        })),
    )
        .into_response()
}

async fn health_handler(
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let client_ip = extract_client_ip(&headers, peer.map(|Extension(c)| c.0));
    if !state.rate_limiter.check_and_record(client_ip) {
        return rate_limited_response();
    }
    let clock = *state.clock.read().await;
    let online_players = state.players.read().await.len();
    let global_vilhaelmite_pct = *state.global_vilhaelmite_pct.read().await;
    Json(HealthResponse {
        status: "ok",
        seed: state.seed,
        season: clock.season().label(),
        day: clock.day_of_year() + 1,
        online_players,
        global_vilhaelmite_pct,
    })
    .into_response()
}

async fn public_status_handler(
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let client_ip = extract_client_ip(&headers, peer.map(|Extension(c)| c.0));
    if !state.rate_limiter.check_and_record(client_ip) {
        return rate_limited_response();
    }
    let bytes = state.public_status_json.read().await.clone();
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (
                header::CACHE_CONTROL,
                "public, max-age=2, stale-while-revalidate=5",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        (*bytes).clone(),
    )
        .into_response()
}

async fn auth_login_handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AuthLoginRequest>,
) -> impl IntoResponse {
    match state
        .store
        .register_or_verify_account(&req.account_id, &req.handle, &req.auth_key_hex)
    {
        Ok(created) => match state.store.issue_session(&req.account_id) {
            Ok(session_token) => (
                StatusCode::OK,
                Json(serde_json::json!(AuthLoginResponse {
                    status: "ok",
                    account_id: req.account_id,
                    created,
                    session_token,
                })),
            ),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "status": "error", "message": e })),
            ),
        },
        Err(e) => (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "status": "error", "message": e })),
        ),
    }
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

async fn sync_neighbor_chunks(
    state: &Arc<AppState>,
    player_id: &str,
    center: ChunkCoord,
) {
    let coords = center.neighbors_radius(1);
    let mut to_send = Vec::new();

    {
        let mut guard = state.players.write().await;
        if let Some(p) = guard.get_mut(player_id) {
            for c in coords {
                if p.sent_chunks.insert(c) {
                    to_send.push(c);
                }
            }
        }
    }

    let tx = {
        let guard = state.players.read().await;
        guard.get(player_id).map(|p| p.tx.clone())
    };
    if let Some(tx) = tx {
        for c in to_send {
            if let Ok(delta) = state.get_or_load_chunk(c).await {
                if !delta.edits.is_empty() || !delta.height_deltas.is_empty() {
                    let _ = tx.send(ServerMsg::ChunkSync { delta });
                }
            }
        }
    }
}

async fn handle_socket(socket: WebSocket, state: Arc<AppState>) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<ServerMsg>();

    let writer_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if let Ok(json) = serde_json::to_string(&msg) {
                if ws_tx.send(Message::Text(json.into())).await.is_err() {
                    break;
                }
            }
        }
    });

    let mut player_id: Option<String> = None;

    while let Some(Ok(frame)) = ws_rx.next().await {
        let text = match frame {
            Message::Text(t) => t,
            Message::Close(_) => break,
            _ => continue,
        };

        let client_msg: ClientMsg = match serde_json::from_str(&text) {
            Ok(m) => m,
            Err(e) => {
                let _ = out_tx.send(ServerMsg::Error {
                    message: format!("Invalid message: {e}"),
                });
                continue;
            }
        };

        match client_msg {
            ClientMsg::Join {
                name,
                region,
                disposition,
                account_id,
                auth_key_hex,
                appearance,
            } => {
                let clean_name = if name.trim().is_empty() {
                    "Traveler".to_string()
                } else {
                    name.trim().chars().take(28).collect()
                };

                let verified_account = if let (Some(aid), Some(akey)) = (account_id, auth_key_hex) {
                    match state.store.register_or_verify_account(&aid, &clean_name, &akey) {
                        Ok(_) => Some(aid),
                        Err(message) => {
                            let _ = out_tx.send(ServerMsg::Error { message });
                            continue;
                        }
                    }
                } else {
                    None
                };

                let sheet = if let Some(ref aid) = verified_account {
                    match state.store.load_active_character_by_account(aid) {
                        Ok(Some(existing)) => existing,
                        _ => {
                            let nonce = state.store.next_nonce().unwrap_or(1);
                            let mut rolled = roll_character(
                                state.seed,
                                nonce,
                                clean_name.clone(),
                                region,
                                disposition,
                                &state.gen,
                            );
                            if let Some(app) = appearance.clone() {
                                rolled.appearance = app;
                            }
                            let _ = state.store.save_character_for_account(aid, &rolled);
                            rolled
                        }
                    }
                } else {
                    match state.store.load_active_character_by_name(&clean_name) {
                        Ok(Some(existing)) => existing,
                        _ => {
                            let nonce = state.store.next_nonce().unwrap_or(1);
                            let mut rolled = roll_character(
                                state.seed,
                                nonce,
                                clean_name.clone(),
                                region,
                                disposition,
                                &state.gen,
                            );
                            if let Some(app) = appearance {
                                rolled.appearance = app;
                            }
                            let _ = state.store.save_character(&rolled);
                            rolled
                        }
                    }
                };

                let pid = sheet.id.clone();
                let center = sheet.pos.chunk_coord();
                player_id = Some(pid.clone());

                {
                    let mut guard = state.players.write().await;
                    guard.insert(
                        pid.clone(),
                        ConnectedPlayer {
                            sheet: sheet.clone(),
                            activity: ActivityLevel::Resting,
                            last_moved_ms: 0,
                            connected_at_unix: unix_now_secs(),
                            sent_chunks: HashSet::new(),
                            tx: out_tx.clone(),
                        },
                    );
                    state.peak_online.fetch_max(guard.len(), Ordering::Relaxed);
                }

                let clock = *state.clock.read().await;
                let weather = *state.weather.read().await;
                let global_vilhaelmite_pct = *state.global_vilhaelmite_pct.read().await;
                let npcs = state.npc_snapshots().await;
                let _ = out_tx.send(ServerMsg::Welcome {
                    seed: state.seed,
                    character: sheet.clone(),
                    clock,
                    global_vilhaelmite_pct,
                    dev_mode: state.config.dev_mode,
                    weather,
                    npcs,
                });

                sync_neighbor_chunks(&state, &pid, center).await;
                refresh_public_status(&state, true).await;
                state
                    .broadcast(ServerMsg::SystemLog {
                        message: format!("{} ({}) entered the shard.", sheet.name, sheet.saint.short_title()),
                    })
                    .await;
            }

            ClientMsg::Move { pos, yaw } => {
                let Some(ref pid) = player_id else { continue };
                let mut new_center = None;
                {
                    let mut guard = state.players.write().await;
                    if let Some(p) = guard.get_mut(pid) {
                        if !p.sheet.metabolism.alive {
                            continue;
                        }
                        let mut clamped = try_cross_face_seam(pos).unwrap_or(pos);
                        let g = sample_tetra_gravity(clamped.face, clamped.x, clamped.z);
                        if !g.in_breach_seam && g.dist_to_edge_m < -2.0 {
                            continue;
                        }
                        let base_h = state.gen.sample_ground_height(clamped.face, clamped.x, clamped.z);
                        let cc = ChunkCoord::from_world(clamped.face, clamped.x, clamped.z);
                        // Allow free 3D vertical exploration across tunnels, spires, and mounds
                        clamped.y = clamped.y.clamp(base_h - 32.0, base_h + 64.0);
                        p.sheet.pos = clamped;
                        p.sheet.yaw = yaw;
                        p.activity = ActivityLevel::Walking;
                        p.last_moved_ms = now_ms();
                        new_center = Some(cc);
                    }
                }
                if let Some(cc) = new_center {
                    sync_neighbor_chunks(&state, pid, cc).await;
                }
            }

            ClientMsg::PlaceEdit {
                coord,
                lx,
                lz,
                kind,
            } => {
                let Some(ref pid) = player_id else { continue };
                let (author, alive) = {
                    let guard = state.players.read().await;
                    match guard.get(pid) {
                        Some(p) => (p.sheet.name.clone(), p.sheet.metabolism.alive),
                        None => continue,
                    }
                };
                if !alive {
                    continue;
                }

                let _ = state.get_or_load_chunk(coord).await;
                let edit = ChunkEdit {
                    lx,
                    lz,
                    kind,
                    author,
                };
                let result = {
                    let mut chunks = state.chunks.write().await;
                    let delta = chunks
                        .entry(coord)
                        .or_insert_with(|| ChunkDelta::empty(coord));
                    match apply_edit(delta, edit.clone()) {
                        Ok(mined) => {
                            let ver = delta.version;
                            let _ = state.store.save_chunk_delta(delta);
                            Ok((ver, mined))
                        }
                        Err(e) => Err(e),
                    }
                };

                match result {
                    Ok((version, _)) => {
                        state
                            .broadcast(ServerMsg::ChunkPatched {
                                coord,
                                version,
                                edit,
                            })
                            .await;
                    }
                    Err(message) => {
                        let _ = out_tx.send(ServerMsg::Error { message });
                    }
                }
            }

            ClientMsg::MineVilhaelmite { coord, lx, lz } => {
                let Some(ref pid) = player_id else { continue };
                let author = {
                    let guard = state.players.read().await;
                    match guard.get(pid) {
                        Some(p) if p.sheet.metabolism.alive => p.sheet.name.clone(),
                        _ => continue,
                    }
                };
                let _ = state.get_or_load_chunk(coord).await;
                let terrain = state.gen.generate_chunk(coord);
                let has_surface_node = terrain.props.iter().any(|p| {
                    p.kind == PropKind::VilhaelmiteNode && p.lx == lx && p.lz == lz
                });
                let min_dig = if coord.face == tetra_core::Face::Chasma {
                    -1.0
                } else {
                    -3.0
                };
                let edit = ChunkEdit {
                    lx,
                    lz,
                    kind: StructureKind::MinedVilhaelmite,
                    author,
                };
                let res = {
                    let mut chunks = state.chunks.write().await;
                    let delta = chunks
                        .entry(coord)
                        .or_insert_with(|| ChunkDelta::empty(coord));
                    let dug_seam = delta.height_offset_at(lx, lz) <= min_dig;
                    if !has_surface_node && !dug_seam {
                        Err("No exposed Vilhaelmite seam here. Dig deeper or search Chasma quarries.".into())
                    } else {
                        match apply_edit(delta, edit.clone()) {
                            Ok(mined) => {
                                let ver = delta.version;
                                let _ = state.store.save_chunk_delta(delta);
                                Ok((ver, mined))
                            }
                            Err(e) => Err(e),
                        }
                    }
                };
                match res {
                    Ok((version, mined)) => {
                        if mined {
                            let mut pct = state.global_vilhaelmite_pct.write().await;
                            *pct = (*pct - 0.02).max(0.0);
                        }
                        let updated_sheet = {
                            let mut guard = state.players.write().await;
                            if let Some(p) = guard.get_mut(pid) {
                                let _ = p.sheet.inventory.add_item(ItemKind::RawVilhaelmite, 1);
                                p.sheet.inventory.degrade_tool(ItemKind::Pickaxe, 0.02);
                                p.sheet.metabolism.radiation_msv += 6.0;
                                p.activity = ActivityLevel::Exerting;
                                let _ = state.store.save_character(&p.sheet);
                                Some(p.sheet.clone())
                            } else {
                                None
                            }
                        };
                        if let Some(sheet) = updated_sheet {
                            let _ = out_tx.send(ServerMsg::CharacterSync {
                                character: sheet,
                                log_messages: vec!["Extracted 1x Raw Vilhaelmite.".into()],
                            });
                        }
                        state
                            .broadcast(ServerMsg::ChunkPatched {
                                coord,
                                version,
                                edit,
                            })
                            .await;
                    }
                    Err(message) => {
                        let _ = out_tx.send(ServerMsg::Error { message });
                    }
                }
            }

            ClientMsg::DeformTerrain { coord, lx, lz, dh } => {
                let Some(ref pid) = player_id else { continue };
                let alive = {
                    let guard = state.players.read().await;
                    guard
                        .get(pid)
                        .map(|p| p.sheet.metabolism.alive)
                        .unwrap_or(false)
                };
                if !alive {
                    continue;
                }
                let _ = state.get_or_load_chunk(coord).await;
                let res = {
                    let mut chunks = state.chunks.write().await;
                    let delta = chunks
                        .entry(coord)
                        .or_insert_with(|| ChunkDelta::empty(coord));
                    match apply_terrain_deform(delta, lx, lz, dh) {
                        Ok((deform, loot, rad)) => {
                            let ver = delta.version;
                            let _ = state.store.save_chunk_delta(delta);
                            Ok((ver, deform, loot, rad))
                        }
                        Err(e) => Err(e),
                    }
                };
                match res {
                    Ok((version, deform, loot, rad)) => {
                        let mut logs = Vec::new();
                        let updated = {
                            let mut guard = state.players.write().await;
                            if let Some(p) = guard.get_mut(pid) {
                                for (k, q) in loot {
                                    if p.sheet.inventory.add_item(k, q).is_ok() {
                                        logs.push(format!("Dug {}x {}.", q, k.label()));
                                    }
                                }
                                if dh < 0.0 {
                                    p.sheet.inventory.degrade_tool(ItemKind::Pickaxe, 0.015);
                                }
                                p.sheet.metabolism.radiation_msv += rad;
                                p.activity = ActivityLevel::Exerting;
                                let _ = state.store.save_character(&p.sheet);
                                Some(p.sheet.clone())
                            } else {
                                None
                            }
                        };
                        if let Some(sheet) = updated {
                            let _ = out_tx.send(ServerMsg::CharacterSync {
                                character: sheet,
                                log_messages: logs,
                            });
                        }
                        state
                            .broadcast(ServerMsg::TerrainDeformed {
                                coord,
                                version,
                                deform,
                            })
                            .await;
                    }
                    Err(message) => {
                        let _ = out_tx.send(ServerMsg::Error { message });
                    }
                }
            }

            ClientMsg::VoxelEdit { coord, op } => {
                let Some(ref pid) = player_id else { continue };
                let alive = {
                    let guard = state.players.read().await;
                    guard
                        .get(pid)
                        .map(|p| p.sheet.metabolism.alive)
                        .unwrap_or(false)
                };
                if !alive {
                    continue;
                }
                let _ = state.get_or_load_chunk(coord).await;
                let res = {
                    let mut chunks = state.chunks.write().await;
                    let delta = chunks
                        .entry(coord)
                        .or_insert_with(|| ChunkDelta::empty(coord));
                    match apply_voxel_op(delta, op, &state.gen) {
                        Ok((loot, rad, msg)) => {
                            let ver = delta.version;
                            let _ = state.store.save_chunk_delta(delta);
                            Ok((ver, loot, rad, msg))
                        }
                        Err(e) => Err(e),
                    }
                };
                match res {
                    Ok((version, loot, rad, msg)) => {
                        let mut logs = vec![msg];
                        let updated = {
                            let mut guard = state.players.write().await;
                            if let Some(p) = guard.get_mut(pid) {
                                for (k, q) in loot {
                                    let _ = p.sheet.inventory.add_item(k, q);
                                }
                                if op.strength < 0.0 {
                                    p.sheet.inventory.degrade_tool(ItemKind::Pickaxe, 0.012);
                                }
                                p.sheet.metabolism.radiation_msv += rad;
                                p.activity = ActivityLevel::Exerting;
                                let _ = state.store.save_character(&p.sheet);
                                Some(p.sheet.clone())
                            } else {
                                None
                            }
                        };
                        if let Some(sheet) = updated {
                            let _ = out_tx.send(ServerMsg::CharacterSync {
                                character: sheet,
                                log_messages: logs.drain(..).collect(),
                            });
                        }
                        state
                            .broadcast(ServerMsg::VoxelEdited { coord, version, op })
                            .await;
                    }
                    Err(message) => {
                        let _ = out_tx.send(ServerMsg::Error { message });
                    }
                }
            }

            ClientMsg::DeconstructPiece {
                coord,
                piece_id,
                piece_label,
            } => {
                let Some(ref pid) = player_id else { continue };
                let _ = state.get_or_load_chunk(coord).await;
                let mut guard = state.players.write().await;
                let Some(p) = guard.get_mut(pid) else {
                    continue;
                };
                if !p.sheet.metabolism.alive {
                    continue;
                }
                let res = {
                    let mut chunks = state.chunks.write().await;
                    let delta = chunks
                        .entry(coord)
                        .or_insert_with(|| ChunkDelta::empty(coord));
                    match deconstruct_interior_piece(
                        delta,
                        piece_id,
                        &piece_label,
                        &mut p.sheet.inventory,
                    ) {
                        Ok(msg) => {
                            let ver = delta.version;
                            let _ = state.store.save_chunk_delta(delta);
                            Ok((ver, msg))
                        }
                        Err(e) => Err(e),
                    }
                };
                match res {
                    Ok((version, msg)) => {
                        p.activity = ActivityLevel::Exerting;
                        let _ = state.store.save_character(&p.sheet);
                        let sheet = p.sheet.clone();
                        drop(guard);
                        let _ = out_tx.send(ServerMsg::CharacterSync {
                            character: sheet,
                            log_messages: vec![msg],
                        });
                        state
                            .broadcast(ServerMsg::PieceRemoved {
                                coord,
                                version,
                                piece_id,
                            })
                            .await;
                    }
                    Err(message) => {
                        drop(guard);
                        let _ = out_tx.send(ServerMsg::Error { message });
                    }
                }
            }

            ClientMsg::EngageNpc { npc_id } => {
                let Some(ref pid) = player_id else { continue };
                let p_pos = {
                    let guard = state.players.read().await;
                    guard.get(pid).map(|p| p.sheet.pos)
                };
                if let Some(pos) = p_pos {
                    let mut npcs = state.npcs.write().await;
                    engage_npc(&mut npcs, &npc_id, pos.x, pos.z);
                }
            }

            ClientMsg::DisengageNpc { npc_id } => {
                if player_id.is_some() {
                    let mut npcs = state.npcs.write().await;
                    disengage_npc(&mut npcs, &npc_id);
                }
            }

            ClientMsg::TalkNpc { npc_id, option_idx } => {
                let Some(ref pid) = player_id else { continue };
                let p_pos = {
                    let guard = state.players.read().await;
                    guard.get(pid).map(|p| p.sheet.pos)
                };
                let npc_info = {
                    let mut npcs = state.npcs.write().await;
                    if let Some(pos) = p_pos {
                        engage_npc(&mut npcs, &npc_id, pos.x, pos.z);
                    }
                    npcs.iter()
                        .find(|n| n.snap.id == npc_id)
                        .map(|n| (n.snap.name.clone(), n.snap.role))
                };
                let Some((npc_name, role)) = npc_info else {
                    let _ = out_tx.send(ServerMsg::Error {
                        message: "Citizen is out of range.".into(),
                    });
                    continue;
                };
                let opts = npc_dialogue_options(role);
                let Some(opt) = opts.get(option_idx) else {
                    continue;
                };
                let mut guard = state.players.write().await;
                if let Some(p) = guard.get_mut(pid) {
                    let (_ok, reply, granted) = evaluate_npc_option(&mut p.sheet, opt);
                    let mut logs = vec![format!("{npc_name}: {reply}")];
                    if let Some(item) = granted {
                        logs.push(format!("Received 1x {} from {}.", item.label(), npc_name));
                    }
                    let _ = state.store.save_character(&p.sheet);
                    let _ = out_tx.send(ServerMsg::CharacterSync {
                        character: p.sheet.clone(),
                        log_messages: logs,
                    });
                }
            }

            ClientMsg::InteractStructure { coord, lx, lz } => {
                let Some(ref pid) = player_id else { continue };
                let _ = state.get_or_load_chunk(coord).await;
                let res = {
                    let mut players = state.players.write().await;
                    let Some(p) = players.get_mut(pid) else {
                        continue;
                    };
                    if !p.sheet.metabolism.alive {
                        continue;
                    }
                    let mut chunks = state.chunks.write().await;
                    let Some(delta) = chunks.get_mut(&coord) else {
                        let _ = out_tx.send(ServerMsg::Error {
                            message: "No structure on that chunk.".into(),
                        });
                        continue;
                    };
                    match advance_blueprint_or_collect(delta, lx, lz, &mut p.sheet.inventory) {
                        Ok((edit, msg)) => {
                            let ver = delta.version;
                            let _ = state.store.save_chunk_delta(delta);
                            p.activity = ActivityLevel::Exerting;
                            let _ = state.store.save_character(&p.sheet);
                            Ok((ver, edit, p.sheet.clone(), msg))
                        }
                        Err(e) => Err(e),
                    }
                };
                match res {
                    Ok((version, edit, sheet, msg)) => {
                        let _ = out_tx.send(ServerMsg::CharacterSync {
                            character: sheet,
                            log_messages: vec![msg],
                        });
                        state
                            .broadcast(ServerMsg::ChunkPatched {
                                coord,
                                version,
                                edit,
                            })
                            .await;
                    }
                    Err(message) => {
                        let _ = out_tx.send(ServerMsg::Error { message });
                    }
                }
            }

            ClientMsg::GatherNearby => {
                let Some(ref pid) = player_id else { continue };
                let updated = {
                    let mut guard = state.players.write().await;
                    if let Some(p) = guard.get_mut(pid) {
                        if !p.sheet.metabolism.alive {
                            continue;
                        }
                        let h = tile_hash(
                            state.seed ^ now_ms(),
                            p.sheet.pos.face,
                            p.sheet.pos.x as i32,
                            p.sheet.pos.z as i32,
                        );
                        let item = match h % 4 {
                            0 => ItemKind::BloomHerb,
                            1 => ItemKind::MorkerMoss,
                            2 => ItemKind::Timber,
                            _ => ItemKind::CleanWater,
                        };
                        let msg = match p.sheet.inventory.add_item(item, 1) {
                            Ok(()) => format!("Foraged 1x {}.", item.label()),
                            Err(e) => e,
                        };
                        let _ = state.store.save_character(&p.sheet);
                        Some((p.sheet.clone(), msg))
                    } else {
                        None
                    }
                };
                if let Some((sheet, msg)) = updated {
                    let _ = out_tx.send(ServerMsg::CharacterSync {
                        character: sheet,
                        log_messages: vec![msg],
                    });
                }
            }

            ClientMsg::Craft { recipe } => {
                let Some(ref pid) = player_id else { continue };
                let (pos, cc) = {
                    let guard = state.players.read().await;
                    match guard.get(pid) {
                        Some(p) => (p.sheet.pos, p.sheet.pos.chunk_coord()),
                        None => continue,
                    }
                };
                let _ = state.get_or_load_chunk(cc).await;
                let has_heat = {
                    let chunks = state.chunks.read().await;
                    chunks
                        .get(&cc)
                        .map(|d| {
                            d.edits.iter().any(|e| {
                                matches!(
                                    e.kind,
                                    StructureKind::VilhaelmiteGenerator { active: true, .. }
                                        | StructureKind::BlackoutShelter
                                ) && {
                                    let (ex, ez) = cc.tile_world_center(e.lx, e.lz);
                                    ((ex - pos.x).powi(2) + (ez - pos.z).powi(2)).sqrt() < 10.0
                                }
                            })
                        })
                        .unwrap_or(false)
                };

                let mut guard = state.players.write().await;
                if let Some(p) = guard.get_mut(pid) {
                    match craft_recipe(&mut p.sheet, recipe, has_heat, true) {
                        Ok(msg) => {
                            let _ = state.store.save_character(&p.sheet);
                            let _ = out_tx.send(ServerMsg::CharacterSync {
                                character: p.sheet.clone(),
                                log_messages: vec![msg],
                            });
                        }
                        Err(e) => {
                            let _ = out_tx.send(ServerMsg::Error { message: e });
                        }
                    }
                }
            }

            ClientMsg::UseItem { item } => {
                let Some(ref pid) = player_id else { continue };
                let mut guard = state.players.write().await;
                if let Some(p) = guard.get_mut(pid) {
                    match use_item(&mut p.sheet, item) {
                        Ok(logs) => {
                            let _ = state.store.save_character(&p.sheet);
                            let _ = out_tx.send(ServerMsg::CharacterSync {
                                character: p.sheet.clone(),
                                log_messages: logs,
                            });
                        }
                        Err(e) => {
                            let _ = out_tx.send(ServerMsg::Error { message: e });
                        }
                    }
                }
            }

            ClientMsg::Relieve => {
                let Some(ref pid) = player_id else { continue };
                let mut guard = state.players.write().await;
                if let Some(p) = guard.get_mut(pid) {
                    let logs = relieve_metabolism(&mut p.sheet.metabolism);
                    let _ = state.store.save_character(&p.sheet);
                    let _ = out_tx.send(ServerMsg::CharacterSync {
                        character: p.sheet.clone(),
                        log_messages: logs,
                    });
                }
            }

            ClientMsg::DevToggleSeason => {
                if !state.config.dev_mode {
                    let _ = out_tx.send(ServerMsg::Error {
                        message: "Season toggle is disabled outside dev_mode".into(),
                    });
                    continue;
                }
                let next_label = {
                    let mut clock = state.clock.write().await;
                    let cur = clock.season();
                    let next = match cur {
                        tetra_core::Season::Bloom => tetra_core::Season::Morker,
                        tetra_core::Season::Morker => tetra_core::Season::Bloom,
                    };
                    clock.dev_season_override = Some(next);
                    next.label()
                };
                state
                    .broadcast(ServerMsg::SystemLog {
                        message: format!("Season shifted to {next_label}."),
                    })
                    .await;
            }

            ClientMsg::Respawn {
                name,
                region,
                disposition,
                account_id,
                appearance,
                ..
            } => {
                let Some(ref pid) = player_id else { continue };
                let nonce = state.store.next_nonce().unwrap_or(1);
                let mut new_sheet = roll_character(
                    state.seed,
                    nonce,
                    name,
                    region,
                    disposition,
                    &state.gen,
                );
                if let Some(app) = appearance {
                    new_sheet.appearance = app;
                }
                if let Some(ref aid) = account_id {
                    let _ = state.store.save_character_for_account(aid, &new_sheet);
                } else {
                    let _ = state.store.save_character(&new_sheet);
                }
                let new_pid = new_sheet.id.clone();
                let center = new_sheet.pos.chunk_coord();

                {
                    let mut guard = state.players.write().await;
                    guard.remove(pid);
                    guard.insert(
                        new_pid.clone(),
                        ConnectedPlayer {
                            sheet: new_sheet.clone(),
                            activity: ActivityLevel::Resting,
                            last_moved_ms: 0,
                            connected_at_unix: unix_now_secs(),
                            sent_chunks: HashSet::new(),
                            tx: out_tx.clone(),
                        },
                    );
                    state.peak_online.fetch_max(guard.len(), Ordering::Relaxed);
                }
                player_id = Some(new_pid.clone());
                let clock = *state.clock.read().await;
                let weather = *state.weather.read().await;
                let global_vilhaelmite_pct = *state.global_vilhaelmite_pct.read().await;
                let npcs = state.npc_snapshots().await;
                let _ = out_tx.send(ServerMsg::Welcome {
                    seed: state.seed,
                    character: new_sheet,
                    clock,
                    global_vilhaelmite_pct,
                    dev_mode: state.config.dev_mode,
                    weather,
                    npcs,
                });
                sync_neighbor_chunks(&state, &new_pid, center).await;
                refresh_public_status(&state, true).await;
            }
        }
    }

    if let Some(pid) = player_id {
        {
            let mut guard = state.players.write().await;
            if let Some(removed) = guard.remove(&pid) {
                let _ = state.store.save_character(&removed.sheet);
            }
        }
        refresh_public_status(&state, false).await;
    }
    writer_task.abort();
}

pub fn spawn_tick_loop(state: Arc<AppState>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        // Keep the loop cadence and simulated dt coupled to the rate advertised by
        // `/api/godot/bootstrap` and `/api/status` (`PUBLIC_TICK_RATE_HZ`).
        let tick_dt = PUBLIC_TICK_INTERVAL_MS as f64 / 1000.0;
        let mut interval = tokio::time::interval(Duration::from_millis(PUBLIC_TICK_INTERVAL_MS));
        let mut tick_counter: u64 = 0;

        loop {
            interval.tick().await;
            tick_counter += 1;

            let (sim_dt, clock) = {
                let mut c = state.clock.write().await;
                let dt = c.advance(tick_dt) as f32;
                (dt, *c)
            };

            let weather = {
                let mut w = state.weather.write().await;
                w.kind = tetra_core::WeatherState::sample_natural(state.seed, &clock, Face::Innangaard);
                *w
            };

            let now = now_ms();
            let mut death_events: Vec<(String, tetra_core::WorldPos, ChunkCoord, ChunkEdit)> =
                Vec::new();
            let mut char_syncs: Vec<(mpsc::UnboundedSender<ServerMsg>, tetra_core::CharacterSheet, Vec<String>)> =
                Vec::new();

            // Step metabolism & Zomboid spoilage every 1.0s (10 ticks)
            if tick_counter % 10 == 0 {
                let chunks_snap = state.chunks.read().await;
                let mut players = state.players.write().await;
                for p in players.values_mut() {
                    if !p.sheet.metabolism.alive {
                        continue;
                    }
                    if now.saturating_sub(p.last_moved_ms) > 400 {
                        p.activity = ActivityLevel::Resting;
                    }

                    let cc = p.sheet.pos.chunk_coord();
                    let terrain = state.gen.generate_chunk(cc);
                    let mut in_shelter = false;
                    let mut generator_heat = false;
                    let mut in_light = clock.season() == tetra_core::Season::Bloom;
                    let mut near_water = false;
                    let mut rad_sources: Vec<RadiationSource> = Vec::new();
                    let delta_opt = chunks_snap.get(&cc);

                    for prop in &terrain.props {
                        let (px, pz) = cc.tile_world_center(prop.lx, prop.lz);
                        let dist = ((px - p.sheet.pos.x).powi(2) + (pz - p.sheet.pos.z).powi(2))
                            .sqrt();
                        match prop.kind {
                            PropKind::WaterPump if dist < 6.0 => near_water = true,
                            PropKind::VilhaelmiteNode => {
                                let mined = delta_opt
                                    .map(|d| {
                                        d.edits.iter().any(|e| {
                                            e.lx == prop.lx
                                                && e.lz == prop.lz
                                                && matches!(e.kind, StructureKind::MinedVilhaelmite)
                                        })
                                    })
                                    .unwrap_or(false);
                                if !mined {
                                    rad_sources.push(RadiationSource {
                                        x: px,
                                        z: pz,
                                        strength_msv_hr: 24.0,
                                        radius_m: 14.0,
                                    });
                                }
                            }
                            PropKind::Streetlamp if dist < 10.0 && clock.clunk_lights_on() => {
                                in_light = true;
                            }
                            _ => {}
                        }
                    }

                    if let Some(delta) = delta_opt {
                        for edit in &delta.edits {
                            let (ex, ez) = cc.tile_world_center(edit.lx, edit.lz);
                            let dist = ((ex - p.sheet.pos.x).powi(2)
                                + (ez - p.sheet.pos.z).powi(2))
                            .sqrt();
                            match edit.kind {
                                StructureKind::BlackoutShelter if dist < 4.5 => in_shelter = true,
                                StructureKind::VilhaelmiteGenerator { active: true, .. }
                                | StructureKind::AutoMiner { active: true, .. }
                                | StructureKind::OreRefinery { .. } => {
                                    if matches!(
                                        edit.kind,
                                        StructureKind::VilhaelmiteGenerator { active: true, .. }
                                    ) && dist < 9.0
                                    {
                                        generator_heat = true;
                                        in_light = true;
                                    }
                                    rad_sources.push(RadiationSource {
                                        x: ex,
                                        z: ez,
                                        strength_msv_hr: 14.0,
                                        radius_m: 12.0,
                                    });
                                }
                                StructureKind::LanternPost if dist < 9.0 => in_light = true,
                                _ => {}
                            }
                        }
                    }

                    let carried_ore = p.sheet.inventory.count(ItemKind::RawVilhaelmite);
                    let radiation_msv_hr = sample_radiation_msv_hr(
                        p.sheet.pos.face,
                        p.sheet.pos.x,
                        p.sheet.pos.z,
                        &rad_sources,
                        carried_ore,
                    );

                    let ambient_temp = clock.ambient_temp_c(p.sheet.pos.face, p.sheet.pos.y);
                    p.sheet.inventory.tick_spoilage(sim_dt * 10.0, ambient_temp);
                    let enc = p.sheet.inventory.encumbrance(p.sheet.max_carry_kg());

                    let env = EnvironmentSample {
                        season: clock.season(),
                        weather: weather.effective_kind(),
                        ambient_temp_c: ambient_temp,
                        in_shelter,
                        in_light,
                        near_water,
                        radiation_msv_hr,
                        generator_heat,
                        activity: p.activity,
                        encumbrance: enc,
                    };

                    let res = step_metabolism(
                        &mut p.sheet.metabolism,
                        &p.sheet.attributes,
                        &p.sheet.traits,
                        &env,
                        sim_dt * 10.0,
                        state.seed ^ tick_counter,
                    );

                    if let Some(cause) = res.died_cause {
                        p.sheet.cause_of_death = Some(cause.clone());
                        let _ = state.store.archive_dead_character(&p.sheet, &cause);
                        let (lx, lz) = ChunkCoord::local_tile(p.sheet.pos.x, p.sheet.pos.z);
                        let edit = ChunkEdit {
                            lx: lx.min(CHUNK_SIZE as u8 - 1),
                            lz: lz.min(CHUNK_SIZE as u8 - 1),
                            kind: StructureKind::CorpseMarker {
                                char_name: p.sheet.name.clone(),
                                saint: p.sheet.saint,
                                cause: cause.clone(),
                            },
                            author: p.sheet.name.clone(),
                        };
                        death_events.push((cause, p.sheet.pos, cc, edit));
                    }

                    char_syncs.push((p.tx.clone(), p.sheet.clone(), res.logs));
                }
            }

            for (tx, sheet, logs) in char_syncs {
                let _ = tx.send(ServerMsg::CharacterSync {
                    character: sheet,
                    log_messages: logs,
                });
            }

            let had_deaths = !death_events.is_empty();
            for (cause, corpse_pos, coord, edit) in death_events {
                let _ = state.get_or_load_chunk(coord).await;
                let ver = {
                    let mut chunks = state.chunks.write().await;
                    let delta = chunks
                        .entry(coord)
                        .or_insert_with(|| ChunkDelta::empty(coord));
                    let _ = apply_edit(delta, edit.clone());
                    let _ = state.store.save_chunk_delta(delta);
                    delta.version
                };
                state
                    .broadcast(ServerMsg::ChunkPatched {
                        coord,
                        version: ver,
                        edit: edit.clone(),
                    })
                    .await;
                state
                    .broadcast(ServerMsg::CharacterDied {
                        cause,
                        corpse_pos,
                        corpse_edit: edit,
                        coord,
                    })
                    .await;
            }
            if had_deaths {
                refresh_public_status(&state, true).await;
            }

            if tick_counter % 50 == 0 {
                state.persist_world_meta().await;
                let players = state.players.read().await;
                for p in players.values() {
                    if p.sheet.metabolism.alive {
                        let _ = state.store.save_character(&p.sheet);
                    }
                }
            }

            // Step Tiberian Sun / VEGAB industrial automation (Auto-Miners + Refineries) every 12s
            if tick_counter % 120 == 0 {
                let (patched, reserve_used) = {
                    let mut chunks = state.chunks.write().await;
                    let (patched, used) = tick_industrial_automation(&mut chunks, &state.gen);
                    for (cc, _) in &patched {
                        if let Some(d) = chunks.get(cc) {
                            let _ = state.store.save_chunk_delta(d);
                        }
                    }
                    (patched, used)
                };
                if reserve_used > 0.0 {
                    let mut pct = state.global_vilhaelmite_pct.write().await;
                    *pct = (*pct - reserve_used).max(0.0);
                }
                for (coord, edit) in patched {
                    let ver = {
                        let chunks = state.chunks.read().await;
                        chunks.get(&coord).map(|d| d.version).unwrap_or(1)
                    };
                    state
                        .broadcast(ServerMsg::ChunkPatched {
                            coord,
                            version: ver,
                            edit,
                        })
                        .await;
                }
            }

            // Step autonomous lore NPCs every 0.2s (2 ticks)
            if tick_counter % 2 == 0 {
                let mut npcs = state.npcs.write().await;
                step_npcs(&mut npcs, &clock, weather.effective_kind(), &state.gen, 0.2);
            }

            let global_vilhaelmite_pct = *state.global_vilhaelmite_pct.read().await;
            let players = state.player_snapshots().await;
            let npcs = state.npc_snapshots().await;
            if !players.is_empty() {
                state
                    .broadcast(ServerMsg::WorldTick {
                        clock,
                        global_vilhaelmite_pct,
                        players,
                        weather,
                        npcs,
                    })
                    .await;
            }

            if tick_counter == 1 || tick_counter % 150 == 0 {
                refresh_public_status(&state, true).await;
            } else if tick_counter % 20 == 0 {
                refresh_public_status(&state, false).await;
            }
        }
    })
}

pub fn default_face() -> Face {
    Face::Innangaard
}
