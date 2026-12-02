use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tetra_core::{
    hash_verifier, sample_tetra_gravity, CharacterSheet, ChunkCoord, ChunkDelta, Face,
    StructureKind,
};
use tetra_worldgen::{classify_district, WorldGenerator};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct WorldMeta {
    pub seed: u64,
    pub elapsed_sim_seconds: f64,
    pub global_vilhaelmite_pct: f32,
    pub account_nonce: u64,
}

#[derive(Debug, Clone, Serialize)]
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

#[derive(Debug, Clone, Serialize)]
pub struct ChunkAdminRow {
    pub face: String,
    pub cx: i32,
    pub cy: i32,
    pub version: i64,
    pub edits_count: usize,
    pub deforms_count: usize,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PublicCitizenRow {
    pub name: String,
    pub level: u32,
    pub social_class: String,
    pub saint: String,
    pub trade: String,
    pub face: String,
    pub district: String,
    pub created_at_unix: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PublicFallenRow {
    pub name: String,
    pub saint: String,
    pub level: u32,
    pub face: String,
    pub cause_of_death: String,
    pub died_at_unix: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PublicWorldOps {
    pub modified_chunks_total: u64,
    pub chunks_innangaard: u64,
    pub chunks_chasma: u64,
    pub chunks_perata: u64,
    pub chunks_neder: u64,
    pub structures_total: u64,
    pub active_generators: u64,
    pub active_auto_miners: u64,
    pub ore_refineries: u64,
    pub shelters_and_lanterns: u64,
    pub blueprints_in_progress: u64,
    pub mined_veins_total: u64,
    pub terrain_deforms_total: u64,
    pub corpse_markers_total: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PublicDbStats {
    pub registered_accounts: u64,
    pub living_citizens: u64,
    pub fallen_citizens: u64,
    pub recent_living: Vec<PublicCitizenRow>,
    pub recent_fallen: Vec<PublicFallenRow>,
    pub world_ops: PublicWorldOps,
}

pub struct WorldStore {
    db_path: String,
    conn: Mutex<Connection>,
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl WorldStore {
    pub fn open(db_path: &str) -> Result<Self, String> {
        if db_path != ":memory:" {
            let p = Path::new(db_path);
            if let Some(parent) = p.parent() {
                if !parent.as_os_str().is_empty() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("create db parent dir: {e}"))?;
                }
            }
        }

        let conn = Connection::open(db_path).map_err(|e| format!("open sqlite: {e}"))?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS world_meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS chunk_deltas (
                face TEXT NOT NULL,
                cx INTEGER NOT NULL,
                cy INTEGER NOT NULL,
                version INTEGER NOT NULL,
                delta_blob BLOB NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (face, cx, cy)
            );

            CREATE TABLE IF NOT EXISTS accounts (
                account_id TEXT PRIMARY KEY,
                handle TEXT NOT NULL,
                salt_hex TEXT NOT NULL,
                verifier_hash TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                last_seen_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sessions (
                token TEXT PRIMARY KEY,
                account_id TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS characters (
                id TEXT PRIMARY KEY,
                account_id TEXT NOT NULL DEFAULT '',
                name TEXT NOT NULL,
                alive INTEGER NOT NULL,
                sheet_json TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                died_at INTEGER,
                cause_of_death TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_characters_name_alive ON characters(name, alive);
            CREATE INDEX IF NOT EXISTS idx_characters_account_alive ON characters(account_id, alive);
            ",
        )
        .map_err(|e| format!("init sqlite schema: {e}"))?;

        Ok(Self {
            db_path: db_path.to_string(),
            conn: Mutex::new(conn),
        })
    }

    pub fn load_or_init_world_meta(&self, default_seed: u64) -> Result<WorldMeta, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;

        let get_val = |k: &str| -> Result<Option<String>, String> {
            conn.query_row(
                "SELECT value FROM world_meta WHERE key = ?1",
                params![k],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("read world_meta {k}: {e}"))
        };

        let seed = match get_val("seed")? {
            Some(v) => v.parse::<u64>().unwrap_or(default_seed),
            None => {
                conn.execute(
                    "INSERT INTO world_meta (key, value) VALUES ('seed', ?1)",
                    params![default_seed.to_string()],
                )
                .map_err(|e| format!("insert seed: {e}"))?;
                default_seed
            }
        };

        let elapsed_sim_seconds = match get_val("elapsed_sim_seconds")? {
            Some(v) => v.parse::<f64>().unwrap_or(21_600.0),
            None => {
                let init = 21_600.0;
                conn.execute(
                    "INSERT INTO world_meta (key, value) VALUES ('elapsed_sim_seconds', ?1)",
                    params![init.to_string()],
                )
                .map_err(|e| format!("insert elapsed_sim_seconds: {e}"))?;
                init
            }
        };

        let global_vilhaelmite_pct = match get_val("global_vilhaelmite_pct")? {
            Some(v) => v.parse::<f32>().unwrap_or(18.5),
            None => {
                let init = 18.5_f32;
                conn.execute(
                    "INSERT INTO world_meta (key, value) VALUES ('global_vilhaelmite_pct', ?1)",
                    params![init.to_string()],
                )
                .map_err(|e| format!("insert global_vilhaelmite_pct: {e}"))?;
                init
            }
        };

        let account_nonce = match get_val("account_nonce")? {
            Some(v) => v.parse::<u64>().unwrap_or(1),
            None => {
                conn.execute(
                    "INSERT INTO world_meta (key, value) VALUES ('account_nonce', '1')",
                    [],
                )
                .map_err(|e| format!("insert account_nonce: {e}"))?;
                1
            }
        };

        Ok(WorldMeta {
            seed,
            elapsed_sim_seconds,
            global_vilhaelmite_pct,
            account_nonce,
        })
    }

    pub fn save_world_meta(&self, meta: &WorldMeta) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let pairs = [
            ("seed", meta.seed.to_string()),
            ("elapsed_sim_seconds", meta.elapsed_sim_seconds.to_string()),
            (
                "global_vilhaelmite_pct",
                meta.global_vilhaelmite_pct.to_string(),
            ),
            ("account_nonce", meta.account_nonce.to_string()),
        ];
        for (k, v) in pairs {
            conn.execute(
                "INSERT INTO world_meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )
            .map_err(|e| format!("upsert world_meta {k}: {e}"))?;
        }
        Ok(())
    }

    pub fn next_nonce(&self) -> Result<u64, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let cur: u64 = conn
            .query_row(
                "SELECT value FROM world_meta WHERE key = 'account_nonce'",
                [],
                |row| {
                    let s: String = row.get(0)?;
                    Ok(s.parse::<u64>().unwrap_or(1))
                },
            )
            .optional()
            .map_err(|e| format!("read nonce: {e}"))?
            .unwrap_or(1);
        let next = cur + 1;
        conn.execute(
            "INSERT INTO world_meta (key, value) VALUES ('account_nonce', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![next.to_string()],
        )
        .map_err(|e| format!("update nonce: {e}"))?;
        Ok(cur)
    }

    /// Registers a new zero-PII account or verifies an existing account's derived `auth_key_hex`.
    /// Returns `Ok(true)` if newly created, `Ok(false)` if verified existing.
    pub fn register_or_verify_account(
        &self,
        account_id: &str,
        handle: &str,
        auth_key_hex: &str,
    ) -> Result<bool, String> {
        if account_id.len() < 16 || auth_key_hex.len() < 32 {
            return Err("Invalid zero-PII credential format".into());
        }
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let existing: Option<(String, String)> = conn
            .query_row(
                "SELECT salt_hex, verifier_hash FROM accounts WHERE account_id = ?1",
                params![account_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("lookup account: {e}"))?;

        let now = unix_now();
        if let Some((salt_hex, expected_hash)) = existing {
            let computed = hash_verifier(&salt_hex, auth_key_hex);
            if computed != expected_hash {
                return Err("Invalid recovery key for this account".into());
            }
            conn.execute(
                "UPDATE accounts SET last_seen_at = ?1 WHERE account_id = ?2",
                params![now, account_id],
            )
            .map_err(|e| format!("update account seen: {e}"))?;
            Ok(false)
        } else {
            let salt_hex = Uuid::new_v4().simple().to_string();
            let verifier_hash = hash_verifier(&salt_hex, auth_key_hex);
            conn.execute(
                "INSERT INTO accounts (account_id, handle, salt_hex, verifier_hash, created_at, last_seen_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                params![account_id, handle, salt_hex, verifier_hash, now],
            )
            .map_err(|e| format!("create account: {e}"))?;
            Ok(true)
        }
    }

    pub fn issue_session(&self, account_id: &str) -> Result<String, String> {
        let token = Uuid::new_v4().simple().to_string();
        let now = unix_now();
        let expires = now + 86_400 * 30;
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        conn.execute(
            "INSERT INTO sessions (token, account_id, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![token, account_id, now, expires],
        )
        .map_err(|e| format!("insert session: {e}"))?;
        Ok(token)
    }

    pub fn load_chunk_delta(&self, coord: ChunkCoord) -> Result<Option<ChunkDelta>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let blob: Option<Vec<u8>> = conn
            .query_row(
                "SELECT delta_blob FROM chunk_deltas WHERE face = ?1 AND cx = ?2 AND cy = ?3",
                params![coord.face.db_key(), coord.cx, coord.cy],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("load chunk_delta: {e}"))?;

        match blob {
            Some(bytes) => Ok(Some(ChunkDelta::decompress_bytes(&bytes)?)),
            None => Ok(None),
        }
    }

    pub fn save_chunk_delta(&self, delta: &ChunkDelta) -> Result<(), String> {
        let blob = delta.compress_bytes()?;
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        conn.execute(
            "INSERT INTO chunk_deltas (face, cx, cy, version, delta_blob, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(face, cx, cy) DO UPDATE SET
               version = excluded.version,
               delta_blob = excluded.delta_blob,
               updated_at = excluded.updated_at",
            params![
                delta.coord.face.db_key(),
                delta.coord.cx,
                delta.coord.cy,
                delta.version as i64,
                blob,
                unix_now()
            ],
        )
        .map_err(|e| format!("save chunk_delta: {e}"))?;
        Ok(())
    }

    pub fn load_active_character_by_name(
        &self,
        name: &str,
    ) -> Result<Option<CharacterSheet>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let json: Option<String> = conn
            .query_row(
                "SELECT sheet_json FROM characters WHERE name = ?1 AND alive = 1 ORDER BY created_at DESC LIMIT 1",
                params![name],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("load active character: {e}"))?;
        match json {
            Some(s) => {
                let sheet = serde_json::from_str(&s)
                    .map_err(|e| format!("deserialize character: {e}"))?;
                Ok(Some(sheet))
            }
            None => Ok(None),
        }
    }

    pub fn load_active_character_by_account(
        &self,
        account_id: &str,
    ) -> Result<Option<CharacterSheet>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let json: Option<String> = conn
            .query_row(
                "SELECT sheet_json FROM characters WHERE account_id = ?1 AND alive = 1 ORDER BY created_at DESC LIMIT 1",
                params![account_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("load active character by account: {e}"))?;
        match json {
            Some(s) => {
                let sheet = serde_json::from_str(&s)
                    .map_err(|e| format!("deserialize character: {e}"))?;
                Ok(Some(sheet))
            }
            None => Ok(None),
        }
    }

    pub fn save_character(&self, sheet: &CharacterSheet) -> Result<(), String> {
        self.save_character_for_account("", sheet)
    }

    pub fn save_character_for_account(
        &self,
        account_id: &str,
        sheet: &CharacterSheet,
    ) -> Result<(), String> {
        let json =
            serde_json::to_string(sheet).map_err(|e| format!("serialize character: {e}"))?;
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        conn.execute(
            "INSERT INTO characters (id, account_id, name, alive, sheet_json, created_at, died_at, cause_of_death)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL)
             ON CONFLICT(id) DO UPDATE SET
               alive = excluded.alive,
               sheet_json = excluded.sheet_json",
            params![
                sheet.id,
                account_id,
                sheet.name,
                if sheet.metabolism.alive { 1 } else { 0 },
                json,
                unix_now()
            ],
        )
        .map_err(|e| format!("save character: {e}"))?;
        Ok(())
    }

    pub fn archive_dead_character(
        &self,
        sheet: &CharacterSheet,
        cause: &str,
    ) -> Result<(), String> {
        let json =
            serde_json::to_string(sheet).map_err(|e| format!("serialize dead character: {e}"))?;
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        conn.execute(
            "INSERT INTO characters (id, account_id, name, alive, sheet_json, created_at, died_at, cause_of_death)
             VALUES (?1, '', ?2, 0, ?3, ?4, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
               alive = 0,
               sheet_json = excluded.sheet_json,
               died_at = excluded.died_at,
               cause_of_death = excluded.cause_of_death",
            params![sheet.id, sheet.name, json, unix_now(), cause],
        )
        .map_err(|e| format!("archive dead character: {e}"))?;
        Ok(())
    }

    pub fn list_accounts_count(&self) -> Result<u64, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let cnt: i64 = conn
            .query_row("SELECT COUNT(*) FROM accounts", [], |row| row.get(0))
            .map_err(|e| format!("count accounts: {e}"))?;
        Ok(cnt.max(0) as u64)
    }

    pub fn list_characters(&self, limit: usize) -> Result<Vec<CharacterAdminRow>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT id, account_id, name, alive, cause_of_death, sheet_json, created_at, died_at
                 FROM characters ORDER BY created_at DESC LIMIT ?1",
            )
            .map_err(|e| format!("prepare list_characters: {e}"))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let json: String = row.get(5)?;
                let parsed: Option<CharacterSheet> = serde_json::from_str(&json).ok();
                Ok(CharacterAdminRow {
                    id: row.get(0)?,
                    account_id: row.get(1)?,
                    name: row.get(2)?,
                    alive: row.get::<_, i64>(3)? != 0,
                    cause_of_death: row.get(4)?,
                    social_class: parsed
                        .as_ref()
                        .map(|s| s.social_class.label().to_string())
                        .unwrap_or_else(|| "?".into()),
                    saint: parsed
                        .as_ref()
                        .map(|s| s.saint.short_title().to_string())
                        .unwrap_or_else(|| "?".into()),
                    level: parsed.as_ref().map(|s| s.level).unwrap_or(1),
                    face: parsed
                        .as_ref()
                        .map(|s| s.pos.face.display_name().to_string())
                        .unwrap_or_else(|| "?".into()),
                    x: parsed.as_ref().map(|s| s.pos.x).unwrap_or(0.0),
                    z: parsed.as_ref().map(|s| s.pos.z).unwrap_or(0.0),
                    created_at: row.get(6)?,
                    died_at: row.get(7)?,
                })
            })
            .map_err(|e| format!("query list_characters: {e}"))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("row list_characters: {e}"))?);
        }
        Ok(out)
    }

    pub fn list_modified_chunks(&self) -> Result<Vec<ChunkAdminRow>, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        let mut stmt = conn
            .prepare(
                "SELECT face, cx, cy, version, delta_blob, updated_at
                 FROM chunk_deltas ORDER BY updated_at DESC LIMIT 200",
            )
            .map_err(|e| format!("prepare list_modified_chunks: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                let face_key: String = row.get(0)?;
                let blob: Vec<u8> = row.get(4)?;
                let delta = ChunkDelta::decompress_bytes(&blob).ok();
                let face_label = Face::from_db_key(&face_key)
                    .map(|f| f.display_name().to_string())
                    .unwrap_or(face_key);
                Ok(ChunkAdminRow {
                    face: face_label,
                    cx: row.get(1)?,
                    cy: row.get(2)?,
                    version: row.get(3)?,
                    edits_count: delta.as_ref().map(|d| d.edits.len()).unwrap_or(0),
                    deforms_count: delta.as_ref().map(|d| d.height_deltas.len()).unwrap_or(0),
                    updated_at: row.get(5)?,
                })
            })
            .map_err(|e| format!("query list_modified_chunks: {e}"))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("row list_modified_chunks: {e}"))?);
        }
        Ok(out)
    }

    pub fn delete_chunk_delta(&self, coord: ChunkCoord) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
        conn.execute(
            "DELETE FROM chunk_deltas WHERE face = ?1 AND cx = ?2 AND cy = ?3",
            params![coord.face.db_key(), coord.cx, coord.cy],
        )
        .map_err(|e| format!("delete chunk_delta: {e}"))?;
        Ok(())
    }

    pub fn snapshot_db_bytes(&self) -> Result<Vec<u8>, String> {
        if self.db_path == ":memory:" {
            return Err("Cannot export in-memory database".into());
        }
        let tmp = std::env::temp_dir().join(format!("tetra_snap_{}.db", Uuid::new_v4().simple()));
        let tmp_str = tmp.to_string_lossy().to_string();
        {
            let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;
            conn.execute("VACUUM INTO ?1", params![tmp_str])
                .map_err(|e| format!("vacuum into snapshot: {e}"))?;
        }
        let bytes = fs::read(&tmp).map_err(|e| format!("read snapshot: {e}"));
        let _ = fs::remove_file(&tmp);
        bytes
    }

    /// Aggregates privacy-safe, coordinate-free world and citizen telemetry from SQLite.
    pub fn load_public_db_stats(&self, gen: &WorldGenerator) -> Result<PublicDbStats, String> {
        let conn = self.conn.lock().map_err(|_| "sqlite mutex poisoned")?;

        let registered_accounts: i64 = conn
            .query_row("SELECT COUNT(*) FROM accounts", [], |row| row.get(0))
            .map_err(|e| format!("count accounts: {e}"))?;
        let living_citizens: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM characters WHERE alive = 1",
                [],
                |row| row.get(0),
            )
            .map_err(|e| format!("count living characters: {e}"))?;
        let fallen_citizens: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM characters WHERE alive = 0",
                [],
                |row| row.get(0),
            )
            .map_err(|e| format!("count fallen characters: {e}"))?;

        let mut recent_living = Vec::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT name, sheet_json, created_at
                     FROM characters
                     WHERE alive = 1
                     ORDER BY created_at DESC
                     LIMIT 12",
                )
                .map_err(|e| format!("prepare recent_living: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    let db_name: String = row.get(0)?;
                    let json: String = row.get(1)?;
                    let created_at_unix: i64 = row.get(2)?;
                    Ok((db_name, json, created_at_unix))
                })
                .map_err(|e| format!("query recent_living: {e}"))?;
            for r in rows {
                let (db_name, json, created_at_unix) =
                    r.map_err(|e| format!("row recent_living: {e}"))?;
                let parsed: Option<CharacterSheet> = serde_json::from_str(&json).ok();
                if let Some(sheet) = parsed {
                    let g = sample_tetra_gravity(sheet.pos.face, sheet.pos.x, sheet.pos.z);
                    let h = gen.sample_ground_height(sheet.pos.face, sheet.pos.x, sheet.pos.z);
                    let district = classify_district(
                        sheet.pos.face,
                        sheet.pos.x,
                        sheet.pos.z,
                        h,
                        g.dist_to_edge_m,
                        g.in_breach_seam,
                    );
                    recent_living.push(PublicCitizenRow {
                        name: sheet.name,
                        level: sheet.level,
                        social_class: sheet.social_class.label().to_string(),
                        saint: sheet.saint.short_title().to_string(),
                        trade: sheet.trade,
                        face: sheet.pos.face.display_name().to_string(),
                        district: district.label().to_string(),
                        created_at_unix,
                    });
                } else {
                    recent_living.push(PublicCitizenRow {
                        name: db_name,
                        level: 1,
                        social_class: "Unknown".to_string(),
                        saint: "Unassigned".to_string(),
                        trade: "Citizen".to_string(),
                        face: "Innangaard".to_string(),
                        district: "Unknown".to_string(),
                        created_at_unix,
                    });
                }
            }
        }

        let mut recent_fallen = Vec::new();
        {
            let mut stmt = conn
                .prepare(
                    "SELECT name, cause_of_death, sheet_json, died_at
                     FROM characters
                     WHERE alive = 0
                     ORDER BY COALESCE(died_at, created_at) DESC
                     LIMIT 8",
                )
                .map_err(|e| format!("prepare recent_fallen: {e}"))?;
            let rows = stmt
                .query_map([], |row| {
                    let db_name: String = row.get(0)?;
                    let db_cause: Option<String> = row.get(1)?;
                    let json: String = row.get(2)?;
                    let died_at_unix: Option<i64> = row.get(3)?;
                    Ok((db_name, db_cause, json, died_at_unix))
                })
                .map_err(|e| format!("query recent_fallen: {e}"))?;
            for r in rows {
                let (db_name, db_cause, json, died_at_unix) =
                    r.map_err(|e| format!("row recent_fallen: {e}"))?;
                let parsed: Option<CharacterSheet> = serde_json::from_str(&json).ok();
                recent_fallen.push(PublicFallenRow {
                    name: parsed
                        .as_ref()
                        .map(|s| s.name.clone())
                        .unwrap_or(db_name),
                    saint: parsed
                        .as_ref()
                        .map(|s| s.saint.short_title().to_string())
                        .unwrap_or_else(|| "Unassigned".to_string()),
                    level: parsed.as_ref().map(|s| s.level).unwrap_or(1),
                    face: parsed
                        .as_ref()
                        .map(|s| s.pos.face.display_name().to_string())
                        .unwrap_or_else(|| "Innangaard".to_string()),
                    cause_of_death: db_cause
                        .or_else(|| parsed.and_then(|s| s.cause_of_death))
                        .unwrap_or_else(|| "Unknown cause".to_string()),
                    died_at_unix,
                });
            }
        }

        let mut world_ops = PublicWorldOps::default();
        {
            let mut stmt = conn
                .prepare("SELECT face, delta_blob FROM chunk_deltas")
                .map_err(|e| format!("prepare chunk_deltas summary: {e}"))?;
            let mut rows = stmt
                .query([])
                .map_err(|e| format!("query chunk_deltas summary: {e}"))?;
            while let Some(row) = rows
                .next()
                .map_err(|e| format!("row chunk_deltas summary: {e}"))?
            {
                let face_key: String = row.get(0).map_err(|e| format!("face col: {e}"))?;
                let blob: Vec<u8> = row.get(1).map_err(|e| format!("blob col: {e}"))?;

                world_ops.modified_chunks_total += 1;
                match Face::from_db_key(&face_key) {
                    Some(Face::Innangaard) => world_ops.chunks_innangaard += 1,
                    Some(Face::Chasma) => world_ops.chunks_chasma += 1,
                    Some(Face::Perata) => world_ops.chunks_perata += 1,
                    Some(Face::Neder) => world_ops.chunks_neder += 1,
                    None => {}
                }

                if let Ok(delta) = ChunkDelta::decompress_bytes(&blob) {
                    world_ops.terrain_deforms_total +=
                        (delta.height_deltas.len() + delta.voxel_ops.len()) as u64;
                    for edit in &delta.edits {
                        match edit.kind {
                            StructureKind::MinedVilhaelmite => {
                                world_ops.mined_veins_total += 1;
                            }
                            StructureKind::CorpseMarker { .. } => {
                                world_ops.corpse_markers_total += 1;
                            }
                            StructureKind::DugPit => {}
                            StructureKind::VilhaelmiteGenerator { active, .. } => {
                                world_ops.structures_total += 1;
                                if active {
                                    world_ops.active_generators += 1;
                                }
                            }
                            StructureKind::AutoMiner { active, .. } => {
                                world_ops.structures_total += 1;
                                if active {
                                    world_ops.active_auto_miners += 1;
                                }
                            }
                            StructureKind::OreRefinery { .. } => {
                                world_ops.structures_total += 1;
                                world_ops.ore_refineries += 1;
                            }
                            StructureKind::BlackoutShelter | StructureKind::LanternPost => {
                                world_ops.structures_total += 1;
                                world_ops.shelters_and_lanterns += 1;
                            }
                            StructureKind::Blueprint { .. } => {
                                world_ops.structures_total += 1;
                                world_ops.blueprints_in_progress += 1;
                            }
                            _ => {
                                world_ops.structures_total += 1;
                            }
                        }
                    }
                }
            }
        }

        Ok(PublicDbStats {
            registered_accounts: registered_accounts.max(0) as u64,
            living_citizens: living_citizens.max(0) as u64,
            fallen_citizens: fallen_citizens.max(0) as u64,
            recent_living,
            recent_fallen,
            world_ops,
        })
    }
}
