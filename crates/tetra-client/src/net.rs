use bevy::prelude::*;
use ewebsock::{WsEvent, WsMessage, WsReceiver, WsSender};
use serde::{Deserialize, Serialize};
use tetra_core::{
    derive_account_id, derive_auth_key, generate_phrase, normalize_and_validate_phrase,
    phrase_to_string, ChunkCoord, ClientMsg, Disposition, RegionChoice, ServerMsg, CHUNK_SIZE,
};
use uuid::Uuid;

#[derive(Resource, Clone)]
pub struct LocalIdentity {
    pub phrase: String,
    pub account_id: String,
    pub auth_key_hex: String,
}

impl LocalIdentity {
    pub fn load_or_create() -> Self {
        let phrase = load_or_create_phrase();
        Self::from_normalized_phrase(phrase)
    }

    pub fn from_normalized_phrase(phrase: String) -> Self {
        let account_id = derive_account_id(&phrase);
        let auth_key_hex = derive_auth_key(&phrase);
        Self {
            phrase,
            account_id,
            auth_key_hex,
        }
    }

    pub fn set_phrase(&mut self, raw: &str) -> Result<(), String> {
        let norm = normalize_and_validate_phrase(raw)?;
        save_phrase(&norm);
        *self = Self::from_normalized_phrase(norm);
        Ok(())
    }

    pub fn regenerate(&mut self) {
        let phrase = new_random_phrase();
        save_phrase(&phrase);
        *self = Self::from_normalized_phrase(phrase);
    }
}

fn new_random_phrase() -> String {
    let bytes = Uuid::new_v4().into_bytes();
    let mut ent = [0u8; 12];
    ent.copy_from_slice(&bytes[..12]);
    phrase_to_string(&generate_phrase(ent))
}

#[cfg(not(target_arch = "wasm32"))]
fn save_phrase(phrase: &str) {
    let path = std::path::Path::new("data/local_identity.txt");
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, format!("{phrase}\n"));
}

#[cfg(target_arch = "wasm32")]
fn save_phrase(phrase: &str) {
    if let Some(win) = web_sys::window() {
        if let Ok(Some(st)) = win.local_storage() {
            let _ = st.set_item("tetra_recovery_phrase", phrase);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_or_create_phrase() -> String {
    if let Ok(raw) = std::env::var("TETRA_RECOVERY_PHRASE") {
        if let Ok(norm) = normalize_and_validate_phrase(&raw) {
            return norm;
        }
    }
    let path = std::path::Path::new("data/local_identity.txt");
    if let Ok(raw) = std::fs::read_to_string(path) {
        if let Ok(norm) = normalize_and_validate_phrase(&raw) {
            return norm;
        }
    }
    let phrase = new_random_phrase();
    save_phrase(&phrase);
    phrase
}

#[cfg(target_arch = "wasm32")]
fn load_or_create_phrase() -> String {
    if let Some(win) = web_sys::window() {
        if let Ok(search) = win.location().search() {
            if let Some(idx) = search.find("phrase=") {
                let raw = &search[idx + 7..];
                let end = raw.find('&').unwrap_or(raw.len());
                let decoded = raw[..end].replace("%20", " ").replace('+', " ");
                if let Ok(norm) = normalize_and_validate_phrase(&decoded) {
                    save_phrase(&norm);
                    return norm;
                }
            }
        }
        if let Ok(Some(st)) = win.local_storage() {
            if let Ok(Some(saved)) = st.get_item("tetra_recovery_phrase") {
                if let Ok(norm) = normalize_and_validate_phrase(&saved) {
                    return norm;
                }
            }
        }
    }
    let phrase = new_random_phrase();
    save_phrase(&phrase);
    phrase
}

#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct JoinProfile {
    pub name: String,
    pub region: RegionChoice,
    pub disposition: Disposition,
    pub server_url: String,
    #[serde(default)]
    pub has_profile: bool,
    #[serde(default)]
    pub appearance: tetra_core::HumanoidAppearance,
}

impl Default for JoinProfile {
    fn default() -> Self {
        Self {
            name: default_player_name(),
            region: RegionChoice::MolstadtOutskirts,
            disposition: Disposition::Analytical,
            server_url: resolve_server_url(),
            has_profile: false,
            appearance: tetra_core::HumanoidAppearance::default(),
        }
    }
}

impl JoinProfile {
    pub fn load_or_default() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(raw) = std::fs::read_to_string("data/local_profile.json") {
                if let Ok(mut p) = serde_json::from_str::<JoinProfile>(&raw) {
                    if let Ok(env_name) = std::env::var("TETRA_PLAYER_NAME") {
                        if !env_name.trim().is_empty() {
                            p.name = env_name;
                        }
                    }
                    if let Ok(env_url) = std::env::var("TETRA_SERVER_URL") {
                        if !env_url.trim().is_empty() {
                            p.server_url = env_url;
                        }
                    }
                    return p;
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(win) = web_sys::window() {
                if let Ok(Some(st)) = win.local_storage() {
                    if let Ok(Some(raw)) = st.get_item("tetra_profile_json") {
                        if let Ok(p) = serde_json::from_str::<JoinProfile>(&raw) {
                            return p;
                        }
                    }
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) {
        if let Ok(json) = serde_json::to_string_pretty(self) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let path = std::path::Path::new("data/local_profile.json");
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, json);
            }
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(win) = web_sys::window() {
                    if let Ok(Some(st)) = win.local_storage() {
                        let _ = st.set_item("tetra_profile_json", &json);
                    }
                }
            }
        }
    }
}

fn default_player_name() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Ok(n) = std::env::var("TETRA_PLAYER_NAME") {
            if !n.trim().is_empty() {
                return n;
            }
        }
    }
    let bytes = Uuid::new_v4().into_bytes();
    let seed = u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]);
    tetra_core::random_swedish_citizen_name(seed)
}

pub struct NetClient {
    pub url: String,
    pub sender: Option<WsSender>,
    pub receiver: Option<WsReceiver>,
    pub connected: bool,
    pub offline_mode: bool,
    pub joined: bool,
    pub last_error: Option<String>,
}

impl NetClient {
    pub fn idle(url: String) -> Self {
        Self {
            url,
            sender: None,
            receiver: None,
            connected: false,
            offline_mode: true,
            joined: false,
            last_error: None,
        }
    }

    pub fn reconnect(&mut self, url: String) {
        self.url = url.clone();
        self.connected = false;
        self.joined = false;
        self.last_error = None;
        match ewebsock::connect(&url, ewebsock::Options::default()) {
            Ok((sender, receiver)) => {
                self.sender = Some(sender);
                self.receiver = Some(receiver);
                self.offline_mode = false;
            }
            Err(err) => {
                warn!("WebSocket connect failed ({url}): {err}");
                self.sender = None;
                self.receiver = None;
                self.offline_mode = true;
                self.last_error = Some(err);
            }
        }
    }

    pub fn send(&mut self, msg: &ClientMsg) {
        if let Some(ref mut tx) = self.sender {
            if let Ok(json) = serde_json::to_string(msg) {
                tx.send(WsMessage::Text(json));
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn resolve_server_url() -> String {
    std::env::var("TETRA_SERVER_URL")
        .unwrap_or_else(|_| "wss://tetra.falcontechnix.com/ws".to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn resolve_server_url() -> String {
    if let Some(win) = web_sys::window() {
        let loc = win.location();
        if let Ok(search) = loc.search() {
            if let Some(idx) = search.find("server=") {
                let raw = &search[idx + 7..];
                let end = raw.find('&').unwrap_or(raw.len());
                let val = &raw[..end];
                if !val.is_empty() {
                    return val.to_string();
                }
            }
        }
        let proto = loc.protocol().unwrap_or_else(|_| "http:".into());
        let host = loc.host().unwrap_or_else(|_| "127.0.0.1:8080".into());
        let ws_proto = if proto == "https:" { "wss" } else { "ws" };
        return format!("{ws_proto}://{host}/ws");
    }
    "ws://127.0.0.1:8080/ws".to_string()
}

pub fn poll_network(
    mut net: NonSendMut<NetClient>,
    identity: Res<LocalIdentity>,
    profile: Res<JoinProfile>,
    mut world_state: ResMut<crate::ClientWorldState>,
    mut player_state: ResMut<crate::LocalPlayerState>,
    mut chunks: ResMut<crate::terrain::ChunkRegistry>,
    mut pending_removals: ResMut<crate::terrain::PendingPieceRemovals>,
    mut logs: ResMut<crate::ui::TerminalLog>,
    mut banner: ResMut<crate::ui::IntroBanner>,
    mut ui: ResMut<crate::ui::UiState>,
    mut q_player_tf: Query<
        (
            &mut Transform,
            &mut avian3d::prelude::Position,
            &mut avian3d::prelude::LinearVelocity,
        ),
        With<crate::LocalPlayerMarker>,
    >,
) {
    let mut events = Vec::new();
    if let Some(ref rx) = net.receiver {
        while let Some(ev) = rx.try_recv() {
            events.push(ev);
        }
    }

    for ev in events {
        match ev {
            WsEvent::Opened => {
                net.connected = true;
                net.offline_mode = false;
                net.last_error = None;
                logs.push(format!("Connected to {}", net.url));
                if !net.joined {
                    net.send(&ClientMsg::Join {
                        name: profile.name.clone(),
                        region: profile.region,
                        disposition: profile.disposition,
                        account_id: Some(identity.account_id.clone()),
                        auth_key_hex: Some(identity.auth_key_hex.clone()),
                        appearance: Some(profile.appearance.clone()),
                    });
                    net.joined = true;
                }
            }
            WsEvent::Closed => {
                if net.connected || !net.offline_mode {
                    net.connected = false;
                    net.offline_mode = true;
                    logs.push("Shard connection closed; running local single-seed simulation.".into());
                }
            }
            WsEvent::Error(err) => {
                warn!("WebSocket error ({}): {err}", net.url);
                if net.connected || !net.offline_mode {
                    net.connected = false;
                    net.offline_mode = true;
                    net.last_error = Some(err.clone());
                    logs.push(format!(
                        "Shard connection error: {err}; running local simulation."
                    ));
                }
            }
            WsEvent::Message(WsMessage::Text(text)) => {
                if let Ok(msg) = serde_json::from_str::<ServerMsg>(&text) {
                    handle_server_msg(
                        msg,
                        &mut world_state,
                        &mut player_state,
                        &mut chunks,
                        &mut pending_removals,
                        &mut logs,
                        &mut banner,
                        &mut ui,
                        &mut q_player_tf,
                    );
                }
            }
            WsEvent::Message(_) => {}
        }
    }
}

fn handle_server_msg(
    msg: ServerMsg,
    world_state: &mut crate::ClientWorldState,
    player_state: &mut crate::LocalPlayerState,
    chunks: &mut crate::terrain::ChunkRegistry,
    pending_removals: &mut crate::terrain::PendingPieceRemovals,
    logs: &mut crate::ui::TerminalLog,
    banner: &mut crate::ui::IntroBanner,
    ui: &mut crate::ui::UiState,
    q_player_tf: &mut Query<
        (
            &mut Transform,
            &mut avian3d::prelude::Position,
            &mut avian3d::prelude::LinearVelocity,
        ),
        With<crate::LocalPlayerMarker>,
    >,
) {
    match msg {
        ServerMsg::Welcome {
            seed,
            character,
            clock,
            global_vilhaelmite_pct,
            dev_mode,
            weather,
            npcs,
        } => {
            world_state.seed = seed;
            world_state.clock = clock;
            world_state.weather = weather;
            world_state.global_vilhaelmite_pct = global_vilhaelmite_pct;
            world_state.dev_mode = dev_mode;
            if !npcs.is_empty() {
                world_state.npcs = npcs;
            }
            player_state.sheet = character.clone();
            if let Ok((mut tf, mut phys_pos, mut vel)) = q_player_tf.get_single_mut() {
                let spawn_pos = Vec3::new(character.pos.x, character.pos.y + 1.2, character.pos.z);
                tf.translation = spawn_pos;
                phys_pos.0 = spawn_pos;
                vel.0 = Vec3::ZERO;
            }
            banner.trigger(
                character.name.clone(),
                format!(
                    "{}  |  {}  |  {}",
                    character.social_class.label(),
                    character.saint.short_title(),
                    character.spawn_region.label()
                ),
            );
            logs.push(format!(
                "Entered {} ({}).",
                player_state.sheet.spawn_region.label(),
                player_state.sheet.saint.short_title()
            ));
        }
        ServerMsg::WorldTick {
            clock,
            global_vilhaelmite_pct,
            players,
            weather,
            npcs,
        } => {
            world_state.clock = clock;
            world_state.weather = weather;
            world_state.global_vilhaelmite_pct = global_vilhaelmite_pct;
            world_state.remote_players = players;
            if !npcs.is_empty() {
                world_state.npcs = npcs;
            }
        }
        ServerMsg::VoxelEdited { coord, version, op } => {
            let entry = chunks
                .deltas
                .entry(coord)
                .or_insert_with(|| tetra_core::ChunkDelta::empty(coord));
            entry.version = version;
            let already = entry.voxel_ops.iter().any(|existing| {
                (existing.x - op.x).abs() < 0.05
                    && (existing.y - op.y).abs() < 0.05
                    && (existing.z - op.z).abs() < 0.05
                    && (existing.strength - op.strength).abs() < 0.05
            });
            if !already {
                entry.voxel_ops.push(op);
            }
            crate::physics::mark_chunk_and_border_dirty(chunks, coord.face, op.x, op.z);
        }
        ServerMsg::PieceRemoved {
            coord,
            version,
            piece_id,
        } => {
            let entry = chunks
                .deltas
                .entry(coord)
                .or_insert_with(|| tetra_core::ChunkDelta::empty(coord));
            entry.version = version;
            if !entry.removed_pieces.contains(&piece_id) {
                entry.removed_pieces.push(piece_id);
            }
            pending_removals.0.push((coord, piece_id));
        }
        ServerMsg::ChunkSync { delta } => {
            let coord = delta.coord;
            chunks.deltas.insert(coord, delta);
            chunks.dirty.insert(coord);
        }
        ServerMsg::ChunkPatched { coord, version, edit } => {
            let entry = chunks
                .deltas
                .entry(coord)
                .or_insert_with(|| tetra_core::ChunkDelta::empty(coord));
            entry.version = version;
            let _ = tetra_sim::apply_edit(entry, edit);
            chunks.dirty.insert(coord);
        }
        ServerMsg::TerrainDeformed {
            coord,
            version,
            deform,
        } => {
            let lx = deform.lx;
            let lz = deform.lz;
            let entry = chunks
                .deltas
                .entry(coord)
                .or_insert_with(|| tetra_core::ChunkDelta::empty(coord));
            entry.version = version;
            if let Some(existing) = entry
                .height_deltas
                .iter_mut()
                .find(|d| d.lx == lx && d.lz == lz)
            {
                *existing = deform;
            } else {
                entry.height_deltas.push(deform);
            }
            chunks.dirty.insert(coord);
            if lx == 0 {
                chunks.dirty.insert(ChunkCoord::new(coord.face, coord.cx - 1, coord.cy));
            }
            if lx as usize >= CHUNK_SIZE - 1 {
                chunks.dirty.insert(ChunkCoord::new(coord.face, coord.cx + 1, coord.cy));
            }
            if lz == 0 {
                chunks.dirty.insert(ChunkCoord::new(coord.face, coord.cx, coord.cy - 1));
            }
            if lz as usize >= CHUNK_SIZE - 1 {
                chunks.dirty.insert(ChunkCoord::new(coord.face, coord.cx, coord.cy + 1));
            }
        }
        ServerMsg::CharacterSync {
            character,
            log_messages,
        } => {
            let local_pos = player_state.sheet.pos;
            let local_yaw = player_state.sheet.yaw;
            player_state.sheet = character;
            if player_state.sheet.metabolism.alive {
                player_state.sheet.pos = local_pos;
                player_state.sheet.yaw = local_yaw;
            }
            if ui.active_npc_id.is_some() && !log_messages.is_empty() {
                ui.dialogue_log = log_messages.join("\n");
                ui.npc_talk_timer = 2.6;
            }
            for line in log_messages {
                logs.push(line);
            }
        }
        ServerMsg::CharacterDied { cause, .. } => {
            player_state.sheet.metabolism.alive = false;
            player_state.sheet.cause_of_death = Some(cause.clone());
            logs.push(format!("PERMADEATH: {cause}"));
        }
        ServerMsg::SystemLog { message } | ServerMsg::Error { message } => {
            logs.push(message);
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn rustls_ring_provider_installs_cleanly() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        assert!(rustls::crypto::CryptoProvider::get_default().is_some());
    }

    #[test]
    #[ignore = "connects to live shard at wss://tetra.falcontechnix.com/ws"]
    fn live_wss_handshake_opens() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (_tx, rx) = ewebsock::connect(
            "wss://tetra.falcontechnix.com/ws",
            ewebsock::Options::default(),
        )
        .expect("ewebsock::connect should start");

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        let mut opened = false;
        while std::time::Instant::now() < deadline {
            while let Some(ev) = rx.try_recv() {
                match ev {
                    WsEvent::Opened => {
                        opened = true;
                        break;
                    }
                    WsEvent::Error(e) => panic!("WSS error: {e}"),
                    WsEvent::Closed => panic!("WSS closed before opening"),
                    WsEvent::Message(_) => {}
                }
            }
            if opened {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(opened, "timed out waiting for WsEvent::Opened");
    }
}
