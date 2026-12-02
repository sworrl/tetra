#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod client;
mod tunnel;
mod vault;

use client::{AdminClient, AdminClockRequest, AdminOverviewResponse};
use eframe::egui;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tetra_core::Face;
use tunnel::SshTunnel;
use vault::{load_identity, provision_device, AdminConfig};

const DEFAULT_SSH_HOST: &str = "your-host.example.com";
const DEFAULT_SSH_USER: &str = "tetra-admin-tunnel";
const DEFAULT_REMOTE_ADMIN_ADDR: &str = "127.0.0.1:9090";

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if let Some(pos) = args.iter().position(|a| a == "--provision") {
        let force = args.iter().any(|a| a == "--force");
        let out_path = args.get(pos + 1).filter(|s| !s.starts_with("--"));
        let ssh_host = std::env::var("TETRA_ADMIN_SSH_HOST")
            .unwrap_or_else(|_| DEFAULT_SSH_HOST.to_string());
        let ssh_user = std::env::var("TETRA_ADMIN_SSH_USER")
            .unwrap_or_else(|_| DEFAULT_SSH_USER.to_string());
        let remote_addr = std::env::var("TETRA_ADMIN_REMOTE_ADDR")
            .unwrap_or_else(|_| DEFAULT_REMOTE_ADMIN_ADDR.to_string());
        match provision_device(force, &ssh_host, &ssh_user, &remote_addr) {
            Ok(info) => {
                let json = serde_json::to_string_pretty(&info).unwrap_or_default();
                if let Some(path) = out_path {
                    if let Err(e) = std::fs::write(path, &json) {
                        eprintln!("Failed writing {}: {e}", path);
                        std::process::exit(1);
                    }
                } else {
                    println!("{json}");
                }
                return;
            }
            Err(e) => {
                eprintln!("Provision error: {e}");
                std::process::exit(1);
            }
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--smoke-test") {
        let out_path = args.get(pos + 1).filter(|s| !s.starts_with("--"));
        match run_smoke_test() {
            Ok(summary) => {
                if let Some(path) = out_path {
                    let _ = std::fs::write(path, &summary);
                } else {
                    println!("{summary}");
                }
                return;
            }
            Err(e) => {
                if let Some(path) = out_path {
                    let _ = std::fs::write(
                        path,
                        serde_json::json!({ "status": "error", "message": e }).to_string(),
                    );
                }
                eprintln!("Smoke test failed: {e}");
                std::process::exit(1);
            }
        }
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("TETRA // Private Device-Bound Admin Console")
            .with_inner_size([1180.0, 820.0])
            .with_min_inner_size([880.0, 620.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "Tetra Admin Console",
        options,
        Box::new(|cc| {
            apply_tetra_theme(&cc.egui_ctx);
            Ok(Box::new(TetraAdminApp::boot()))
        }),
    );
}

fn run_smoke_test() -> Result<String, String> {
    let (cfg, key) = load_identity()?;
    let tunnel = SshTunnel::start(&cfg)?;
    let client = AdminClient::new(tunnel.local_port, cfg.device_id.clone(), key);
    let ov = client.overview()?;
    Ok(serde_json::to_string_pretty(&serde_json::json!({
        "status": "ok",
        "device_id": cfg.device_id,
        "local_port": tunnel.local_port,
        "seed": ov.seed,
        "season": ov.clock.season,
        "day": ov.clock.day_of_year,
        "weather": ov.weather,
        "global_vilhaelmite_pct": ov.global_vilhaelmite_pct,
        "accounts_count": ov.accounts_count,
        "online_players": ov.online_players.len(),
        "modified_chunks": ov.modified_chunks.len(),
    }))
    .unwrap_or_default())
}

fn apply_tetra_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(11, 13, 16);
    visuals.window_fill = egui::Color32::from_rgb(16, 19, 24);
    visuals.extreme_bg_color = egui::Color32::from_rgb(8, 10, 13);
    visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(19, 23, 29);
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(26, 31, 39);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(42, 49, 60);
    visuals.widgets.active.bg_fill = egui::Color32::from_rgb(200, 150, 70);
    visuals.selection.bg_fill = egui::Color32::from_rgb(160, 118, 52);
    ctx.set_visuals(visuals);
}

struct ActiveSession {
    cfg: AdminConfig,
    tunnel: SshTunnel,
    client: AdminClient,
}

struct TetraAdminApp {
    session: Option<ActiveSession>,
    lock_error: Option<String>,
    overview: Option<AdminOverviewResponse>,
    last_refresh: Instant,
    auto_refresh: bool,
    status_line: String,
    logs: Vec<String>,

    season_choice: String,
    weather_choice: String,
    day_time_scale_input: String,
    advance_days_input: String,
    vilhaelmite_pct_input: String,
    broadcast_input: String,

    tp_face: Face,
    tp_x_input: String,
    tp_z_input: String,
}

impl TetraAdminApp {
    fn boot() -> Self {
        let mut app = Self {
            session: None,
            lock_error: None,
            overview: None,
            last_refresh: Instant::now() - Duration::from_secs(60),
            auto_refresh: true,
            status_line: "Initializing hardware vault & SSH tunnel...".into(),
            logs: Vec::new(),
            season_choice: "auto".into(),
            weather_choice: "auto".into(),
            day_time_scale_input: "3.0".into(),
            advance_days_input: "1.0".into(),
            vilhaelmite_pct_input: "100.0".into(),
            broadcast_input: String::new(),
            tp_face: Face::Innangaard,
            tp_x_input: "170.0".into(),
            tp_z_input: "0.0".into(),
        };

        match load_identity() {
            Ok((cfg, key)) => {
                app.push_log(format!("DPAPI unsealed identity for device {}", cfg.device_id));
                match SshTunnel::start(&cfg) {
                    Ok(tunnel) => {
                        let port = tunnel.local_port;
                        let client = AdminClient::new(port, cfg.device_id.clone(), key);
                        app.push_log(format!(
                            "SSH tunnel live: 127.0.0.1:{port} -> {} via {}@{}",
                            cfg.remote_admin_addr, cfg.ssh_user, cfg.ssh_host
                        ));
                        app.session = Some(ActiveSession {
                            cfg,
                            tunnel,
                            client,
                        });
                        app.refresh_now();
                    }
                    Err(e) => {
                        app.lock_error = Some(format!("SSH tunnel failed: {e}"));
                        app.status_line = "TUNNEL ERROR".into();
                        app.push_log(format!("ERROR: {e}"));
                    }
                }
            }
            Err(e) => {
                app.lock_error = Some(e.clone());
                app.status_line = "DEVICE LOCK DENIED".into();
                app.push_log(format!("LOCKED OUT: {e}"));
            }
        }

        app
    }

    fn push_log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
        if self.logs.len() > 80 {
            let overflow = self.logs.len() - 80;
            self.logs.drain(0..overflow);
        }
    }

    fn refresh_now(&mut self) {
        let Some(ref sess) = self.session else {
            return;
        };
        match sess.client.overview() {
            Ok(ov) => {
                self.day_time_scale_input = format!("{:.1}", ov.clock.day_time_scale);
                self.vilhaelmite_pct_input = format!("{:.1}", ov.global_vilhaelmite_pct);
                self.overview = Some(ov);
                self.status_line = format!(
                    "CONNECTED (127.0.0.1:{}) // SIGNED ED25519",
                    sess.tunnel.local_port
                );
            }
            Err(e) => {
                self.status_line = format!("REQUEST FAILED: {e}");
                self.push_log(format!("Overview error: {e}"));
            }
        }
        self.last_refresh = Instant::now();
    }

    fn reconnect_tunnel(&mut self) {
        self.session = None;
        self.lock_error = None;
        match load_identity() {
            Ok((cfg, key)) => match SshTunnel::start(&cfg) {
                Ok(tunnel) => {
                    let port = tunnel.local_port;
                    let client = AdminClient::new(port, cfg.device_id.clone(), key);
                    self.session = Some(ActiveSession {
                        cfg,
                        tunnel,
                        client,
                    });
                    self.push_log(format!("Reconnected SSH tunnel on 127.0.0.1:{port}"));
                    self.refresh_now();
                }
                Err(e) => {
                    self.lock_error = Some(format!("SSH tunnel failed: {e}"));
                    self.push_log(format!("Reconnect failed: {e}"));
                }
            },
            Err(e) => {
                self.lock_error = Some(e);
            }
        }
    }
}

impl eframe::App for TetraAdminApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(ref mut sess) = self.session {
            if !sess.tunnel.is_alive() {
                self.status_line = "SSH tunnel dropped; click Reconnect Tunnel.".into();
            } else if self.auto_refresh && self.last_refresh.elapsed() >= Duration::from_secs(5) {
                self.refresh_now();
            }
        }
        if self.auto_refresh {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        egui::TopBottomPanel::top("top_banner").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading(
                    egui::RichText::new("TETRA // PRIVATE ADMIN")
                        .color(egui::Color32::from_rgb(200, 150, 70))
                        .strong(),
                );
                ui.separator();
                if let Some(ref sess) = self.session {
                    ui.label(
                        egui::RichText::new(format!(
                            "Device: {} | Key: {}.. | 127.0.0.1:{}",
                            sess.cfg.device_id,
                            &sess.cfg.pubkey_hex[..12.min(sess.cfg.pubkey_hex.len())],
                            sess.tunnel.local_port
                        ))
                        .monospace()
                        .color(egui::Color32::from_rgb(120, 185, 138)),
                    );
                } else {
                    ui.label(
                        egui::RichText::new("LOCKED / DISCONNECTED")
                            .monospace()
                            .color(egui::Color32::from_rgb(215, 95, 95)),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Reconnect Tunnel").clicked() {
                        self.reconnect_tunnel();
                    }
                    if self.session.is_some() && ui.button("Refresh").clicked() {
                        self.refresh_now();
                    }
                    ui.checkbox(&mut self.auto_refresh, "Auto 5s");
                });
            });
            ui.label(
                egui::RichText::new(&self.status_line)
                    .small()
                    .monospace()
                    .color(egui::Color32::from_rgb(155, 162, 173)),
            );
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            if let Some(ref err) = self.lock_error {
                ui.add_space(24.0);
                egui::Frame::group(ui.style())
                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(190, 70, 70)))
                    .show(ui, |ui| {
                        ui.heading(
                            egui::RichText::new("DEVICE / TUNNEL ACCESS DENIED")
                                .color(egui::Color32::from_rgb(230, 100, 100)),
                        );
                        ui.add_space(8.0);
                        ui.label(err);
                        ui.add_space(8.0);
                        ui.label(
                            "This admin console is bound to Justin's PC hardware via Windows DPAPI, \
                             a hardware-locked Ed25519 signing key, and a pinned private SSH tunnel.",
                        );
                    });
                return;
            }

            let Some(ref sess) = self.session else {
                ui.label("No active session.");
                return;
            };
            let client_handle_device = sess.cfg.device_id.clone();

            egui::ScrollArea::vertical().show(ui, |ui| {
                // Telemetry cards
                if let Some(ref ov) = self.overview {
                    ui.horizontal_wrapped(|ui| {
                        stat_card(ui, "SEED", &ov.seed.to_string());
                        stat_card(
                            ui,
                            "TETRA CLOCK",
                            &format!(
                                "Y{} D{} | {} | {:.2}h",
                                ov.clock.tetra_year,
                                ov.clock.day_of_year,
                                ov.clock.season,
                                ov.clock.time_of_day * 24.0
                            ),
                        );
                        stat_card(
                            ui,
                            "WEATHER",
                            &format!(
                                "{}{}",
                                ov.weather,
                                ov.weather_override
                                    .as_deref()
                                    .map(|w| format!(" [ovr:{w}]"))
                                    .unwrap_or_default()
                            ),
                        );
                        stat_card(
                            ui,
                            "VILHAELMITE",
                            &format!("{:.1}%", ov.global_vilhaelmite_pct),
                        );
                        stat_card(
                            ui,
                            "POPULATION",
                            &format!(
                                "{} online / {} accts / {} chars",
                                ov.online_players.len(),
                                ov.accounts_count,
                                ov.characters.len()
                            ),
                        );
                        stat_card(ui, "MOD CHUNKS", &ov.modified_chunks.len().to_string());
                    });
                    if let Some(ref hol) = ov.clock.holiday {
                        ui.label(
                            egui::RichText::new(format!(
                                "Holiday: {hol} | Clunk lights: {} | Dev mode: {} | Auth device: {}",
                                ov.clock.clunk_lights_on, ov.dev_mode, client_handle_device
                            ))
                            .small()
                            .monospace(),
                        );
                    }
                    ui.add_space(8.0);
                }

                // Controls section
                let mut do_refresh = false;
                let mut clock_req: Option<AdminClockRequest> = None;
                let mut broadcast_msg: Option<String> = None;
                let mut player_act: Option<(String, String)> = None;
                let mut reset_chunk_target: Option<(String, i32, i32)> = None;
                let mut do_export_db = false;

                ui.collapsing("World Clock, Weather & Broadcast Controls", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Season:");
                        for (val, lbl) in [("auto", "Auto"), ("bloom", "Bloom"), ("morker", "Morker")] {
                            ui.selectable_value(&mut self.season_choice, val.to_string(), lbl);
                        }
                        if ui.button("Apply Season").clicked() {
                            clock_req = Some(AdminClockRequest {
                                season_override: Some(self.season_choice.clone()),
                                weather_override: None,
                                day_time_scale: None,
                                advance_days: None,
                                global_vilhaelmite_pct: None,
                            });
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.label("Weather:");
                        egui::ComboBox::from_id_salt("weather_combo")
                            .selected_text(&self.weather_choice)
                            .show_ui(ui, |ui| {
                                for w in [
                                    "auto",
                                    "blisteringclear",
                                    "smogbreak",
                                    "wildfirehaze",
                                    "drystorm",
                                    "deadcalmdark",
                                    "coldmist",
                                    "chasmadust",
                                    "mountainsnow",
                                ] {
                                    ui.selectable_value(&mut self.weather_choice, w.to_string(), w);
                                }
                            });
                        if ui.button("Apply Weather").clicked() {
                            clock_req = Some(AdminClockRequest {
                                season_override: None,
                                weather_override: Some(self.weather_choice.clone()),
                                day_time_scale: None,
                                advance_days: None,
                                global_vilhaelmite_pct: None,
                            });
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        ui.label("Time Scale:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.day_time_scale_input)
                                .desired_width(60.0),
                        );
                        if ui.button("Set Scale").clicked() {
                            if let Ok(scale) = self.day_time_scale_input.trim().parse::<f64>() {
                                clock_req = Some(AdminClockRequest {
                                    season_override: None,
                                    weather_override: None,
                                    day_time_scale: Some(scale),
                                    advance_days: None,
                                    global_vilhaelmite_pct: None,
                                });
                            }
                        }

                        ui.separator();
                        ui.label("Advance Days:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.advance_days_input)
                                .desired_width(60.0),
                        );
                        if ui.button("Advance").clicked() {
                            if let Ok(days) = self.advance_days_input.trim().parse::<f64>() {
                                clock_req = Some(AdminClockRequest {
                                    season_override: None,
                                    weather_override: None,
                                    day_time_scale: None,
                                    advance_days: Some(days),
                                    global_vilhaelmite_pct: None,
                                });
                            }
                        }

                        ui.separator();
                        ui.label("Global Vilhaelmite %:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.vilhaelmite_pct_input)
                                .desired_width(60.0),
                        );
                        if ui.button("Set Reserve").clicked() {
                            if let Ok(pct) = self.vilhaelmite_pct_input.trim().parse::<f32>() {
                                clock_req = Some(AdminClockRequest {
                                    season_override: None,
                                    weather_override: None,
                                    day_time_scale: None,
                                    advance_days: None,
                                    global_vilhaelmite_pct: Some(pct),
                                });
                            }
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("TTV / Admin Broadcast:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.broadcast_input)
                                .desired_width(420.0),
                        );
                        if ui.button("Send Broadcast").clicked() && !self.broadcast_input.trim().is_empty()
                        {
                            broadcast_msg = Some(self.broadcast_input.trim().to_string());
                        }
                        if ui.button("Export SQLite DB Backup").clicked() {
                            do_export_db = true;
                        }
                    });
                });

                ui.add_space(6.0);

                // Teleport target bar + Online players
                ui.collapsing("Online Players", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Teleport target -> Face:");
                        for f in [
                            Face::Innangaard,
                            Face::Chasma,
                            Face::Perata,
                            Face::Neder,
                        ] {
                            ui.selectable_value(&mut self.tp_face, f, f.display_name());
                        }
                        ui.label("X:");
                        ui.add(egui::TextEdit::singleline(&mut self.tp_x_input).desired_width(64.0));
                        ui.label("Z:");
                        ui.add(egui::TextEdit::singleline(&mut self.tp_z_input).desired_width(64.0));
                    });

                    if let Some(ref ov) = self.overview {
                        if ov.online_players.is_empty() {
                            ui.label("No players currently connected.");
                        } else {
                            egui::Grid::new("online_players_grid")
                                .striped(true)
                                .show(ui, |ui| {
                                    for hdr in [
                                        "Name", "Class", "Location", "HP", "Hydr%", "Temp", "Rad",
                                        "Actions",
                                    ] {
                                        ui.strong(hdr);
                                    }
                                    ui.end_row();
                                    for p in &ov.online_players {
                                        ui.label(format!("{} (Lv{})", p.name, p.level));
                                        ui.label(&p.social_class);
                                        ui.label(format!(
                                            "{} ({:.1}, {:.1}) {:.1}deg",
                                            p.face, p.x, p.z, p.slope_deg
                                        ));
                                        ui.label(format!("{:.0}", p.health));
                                        ui.label(format!("{:.0}%", p.hydration_pct));
                                        ui.label(format!("{:.1}C", p.core_temp_c));
                                        ui.label(format!("{:.1} mSv", p.radiation_msv));
                                        ui.horizontal(|ui| {
                                            if ui.small_button("Heal").clicked() {
                                                player_act = Some((p.id.clone(), "heal".into()));
                                            }
                                            if ui.small_button("Teleport").clicked() {
                                                player_act =
                                                    Some((p.id.clone(), "teleport".into()));
                                            }
                                            if ui.small_button("Kick").clicked() {
                                                player_act = Some((p.id.clone(), "kick".into()));
                                            }
                                        });
                                        ui.end_row();
                                    }
                                });
                        }
                    }
                });

                ui.add_space(6.0);

                ui.collapsing("Modified Chunks & Saved Citizens", |ui| {
                    if let Some(ref ov) = self.overview {
                        ui.strong(format!("Modified Chunks ({})", ov.modified_chunks.len()));
                        if !ov.modified_chunks.is_empty() {
                            egui::Grid::new("chunks_grid").striped(true).show(ui, |ui| {
                                for hdr in ["Face", "Chunk", "Version", "Edits", "Deforms", "Action"]
                                {
                                    ui.strong(hdr);
                                }
                                ui.end_row();
                                for c in ov.modified_chunks.iter().take(40) {
                                    ui.label(&c.face);
                                    ui.label(format!("({}, {})", c.cx, c.cy));
                                    ui.label(c.version.to_string());
                                    ui.label(c.edits_count.to_string());
                                    ui.label(c.deforms_count.to_string());
                                    if ui.small_button("Reset Chunk").clicked() {
                                        reset_chunk_target =
                                            Some((c.face.clone(), c.cx, c.cy));
                                    }
                                    ui.end_row();
                                }
                            });
                        }

                        ui.add_space(6.0);
                        ui.strong(format!("Saved Citizens ({})", ov.characters.len()));
                        if !ov.characters.is_empty() {
                            egui::Grid::new("chars_grid").striped(true).show(ui, |ui| {
                                for hdr in ["Name", "Alive", "Class", "Saint", "Pos"] {
                                    ui.strong(hdr);
                                }
                                ui.end_row();
                                for ch in ov.characters.iter().take(30) {
                                    ui.label(format!("{} (Lv{})", ch.name, ch.level));
                                    ui.label(if ch.alive {
                                        "alive".into()
                                    } else {
                                        format!(
                                            "dead ({})",
                                            ch.cause_of_death.as_deref().unwrap_or("unknown")
                                        )
                                    });
                                    ui.label(&ch.social_class);
                                    ui.label(&ch.saint);
                                    ui.label(format!("{} ({:.0}, {:.0})", ch.face, ch.x, ch.z));
                                    ui.end_row();
                                }
                            });
                        }
                    }
                });

                ui.add_space(8.0);
                ui.separator();
                ui.strong("Admin Audit Log");
                for line in self.logs.iter().rev().take(12) {
                    ui.label(egui::RichText::new(line).small().monospace());
                }

                // Execute triggered actions cleanly against self.session
                if let Some(req) = clock_req {
                    if let Some(ref s) = self.session {
                        match s.client.update_clock(&req) {
                            Ok(res) => {
                                self.push_log(format!("Clock updated: {}", res.notes.join("; ")));
                                do_refresh = true;
                            }
                            Err(e) => self.push_log(format!("Clock update error: {e}")),
                        }
                    }
                }
                if let Some(msg) = broadcast_msg {
                    if let Some(ref s) = self.session {
                        match s.client.broadcast(&msg) {
                            Ok(()) => {
                                self.push_log(format!("Broadcast sent: {msg}"));
                                self.broadcast_input.clear();
                            }
                            Err(e) => self.push_log(format!("Broadcast error: {e}")),
                        }
                    }
                }
                if let Some((pid, act)) = player_act {
                    if let Some(ref s) = self.session {
                        let (face, tx, tz) = if act == "teleport" {
                            (
                                Some(self.tp_face),
                                self.tp_x_input.trim().parse::<f32>().ok(),
                                self.tp_z_input.trim().parse::<f32>().ok(),
                            )
                        } else {
                            (None, None, None)
                        };
                        match s.client.player_action(&pid, &act, face, tx, tz) {
                            Ok(()) => {
                                self.push_log(format!("Player action '{act}' applied to {pid}"));
                                do_refresh = true;
                            }
                            Err(e) => self.push_log(format!("Player action error: {e}")),
                        }
                    }
                }
                if let Some((face, cx, cy)) = reset_chunk_target {
                    if let Some(ref s) = self.session {
                        match s.client.reset_chunk(&face, cx, cy) {
                            Ok(()) => {
                                self.push_log(format!("Reset chunk {face} ({cx}, {cy})"));
                                do_refresh = true;
                            }
                            Err(e) => self.push_log(format!("Chunk reset error: {e}")),
                        }
                    }
                }
                if do_export_db {
                    if let Some(ref s) = self.session {
                        match s.client.export_db() {
                            Ok(bytes) => {
                                let ts = SystemTime::now()
                                    .duration_since(UNIX_EPOCH)
                                    .map(|d| d.as_secs())
                                    .unwrap_or(0);
                                let dir = std::env::var_os("USERPROFILE")
                                    .map(|p| PathBuf::from(p).join("Downloads"))
                                    .unwrap_or_else(|| PathBuf::from("."));
                                let dest = dir.join(format!("tetra-backup-{ts}.db"));
                                match std::fs::write(&dest, &bytes) {
                                    Ok(()) => self.push_log(format!(
                                        "Saved DB snapshot ({} bytes) -> {}",
                                        bytes.len(),
                                        dest.display()
                                    )),
                                    Err(e) => self.push_log(format!(
                                        "Failed saving DB snapshot to {}: {e}",
                                        dest.display()
                                    )),
                                }
                            }
                            Err(e) => self.push_log(format!("DB export error: {e}")),
                        }
                    }
                }
                if do_refresh {
                    self.refresh_now();
                }
            });
        });
    }
}

fn stat_card(ui: &mut egui::Ui, label: &str, value: &str) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(160.0);
        ui.label(
            egui::RichText::new(label)
                .small()
                .color(egui::Color32::from_rgb(200, 150, 70)),
        );
        ui.label(egui::RichText::new(value).monospace().strong());
    });
}
