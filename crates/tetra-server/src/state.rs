use crate::config::ServerConfig;
use crate::status::{
    build_public_status_bytes, IpRateLimiter, PublicClientBuildInfo, StatusInputs,
};
use crate::storage::{PublicDbStats, WorldMeta, WorldStore};
use axum::body::Bytes;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tetra_core::{
    ActivityLevel, CharacterSheet, ChunkCoord, ChunkDelta, ClockConfig, Face, NpcSnapshot,
    PlayerSnapshot, ServerMsg, TetraClock, WeatherState,
};
use tetra_sim::{spawn_world_npcs, NpcAgent};
use tetra_worldgen::WorldGenerator;
use tokio::sync::{mpsc, RwLock};

pub struct ConnectedPlayer {
    pub sheet: CharacterSheet,
    pub activity: ActivityLevel,
    pub last_moved_ms: u64,
    pub connected_at_unix: i64,
    pub sent_chunks: HashSet<ChunkCoord>,
    pub tx: mpsc::UnboundedSender<ServerMsg>,
}

pub struct AppState {
    pub config: ServerConfig,
    pub seed: u64,
    pub gen: WorldGenerator,
    pub store: Arc<WorldStore>,
    pub started_at: Instant,
    pub peak_online: AtomicUsize,
    pub clock: RwLock<TetraClock>,
    pub weather: RwLock<WeatherState>,
    pub global_vilhaelmite_pct: RwLock<f32>,
    pub chunks: RwLock<HashMap<ChunkCoord, ChunkDelta>>,
    pub players: RwLock<HashMap<String, ConnectedPlayer>>,
    pub npcs: RwLock<Vec<NpcAgent>>,
    pub admin_nonces: Mutex<HashMap<String, i64>>,
    pub public_db_stats: RwLock<PublicDbStats>,
    pub public_status_json: RwLock<Arc<Bytes>>,
    pub client_build_cache: Mutex<Option<(u64, u64, PublicClientBuildInfo)>>,
    pub rate_limiter: Arc<IpRateLimiter>,
}

impl AppState {
    pub fn init(config: ServerConfig) -> Result<Arc<Self>, String> {
        let store = Arc::new(WorldStore::open(&config.db_path)?);
        let meta = store.load_or_init_world_meta(config.world_seed)?;
        let mut clock = TetraClock::with_config(ClockConfig {
            day_time_scale: config.day_time_scale,
            ..ClockConfig::default()
        });
        clock.elapsed_sim_seconds = meta.elapsed_sim_seconds;
        let weather = WeatherState {
            kind: WeatherState::sample_natural(meta.seed, &clock, Face::Innangaard),
            intensity: 0.65,
            dev_override: None,
        };
        let gen = WorldGenerator::new(meta.seed);
        let npcs = spawn_world_npcs(meta.seed, &gen);
        let npc_snaps: Vec<NpcSnapshot> = npcs.iter().map(|n| n.snap.clone()).collect();
        let db_stats = store.load_public_db_stats(&gen).unwrap_or_default();

        let initial_bytes = build_public_status_bytes(StatusInputs {
            seed: meta.seed,
            uptime_secs: 0,
            peak_online_session: 0,
            clock,
            weather,
            global_vilhaelmite_pct: meta.global_vilhaelmite_pct,
            gen: &gen,
            npcs: &npc_snaps,
            db_stats: &db_stats,
            online_players: Vec::new(),
            online_names_lower: HashSet::new(),
            client_build: None,
        });

        Ok(Arc::new(Self {
            seed: meta.seed,
            gen,
            store,
            started_at: Instant::now(),
            peak_online: AtomicUsize::new(0),
            clock: RwLock::new(clock),
            weather: RwLock::new(weather),
            global_vilhaelmite_pct: RwLock::new(meta.global_vilhaelmite_pct),
            chunks: RwLock::new(HashMap::new()),
            players: RwLock::new(HashMap::new()),
            npcs: RwLock::new(npcs),
            admin_nonces: Mutex::new(HashMap::new()),
            public_db_stats: RwLock::new(db_stats),
            public_status_json: RwLock::new(Arc::new(initial_bytes)),
            client_build_cache: Mutex::new(None),
            rate_limiter: Arc::new(IpRateLimiter::new(60, Duration::from_secs(10), 4096)),
            config,
        }))
    }

    pub async fn get_or_load_chunk(&self, coord: ChunkCoord) -> Result<ChunkDelta, String> {
        {
            let guard = self.chunks.read().await;
            if let Some(d) = guard.get(&coord) {
                return Ok(d.clone());
            }
        }
        let loaded = self
            .store
            .load_chunk_delta(coord)?
            .unwrap_or_else(|| ChunkDelta::empty(coord));
        let mut guard = self.chunks.write().await;
        let entry = guard.entry(coord).or_insert_with(|| loaded.clone());
        Ok(entry.clone())
    }

    pub async fn broadcast(&self, msg: ServerMsg) {
        let guard = self.players.read().await;
        for p in guard.values() {
            let _ = p.tx.send(msg.clone());
        }
    }

    pub async fn player_snapshots(&self) -> Vec<PlayerSnapshot> {
        let guard = self.players.read().await;
        guard
            .values()
            .map(|p| PlayerSnapshot {
                id: p.sheet.id.clone(),
                name: p.sheet.name.clone(),
                saint: p.sheet.saint,
                social_class: p.sheet.social_class,
                pos: p.sheet.pos,
                yaw: p.sheet.yaw,
                alive: p.sheet.metabolism.alive,
                appearance: p.sheet.appearance.clone(),
            })
            .collect()
    }

    pub async fn npc_snapshots(&self) -> Vec<NpcSnapshot> {
        let guard = self.npcs.read().await;
        guard.iter().map(|n| n.snap.clone()).collect()
    }

    pub async fn persist_world_meta(&self) {
        let elapsed_sim_seconds = self.clock.read().await.elapsed_sim_seconds;
        let global_vilhaelmite_pct = *self.global_vilhaelmite_pct.read().await;
        let _ = self.store.save_world_meta(&WorldMeta {
            seed: self.seed,
            elapsed_sim_seconds,
            global_vilhaelmite_pct,
            account_nonce: 1, // nonce is updated atomically by next_nonce; keep safe or query
        });
    }
}
