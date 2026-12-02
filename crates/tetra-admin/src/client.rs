use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tetra_core::{
    admin_canonical_message, Face, HEADER_ADMIN_DEVICE, HEADER_ADMIN_NONCE,
    HEADER_ADMIN_SIGNATURE, HEADER_ADMIN_TIMESTAMP,
};

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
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

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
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

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct CharacterAdminRow {
    pub id: String,
    pub account_id: String,
    pub name: String,
    pub alive: bool,
    pub cause_of_death: Option<String>,
    pub social_class: String,
    pub saint: String,
    pub level: u32,
    pub face: String,
    pub x: f32,
    pub z: f32,
    pub created_at: i64,
    pub died_at: Option<i64>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct ChunkAdminRow {
    pub face: String,
    pub cx: i32,
    pub cy: i32,
    pub version: i64,
    pub edits_count: usize,
    pub deforms_count: usize,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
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

#[derive(Debug, Clone, Serialize)]
pub struct AdminClockRequest {
    pub season_override: Option<String>,
    pub weather_override: Option<String>,
    pub day_time_scale: Option<f64>,
    pub advance_days: Option<f64>,
    pub global_vilhaelmite_pct: Option<f32>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct AdminNotesResponse {
    pub status: String,
    #[serde(default)]
    pub notes: Vec<String>,
}

pub struct AdminClient {
    base_url: String,
    device_id: String,
    signing_key: SigningKey,
    agent: ureq::Agent,
}

impl AdminClient {
    pub fn new(local_port: u16, device_id: String, signing_key: SigningKey) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(4))
            .timeout_read(Duration::from_secs(10))
            .timeout_write(Duration::from_secs(6))
            .build();
        Self {
            base_url: format!("http://127.0.0.1:{local_port}"),
            device_id,
            signing_key,
            agent,
        }
    }

    fn send_signed_bytes(&self, method: &str, path: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let mut nonce_bytes = [0u8; 16];
        getrandom::getrandom(&mut nonce_bytes).map_err(|e| format!("RNG error: {e}"))?;
        let nonce = hex::encode(nonce_bytes);

        let canonical = admin_canonical_message(method, path, ts, &nonce, body);
        let sig = self.signing_key.sign(&canonical);
        let sig_hex = hex::encode(sig.to_bytes());

        let url = format!("{}{}", self.base_url, path);
        let mut req = self
            .agent
            .request(method, &url)
            .set(HEADER_ADMIN_DEVICE, &self.device_id)
            .set(HEADER_ADMIN_TIMESTAMP, &ts.to_string())
            .set(HEADER_ADMIN_NONCE, &nonce)
            .set(HEADER_ADMIN_SIGNATURE, &sig_hex);
        if !body.is_empty() {
            req = req.set("content-type", "application/json");
        }

        let resp = match req.send_bytes(body) {
            Ok(r) => r,
            Err(ureq::Error::Status(code, r)) => {
                let err_body = r.into_string().unwrap_or_default();
                return Err(format!("HTTP {code} on {method} {path}: {err_body}"));
            }
            Err(ureq::Error::Transport(t)) => {
                return Err(format!("Transport error on {method} {path}: {t}"));
            }
        };

        let mut out = Vec::new();
        resp.into_reader()
            .read_to_end(&mut out)
            .map_err(|e| format!("Failed reading response body: {e}"))?;
        Ok(out)
    }

    pub fn overview(&self) -> Result<AdminOverviewResponse, String> {
        let raw = self.send_signed_bytes("GET", "/api/admin/overview", b"")?;
        serde_json::from_slice(&raw).map_err(|e| format!("Decode overview JSON error: {e}"))
    }

    pub fn update_clock(&self, req: &AdminClockRequest) -> Result<AdminNotesResponse, String> {
        let body = serde_json::to_vec(req).map_err(|e| e.to_string())?;
        let raw = self.send_signed_bytes("POST", "/api/admin/clock", &body)?;
        serde_json::from_slice(&raw).map_err(|e| format!("Decode clock response error: {e}"))
    }

    pub fn broadcast(&self, message: &str) -> Result<(), String> {
        let body = serde_json::to_vec(&serde_json::json!({ "message": message }))
            .map_err(|e| e.to_string())?;
        let _ = self.send_signed_bytes("POST", "/api/admin/broadcast", &body)?;
        Ok(())
    }

    pub fn player_action(
        &self,
        player_id: &str,
        action: &str,
        face: Option<Face>,
        x: Option<f32>,
        z: Option<f32>,
    ) -> Result<(), String> {
        let body = serde_json::to_vec(&serde_json::json!({
            "player_id": player_id,
            "action": action,
            "face": face,
            "x": x,
            "z": z,
        }))
        .map_err(|e| e.to_string())?;
        let _ = self.send_signed_bytes("POST", "/api/admin/player/action", &body)?;
        Ok(())
    }

    pub fn reset_chunk(&self, face: &str, cx: i32, cy: i32) -> Result<(), String> {
        let body = serde_json::to_vec(&serde_json::json!({
            "face": face,
            "cx": cx,
            "cy": cy,
        }))
        .map_err(|e| e.to_string())?;
        let _ = self.send_signed_bytes("POST", "/api/admin/chunk/reset", &body)?;
        Ok(())
    }

    pub fn export_db(&self) -> Result<Vec<u8>, String> {
        self.send_signed_bytes("GET", "/api/admin/export-db", b"")
    }
}
