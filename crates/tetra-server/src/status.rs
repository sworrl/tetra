use crate::state::AppState;
use crate::storage::{PublicDbStats, PublicFallenRow, PublicWorldOps};
use axum::body::Bytes;
use axum::http::HeaderMap;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tetra_core::{
    sample_tetra_gravity, ActivityLevel, Face, NpcSnapshot, Season, TetraClock, WeatherState,
};
use tetra_worldgen::{classify_district, WorldGenerator};

pub const PUBLIC_TICK_RATE_HZ: u32 = 10;
/// Wall-clock spacing between authoritative simulation ticks; derived from the advertised rate
/// so `bootstrap.tick_hz` and the tick loop cannot drift apart.
pub const PUBLIC_TICK_INTERVAL_MS: u64 = 1000 / PUBLIC_TICK_RATE_HZ as u64;
pub const INDUSTRIAL_TICK_SECS: u32 = 12;
const MAX_ONLINE_PLAYERS_IN_STATUS: usize = 64;

#[derive(Debug, Clone, Serialize)]
pub struct PublicServerInfo {
    pub status: &'static str,
    pub version: &'static str,
    pub uptime_secs: u64,
    pub tick_rate_hz: u32,
    pub industrial_tick_secs: u32,
    pub world_seed: u64,
    pub generated_at_unix: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicClockInfo {
    pub tetra_year: u32,
    pub day_of_year: u32,
    pub days_per_year: u32,
    pub season: &'static str,
    pub season_day: u32,
    pub season_total_days: u32,
    pub days_until_season_shift: u32,
    pub time_of_day: f32,
    pub clock_hhmm: String,
    pub day_time_scale: f64,
    pub holiday: Option<&'static str>,
    pub clunk_lights_on: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicWeatherInfo {
    pub label: &'static str,
    pub wind_pct: u8,
    pub fog_density: f32,
    pub sun_mult: f32,
    pub precip_rate: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicFaceTelemetry {
    pub face: &'static str,
    pub color_hint: &'static str,
    pub ambient_temp_c: f32,
    pub weather: &'static str,
    pub online_players: usize,
    pub active_npcs: usize,
    pub modified_chunks: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicPopulationInfo {
    pub online_players: usize,
    pub peak_online_session: usize,
    pub registered_accounts: u64,
    pub living_citizens: u64,
    pub fallen_citizens: u64,
    pub active_npcs: usize,
    pub npc_lanterns_lit: usize,
    pub npc_states: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicOnlinePlayer {
    pub name: String,
    pub saint: &'static str,
    pub saint_full: &'static str,
    pub social_class: &'static str,
    pub trade: String,
    pub vaagi: &'static str,
    pub level: u32,
    pub face: &'static str,
    pub district: &'static str,
    pub activity: &'static str,
    pub alive: bool,
    pub health_pct: f32,
    pub hydration_pct: f32,
    pub stamina_pct: f32,
    pub core_temp_c: f32,
    pub heart_rate_bpm: f32,
    pub radiation_msv: f32,
    pub achronia_stage: u8,
    pub slope_deg: f32,
    pub effective_g: f32,
    pub shivering: bool,
    pub traits: Vec<&'static str>,
    pub online_secs: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicLivingCitizen {
    pub name: String,
    pub level: u32,
    pub social_class: String,
    pub saint: String,
    pub trade: String,
    pub face: String,
    pub district: String,
    pub created_at_unix: i64,
    pub online: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicNpcSummary {
    pub name: String,
    pub role: &'static str,
    pub faction: &'static str,
    pub saint: &'static str,
    pub face: &'static str,
    pub district: &'static str,
    pub state: &'static str,
    pub lantern_on: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicClientBuildInfo {
    pub filename: &'static str,
    pub size_bytes: u64,
    pub updated_at_unix: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PublicStatusResponse {
    pub server: PublicServerInfo,
    pub clock: PublicClockInfo,
    pub weather: PublicWeatherInfo,
    pub global_vilhaelmite_pct: f32,
    pub faces: Vec<PublicFaceTelemetry>,
    pub population: PublicPopulationInfo,
    pub online_players: Vec<PublicOnlinePlayer>,
    pub recent_living: Vec<PublicLivingCitizen>,
    pub recent_fallen: Vec<PublicFallenRow>,
    pub npcs: Vec<PublicNpcSummary>,
    pub world_ops: PublicWorldOps,
    pub client_build: Option<PublicClientBuildInfo>,
}

/// Strips ASCII control characters and Unicode bidirectional overrides, collapses whitespace,
/// and caps the output length in Unicode scalar values.
pub fn sanitize_public_text(raw: &str, max_chars: usize) -> String {
    let mut cleaned = String::with_capacity(raw.len().min(max_chars));
    let mut last_was_space = false;

    for ch in raw.chars() {
        let code = ch as u32;
        if code < 0x20 || code == 0x7F {
            continue;
        }
        if matches!(
            ch,
            '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        ) {
            continue;
        }
        let out_ch = if ch.is_whitespace() { ' ' } else { ch };
        if out_ch == ' ' {
            if !last_was_space && !cleaned.is_empty() {
                cleaned.push(' ');
                last_was_space = true;
            }
        } else {
            cleaned.push(out_ch);
            last_was_space = false;
        }
        if cleaned.chars().count() >= max_chars {
            break;
        }
    }

    cleaned.trim().to_string()
}

pub fn unix_now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn activity_label(activity: ActivityLevel) -> &'static str {
    match activity {
        ActivityLevel::Resting => "Resting",
        ActivityLevel::Walking => "Walking",
        ActivityLevel::Exerting => "Exerting",
    }
}

fn format_clock_hhmm(time_of_day: f32) -> String {
    let clamped = time_of_day.rem_euclid(1.0);
    let total_mins = ((clamped * 1440.0).floor() as u32) % 1440;
    let hh = total_mins / 60;
    let mm = total_mins % 60;
    format!("{hh:02}:{mm:02}")
}

fn coarse_district_label(gen: &WorldGenerator, face: Face, x: f32, z: f32) -> &'static str {
    let g = sample_tetra_gravity(face, x, z);
    let h = gen.sample_ground_height(face, x, z);
    classify_district(face, x, z, h, g.dist_to_edge_m, g.in_breach_seam).label()
}

/// Inspects `<web_dir>/downloads/Tetra.exe` and computes its SHA-256 via 64 KB buffered reads,
/// caching by `(size_bytes, updated_at_unix)` so repeated refreshes cost zero disk I/O.
pub fn inspect_client_build(
    web_dir: Option<&str>,
    cache: &Mutex<Option<(u64, u64, PublicClientBuildInfo)>>,
) -> Option<PublicClientBuildInfo> {
    let dir = web_dir?;
    let exe_path = Path::new(dir).join("downloads").join("Tetra.exe");
    let meta = fs::metadata(&exe_path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let size_bytes = meta.len();
    let updated_at_unix = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    if let Ok(guard) = cache.lock() {
        if let Some((cached_size, cached_mtime, ref info)) = *guard {
            if cached_size == size_bytes && cached_mtime == updated_at_unix {
                return Some(info.clone());
            }
        }
    }

    let file = File::open(&exe_path).ok()?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let sha256 = hex::encode(hasher.finalize());
    let info = PublicClientBuildInfo {
        filename: "Tetra.exe",
        size_bytes,
        updated_at_unix,
        sha256,
    };

    if let Ok(mut guard) = cache.lock() {
        *guard = Some((size_bytes, updated_at_unix, info.clone()));
    }
    Some(info)
}

pub struct StatusInputs<'a> {
    pub seed: u64,
    pub uptime_secs: u64,
    pub peak_online_session: usize,
    pub clock: TetraClock,
    pub weather: WeatherState,
    pub global_vilhaelmite_pct: f32,
    pub gen: &'a WorldGenerator,
    pub npcs: &'a [NpcSnapshot],
    pub db_stats: &'a PublicDbStats,
    pub online_players: Vec<PublicOnlinePlayer>,
    pub online_names_lower: HashSet<String>,
    pub client_build: Option<PublicClientBuildInfo>,
}

pub fn build_public_status_bytes(inputs: StatusInputs<'_>) -> Bytes {
    let now_unix = unix_now_secs();
    let clock = inputs.clock;
    let season = clock.season();
    let doy = clock.day_of_year();
    let bloom_days = clock.config.bloom_days.max(1);
    let morker_days = clock.config.morker_days.max(1);
    let (season_day, season_total_days, days_until_season_shift) = match season {
        Season::Bloom => {
            let sd = doy.min(bloom_days - 1) + 1;
            let rem = bloom_days.saturating_sub(sd - 1);
            (sd, bloom_days, rem)
        }
        Season::Morker => {
            let m_idx = doy.saturating_sub(bloom_days).min(morker_days - 1);
            let sd = m_idx + 1;
            let rem = morker_days.saturating_sub(m_idx);
            (sd, morker_days, rem)
        }
    };

    let eff_weather = inputs.weather.effective_kind();
    let tod = clock.time_of_day();

    let mut online_players = inputs.online_players;
    online_players.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| a.name.cmp(&b.name)));
    let total_online = online_players.len();
    online_players.truncate(MAX_ONLINE_PLAYERS_IN_STATUS);

    let mut online_by_face: HashMap<&'static str, usize> = HashMap::new();
    for p in &online_players {
        *online_by_face.entry(p.face).or_insert(0) += 1;
    }

    let mut npcs_by_face: HashMap<&'static str, usize> = HashMap::new();
    let mut npc_states: BTreeMap<String, usize> = BTreeMap::new();
    let mut npc_lanterns_lit = 0usize;
    let mut npc_summaries = Vec::with_capacity(inputs.npcs.len());

    for n in inputs.npcs {
        let face_name = n.pos.face.display_name();
        *npcs_by_face.entry(face_name).or_insert(0) += 1;
        let state_label = n.state.label();
        *npc_states.entry(state_label.to_string()).or_insert(0) += 1;
        if n.lantern_on {
            npc_lanterns_lit += 1;
        }
        npc_summaries.push(PublicNpcSummary {
            name: sanitize_public_text(&n.name, 40),
            role: n.role.label(),
            faction: n.faction.label(),
            saint: n.saint.short_title(),
            face: face_name,
            district: coarse_district_label(inputs.gen, n.pos.face, n.pos.x, n.pos.z),
            state: state_label,
            lantern_on: n.lantern_on,
        });
    }

    let face_order = [Face::Innangaard, Face::Chasma, Face::Perata, Face::Neder];
    let mut faces = Vec::with_capacity(4);
    for f in face_order {
        let face_name = f.display_name();
        let face_weather = if inputs.weather.dev_override.is_some() {
            eff_weather
        } else {
            tetra_core::WeatherState::sample_natural(inputs.seed, &clock, f)
        };
        let modified_chunks = match f {
            Face::Innangaard => inputs.db_stats.world_ops.chunks_innangaard,
            Face::Chasma => inputs.db_stats.world_ops.chunks_chasma,
            Face::Perata => inputs.db_stats.world_ops.chunks_perata,
            Face::Neder => inputs.db_stats.world_ops.chunks_neder,
        };
        faces.push(PublicFaceTelemetry {
            face: face_name,
            color_hint: f.color_hint(),
            ambient_temp_c: clock.ambient_temp_c(f, 0.0) + face_weather.temp_offset_c(),
            weather: face_weather.label(),
            online_players: *online_by_face.get(face_name).unwrap_or(&0),
            active_npcs: *npcs_by_face.get(face_name).unwrap_or(&0),
            modified_chunks,
        });
    }

    let recent_living: Vec<PublicLivingCitizen> = inputs
        .db_stats
        .recent_living
        .iter()
        .map(|row| {
            let clean_name = sanitize_public_text(&row.name, 28);
            let is_online = inputs
                .online_names_lower
                .contains(&clean_name.to_ascii_lowercase());
            PublicLivingCitizen {
                name: clean_name,
                level: row.level,
                social_class: sanitize_public_text(&row.social_class, 32),
                saint: sanitize_public_text(&row.saint, 32),
                trade: sanitize_public_text(&row.trade, 40),
                face: sanitize_public_text(&row.face, 24),
                district: sanitize_public_text(&row.district, 32),
                created_at_unix: row.created_at_unix,
                online: is_online,
            }
        })
        .collect();

    let recent_fallen: Vec<PublicFallenRow> = inputs
        .db_stats
        .recent_fallen
        .iter()
        .map(|row| PublicFallenRow {
            name: sanitize_public_text(&row.name, 28),
            saint: sanitize_public_text(&row.saint, 32),
            level: row.level,
            face: sanitize_public_text(&row.face, 24),
            cause_of_death: sanitize_public_text(&row.cause_of_death, 96),
            died_at_unix: row.died_at_unix,
        })
        .collect();

    let resp = PublicStatusResponse {
        server: PublicServerInfo {
            status: "online",
            version: env!("CARGO_PKG_VERSION"),
            uptime_secs: inputs.uptime_secs,
            tick_rate_hz: PUBLIC_TICK_RATE_HZ,
            industrial_tick_secs: INDUSTRIAL_TICK_SECS,
            world_seed: inputs.seed,
            generated_at_unix: now_unix,
        },
        clock: PublicClockInfo {
            tetra_year: clock.tetra_year(),
            day_of_year: doy + 1,
            days_per_year: clock.days_per_tetra_year(),
            season: season.label(),
            season_day,
            season_total_days,
            days_until_season_shift,
            time_of_day: tod,
            clock_hhmm: format_clock_hhmm(tod),
            day_time_scale: clock.config.day_time_scale,
            holiday: clock.holiday().label(),
            clunk_lights_on: clock.clunk_lights_on(),
        },
        weather: PublicWeatherInfo {
            label: eff_weather.label(),
            wind_pct: (eff_weather.wind_strength() * 100.0).round() as u8,
            fog_density: eff_weather.fog_density(),
            sun_mult: eff_weather.sun_mult(),
            precip_rate: eff_weather.precipitation_rate(),
        },
        global_vilhaelmite_pct: inputs.global_vilhaelmite_pct,
        faces,
        population: PublicPopulationInfo {
            online_players: total_online,
            peak_online_session: inputs.peak_online_session.max(total_online),
            registered_accounts: inputs.db_stats.registered_accounts,
            living_citizens: inputs.db_stats.living_citizens,
            fallen_citizens: inputs.db_stats.fallen_citizens,
            active_npcs: npc_summaries.len(),
            npc_lanterns_lit,
            npc_states,
        },
        online_players,
        recent_living,
        recent_fallen,
        npcs: npc_summaries,
        world_ops: inputs.db_stats.world_ops.clone(),
        client_build: inputs.client_build,
    };

    let vec = serde_json::to_vec(&resp).unwrap_or_else(|_| b"{}".to_vec());
    Bytes::from(vec)
}

/// Refreshes the cached `/api/status` JSON snapshot in `AppState`.
/// When `refresh_db` is true, SQLite aggregates and `Tetra.exe` build metadata are updated
/// inside `tokio::task::spawn_blocking` so the async runtime never blocks on disk I/O.
pub async fn refresh_public_status(state: &Arc<AppState>, refresh_db: bool) {
    if refresh_db {
        let state_ref = state.clone();

        let blocked = tokio::task::spawn_blocking(move || {
            let db_res = state_ref.store.load_public_db_stats(&state_ref.gen);
            let build_info = inspect_client_build(
                state_ref.config.web_dir.as_deref(),
                &state_ref.client_build_cache,
            );
            (db_res, build_info)
        })
        .await;

        if let Ok((db_res, build_info)) = blocked {
            if let Ok(stats) = db_res {
                *state.public_db_stats.write().await = stats;
            }
            let _ = build_info;
        }
    }

    let now_unix = unix_now_secs();
    let clock = *state.clock.read().await;
    let weather = *state.weather.read().await;
    let global_vilhaelmite_pct = *state.global_vilhaelmite_pct.read().await;
    let db_stats = state.public_db_stats.read().await.clone();
    let npcs = state.npc_snapshots().await;

    let mut online_names_lower = HashSet::new();
    let online_players = {
        let guard = state.players.read().await;
        guard
            .values()
            .map(|p| {
                let s = &p.sheet;
                let clean_name = sanitize_public_text(&s.name, 28);
                online_names_lower.insert(clean_name.to_ascii_lowercase());
                let g = sample_tetra_gravity(s.pos.face, s.pos.x, s.pos.z);
                let h = state.gen.sample_ground_height(s.pos.face, s.pos.x, s.pos.z);
                let district = classify_district(
                    s.pos.face,
                    s.pos.x,
                    s.pos.z,
                    h,
                    g.dist_to_edge_m,
                    g.in_breach_seam,
                )
                .label();
                PublicOnlinePlayer {
                    name: clean_name,
                    saint: s.saint.short_title(),
                    saint_full: s.saint.label(),
                    social_class: s.social_class.label(),
                    trade: sanitize_public_text(&s.trade, 40),
                    vaagi: s.vaagi.label(),
                    level: s.level,
                    face: s.pos.face.display_name(),
                    district,
                    activity: activity_label(p.activity),
                    alive: s.metabolism.alive,
                    health_pct: s.metabolism.health.clamp(0.0, 100.0),
                    hydration_pct: s.metabolism.hydration_pct(),
                    stamina_pct: s.metabolism.stamina_pct.clamp(0.0, 100.0),
                    core_temp_c: s.metabolism.core_temp_c,
                    heart_rate_bpm: s.metabolism.heart_rate_bpm,
                    radiation_msv: s.metabolism.radiation_msv,
                    achronia_stage: s.metabolism.achronia_stage,
                    slope_deg: g.apparent_slope_deg,
                    effective_g: g.effective_g,
                    shivering: s.metabolism.shivering,
                    traits: s.traits.iter().map(|t| t.label()).collect(),
                    online_secs: now_unix.saturating_sub(p.connected_at_unix).max(0) as u64,
                }
            })
            .collect::<Vec<_>>()
    };

    let client_build = state
        .client_build_cache
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|(_, _, info)| info.clone()));

    let bytes = build_public_status_bytes(StatusInputs {
        seed: state.seed,
        uptime_secs: state.started_at.elapsed().as_secs(),
        peak_online_session: state.peak_online.load(Ordering::Relaxed),
        clock,
        weather,
        global_vilhaelmite_pct,
        gen: &state.gen,
        npcs: &npcs,
        db_stats: &db_stats,
        online_players,
        online_names_lower,
        client_build,
    });

    *state.public_status_json.write().await = Arc::new(bytes);
}

#[derive(Debug, Clone, Copy)]
struct RateBucket {
    window_start: Instant,
    count: u32,
}

/// Bounded per-IP fixed-window rate limiter to protect public telemetry endpoints from floods.
pub struct IpRateLimiter {
    max_requests: u32,
    window: Duration,
    max_entries: usize,
    buckets: Mutex<HashMap<IpAddr, RateBucket>>,
}

impl IpRateLimiter {
    pub fn new(max_requests: u32, window: Duration, max_entries: usize) -> Self {
        Self {
            max_requests,
            window,
            max_entries: max_entries.max(16),
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn check_and_record(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let Ok(mut map) = self.buckets.lock() else {
            return true;
        };

        if map.len() >= self.max_entries && !map.contains_key(&ip) {
            map.retain(|_, b| now.duration_since(b.window_start) < self.window);
            if map.len() >= self.max_entries {
                map.clear();
            }
        }

        let entry = map.entry(ip).or_insert(RateBucket {
            window_start: now,
            count: 0,
        });

        if now.duration_since(entry.window_start) >= self.window {
            entry.window_start = now;
            entry.count = 1;
            return true;
        }

        if entry.count >= self.max_requests {
            return false;
        }
        entry.count += 1;
        true
    }
}

fn is_trusted_proxy(ip: IpAddr) -> bool {
    ip.is_loopback() || ip == IpAddr::V4(Ipv4Addr::new(10, 10, 10, 5))
}

/// Extracts client IP for rate limiting. Proxy headers (`CF-Connecting-IP`, `X-Forwarded-For`)
/// are trusted only when the direct TCP peer is loopback or the Caddy proxy (`10.10.10.5`).
pub fn extract_client_ip(headers: &HeaderMap, peer: Option<SocketAddr>) -> IpAddr {
    let peer_ip = peer
        .map(|s| s.ip())
        .unwrap_or_else(|| IpAddr::V4(Ipv4Addr::LOCALHOST));

    if peer.is_none() || is_trusted_proxy(peer_ip) {
        if let Some(cf) = headers
            .get("cf-connecting-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return cf;
        }
        if let Some(xff) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return xff;
        }
    }

    peer_ip
}
