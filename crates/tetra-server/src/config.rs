use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub bind_addr: String,
    pub world_seed: u64,
    pub db_path: String,
    pub day_time_scale: f64,
    pub dev_mode: bool,
    pub web_dir: Option<String>,
    #[serde(default)]
    pub admin_bind_addr: Option<String>,
    #[serde(default)]
    pub admin_pubkey_hex: Option<String>,
    #[serde(default)]
    pub admin_device_id: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: "127.0.0.1:8080".to_string(),
            world_seed: 4_207_374,
            db_path: "data/tetra.db".to_string(),
            day_time_scale: 3.0,
            dev_mode: true,
            web_dir: None,
            admin_bind_addr: None,
            admin_pubkey_hex: None,
            admin_device_id: None,
        }
    }
}

impl ServerConfig {
    pub fn load_with_env(path: Option<&Path>) -> Self {
        let mut cfg = Self::default();

        let toml_path = path.unwrap_or_else(|| Path::new("tetra-server.toml"));
        if toml_path.exists() {
            if let Ok(raw) = fs::read_to_string(toml_path) {
                if let Ok(parsed) = toml::from_str::<ServerConfig>(&raw) {
                    cfg = parsed;
                }
            }
        }

        if let Ok(v) = std::env::var("TETRA_BIND") {
            cfg.bind_addr = v;
        }
        if let Ok(v) = std::env::var("TETRA_DB") {
            cfg.db_path = v;
        }
        if let Ok(v) = std::env::var("TETRA_SEED") {
            if let Ok(seed) = v.parse::<u64>() {
                cfg.world_seed = seed;
            }
        }
        if let Ok(v) = std::env::var("TETRA_DEV_MODE") {
            cfg.dev_mode = matches!(v.as_str(), "1" | "true" | "TRUE" | "yes");
        }
        if let Ok(v) = std::env::var("TETRA_WEB_DIR") {
            if !v.is_empty() {
                cfg.web_dir = Some(v);
            }
        }
        if let Ok(v) = std::env::var("TETRA_ADMIN_BIND") {
            if !v.trim().is_empty() {
                cfg.admin_bind_addr = Some(v.trim().to_string());
            }
        }
        if let Ok(v) = std::env::var("TETRA_ADMIN_PUBKEY") {
            if !v.trim().is_empty() {
                cfg.admin_pubkey_hex = Some(v.trim().to_string());
            }
        }
        if let Ok(v) = std::env::var("TETRA_ADMIN_DEVICE_ID") {
            if !v.trim().is_empty() {
                cfg.admin_device_id = Some(v.trim().to_string());
            }
        }

        cfg
    }
}
