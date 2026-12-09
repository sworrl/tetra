use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use std::collections::VecDeque;
use tetra_core::{
    all_recipes, breach_seam_edge_x, sample_tetra_gravity, BlueprintTarget, ClientMsg,
    Disposition, Face, HumanoidAppearance, ItemKind, RegionChoice, Season, StructureKind,
    WeatherKind, WorldPos, TETRA_FACE_RADIUS_M, TILE_SIZE,
};
use tetra_sim::{
    craft_recipe, disengage_npc, evaluate_npc_option, evaluate_option, npc_dialogue_options,
    relieve_metabolism, roll_character, use_item, vegab_contract_terminal_options,
};
use tetra_worldgen::{FJELLVIK_SPIRE_CENTER, PEAK_CENTER};

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenState {
    Title,
    Intake,
    Playing,
    Pause,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleDrawer {
    None,
    Account,
    Settings,
}

#[derive(Resource, Default)]
pub struct IntroBanner {
    pub timer: f32,
    pub headline: String,
    pub subline: String,
}

impl IntroBanner {
    pub fn trigger(&mut self, headline: String, subline: String) {
        self.timer = 4.0;
        self.headline = headline;
        self.subline = subline;
    }
}

#[derive(Resource)]
pub struct TerminalLog {
    pub entries: VecDeque<(String, f32)>,
}

impl Default for TerminalLog {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
        }
    }
}

impl TerminalLog {
    pub fn push(&mut self, msg: String) {
        if self.entries.len() >= 6 {
            self.entries.pop_front();
        }
        self.entries.push_back((msg, 8.5));
    }

    pub fn tick(&mut self, dt: f32) {
        for (_, ttl) in &mut self.entries {
            *ttl -= dt;
        }
        while matches!(self.entries.front(), Some((_, ttl)) if *ttl <= 0.0) {
            self.entries.pop_front();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuTab {
    Inventory,
    Metabolism,
    CraftBuild,
    Citizen,
    MapOps,
    Codex,
    SystemDev,
}

#[derive(Resource)]
pub struct UiState {
    pub panel_open: bool,
    pub tab: MenuTab,
    pub drawer: TitleDrawer,
    pub intake_live: bool,
    pub phrase_import: String,
    pub phrase_status: String,
    pub show_phrase: bool,
    pub dialogue_log: String,
    pub active_npc_id: Option<String>,
    pub npc_mood: crate::faces::NpcMood,
    pub npc_talk_timer: f32,
    pub map_full_triangle: bool,
    pub hero_tex_id: Option<egui::TextureId>,
    pub codex_search: String,
    pub codex_category: Option<tetra_core::LoreCategory>,
    pub codex_tier: Option<tetra_core::LoreTier>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            panel_open: false,
            tab: MenuTab::Inventory,
            drawer: TitleDrawer::None,
            intake_live: true,
            phrase_import: String::new(),
            phrase_status: String::new(),
            show_phrase: false,
            dialogue_log: "VEGAB Dispatch Terminal ready.".into(),
            active_npc_id: None,
            npc_mood: crate::faces::NpcMood::Neutral,
            npc_talk_timer: 0.0,
            map_full_triangle: false,
            hero_tex_id: None,
            codex_search: String::new(),
            codex_category: None,
            codex_tier: None,
        }
    }
}

#[derive(Resource, Default)]
pub struct UiInputCaptured {
    pub keyboard: bool,
    pub pointer: bool,
}

fn apply_bleak_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = egui::Color32::from_rgba_unmultiplied(12, 14, 17, 238);
    visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(10, 12, 15, 225);
    visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(44, 49, 56));
    visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(22, 25, 30);
    visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(38, 44, 52);
    visuals.selection.bg_fill = egui::Color32::from_rgb(138, 96, 42);
    ctx.set_visuals(visuals);
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct UiScreenBundle<'w, 's> {
    pub exit_ev: EventWriter<'w, AppExit>,
    pub screen: ResMut<'w, ScreenState>,
    pub ui: ResMut<'w, UiState>,
    pub input_cap: ResMut<'w, UiInputCaptured>,
    pub profile: ResMut<'w, crate::net::JoinProfile>,
    pub identity: ResMut<'w, crate::net::LocalIdentity>,
    pub world_state: ResMut<'w, crate::ClientWorldState>,
    pub player_state: ResMut<'w, crate::LocalPlayerState>,
    pub chunks: ResMut<'w, crate::terrain::ChunkRegistry>,
    pub logs: ResMut<'w, TerminalLog>,
    pub banner: ResMut<'w, IntroBanner>,
    pub cam_cfg: ResMut<'w, crate::camera::GameCamera>,
    pub ctrl: ResMut<'w, crate::camera::ControlSettings>,
    pub gfx: ResMut<'w, crate::lighting::GraphicsSettings>,
    pub movement: Res<'w, crate::physics::MovementState>,
    pub build_mode: ResMut<'w, crate::physics::BuildModeState>,
    pub interact_target: Res<'w, crate::physics::InteractTarget>,
    pub gen_res: Res<'w, crate::WorldGenRes>,
    pub offline_npcs: ResMut<'w, crate::OfflineNpcs>,
    pub q_player_tf: Query<
        'w,
        's,
        (
            &'static mut Transform,
            &'static mut avian3d::prelude::Position,
            &'static mut avian3d::prelude::LinearVelocity,
        ),
        With<crate::LocalPlayerMarker>,
    >,
}

fn disengage_active_npc(
    ui: &mut UiState,
    net: &mut crate::net::NetClient,
    offline_npcs: &mut crate::OfflineNpcs,
) {
    if let Some(npc_id) = ui.active_npc_id.take() {
        if net.connected {
            net.send(&ClientMsg::DisengageNpc { npc_id });
        } else {
            disengage_npc(&mut offline_npcs.0, &npc_id);
        }
    }
}

pub fn render_ui(
    time: Res<Time>,
    mut contexts: EguiContexts,
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<crate::models::ModelAssets>,
    mut net: NonSendMut<crate::net::NetClient>,
    mut b: UiScreenBundle,
) {
    let dt = time.delta_secs();
    let elapsed_secs = time.elapsed_secs();
    b.logs.tick(dt);
    b.ui.npc_talk_timer = (b.ui.npc_talk_timer - dt).max(0.0);
    if b.banner.timer > 0.0 {
        b.banner.timer = (b.banner.timer - dt).max(0.0);
    }

    if b.ui.hero_tex_id.is_none() {
        b.ui.hero_tex_id = Some(contexts.add_image(assets.hero_tex.clone()));
    }

    // Top-level screen / BCU / Pause transitions
    match *b.screen {
        ScreenState::Playing => {
            if keys.just_pressed(KeyCode::Tab) || keys.just_pressed(KeyCode::KeyI) {
                b.ui.panel_open = !b.ui.panel_open;
            } else if keys.just_pressed(KeyCode::KeyM) {
                b.ui.panel_open = !(b.ui.panel_open && b.ui.tab == MenuTab::MapOps);
                b.ui.tab = MenuTab::MapOps;
            } else if keys.just_pressed(KeyCode::KeyJ) {
                b.ui.panel_open = !(b.ui.panel_open && b.ui.tab == MenuTab::Codex);
                b.ui.tab = MenuTab::Codex;
            } else if keys.just_pressed(KeyCode::Escape) {
                if b.ui.active_npc_id.is_some() {
                    disengage_active_npc(&mut b.ui, &mut net, &mut b.offline_npcs);
                } else if b.build_mode.active {
                    b.build_mode.active = false;
                } else if b.ui.panel_open {
                    b.ui.panel_open = false;
                } else {
                    *b.screen = ScreenState::Pause;
                    b.ui.drawer = TitleDrawer::None;
                }
            }
        }
        ScreenState::Pause => {
            if keys.just_pressed(KeyCode::Escape) {
                *b.screen = ScreenState::Playing;
            }
        }
        ScreenState::Intake => {
            if keys.just_pressed(KeyCode::Escape) {
                *b.screen = ScreenState::Title;
            }
        }
        ScreenState::Title => {}
    }

    let ctx = contexts.ctx_mut();
    apply_bleak_theme(ctx);

    match *b.screen {
        ScreenState::Title => {
            render_title_screen(
                ctx,
                &mut b.screen,
                &mut b.ui,
                &mut b.profile,
                &mut b.identity,
                &mut net,
                &b.world_state,
                &mut b.player_state,
                &b.gen_res,
                &mut b.q_player_tf,
                &mut b.logs,
                &mut b.banner,
                &mut b.ctrl,
                &mut b.gfx,
                &mut b.exit_ev,
            );
            b.input_cap.keyboard = true;
            b.input_cap.pointer = true;
        }
        ScreenState::Intake => {
            render_intake_screen(
                ctx,
                &mut b.screen,
                &b.ui,
                &mut b.profile,
                &mut net,
                &b.world_state,
                &mut b.player_state,
                &b.gen_res,
                &mut b.q_player_tf,
                &mut b.logs,
                &mut b.banner,
            );
            b.input_cap.keyboard = true;
            b.input_cap.pointer = true;
        }
        ScreenState::Pause => {
            render_pause_menu(
                ctx,
                &mut b.screen,
                &mut b.ui,
                &mut b.profile,
                &mut b.identity,
                &mut b.ctrl,
                &mut b.gfx,
                &mut b.exit_ev,
            );
            b.input_cap.keyboard = true;
            b.input_cap.pointer = true;
        }
        ScreenState::Playing => {
            render_hud_minimal(
                ctx,
                &net,
                &b.world_state,
                &b.player_state,
                &b.cam_cfg,
                &b.movement,
                &b.build_mode,
                &b.interact_target,
                &b.banner,
                &b.logs,
            );

            if b.ui.panel_open {
                render_bcu_overlay(
                    ctx,
                    &mut b.screen,
                    &mut b.ui,
                    &mut net,
                    &b.identity,
                    &mut b.world_state,
                    &mut b.player_state,
                    &mut b.chunks,
                    &mut b.logs,
                    &mut b.cam_cfg,
                    &mut b.ctrl,
                    &mut b.gfx,
                    &mut b.build_mode,
                    &b.gen_res,
                    &mut b.q_player_tf,
                );
            }

            if b.ui.active_npc_id.is_some() {
                render_npc_dialogue_modal(
                    ctx,
                    elapsed_secs,
                    &mut b.ui,
                    &mut net,
                    &mut b.offline_npcs,
                    &b.world_state,
                    &mut b.player_state,
                    &mut b.logs,
                );
            }

            if !b.player_state.sheet.metabolism.alive {
                render_death_modal(
                    ctx,
                    &b.profile,
                    &b.identity,
                    &mut net,
                    &b.world_state,
                    &mut b.player_state,
                    &b.gen_res,
                    &mut b.q_player_tf,
                    &mut b.logs,
                    &mut b.banner,
                );
            }

            b.input_cap.keyboard = ctx.wants_keyboard_input()
                || b.ui.panel_open
                || b.ui.active_npc_id.is_some()
                || !b.player_state.sheet.metabolism.alive;
            b.input_cap.pointer = ctx.is_pointer_over_area()
                || b.ui.panel_open
                || b.ui.active_npc_id.is_some()
                || !b.player_state.sheet.metabolism.alive;
        }
    }
}

fn spawn_local_character(
    live: bool,
    profile: &mut crate::net::JoinProfile,
    net: &mut crate::net::NetClient,
    world_state: &crate::ClientWorldState,
    player_state: &mut crate::LocalPlayerState,
    gen_res: &crate::WorldGenRes,
    q_player_tf: &mut Query<(&mut Transform, &mut avian3d::prelude::Position, &mut avian3d::prelude::LinearVelocity), With<crate::LocalPlayerMarker>>,
    logs: &mut TerminalLog,
    banner: &mut IntroBanner,
    screen: &mut ScreenState,
) {
    profile.has_profile = true;
    profile.save();

    let mut rolled = roll_character(
        world_state.seed,
        1,
        profile.name.clone(),
        profile.region,
        profile.disposition,
        &gen_res.0,
    );
    rolled.appearance = profile.appearance.clone();
    player_state.sheet = rolled.clone();
    if let Ok((mut tf, mut phys_pos, mut vel)) = q_player_tf.get_single_mut() {
        let next = Vec3::new(rolled.pos.x, rolled.pos.y + 1.2, rolled.pos.z);
        tf.translation = next;
        phys_pos.0 = next;
        vel.0 = Vec3::ZERO;
    }

    if live {
        net.reconnect(profile.server_url.clone());
        if let Some(ref err) = net.last_error {
            logs.push(format!("Shard connection error: {err}; running local simulation."));
        } else {
            logs.push(format!("Connecting to {}...", profile.server_url));
        }
    } else {
        net.offline_mode = true;
        net.connected = false;
        banner.trigger(
            rolled.name.clone(),
            format!(
                "{}  |  {}  |  {}",
                rolled.social_class.label(),
                rolled.saint.short_title(),
                rolled.spawn_region.label()
            ),
        );
        logs.push("Started local offline world.".into());
    }
    *screen = ScreenState::Playing;
}

fn render_title_screen(
    ctx: &egui::Context,
    screen: &mut ScreenState,
    ui: &mut UiState,
    profile: &mut crate::net::JoinProfile,
    identity: &mut crate::net::LocalIdentity,
    net: &mut crate::net::NetClient,
    world_state: &crate::ClientWorldState,
    player_state: &mut crate::LocalPlayerState,
    gen_res: &crate::WorldGenRes,
    q_player_tf: &mut Query<(&mut Transform, &mut avian3d::prelude::Position, &mut avian3d::prelude::LinearVelocity), With<crate::LocalPlayerMarker>>,
    logs: &mut TerminalLog,
    banner: &mut IntroBanner,
    ctrl: &mut crate::camera::ControlSettings,
    gfx: &mut crate::lighting::GraphicsSettings,
    #[allow(unused_variables)] exit_ev: &mut EventWriter<AppExit>,
) {
    // Left dark translucent curtain over live 3D foggy backdrop
    let sr = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::background()).rect_filled(
        egui::Rect::from_min_max(sr.min, egui::pos2(sr.min.x + 420.0, sr.max.y)),
        0.0,
        egui::Color32::from_rgba_unmultiplied(8, 10, 13, 210),
    );

    egui::Area::new(egui::Id::new("title_menu_left"))
        .anchor(egui::Align2::LEFT_CENTER, [48.0, -20.0])
        .show(ctx, |a| {
            a.set_max_width(340.0);
            a.label(
                egui::RichText::new("T E T R A")
                    .size(40.0)
                    .strong()
                    .color(egui::Color32::from_rgb(214, 206, 188)),
            );
            a.label(
                egui::RichText::new("Four faces. Cold gravity. Earn the next breath.")
                    .size(13.0)
                    .color(egui::Color32::from_rgb(138, 142, 148)),
            );
            a.add_space(26.0);

            let btn_size = egui::vec2(260.0, 34.0);
            let live_label = if profile.has_profile {
                format!("CONTINUE LIVE ({})", profile.name)
            } else {
                "ENTER LIVE WORLD".into()
            };
            if a.add_sized(btn_size, egui::Button::new(live_label))
                .clicked()
            {
                if profile.has_profile {
                    spawn_local_character(
                        true,
                        profile,
                        net,
                        world_state,
                        player_state,
                        gen_res,
                        q_player_tf,
                        logs,
                        banner,
                        screen,
                    );
                } else {
                    ui.intake_live = true;
                    *screen = ScreenState::Intake;
                }
            }
            a.add_space(6.0);
            if a.add_sized(btn_size, egui::Button::new("SOLO OFFLINE SEED"))
                .clicked()
            {
                if profile.has_profile {
                    spawn_local_character(
                        false,
                        profile,
                        net,
                        world_state,
                        player_state,
                        gen_res,
                        q_player_tf,
                        logs,
                        banner,
                        screen,
                    );
                } else {
                    ui.intake_live = false;
                    *screen = ScreenState::Intake;
                }
            }
            a.add_space(6.0);
            if a.add_sized(btn_size, egui::Button::new("NEW CITIZEN"))
                .clicked()
            {
                ui.intake_live = true;
                *screen = ScreenState::Intake;
            }
            a.add_space(12.0);
            if a.add_sized(btn_size, egui::Button::new("ACCOUNT & SERVER"))
                .clicked()
            {
                ui.drawer = if ui.drawer == TitleDrawer::Account {
                    TitleDrawer::None
                } else {
                    TitleDrawer::Account
                };
            }
            a.add_space(6.0);
            if a.add_sized(btn_size, egui::Button::new("SETTINGS"))
                .clicked()
            {
                ui.drawer = if ui.drawer == TitleDrawer::Settings {
                    TitleDrawer::None
                } else {
                    TitleDrawer::Settings
                };
            }
            a.add_space(6.0);
            #[cfg(not(target_arch = "wasm32"))]
            if a.add_sized(btn_size, egui::Button::new("QUIT")).clicked() {
                exit_ev.send(AppExit::Success);
            }
        });

    match ui.drawer {
        TitleDrawer::Account => {
            egui::Window::new("ACCOUNT & SERVER")
                .anchor(egui::Align2::RIGHT_CENTER, [-48.0, 0.0])
                .collapsible(false)
                .resizable(false)
                .default_width(420.0)
                .show(ctx, |w| {
                    render_account_drawer(w, ui, profile, identity);
                    w.add_space(8.0);
                    if w.button("Close").clicked() {
                        ui.drawer = TitleDrawer::None;
                    }
                });
        }
        TitleDrawer::Settings => {
            egui::Window::new("SETTINGS")
                .anchor(egui::Align2::RIGHT_CENTER, [-48.0, 0.0])
                .collapsible(false)
                .resizable(false)
                .default_width(360.0)
                .show(ctx, |w| {
                    render_settings_controls(w, ctrl, gfx);
                    w.add_space(8.0);
                    if w.button("Close").clicked() {
                        ui.drawer = TitleDrawer::None;
                    }
                });
        }
        TitleDrawer::None => {}
    }

    egui::Area::new(egui::Id::new("title_footer"))
        .anchor(egui::Align2::LEFT_BOTTOM, [48.0, -18.0])
        .show(ctx, |a| {
            a.small(
                egui::RichText::new(
                    "Code: GNU AGPLv3 | Lore: Jeffiot (CC BY-NC 4.0) | github.com/sworrl/tetra",
                )
                .color(egui::Color32::from_rgb(106, 110, 118)),
            );
        });
}

fn render_account_drawer(
    w: &mut egui::Ui,
    ui: &mut UiState,
    profile: &mut crate::net::JoinProfile,
    identity: &mut crate::net::LocalIdentity,
) {
    w.label("Zero-PII Account Key (stored locally on this machine):");
    w.monospace(format!("ID: {}", &identity.account_id[..16]));
    w.horizontal(|r| {
        if r.button(if ui.show_phrase {
            "Hide 12-Word Phrase"
        } else {
            "Reveal 12-Word Phrase"
        })
        .clicked()
        {
            ui.show_phrase = !ui.show_phrase;
        }
        if r.button("Copy Phrase").clicked() {
            r.ctx().copy_text(identity.phrase.clone());
            ui.phrase_status = "Copied 12 words to clipboard.".into();
        }
    });
    if ui.show_phrase {
        w.add(
            egui::TextEdit::multiline(&mut identity.phrase.as_str())
                .desired_rows(2)
                .desired_width(380.0),
        );
    }
    w.horizontal(|r| {
        r.add(
            egui::TextEdit::singleline(&mut ui.phrase_import)
                .hint_text("Paste 12 words to recover")
                .desired_width(240.0),
        );
        if r.button("Recover").clicked() {
            match identity.set_phrase(&ui.phrase_import) {
                Ok(()) => {
                    ui.phrase_status = "Loaded recovery phrase.".into();
                    ui.phrase_import.clear();
                }
                Err(e) => ui.phrase_status = e,
            }
        }
        if r.button("New Key").clicked() {
            identity.regenerate();
            ui.phrase_status = "Generated new 12-word phrase.".into();
        }
    });
    if !ui.phrase_status.is_empty() {
        w.small(&ui.phrase_status);
    }
    w.separator();
    w.label("Multiplayer WebSocket Endpoint:");
    w.text_edit_singleline(&mut profile.server_url);
}

fn render_settings_controls(
    w: &mut egui::Ui,
    ctrl: &mut crate::camera::ControlSettings,
    gfx: &mut crate::lighting::GraphicsSettings,
) {
    w.strong("Controls");
    let mut sens_pct = ctrl.mouse_sensitivity * 1000.0;
    if w.add(egui::Slider::new(&mut sens_pct, 0.8..=6.0).text("Mouse Sensitivity"))
        .changed()
    {
        ctrl.mouse_sensitivity = sens_pct / 1000.0;
    }
    w.checkbox(&mut ctrl.invert_y, "Invert Mouse Y");
    w.checkbox(&mut ctrl.invert_scroll_pace, "Invert Scroll Pace");
    w.add(egui::Slider::new(&mut ctrl.fov_deg, 60.0..=95.0).text("Field of View"));

    w.separator();
    w.strong("Rendering");
    #[cfg(not(target_arch = "wasm32"))]
    {
        if w.checkbox(&mut gfx.volumetrics, "Volumetric Fog & Light Shafts")
            .changed()
        {
            gfx.dirty = true;
        }
        if w.checkbox(&mut gfx.ssr, "Raymarched Water Reflections (SSR)")
            .changed()
        {
            gfx.dirty = true;
        }
        if w.checkbox(&mut gfx.ssao, "Ambient Occlusion (SSAO)")
            .changed()
        {
            gfx.dirty = true;
        }
        if w.checkbox(&mut gfx.bloom, "HDR Bloom").changed() {
            gfx.dirty = true;
        }
    }
    if w.checkbox(&mut gfx.shadows, "Directional Shadows").changed() {
        gfx.dirty = true;
    }
    #[cfg(target_arch = "wasm32")]
    w.small("WebGL2 mode: shadows default off for smoother FPS.");
}

fn render_intake_screen(
    ctx: &egui::Context,
    screen: &mut ScreenState,
    ui: &UiState,
    profile: &mut crate::net::JoinProfile,
    net: &mut crate::net::NetClient,
    world_state: &crate::ClientWorldState,
    player_state: &mut crate::LocalPlayerState,
    gen_res: &crate::WorldGenRes,
    q_player_tf: &mut Query<(&mut Transform, &mut avian3d::prelude::Position, &mut avian3d::prelude::LinearVelocity), With<crate::LocalPlayerMarker>>,
    logs: &mut TerminalLog,
    banner: &mut IntroBanner,
) {
    egui::Window::new("CITIZEN INTAKE")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .default_width(520.0)
        .show(ctx, |w| {
            w.horizontal(|r| {
                r.label("Name:");
                r.text_edit_singleline(&mut profile.name);

                // Vector die button for Swedish / Nordic-inspired random names
                let (die_rect, die_resp) =
                    r.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::click());
                let fill = if die_resp.hovered() {
                    egui::Color32::from_rgb(56, 62, 72)
                } else {
                    egui::Color32::from_rgb(28, 32, 38)
                };
                let p = r.painter();
                p.rect_filled(die_rect, 4.0, fill);
                p.rect_stroke(
                    die_rect,
                    4.0,
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(104, 110, 120)),
                    egui::StrokeKind::Inside,
                );
                let pip = egui::Color32::from_rgb(220, 212, 194);
                for (px, py) in [
                    (0.28, 0.28),
                    (0.72, 0.28),
                    (0.50, 0.50),
                    (0.28, 0.72),
                    (0.72, 0.72),
                ] {
                    p.circle_filled(
                        egui::pos2(
                            die_rect.min.x + die_rect.width() * px,
                            die_rect.min.y + die_rect.height() * py,
                        ),
                        1.8,
                        pip,
                    );
                }
                if die_resp.on_hover_text("Roll random Swedish citizen name").clicked() {
                    let bytes = uuid::Uuid::new_v4().into_bytes();
                    let seed = u64::from_le_bytes([
                        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6],
                        bytes[7],
                    ]);
                    profile.name = tetra_core::random_swedish_citizen_name(seed);
                }
            });
            w.add_space(6.0);
            w.strong("Starting Sector");
            for (reg, desc) in [
                (
                    RegionChoice::LowerThird,
                    "Sunken slag flats below Molstadt. Mud, drainage rot, scarce clean water.",
                ),
                (
                    RegionChoice::MolstadtOutskirts,
                    "Contradicting brick, stucco, and concrete blocks on dry Innangaard road.",
                ),
                (
                    RegionChoice::RailCorridor,
                    "VEGAB ballast line and timber outposts leading east toward Chasma.",
                ),
                (
                    RegionChoice::ChasmaFrontier,
                    "Red shale desert and temporary VEGAB oil-rig housing. Vilhaelmite country.",
                ),
            ] {
                w.horizontal(|r| {
                    r.selectable_value(&mut profile.region, reg, reg.label());
                    r.small(desc);
                });
            }
            w.add_space(6.0);
            w.strong("Disposition");
            w.horizontal_wrapped(|r| {
                for d in [
                    Disposition::Compassionate,
                    Disposition::Analytical,
                    Disposition::Ambitious,
                    Disposition::Mystic,
                    Disposition::Defiant,
                ] {
                    r.selectable_value(&mut profile.disposition, d, d.label());
                }
            });
            w.small("Social class, Personal Saint, Väägi, home quarter, and background map roll from seed on wake-up.");
            w.separator();
            w.horizontal(|r| {
                r.strong("Appearance & Build");
                if r.button("Randomize Look").clicked() {
                    let bytes = uuid::Uuid::new_v4().into_bytes();
                    let h = u64::from_le_bytes([
                        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6],
                        bytes[7],
                    ]);
                    profile.appearance =
                        HumanoidAppearance::from_seed(h, tetra_core::SocialClass::Middle);
                }
            });
            w.horizontal(|r| {
                r.add(
                    egui::Slider::new(&mut profile.appearance.height_scale, 0.90..=1.12)
                        .text("Height"),
                );
                r.add(
                    egui::Slider::new(&mut profile.appearance.build_scale, 0.88..=1.18)
                        .text("Build"),
                );
            });
            w.horizontal_wrapped(|r| {
                if r.button(format!("Skin {}", profile.appearance.skin_tone + 1))
                    .clicked()
                {
                    profile.appearance.skin_tone = (profile.appearance.skin_tone + 1) % 5;
                }
                let hair_name = match profile.appearance.hair_style % 5 {
                    0 => "Cropped",
                    1 => "Swept",
                    2 => "Nordic Bun",
                    3 => "Patrol Cap",
                    _ => "Miner Helmet",
                };
                if r.button(format!("Hair: {hair_name}")).clicked() {
                    profile.appearance.hair_style = (profile.appearance.hair_style + 1) % 5;
                }
                if r.button(format!("Hair Tone {}", profile.appearance.hair_color + 1))
                    .clicked()
                {
                    profile.appearance.hair_color = (profile.appearance.hair_color + 1) % 5;
                }
                if r.button(format!("Coat {}", profile.appearance.coat_style + 1))
                    .clicked()
                {
                    profile.appearance.coat_style = (profile.appearance.coat_style + 1) % 5;
                }
                let beard_lbl = if profile.appearance.facial_hair >= 2 {
                    "Beard: Yes"
                } else {
                    "Beard: Clean"
                };
                if r.button(beard_lbl).clicked() {
                    profile.appearance.facial_hair =
                        if profile.appearance.facial_hair >= 2 { 0 } else { 2 };
                }
            });
            w.add_space(10.0);
            w.horizontal(|r| {
                if r.button("WAKE UP").clicked() {
                    spawn_local_character(
                        ui.intake_live,
                        profile,
                        net,
                        world_state,
                        player_state,
                        gen_res,
                        q_player_tf,
                        logs,
                        banner,
                        screen,
                    );
                }
                if r.button("SOLO OFFLINE").clicked() {
                    spawn_local_character(
                        false,
                        profile,
                        net,
                        world_state,
                        player_state,
                        gen_res,
                        q_player_tf,
                        logs,
                        banner,
                        screen,
                    );
                }
                if r.button("BACK").clicked() {
                    *screen = ScreenState::Title;
                }
            });
        });
}

fn render_pause_menu(
    ctx: &egui::Context,
    screen: &mut ScreenState,
    ui: &mut UiState,
    profile: &mut crate::net::JoinProfile,
    identity: &mut crate::net::LocalIdentity,
    ctrl: &mut crate::camera::ControlSettings,
    gfx: &mut crate::lighting::GraphicsSettings,
    #[allow(unused_variables)] exit_ev: &mut EventWriter<AppExit>,
) {
    let sr = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::background()).rect_filled(
        sr,
        0.0,
        egui::Color32::from_rgba_unmultiplied(6, 8, 10, 165),
    );

    egui::Window::new("PAUSED")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .default_width(260.0)
        .show(ctx, |w| {
            let sz = egui::vec2(230.0, 30.0);
            if w.add_sized(sz, egui::Button::new("RESUME")).clicked() {
                *screen = ScreenState::Playing;
            }
            if w.add_sized(sz, egui::Button::new("SETTINGS")).clicked() {
                ui.drawer = if ui.drawer == TitleDrawer::Settings {
                    TitleDrawer::None
                } else {
                    TitleDrawer::Settings
                };
            }
            if w.add_sized(sz, egui::Button::new("ACCOUNT KEY")).clicked() {
                ui.drawer = if ui.drawer == TitleDrawer::Account {
                    TitleDrawer::None
                } else {
                    TitleDrawer::Account
                };
            }
            if w.add_sized(sz, egui::Button::new("RETURN TO TITLE"))
                .clicked()
            {
                ui.drawer = TitleDrawer::None;
                *screen = ScreenState::Title;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if w.add_sized(sz, egui::Button::new("QUIT")).clicked() {
                exit_ev.send(AppExit::Success);
            }
        });

    if ui.drawer == TitleDrawer::Settings {
        egui::Window::new("SETTINGS")
            .anchor(egui::Align2::RIGHT_CENTER, [-36.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |w| {
                render_settings_controls(w, ctrl, gfx);
            });
    } else if ui.drawer == TitleDrawer::Account {
        egui::Window::new("ACCOUNT KEY")
            .anchor(egui::Align2::RIGHT_CENTER, [-36.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .default_width(400.0)
            .show(ctx, |w| {
                render_account_drawer(w, ui, profile, identity);
            });
    }
}

fn render_hud_minimal(
    ctx: &egui::Context,
    net: &crate::net::NetClient,
    world_state: &crate::ClientWorldState,
    player_state: &crate::LocalPlayerState,
    cam_cfg: &crate::camera::GameCamera,
    movement: &crate::physics::MovementState,
    build_mode: &crate::physics::BuildModeState,
    interact_target: &crate::physics::InteractTarget,
    banner: &IntroBanner,
    logs: &TerminalLog,
) {
    let s = &player_state.sheet;
    let m = &s.metabolism;
    let sr = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Background,
        egui::Id::new("hud_vignette"),
    ));

    // Subtle non-blocking distress / radiation / thermal border tint
    let hp_low = (1.0 - m.health / 45.0).clamp(0.0, 1.0);
    if hp_low > 0.0 {
        let alpha = (hp_low * 75.0) as u8;
        painter.rect_stroke(
            sr,
            0.0,
            egui::Stroke::new(28.0_f32, egui::Color32::from_rgba_unmultiplied(120, 22, 22, alpha)),
            egui::StrokeKind::Inside,
        );
    }
    if m.achronia_stage >= 1 {
        painter.rect_stroke(
            sr,
            0.0,
            egui::Stroke::new(14.0_f32, egui::Color32::from_rgba_unmultiplied(40, 130, 125, 36)),
            egui::StrokeKind::Inside,
        );
    }

    // Minimal top-center compass tape (degrees from yaw + seam indicator)
    let heading_deg = ((-cam_cfg.yaw).to_degrees()).rem_euclid(360.0);
    let cardinal = match (((heading_deg + 22.5) / 45.0) as usize) % 8 {
        0 => "N",
        1 => "NE",
        2 => "E",
        3 => "SE",
        4 => "S",
        5 => "SW",
        6 => "W",
        _ => "NW",
    };
    let g = sample_tetra_gravity(s.pos.face, s.pos.x, s.pos.z);
    egui::Area::new(egui::Id::new("compass_top"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 10.0])
        .show(ctx, |a| {
            a.horizontal(|r| {
                r.label(
                    egui::RichText::new(format!(
                        "{}  {:03.0}  |  {}  D{}  {} ({}h)  |  {:.0}m edge",
                        cardinal,
                        heading_deg,
                        s.pos.face.display_name(),
                        world_state.clock.day_of_year() + 1,
                        world_state.clock.season().label(),
                        world_state.clock.hours_until_season_shift(),
                        g.dist_to_edge_m.max(0.0)
                    ))
                    .size(12.0)
                    .color(egui::Color32::from_rgba_unmultiplied(208, 206, 198, 200)),
                );
                if net.connected {
                    r.small(
                        egui::RichText::new("  [ONLINE]")
                            .color(egui::Color32::from_rgb(122, 194, 134)),
                    );
                } else if !net.offline_mode {
                    r.small(
                        egui::RichText::new("  [CONNECTING]")
                            .color(egui::Color32::from_rgb(214, 192, 108)),
                    );
                } else {
                    r.small(
                        egui::RichText::new("  [LOCAL]")
                            .color(egui::Color32::from_rgb(214, 146, 86)),
                    );
                }
            });
        });

    // Minimal center reticle + contextual [F] or Build Mode prompt
    let center = sr.center();
    painter.circle_filled(
        center,
        1.8,
        egui::Color32::from_rgba_unmultiplied(220, 220, 210, 170),
    );
    if build_mode.active {
        egui::Area::new(egui::Id::new("build_prompt"))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 34.0])
            .show(ctx, |a| {
                a.label(
                    egui::RichText::new(format!(
                        "BLUEPRINT: {} ({} deg)\n[LMB] Place  |  [Wheel] Rotate  |  [R] Next  |  [RMB] Cancel",
                        build_mode.selected.label(),
                        build_mode.yaw_deg
                    ))
                    .size(12.0)
                    .color(egui::Color32::from_rgb(160, 214, 175)),
                );
            });
    } else if !interact_target.prompt.is_empty() {
        egui::Area::new(egui::Id::new("interact_prompt"))
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 30.0])
            .show(ctx, |a| {
                a.label(
                    egui::RichText::new(&interact_target.prompt)
                        .size(13.0)
                        .color(egui::Color32::from_rgb(228, 214, 178)),
                );
            });
    }

    // Fading wake-up intro banner
    if banner.timer > 0.0 {
        let alpha = (banner.timer.min(1.0) * 230.0) as u8;
        egui::Area::new(egui::Id::new("intro_banner"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 62.0])
            .show(ctx, |a| {
                a.vertical_centered(|v| {
                    v.label(
                        egui::RichText::new(&banner.headline)
                            .size(22.0)
                            .color(egui::Color32::from_rgba_unmultiplied(220, 212, 194, alpha)),
                    );
                    v.label(
                        egui::RichText::new(&banner.subline)
                            .size(12.0)
                            .color(egui::Color32::from_rgba_unmultiplied(156, 154, 146, alpha)),
                    );
                });
            });
    }

    // Bottom-left compact SCUM vitals cluster
    egui::Area::new(egui::Id::new("scum_vitals_bl"))
        .anchor(egui::Align2::LEFT_BOTTOM, [14.0, -14.0])
        .show(ctx, |a| {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(10, 12, 15, 188))
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgb(40, 44, 52),
                ))
                .inner_margin(8.0)
                .show(a, |f| {
                    f.set_width(210.0);
                    let eng_pct = (m.kcal_in_today / 2400.0).clamp(0.0, 1.0);
                    for (lbl, frac, col) in [
                        (
                            format!("HP  {:.0}%", m.health),
                            (m.health / 100.0).clamp(0.0, 1.0),
                            egui::Color32::from_rgb(168, 66, 62),
                        ),
                        (
                            format!("STM {:.0}%", m.stamina_pct),
                            (m.stamina_pct / 100.0).clamp(0.0, 1.0),
                            egui::Color32::from_rgb(154, 148, 126),
                        ),
                        (
                            format!("H2O {:.0}%", m.hydration_pct()),
                            (m.hydration_pct() / 100.0).clamp(0.0, 1.0),
                            egui::Color32::from_rgb(76, 134, 158),
                        ),
                        (
                            format!("ENG {:.0} kcal", m.kcal_in_today),
                            eng_pct,
                            egui::Color32::from_rgb(160, 120, 62),
                        ),
                    ] {
                        f.add(
                            egui::ProgressBar::new(frac)
                                .desired_height(13.0)
                                .fill(col)
                                .text(egui::RichText::new(lbl).size(10.5)),
                        );
                        f.add_space(2.0);
                    }
                    let pips = match movement.pace_level {
                        0 => "*...",
                        1 => "**..",
                        2 => "***.",
                        _ => "****",
                    };
                    let l_str = if movement.lantern_on { "LAMP ON" } else { "LAMP OFF" };
                    f.small(format!(
                        "{} [{}] {} | {:.1}C | {}",
                        movement.stance.label(),
                        pips,
                        movement.pace_label(),
                        m.core_temp_c,
                        l_str
                    ));
                });
        });

    // Bottom-center 5-slot SCUM quickbar
    egui::Area::new(egui::Id::new("quickbar_bc"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -14.0])
        .show(ctx, |a| {
            a.horizontal(|r| {
                let slots = [
                    "1 Tool",
                    "2 Water",
                    "3 Ration",
                    "4 Flare [G]",
                    "5 Lantern [L]",
                ];
                for (i, label) in slots.iter().enumerate() {
                    let active = movement.active_slot as usize == i;
                    let fill = if active {
                        egui::Color32::from_rgba_unmultiplied(128, 92, 42, 220)
                    } else {
                        egui::Color32::from_rgba_unmultiplied(14, 16, 20, 195)
                    };
                    egui::Frame::NONE
                        .fill(fill)
                        .stroke(egui::Stroke::new(
                            1.0_f32,
                            egui::Color32::from_rgb(56, 60, 68),
                        ))
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(r, |b| {
                            b.small(*label);
                        });
                }
            });
        });

    // Bottom-right quiet fading event feed
    if !logs.entries.is_empty() {
        egui::Area::new(egui::Id::new("log_feed_br"))
            .anchor(egui::Align2::RIGHT_BOTTOM, [-14.0, -14.0])
            .show(ctx, |a| {
                a.set_max_width(360.0);
                a.with_layout(egui::Layout::bottom_up(egui::Align::RIGHT), |col| {
                    for (line, ttl) in logs.entries.iter().rev() {
                        let alpha = ((*ttl / 1.5).clamp(0.0, 1.0) * 220.0) as u8;
                        col.label(
                            egui::RichText::new(line)
                                .size(12.0)
                                .color(egui::Color32::from_rgba_unmultiplied(204, 202, 194, alpha)),
                        );
                    }
                });
            });
    }
}

fn render_bcu_overlay(
    ctx: &egui::Context,
    screen: &mut ScreenState,
    ui: &mut UiState,
    net: &mut crate::net::NetClient,
    identity: &crate::net::LocalIdentity,
    world_state: &mut crate::ClientWorldState,
    player_state: &mut crate::LocalPlayerState,
    chunks: &mut crate::terrain::ChunkRegistry,
    logs: &mut TerminalLog,
    cam_cfg: &mut crate::camera::GameCamera,
    ctrl: &mut crate::camera::ControlSettings,
    gfx: &mut crate::lighting::GraphicsSettings,
    build_mode: &mut crate::physics::BuildModeState,
    gen_res: &crate::WorldGenRes,
    q_player_tf: &mut Query<(&mut Transform, &mut avian3d::prelude::Position, &mut avian3d::prelude::LinearVelocity), With<crate::LocalPlayerMarker>>,
) {
    let mut open = ui.panel_open;
    let mut close_now = false;
    egui::Window::new("BCU TERMINAL  [Tab]")
        .open(&mut open)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .default_size([780.0, 500.0])
        .show(ctx, |w| {
            w.horizontal(|r| {
                for (tab, label) in [
                    (MenuTab::Inventory, "INVENTORY"),
                    (MenuTab::Metabolism, "METABOLISM"),
                    (MenuTab::CraftBuild, "CRAFT & BUILD"),
                    (MenuTab::Citizen, "CITIZEN"),
                    (MenuTab::MapOps, "MAP & OPS [M]"),
                    (MenuTab::Codex, "CODEX [J]"),
                    (MenuTab::SystemDev, "SYSTEM / DEV"),
                ] {
                    r.selectable_value(&mut ui.tab, tab, label);
                }
            });
            w.separator();

            egui::ScrollArea::vertical().show(w, |s| match ui.tab {
                MenuTab::Inventory => {
                    let max_w = player_state.sheet.max_carry_kg();
                    let cur_w = player_state.sheet.inventory.total_effective_weight_kg();
                    s.label(format!(
                        "Carry Weight: {:.2} / {:.2} kg ({})",
                        cur_w,
                        max_w,
                        player_state.sheet.inventory.encumbrance(max_w).label()
                    ));
                    for c in &player_state.sheet.inventory.containers {
                        s.separator();
                        s.strong(format!(
                            "{} ({:.1}/{:.1} kg)",
                            c.kind.label(),
                            c.raw_weight_kg(),
                            c.kind.capacity_kg()
                        ));
                        for item in &c.items {
                            s.label(format!(
                                "  {} x{} | Cond {:.0}%{}",
                                item.kind.label(),
                                item.qty,
                                item.condition * 100.0,
                                item.freshness
                                    .map(|f| format!(" | Fresh {:.0}%", f * 100.0))
                                    .unwrap_or_default()
                            ));
                        }
                    }
                    s.separator();
                    s.horizontal_wrapped(|r| {
                        for item in [
                            ItemKind::CleanWater,
                            ItemKind::ElectrolyteBrew,
                            ItemKind::CannedRation,
                            ItemKind::NoodleSoup,
                            ItemKind::MorkerSpirit,
                            ItemKind::ChelationTincture,
                            ItemKind::VilhaelmiteElixir,
                            ItemKind::FieldBandage,
                        ] {
                            if r.button(format!("Use {}", item.label())).clicked() {
                                if net.connected {
                                    net.send(&ClientMsg::UseItem { item });
                                } else {
                                    match use_item(&mut player_state.sheet, item) {
                                        Ok(ls) => {
                                            for l in ls {
                                                logs.push(l);
                                            }
                                        }
                                        Err(e) => logs.push(e),
                                    }
                                }
                            }
                        }
                    });
                }
                MenuTab::Metabolism => {
                    let m = &player_state.sheet.metabolism;
                    s.label(format!(
                        "Core Temp: {:.1} C  |  Sweat: {:.0} ml/h  |  Shiver: {}  |  HR: {:.0} bpm",
                        m.core_temp_c, m.sweat_ml_hr, m.shivering, m.heart_rate_bpm
                    ));
                    s.label(format!(
                        "Calories In/Out: {:.0}/{:.0} kcal  |  Glycogen: {:.0} kcal  |  Fat: {:.2} kg  |  Muscle: {:.2} kg",
                        m.kcal_in_today, m.kcal_out_today, m.glycogen_kcal, m.body_fat_kg, m.muscle_mass_kg
                    ));
                    s.label(format!(
                        "Water: {:.0} ml  |  Na: {:.0}%  K: {:.0}%  |  Vit C: {:.0}%  Vit D: {:.0}%",
                        m.water_ml, m.sodium_pct, m.potassium_pct, m.vitamin_c_pct, m.vitamin_d_pct
                    ));
                    s.label(format!(
                        "Radiation: {:.1} mSv  |  Achronia Stage: {}  |  Sleep Debt: {:.0}%",
                        m.radiation_msv, m.achronia_stage, m.sleep_debt_pct
                    ));
                    s.label(format!(
                        "Stomach: {:.0}%  Intestine: {:.0}%  Bladder: {:.0}%  Bowel: {:.0}%",
                        m.stomach_pct, m.intestine_pct, m.bladder_pct, m.bowel_pct
                    ));
                    if s.button("Relieve Bladder / Bowel").clicked() {
                        if net.connected {
                            net.send(&ClientMsg::Relieve);
                        } else {
                            for l in relieve_metabolism(&mut player_state.sheet.metabolism) {
                                logs.push(l);
                            }
                        }
                    }
                }
                MenuTab::CraftBuild => {
                    s.strong("SCUM Blueprint Placement (Ghost Mode)");
                    s.horizontal_wrapped(|r| {
                        for bp in BlueprintTarget::all() {
                            if r.button(format!(
                                "{} ({} mats)",
                                bp.label(),
                                bp.materials_needed()
                            ))
                            .clicked()
                            {
                                build_mode.selected = *bp;
                                build_mode.active = true;
                                close_now = true;
                                *screen = ScreenState::Playing;
                                logs.push(format!(
                                    "Ghost active: {} ([LMB] Place, [Wheel] Rotate, [F] Build).",
                                    bp.label()
                                ));
                            }
                        }
                    });
                    s.separator();
                    s.strong("Alchemy, Cooking & Fabrication");
                    for r in all_recipes() {
                        s.horizontal(|row| {
                            row.label(format!(
                                "{} -> {}x {}",
                                r.name, r.output.1, r.output.0.label()
                            ));
                            if row.button("Craft").clicked() {
                                if net.connected {
                                    net.send(&ClientMsg::Craft { recipe: r.id });
                                } else {
                                    match craft_recipe(&mut player_state.sheet, r.id, false, false) {
                                        Ok(msg) => logs.push(msg),
                                        Err(e) => logs.push(e),
                                    }
                                }
                            }
                        });
                    }
                }
                MenuTab::Citizen => {
                    let sh = &player_state.sheet;
                    s.label(format!(
                        "{} (Age {}) | {} | Saint: {} | Vaagi: {}",
                        sh.name,
                        sh.age_years,
                        sh.social_class.label(),
                        sh.saint.short_title(),
                        sh.vaagi.label()
                    ));
                    if !sh.home_label.is_empty() {
                        s.strong(format!("Home Quarter: {}", sh.home_label));
                    }
                    if !sh.backstory.is_empty() {
                        s.small(&sh.backstory);
                    }
                    s.add_space(4.0);
                    s.label(format!(
                        "GRIT {}  PER {}  END {}  PRE {}  INT {}  AGI {}",
                        sh.attributes.grit,
                        sh.attributes.perception,
                        sh.attributes.endurance,
                        sh.attributes.presence,
                        sh.attributes.intellect,
                        sh.attributes.agility
                    ));
                    s.label(format!(
                        "Survival {} | Mechanics {} | Alchemy {} | Barter {} | Mining {} | Speech {}",
                        sh.skills.survival,
                        sh.skills.mechanics,
                        sh.skills.alchemy,
                        sh.skills.barter,
                        sh.skills.mining,
                        sh.skills.speech
                    ));
                    s.small(format!(
                        "Known Map Zones: {} | Account ID: {}",
                        sh.known_zones.len(),
                        &identity.account_id[..16]
                    ));
                    s.separator();
                    s.strong("VEGAB Dispatch Terminal");
                    s.label(&ui.dialogue_log);
                    for opt in vegab_contract_terminal_options() {
                        if s.button(opt.label).clicked() {
                            let (_ok, reply) = evaluate_option(&mut player_state.sheet, &opt);
                            ui.dialogue_log = reply.to_string();
                            logs.push(reply.to_string());
                        }
                    }
                }
                MenuTab::MapOps => {
                    render_tactical_ops_map(s, ui, world_state, player_state, chunks, gen_res);
                }
                MenuTab::Codex => {
                    render_lore_codex(s, ui);
                }
                MenuTab::SystemDev => {
                    s.strong("Dev & World Overrides");
                    s.horizontal(|r| {
                        if r.button("Toggle Bloom / Morker").clicked() {
                            if net.connected {
                                net.send(&ClientMsg::DevToggleSeason);
                            } else {
                                let next = match world_state.clock.season() {
                                    Season::Bloom => Season::Morker,
                                    Season::Morker => Season::Bloom,
                                };
                                world_state.clock.dev_season_override = Some(next);
                                logs.push(format!("Season toggled to {}.", next.label()));
                            }
                        }
                        if r.button("Cycle Weather").clicked() {
                            let next = match world_state.weather.effective_kind() {
                                WeatherKind::BlisteringClear => Some(WeatherKind::WildfireHaze),
                                WeatherKind::WildfireHaze => Some(WeatherKind::SmogBreak),
                                WeatherKind::SmogBreak => Some(WeatherKind::ColdMist),
                                WeatherKind::ColdMist => Some(WeatherKind::MountainSnow),
                                _ => None,
                            };
                            world_state.weather.dev_override = next;
                        }
                        if r.button("Jump to Chasma Seam").clicked() {
                            let sx = breach_seam_edge_x(0.0) - 85.0;
                            let sy = gen_res.0.sample_ground_height(Face::Innangaard, sx, 0.0) + 1.5;
                            player_state.sheet.pos = WorldPos::new(Face::Innangaard, sx, sy, 0.0);
                            if let Ok((mut tf, mut phys_pos, mut vel)) = q_player_tf.get_single_mut() {
                                let next = Vec3::new(sx, sy + 1.0, 0.0);
                                tf.translation = next;
                                phys_pos.0 = next;
                                vel.0 = Vec3::ZERO;
                            }
                            logs.push("Jumped near Innangaard-Chasma Seam.".into());
                        }
                        if r.button("Toggle Camera [Enter]").clicked() {
                            cam_cfg.mode = match cam_cfg.mode {
                                crate::camera::CameraMode::ThirdPerson => {
                                    crate::camera::CameraMode::FirstPerson
                                }
                                crate::camera::CameraMode::FirstPerson => {
                                    crate::camera::CameraMode::ThirdPerson
                                }
                            };
                        }
                    });
                    s.separator();
                    render_settings_controls(s, ctrl, gfx);
                }
            });
        });
    ui.panel_open = open && !close_now;
}

fn render_lore_codex(w: &mut egui::Ui, ui_state: &mut UiState) {
    w.strong("TETRA LORE & ATTRIBUTION COMPENDIUM");
    w.small(
        "Official Jeffiot canon, attributed Discord sub-canon (CC BY-NC 4.0), and open postulated proposals.",
    );
    w.add_space(6.0);

    w.horizontal(|r| {
        r.label("Search:");
        r.add(
            egui::TextEdit::singleline(&mut ui_state.codex_search)
                .desired_width(240.0)
                .hint_text("Filter title, place, faction, author..."),
        );
        if !ui_state.codex_search.is_empty() && r.button("Clear").clicked() {
            ui_state.codex_search.clear();
        }
    });
    w.add_space(4.0);

    w.horizontal_wrapped(|r| {
        r.small("Tier:");
        if r.selectable_label(ui_state.codex_tier.is_none(), "ALL").clicked() {
            ui_state.codex_tier = None;
        }
        for &tier in tetra_core::LoreTier::ALL {
            if r.selectable_label(ui_state.codex_tier == Some(tier), tier.label())
                .clicked()
            {
                ui_state.codex_tier = Some(tier);
            }
        }
    });

    w.horizontal_wrapped(|r| {
        r.small("Topic:");
        if r.selectable_label(ui_state.codex_category.is_none(), "ALL")
            .clicked()
        {
            ui_state.codex_category = None;
        }
        for &cat in tetra_core::LoreCategory::ALL {
            if r.selectable_label(ui_state.codex_category == Some(cat), cat.label())
                .clicked()
            {
                ui_state.codex_category = Some(cat);
            }
        }
    });

    let all_entries = tetra_core::lore_compendium();
    let needle = ui_state.codex_search.trim().to_ascii_lowercase();
    let matches: Vec<&tetra_core::LoreEntry> = all_entries
        .iter()
        .filter(|e| {
            if let Some(t) = ui_state.codex_tier {
                if e.tier != t {
                    return false;
                }
            }
            if let Some(c) = ui_state.codex_category {
                if e.category != c {
                    return false;
                }
            }
            if needle.is_empty() {
                return true;
            }
            e.title.to_ascii_lowercase().contains(&needle)
                || e.attribution.to_ascii_lowercase().contains(&needle)
                || e.summary.to_ascii_lowercase().contains(&needle)
                || e.details.to_ascii_lowercase().contains(&needle)
                || e.category.label().to_ascii_lowercase().contains(&needle)
        })
        .collect();

    w.add_space(4.0);
    w.small(format!(
        "Showing {} / {} entries  |  Full archive: docs/LORE-COMPENDIUM.md & /lore/",
        matches.len(),
        all_entries.len()
    ));
    w.separator();

    for entry in matches {
        let tier_color = match entry.tier {
            tetra_core::LoreTier::OfficialCanon => egui::Color32::from_rgb(226, 184, 116),
            tetra_core::LoreTier::CommunitySubCanon => egui::Color32::from_rgb(122, 198, 178),
            tetra_core::LoreTier::PostulatedGameLore => egui::Color32::from_rgb(142, 178, 224),
        };
        egui::Frame::NONE
            .fill(egui::Color32::from_rgba_unmultiplied(18, 22, 28, 220))
            .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(46, 54, 64)))
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(w, |c| {
                c.horizontal_wrapped(|h| {
                    h.strong(entry.title);
                    h.label(
                        egui::RichText::new(format!("[{}]", entry.tier.label()))
                            .size(11.0)
                            .color(tier_color),
                    );
                    h.small(format!("({})", entry.category.label()));
                });
                c.small(format!("Source: {}", entry.attribution));
                c.add_space(3.0);
                c.label(entry.summary);
                c.add_space(2.0);
                c.small(entry.details);
            });
        w.add_space(6.0);
    }

    w.separator();
    w.small(
        "World & lore: Jeffiot (jeffiot.net/tetra) + Jeffiot Clubhouse Discord contributors under CC BY-NC 4.0. Suggest additions/fixes on github.com/sworrl/tetra.",
    );
}

fn render_tactical_ops_map(
    w: &mut egui::Ui,
    ui_state: &mut UiState,
    world_state: &crate::ClientWorldState,
    player_state: &crate::LocalPlayerState,
    chunks: &crate::terrain::ChunkRegistry,
    gen_res: &crate::WorldGenRes,
) {
    let sh = &player_state.sheet;
    let face = sh.pos.face;
    let has_survey = sh.has_vegab_survey_map();
    let has_map = sh.has_physical_map();
    let map_tier = if has_survey {
        "VEGAB Survey Map (Full Face Telemetry)"
    } else if has_map {
        "Regional Map (Charted Terrain & Landmarks)"
    } else {
        "No Physical Map (Memory Sketch Only - Craft in BCU or loot lockers)"
    };

    w.horizontal(|r| {
        r.strong(format!(
            "Sector Map: {}   |   Vilhaelmite: {:.2}%",
            face.display_name(),
            world_state.global_vilhaelmite_pct
        ));
        if r.button(if ui_state.map_full_triangle {
            "Mode: 1:1 Triangle"
        } else {
            "Mode: Local RTS"
        })
        .clicked()
        {
            ui_state.map_full_triangle = !ui_state.map_full_triangle;
        }
    });
    w.small(format!("{map_tier}   |   Known zones: {}", sh.known_zones.len()));

    let map_size = egui::vec2(720.0, 380.0);
    let (resp, painter) = w.allocate_painter(map_size, egui::Sense::hover());
    let rect = resp.rect;
    painter.rect_filled(rect, 2.0, egui::Color32::from_rgb(12, 14, 17));
    painter.rect_stroke(
        rect,
        2.0,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(48, 54, 62)),
        egui::StrokeKind::Inside,
    );

    if ui_state.map_full_triangle {
        // 1:1 Apex-North triangular continent overview with fog-of-war
        let tri_h = TETRA_FACE_RADIUS_M * 3.0;
        let tri_half_w = TETRA_FACE_RADIUS_M * 3.0_f32.sqrt();
        let tri_to_screen = |wx: f32, wz: f32| -> egui::Pos2 {
            let nx = (wx / (tri_half_w * 2.15)) + 0.5;
            let nz = 1.0 - ((wz + TETRA_FACE_RADIUS_M) / tri_h).clamp(-0.05, 1.05);
            egui::pos2(
                rect.min.x + nx * rect.width(),
                rect.min.y + 12.0 + nz * (rect.height() - 24.0),
            )
        };
        let v_apex = tri_to_screen(0.0, TETRA_FACE_RADIUS_M * 2.0);
        let v_sw = tri_to_screen(-tri_half_w, -TETRA_FACE_RADIUS_M);
        let v_se = tri_to_screen(tri_half_w, -TETRA_FACE_RADIUS_M);
        painter.add(egui::Shape::closed_line(
            vec![v_apex, v_sw, v_se],
            egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(138, 114, 72)),
        ));

        for kz in &sh.known_zones {
            if kz.face != face {
                continue;
            }
            let sp = tri_to_screen(kz.x, kz.z);
            let r_px = (kz.radius / (tri_h * 0.085)).clamp(8.0, 28.0);
            painter.circle_filled(
                sp,
                r_px,
                egui::Color32::from_rgba_unmultiplied(64, 92, 82, 95),
            );
            painter.circle_stroke(
                sp,
                r_px,
                egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(112, 168, 144)),
            );
        }

        if let Some(hp) = sh.home_pos {
            if hp.face == face {
                let hsp = tri_to_screen(hp.x, hp.z);
                painter.rect_filled(
                    egui::Rect::from_center_size(hsp, egui::vec2(7.0, 7.0)),
                    1.0,
                    egui::Color32::from_rgb(116, 198, 126),
                );
                painter.text(
                    hsp + egui::vec2(7.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    "HOME",
                    egui::FontId::monospace(10.0),
                    egui::Color32::from_rgb(154, 224, 164),
                );
            }
        }

        if face == Face::Innangaard {
            let seam_x = breach_seam_edge_x(0.0) - 80.0;
            for (lx, lz, tag) in [
                (PEAK_CENTER.0, PEAK_CENTER.1, "THE PEAK"),
                (0.0f32, 5000.0f32, "ASTERHOLM"),
                (FJELLVIK_SPIRE_CENTER.0, FJELLVIK_SPIRE_CENTER.1, "FJELLVIK"),
                (0.0, 32.0, "MOLSTADT"),
                (-40.0, -140.0, "LOWER THIRD"),
                (seam_x, 0.0, "BREACH PASS"),
            ] {
                if has_survey || sh.knows_point(face, lx, lz) {
                    let sp = tri_to_screen(lx, lz);
                    painter.circle_filled(sp, 3.0, egui::Color32::from_rgb(206, 174, 108));
                    painter.text(
                        sp + egui::vec2(6.0, -6.0),
                        egui::Align2::LEFT_CENTER,
                        tag,
                        egui::FontId::monospace(9.5),
                        egui::Color32::from_rgb(206, 174, 108),
                    );
                }
            }
        }

        let psp = tri_to_screen(sh.pos.x, sh.pos.z);
        painter.circle_filled(psp, 5.0, egui::Color32::from_rgb(242, 236, 220));
        return;
    }

    let px = sh.pos.x;
    let pz = sh.pos.z;
    let view_radius_m = 110.0f32;
    let to_screen = |wx: f32, wz: f32| -> egui::Pos2 {
        let nx = ((wx - px) / (view_radius_m * 1.9)) + 0.5;
        let nz = ((wz - pz) / view_radius_m) * 0.5 + 0.5;
        egui::pos2(
            rect.min.x + nx * rect.width(),
            rect.min.y + nz * rect.height(),
        )
    };

    // Draw sampled terrain elevation & road/rail corridor under fog-of-war
    let step = 8.0f32;
    let mut wz = pz - view_radius_m;
    while wz <= pz + view_radius_m {
        let mut wx = px - view_radius_m * 1.8;
        while wx <= px + view_radius_m * 1.8 {
            let sp = to_screen(wx, wz);
            if rect.contains(sp) {
                let d_player = ((wx - px).powi(2) + (wz - pz).powi(2)).sqrt();
                let visible = has_survey
                    || (has_map && (d_player < 70.0 || sh.knows_point(face, wx, wz)))
                    || d_player < 38.0;
                if !visible {
                    painter.rect_filled(
                        egui::Rect::from_center_size(sp, egui::vec2(7.0, 7.0)),
                        0.0,
                        egui::Color32::from_rgb(10, 11, 14),
                    );
                } else {
                    let h = gen_res.0.sample_height(face, wx, wz);
                    let g = gen_res.0.sample_ground(face, wx, wz, h);
                    let col = match g {
                        tetra_worldgen::GroundKind::DryRoad => egui::Color32::from_rgb(86, 80, 68),
                        tetra_worldgen::GroundKind::RailBed => egui::Color32::from_rgb(56, 48, 46),
                        tetra_worldgen::GroundKind::ChasmaShale => {
                            egui::Color32::from_rgb(86, 44, 34)
                        }
                        tetra_worldgen::GroundKind::Water => egui::Color32::from_rgb(24, 48, 62),
                        _ => {
                            let shade = ((h + 10.0) * 1.6).clamp(18.0, 56.0) as u8;
                            egui::Color32::from_rgb(shade, shade + 2, shade)
                        }
                    };
                    painter.rect_filled(
                        egui::Rect::from_center_size(sp, egui::vec2(7.0, 7.0)),
                        0.0,
                        col,
                    );
                }
            }
            wx += step;
        }
        wz += step;
    }

    // Collect RTS industrial nodes across loaded chunks on this face
    let mut hubs: Vec<(f32, f32)> = Vec::new();
    let mut miners: Vec<(f32, f32, u32, u32)> = Vec::new();
    let mut refineries: Vec<(f32, f32, u32, u32)> = Vec::new();

    for (cc, delta) in &chunks.deltas {
        if cc.face != face {
            continue;
        }
        for edit in &delta.edits {
            let (ex, ez) = cc.tile_world_center(edit.lx, edit.lz);
            let sp = to_screen(ex, ez);
            match edit.kind {
                StructureKind::VilhaelmiteGenerator { active: true, .. } => {
                    hubs.push((ex, ez));
                    let rad_px = (34.0 / (view_radius_m * 2.0)) * rect.height();
                    if rect.contains(sp) {
                        painter.circle_stroke(
                            sp,
                            rad_px,
                            egui::Stroke::new(
                                1.2_f32,
                                egui::Color32::from_rgba_unmultiplied(210, 160, 64, 140),
                            ),
                        );
                        painter.circle_filled(sp, 4.0, egui::Color32::from_rgb(220, 174, 72));
                    }
                }
                StructureKind::AutoMiner {
                    stored_ore,
                    stored_rock,
                    ..
                } => {
                    miners.push((ex, ez, stored_ore, stored_rock));
                }
                StructureKind::OreRefinery {
                    stored_ore,
                    stored_metal,
                    ..
                } => {
                    hubs.push((ex, ez));
                    refineries.push((ex, ez, stored_ore, stored_metal));
                }
                StructureKind::Blueprint { .. } => {
                    if rect.contains(sp) {
                        painter.rect_stroke(
                            egui::Rect::from_center_size(sp, egui::vec2(7.0, 7.0)),
                            0.0,
                            egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(130, 210, 150)),
                            egui::StrokeKind::Outside,
                        );
                    }
                }
                _ => {}
            }
        }
    }

    // Draw Auto-Miner -> Refinery supply links
    for &(mx, mz, _, _) in &miners {
        let msp = to_screen(mx, mz);
        for &(rx, rz, _, _) in &refineries {
            if ((mx - rx).powi(2) + (mz - rz).powi(2)).sqrt() <= 38.0 {
                let rsp = to_screen(rx, rz);
                painter.line_segment(
                    [msp, rsp],
                    egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(90, 186, 178)),
                );
            }
        }
    }

    for &(mx, mz, ore, rock) in &miners {
        let sp = to_screen(mx, mz);
        if rect.contains(sp) {
            painter.circle_filled(sp, 4.5, egui::Color32::from_rgb(86, 206, 196));
            painter.text(
                sp + egui::vec2(6.0, -6.0),
                egui::Align2::LEFT_CENTER,
                format!("M({ore}o/{rock}r)"),
                egui::FontId::monospace(10.0),
                egui::Color32::from_rgb(170, 224, 218),
            );
        }
    }
    for &(rx, rz, ore, metal) in &refineries {
        let sp = to_screen(rx, rz);
        let rad_px = (34.0 / (view_radius_m * 2.0)) * rect.height();
        if rect.contains(sp) {
            painter.circle_stroke(
                sp,
                rad_px,
                egui::Stroke::new(
                    1.0_f32,
                    egui::Color32::from_rgba_unmultiplied(210, 130, 56, 110),
                ),
            );
            painter.rect_filled(
                egui::Rect::from_center_size(sp, egui::vec2(9.0, 9.0)),
                1.0,
                egui::Color32::from_rgb(220, 138, 62),
            );
            painter.text(
                sp + egui::vec2(8.0, -6.0),
                egui::Align2::LEFT_CENTER,
                format!("REF({metal}m/{ore}o)"),
                egui::FontId::monospace(10.0),
                egui::Color32::from_rgb(236, 182, 118),
            );
        }
    }

    // Draw nearby autonomous NPC markers
    for npc in &world_state.npcs {
        if npc.pos.face != face {
            continue;
        }
        let sp = to_screen(npc.pos.x, npc.pos.z);
        if rect.contains(sp) {
            let col = match npc.role {
                tetra_core::NpcRole::VegabWarden => egui::Color32::from_rgb(218, 174, 72),
                tetra_core::NpcRole::FornFemCleric => egui::Color32::from_rgb(186, 98, 120),
                tetra_core::NpcRole::ChasmaMiner => egui::Color32::from_rgb(198, 128, 72),
                _ => egui::Color32::from_rgb(164, 184, 198),
            };
            painter.circle_filled(sp, 3.2, col);
        }
    }

    // Home marker inside sector
    if let Some(hp) = sh.home_pos {
        if hp.face == face {
            let hsp = to_screen(hp.x, hp.z);
            if rect.contains(hsp) {
                painter.rect_filled(
                    egui::Rect::from_center_size(hsp, egui::vec2(8.0, 8.0)),
                    1.0,
                    egui::Color32::from_rgb(116, 198, 126),
                );
                painter.text(
                    hsp + egui::vec2(8.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    "HOME",
                    egui::FontId::monospace(10.0),
                    egui::Color32::from_rgb(154, 224, 164),
                );
            }
        }
    }

    // Canon 1:1 landmark overlays when within view and known
    if face == Face::Innangaard {
        let seam_x = breach_seam_edge_x(0.0) - 80.0;
        for (lx, lz, tag) in [
            (PEAK_CENTER.0, PEAK_CENTER.1, "THE PEAK"),
            (0.0f32, 5000.0f32, "ASTERHOLM"),
            (0.0, 32.0, "MOLSTADT"),
            (-40.0, -140.0, "LOWER THIRD"),
            (58.0, 12.0, "VEGAB RAIL"),
            (FJELLVIK_SPIRE_CENTER.0, FJELLVIK_SPIRE_CENTER.1, "FJELLVIK SPIRE"),
            (seam_x, 0.0, "BREAKTHROUGH PASS"),
        ] {
            if has_survey || sh.knows_point(face, lx, lz) {
                let sp = to_screen(lx, lz);
                if rect.contains(sp) {
                    painter.text(
                        sp,
                        egui::Align2::CENTER_CENTER,
                        tag,
                        egui::FontId::monospace(10.0),
                        egui::Color32::from_rgb(206, 174, 108),
                    );
                }
            }
        }
    }

    // Player marker at map center + look vector
    let p_sp = rect.center();
    let dir = egui::vec2(-player_state.sheet.yaw.sin(), -player_state.sheet.yaw.cos()) * 12.0;
    painter.circle_filled(p_sp, 4.5, egui::Color32::from_rgb(236, 232, 220));
    painter.line_segment(
        [p_sp, p_sp + dir],
        egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(236, 232, 220)),
    );

    let _ = TILE_SIZE;
    let _ = hubs;
}

fn render_npc_dialogue_modal(
    ctx: &egui::Context,
    elapsed_secs: f32,
    ui: &mut UiState,
    net: &mut crate::net::NetClient,
    offline_npcs: &mut crate::OfflineNpcs,
    world_state: &crate::ClientWorldState,
    player_state: &mut crate::LocalPlayerState,
    logs: &mut TerminalLog,
) {
    let Some(ref npc_id) = ui.active_npc_id.clone() else {
        return;
    };
    let Some(npc) = world_state.npcs.iter().find(|n| &n.id == npc_id) else {
        ui.active_npc_id = None;
        return;
    };
    let dist_sq = (npc.pos.x - player_state.sheet.pos.x).powi(2)
        + (npc.pos.z - player_state.sheet.pos.z).powi(2);
    if npc.pos.face != player_state.sheet.pos.face || dist_sq > 144.0 {
        disengage_active_npc(ui, net, offline_npcs);
        return;
    }

    let recipe = crate::faces::face_recipe_for_npc(&npc.id, npc.role);
    let pointer_pos = ctx.input(|i| i.pointer.hover_pos()).unwrap_or(ctx.screen_rect().center());
    let cursor_offset = pointer_pos - ctx.screen_rect().center();

    let mut close = false;
    egui::Window::new(format!("{}  |  {}", npc.name, npc.role.label()))
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .default_width(640.0)
        .show(ctx, |w| {
            w.horizontal_top(|row| {
                row.vertical(|left| {
                    crate::faces::render_reactive_portrait(
                        left,
                        &recipe,
                        ui.npc_mood,
                        elapsed_secs,
                        ui.npc_talk_timer,
                        cursor_offset,
                    );
                });
                row.add_space(10.0);
                row.vertical(|right| {
                    right.small(format!(
                        "Faction: {}  |  Saint: {}  |  Status: {}",
                        npc.faction.label(),
                        npc.saint.short_title(),
                        npc.state.label()
                    ));
                    right.separator();
                    if !ui.dialogue_log.is_empty() {
                        right.label(&ui.dialogue_log);
                        right.add_space(6.0);
                    }
                    for (idx, opt) in npc_dialogue_options(npc.role).iter().enumerate() {
                        if right.button(opt.label).clicked() {
                            ui.npc_talk_timer = 2.8;
                            if net.connected {
                                ui.npc_mood = if npc.state == tetra_core::NpcBehaviorState::Sheltering
                                    || (npc.role == tetra_core::NpcRole::VegabWarden && idx > 0)
                                {
                                    crate::faces::NpcMood::Grim
                                } else if idx == 0 {
                                    crate::faces::NpcMood::Warm
                                } else {
                                    crate::faces::NpcMood::Guarded
                                };
                                net.send(&ClientMsg::TalkNpc {
                                    npc_id: npc.id.clone(),
                                    option_idx: idx,
                                });
                            } else {
                                let (ok, reply, granted) =
                                    evaluate_npc_option(&mut player_state.sheet, opt);
                                ui.npc_mood = if ok {
                                    crate::faces::NpcMood::Warm
                                } else if npc.role == tetra_core::NpcRole::VegabWarden {
                                    crate::faces::NpcMood::Grim
                                } else {
                                    crate::faces::NpcMood::Suspicious
                                };
                                let mut text = format!("{}: {}", npc.name, reply);
                                if let Some(item) = granted {
                                    text.push_str(&format!("\nReceived 1x {}.", item.label()));
                                }
                                ui.dialogue_log = text.clone();
                                logs.push(text);
                            }
                        }
                    }
                    right.add_space(8.0);
                    if right.button("Leave [Esc]").clicked() {
                        close = true;
                    }
                });
            });
        });

    if close {
        disengage_active_npc(ui, net, offline_npcs);
    }
}

fn render_death_modal(
    ctx: &egui::Context,
    profile: &crate::net::JoinProfile,
    identity: &crate::net::LocalIdentity,
    net: &mut crate::net::NetClient,
    world_state: &crate::ClientWorldState,
    player_state: &mut crate::LocalPlayerState,
    gen_res: &crate::WorldGenRes,
    q_player_tf: &mut Query<(&mut Transform, &mut avian3d::prelude::Position, &mut avian3d::prelude::LinearVelocity), With<crate::LocalPlayerMarker>>,
    logs: &mut TerminalLog,
    banner: &mut IntroBanner,
) {
    let red = egui::Color32::from_rgb(212, 82, 74);
    egui::Window::new("CITIZEN TERMINATED")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |w| {
            w.colored_label(
                red,
                format!(
                    "Cause of Death: {}",
                    player_state
                        .sheet
                        .cause_of_death
                        .as_deref()
                        .unwrap_or("Fatal physiological failure")
                ),
            );
            w.label(format!(
                "Corpse marker recorded at ({:.1}, {:.1}) on {}.",
                player_state.sheet.pos.x,
                player_state.sheet.pos.z,
                player_state.sheet.pos.face.display_name()
            ));
            if w.button("Roll New Citizen").clicked() {
                if net.connected {
                    net.send(&ClientMsg::Respawn {
                        name: profile.name.clone(),
                        region: profile.region,
                        disposition: profile.disposition,
                        account_id: Some(identity.account_id.clone()),
                        auth_key_hex: Some(identity.auth_key_hex.clone()),
                        appearance: Some(profile.appearance.clone()),
                    });
                } else {
                    let mut rolled = roll_character(
                        world_state.seed,
                        (world_state.clock.elapsed_sim_seconds as u64).wrapping_add(1),
                        profile.name.clone(),
                        profile.region,
                        profile.disposition,
                        &gen_res.0,
                    );
                    rolled.appearance = profile.appearance.clone();
                    player_state.sheet = rolled.clone();
                    if let Ok((mut tf, mut phys_pos, mut vel)) = q_player_tf.get_single_mut() {
                        let next = Vec3::new(rolled.pos.x, rolled.pos.y + 1.2, rolled.pos.z);
                        tf.translation = next;
                        phys_pos.0 = next;
                        vel.0 = Vec3::ZERO;
                    }
                    banner.trigger(
                        rolled.name.clone(),
                        format!(
                            "{}  |  {}  |  {}",
                            rolled.social_class.label(),
                            rolled.saint.short_title(),
                            rolled.spawn_region.label()
                        ),
                    );
                    logs.push("Rolled new local citizen.".into());
                }
            }
        });
}
