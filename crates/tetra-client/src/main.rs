mod assets_ext;
mod audio;
mod camera;
mod deform;
mod faces;
mod lighting;
mod models;
mod net;
mod physics;
mod terrain;
mod ui;
mod vfx;

use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::transform::TransformSystem;
use bevy_egui::EguiPlugin;
use bevy_tnua::prelude::*;
use bevy_tnua_avian3d::*;
use std::collections::HashMap;
use tetra_core::{
    ActivityLevel, CharacterSheet, ItemKind, NpcSnapshot, PlayerSnapshot, Season, StructureKind,
    TetraClock, WeatherState,
};
use tetra_sim::{
    roll_character, sample_radiation_msv_hr, spawn_world_npcs, step_metabolism, step_npcs,
    tick_industrial_automation, EnvironmentSample, NpcAgent, RadiationSource,
};
use tetra_worldgen::{PropKind, WorldGenerator};

#[cfg(not(target_arch = "wasm32"))]
use bevy::pbr::DefaultOpaqueRendererMethod;

#[derive(Resource)]
pub struct WorldGenRes(pub WorldGenerator);

#[derive(Resource)]
pub struct ClientWorldState {
    pub seed: u64,
    pub clock: TetraClock,
    pub weather: WeatherState,
    pub global_vilhaelmite_pct: f32,
    pub dev_mode: bool,
    pub remote_players: Vec<PlayerSnapshot>,
    pub npcs: Vec<NpcSnapshot>,
}

#[derive(Resource)]
pub struct OfflineNpcs(pub Vec<NpcAgent>);

#[derive(Resource)]
pub struct LocalPlayerState {
    pub sheet: CharacterSheet,
    pub activity: ActivityLevel,
    pub net_move_timer: f32,
    pub sim_tick_timer: f32,
    pub rts_tick_timer: f32,
}

#[derive(Component)]
pub struct LocalPlayerMarker;

#[derive(Component)]
pub struct RemotePlayerMarker(pub String);

#[derive(Resource, Default)]
pub struct RemoteEntityMap(pub HashMap<String, Entity>);

#[derive(Component)]
pub struct NpcMarker(#[allow(dead_code)] pub String);

#[derive(Resource, Default)]
pub struct NpcEntityMap(pub HashMap<String, Entity>);

fn setup_scene(mut commands: Commands) {
    #[allow(unused_mut, unused_variables)]
    let mut cam = commands.spawn((
        Camera3d::default(),
        DistanceFog {
            color: Color::srgb(0.28, 0.30, 0.33),
            falloff: FogFalloff::Linear {
                start: 16.0,
                end: 88.0,
            },
            ..default()
        },
        Transform::from_xyz(10.0, 6.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    lighting::attach_common_camera_effects(&mut cam);
    #[cfg(not(target_arch = "wasm32"))]
    lighting::attach_native_camera_effects(&mut cam);

    #[allow(unused_mut, unused_variables)]
    let mut sun = commands.spawn((
        DirectionalLight {
            illuminance: 14_500.0,
            shadows_enabled: true,
            color: Color::srgb(0.86, 0.88, 0.90),
            ..default()
        },
        lighting::build_sun_cascade_config(),
        Transform::from_xyz(45.0, 28.0, 25.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    #[cfg(not(target_arch = "wasm32"))]
    lighting::attach_native_sun_volumetric(&mut sun);
}

fn spawn_local_player(
    mut commands: Commands,
    assets: Res<models::ModelAssets>,
    player_state: Res<LocalPlayerState>,
) {
    let p = &player_state.sheet.pos;
    let mut rig_holder = None;
    let ent = commands
        .spawn((
            LocalPlayerMarker,
            RigidBody::Dynamic,
            Collider::capsule(0.32, 1.15),
            TnuaController::default(),
            TnuaAvian3dSensorShape(Collider::cylinder(0.28, 0.0)),
            LockedAxes::ROTATION_LOCKED,
            Friction::new(0.0),
            Restitution::new(0.0),
            LinearVelocity::default(),
            Transform::from_xyz(p.x, p.y + 1.2, p.z),
            Visibility::default(),
        ))
        .with_children(|parent| {
            rig_holder = Some(models::spawn_player_rig_children(
                parent,
                &assets,
                &player_state.sheet.appearance,
                true,
                true,
            ));
        })
        .id();

    if let Some(rig) = rig_holder {
        commands.entity(ent).insert(rig);
    }
}

fn offline_metabolism_step(
    time: Res<Time>,
    net: NonSend<net::NetClient>,
    screen: Res<ui::ScreenState>,
    gen_res: Res<WorldGenRes>,
    mut offline_npcs: ResMut<OfflineNpcs>,
    mut chunks: ResMut<terrain::ChunkRegistry>,
    mut world_state: ResMut<ClientWorldState>,
    mut player_state: ResMut<LocalPlayerState>,
    mut logs: ResMut<ui::TerminalLog>,
) {
    if net.connected || *screen != ui::ScreenState::Playing {
        return;
    }

    let dt = time.delta_secs();
    let sim_dt = world_state.clock.advance(dt as f64) as f32;
    world_state.weather.kind = tetra_core::WeatherState::sample_natural(
        world_state.seed,
        &world_state.clock,
        player_state.sheet.pos.face,
    );

    // Step autonomous lore NPCs locally in offline mode
    step_npcs(
        &mut offline_npcs.0,
        &world_state.clock,
        world_state.weather.effective_kind(),
        &gen_res.0,
        dt,
    );
    world_state.npcs = offline_npcs.0.iter().map(|n| n.snap.clone()).collect();

    // Offline Tiberian-Sun auto-miner + refinery automation step every 12s
    player_state.rts_tick_timer += dt;
    if player_state.rts_tick_timer >= 12.0 {
        player_state.rts_tick_timer = 0.0;
        let (patched, used) = tick_industrial_automation(&mut chunks.deltas, &gen_res.0);
        if used > 0.0 {
            world_state.global_vilhaelmite_pct =
                (world_state.global_vilhaelmite_pct - used).max(0.0);
        }
        for (cc, _) in patched {
            chunks.dirty.insert(cc);
        }
    }

    player_state.sim_tick_timer += dt;
    if player_state.sim_tick_timer < 1.0 {
        return;
    }
    let step_dt = sim_dt.max(3.0);
    player_state.sim_tick_timer = 0.0;

    if !player_state.sheet.metabolism.alive {
        return;
    }

    let cc = player_state.sheet.pos.chunk_coord();
    let generated;
    let terrain = if let Some(cached) = chunks.terrain_cache.get(&cc) {
        cached
    } else {
        generated = gen_res.0.generate_chunk(cc);
        &generated
    };
    let delta_opt = chunks.deltas.get(&cc);
    let activity = player_state.activity;
    let season = world_state.clock.season();
    let weather = world_state.weather.effective_kind();

    let mut rad_sources = Vec::new();
    let mut near_water = false;
    for prop in &terrain.props {
        let (px, pz) = cc.tile_world_center(prop.lx, prop.lz);
        let dist = ((px - player_state.sheet.pos.x).powi(2)
            + (pz - player_state.sheet.pos.z).powi(2))
        .sqrt();
        match prop.kind {
            PropKind::WaterPump if dist < 6.0 => near_water = true,
            PropKind::VilhaelmiteNode => {
                rad_sources.push(RadiationSource {
                    x: px,
                    z: pz,
                    strength_msv_hr: 24.0,
                    radius_m: 14.0,
                });
            }
            _ => {}
        }
    }

    let in_shelter = delta_opt
        .map(|d| {
            d.edits
                .iter()
                .any(|e| matches!(e.kind, StructureKind::BlackoutShelter))
        })
        .unwrap_or(false);
    if let Some(d) = delta_opt {
        for edit in &d.edits {
            if matches!(
                edit.kind,
                StructureKind::VilhaelmiteGenerator { active: true, .. }
                    | StructureKind::AutoMiner { active: true, .. }
                    | StructureKind::OreRefinery { .. }
            ) {
                let (ex, ez) = cc.tile_world_center(edit.lx, edit.lz);
                rad_sources.push(RadiationSource {
                    x: ex,
                    z: ez,
                    strength_msv_hr: 14.0,
                    radius_m: 12.0,
                });
            }
        }
    }

    let sheet = &mut player_state.sheet;
    let ambient = world_state
        .clock
        .ambient_temp_c(sheet.pos.face, sheet.pos.y);
    sheet.inventory.tick_spoilage(step_dt, ambient);
    let enc = sheet.inventory.encumbrance(sheet.max_carry_kg());
    let carried_ore = sheet.inventory.count(ItemKind::RawVilhaelmite);
    let rad_rate = sample_radiation_msv_hr(
        sheet.pos.face,
        sheet.pos.x,
        sheet.pos.z,
        &rad_sources,
        carried_ore,
    );

    let env = EnvironmentSample {
        season,
        weather,
        ambient_temp_c: ambient,
        in_shelter,
        in_light: season == Season::Bloom,
        near_water,
        radiation_msv_hr: rad_rate,
        generator_heat: false,
        activity,
        encumbrance: enc,
    };
    let res = step_metabolism(
        &mut sheet.metabolism,
        &sheet.attributes,
        &sheet.traits,
        &env,
        step_dt,
        world_state.seed,
    );
    for l in res.logs {
        logs.push(l);
    }
    if let Some(cause) = res.died_cause {
        sheet.cause_of_death = Some(cause.clone());
        logs.push(format!("PERMADEATH: {cause}"));
    }
}

fn sync_remote_players(
    mut commands: Commands,
    assets: Res<models::ModelAssets>,
    world_state: Res<ClientWorldState>,
    local_state: Res<LocalPlayerState>,
    mut map: ResMut<RemoteEntityMap>,
    mut q_remote: Query<&mut Transform, With<RemotePlayerMarker>>,
) {
    let active_ids: std::collections::HashSet<&str> = world_state
        .remote_players
        .iter()
        .filter(|p| p.id != local_state.sheet.id)
        .map(|p| p.id.as_str())
        .collect();

    let existing: Vec<String> = map.0.keys().cloned().collect();
    for id in existing {
        if !active_ids.contains(id.as_str()) {
            if let Some(ent) = map.0.remove(&id) {
                commands.entity(ent).despawn_recursive();
            }
        }
    }

    for snap in &world_state.remote_players {
        if snap.id == local_state.sheet.id || snap.pos.face != local_state.sheet.pos.face {
            continue;
        }
        let target = Vec3::new(snap.pos.x, snap.pos.y + 0.92, snap.pos.z);
        if let Some(&ent) = map.0.get(&snap.id) {
            if let Ok(mut tf) = q_remote.get_mut(ent) {
                tf.translation = tf.translation.lerp(target, 0.35);
                tf.rotation = Quat::from_rotation_y(snap.yaw);
            }
        } else {
            let mut rig_holder = None;
            let ent = commands
                .spawn((
                    RemotePlayerMarker(snap.id.clone()),
                    RigidBody::Kinematic,
                    Collider::capsule(0.34, 1.15),
                    Transform::from_translation(target)
                        .with_rotation(Quat::from_rotation_y(snap.yaw)),
                    Visibility::default(),
                ))
                .with_children(|parent| {
                    rig_holder = Some(models::spawn_player_rig_children(
                        parent,
                        &assets,
                        &snap.appearance,
                        false,
                        false,
                    ));
                })
                .id();
            if let Some(rig) = rig_holder {
                commands.entity(ent).insert(rig);
            }
            map.0.insert(snap.id.clone(), ent);
        }
    }
}

fn sync_npcs(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<models::ModelAssets>,
    world_state: Res<ClientWorldState>,
    local_state: Res<LocalPlayerState>,
    mut map: ResMut<NpcEntityMap>,
    mut q_npc: Query<&mut Transform, With<NpcMarker>>,
) {
    let dt = time.delta_secs();
    let face = local_state.sheet.pos.face;
    let px = local_state.sheet.pos.x;
    let pz = local_state.sheet.pos.z;

    let visible_ids: std::collections::HashSet<&str> = world_state
        .npcs
        .iter()
        .filter(|n| {
            n.pos.face == face && ((n.pos.x - px).powi(2) + (n.pos.z - pz).powi(2)).sqrt() <= 95.0
        })
        .map(|n| n.id.as_str())
        .collect();

    let existing: Vec<String> = map.0.keys().cloned().collect();
    for id in existing {
        if !visible_ids.contains(id.as_str()) {
            if let Some(ent) = map.0.remove(&id) {
                commands.entity(ent).despawn_recursive();
            }
        }
    }

    for snap in &world_state.npcs {
        if !visible_ids.contains(snap.id.as_str()) {
            continue;
        }
        let target = Vec3::new(snap.pos.x, snap.pos.y + 0.92, snap.pos.z);
        if let Some(&ent) = map.0.get(&snap.id) {
            if let Ok(mut tf) = q_npc.get_mut(ent) {
                tf.translation = tf.translation.lerp(target, (dt * 10.0).min(1.0));
                tf.rotation = tf
                    .rotation
                    .slerp(Quat::from_rotation_y(snap.yaw), (dt * 9.0).min(1.0));
            }
        } else {
            let mut rig_holder = None;
            let npc_appearance = models::appearance_for_npc(&snap.id, snap.role);
            let ent = commands
                .spawn((
                    NpcMarker(snap.id.clone()),
                    RigidBody::Kinematic,
                    Collider::capsule(0.34, 1.15),
                    Transform::from_translation(target)
                        .with_rotation(Quat::from_rotation_y(snap.yaw)),
                    Visibility::default(),
                ))
                .with_children(|parent| {
                    rig_holder = Some(models::spawn_npc_rig_children(
                        parent,
                        &assets,
                        snap.id.clone(),
                        snap.role,
                        &npc_appearance,
                    ));
                })
                .id();
            if let Some(rig) = rig_holder {
                commands.entity(ent).insert(rig);
            }
            map.0.insert(snap.id.clone(), ent);
        }
    }
}

fn chart_explored_ground(
    time: Res<Time>,
    mut timer: Local<f32>,
    screen: Res<ui::ScreenState>,
    gen_res: Res<WorldGenRes>,
    mut player_state: ResMut<LocalPlayerState>,
    mut logs: ResMut<ui::TerminalLog>,
) {
    if *screen != ui::ScreenState::Playing {
        return;
    }
    *timer += time.delta_secs();
    if *timer < 1.5 {
        return;
    }
    *timer = 0.0;

    let pos = player_state.sheet.pos;
    let grav = tetra_core::sample_tetra_gravity(pos.face, pos.x, pos.z);
    let h = gen_res.0.sample_height(pos.face, pos.x, pos.z);
    let district = tetra_worldgen::classify_district(
        pos.face,
        pos.x,
        pos.z,
        h,
        grav.dist_to_edge_m,
        grav.in_breach_seam,
    );
    let label = format!("{district:?}");
    if player_state
        .sheet
        .add_known_zone(pos.face, pos.x, pos.z, 95.0, label.clone())
        && player_state.sheet.has_physical_map()
    {
        logs.push(format!("Charted {label} onto your map."));
    }
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    let _ = rustls::crypto::ring::default_provider().install_default();

    let seed = 4_207_374;
    let gen = WorldGenerator::new(seed);
    let profile = net::JoinProfile::load_or_default();
    let sheet = roll_character(
        seed,
        1,
        profile.name.clone(),
        profile.region,
        profile.disposition,
        &gen,
    );
    let npc_agents = spawn_world_npcs(seed, &gen);
    let initial_npcs: Vec<NpcSnapshot> = npc_agents.iter().map(|n| n.snap.clone()).collect();

    let mut app = App::new();

    #[cfg(not(target_arch = "wasm32"))]
    app.insert_resource(DefaultOpaqueRendererMethod::deferred());
    #[cfg(target_arch = "wasm32")]
    app.insert_resource(bevy::pbr::DirectionalLightShadowMap { size: 1024 });

    let primary_win = Window {
        title: "Tetra".to_string(),
        canvas: Some("#tetra-canvas".to_string()),
        fit_canvas_to_parent: true,
        #[cfg(target_arch = "wasm32")]
        resolution: bevy::window::WindowResolution::default().with_scale_factor_override(1.0),
        ..default()
    };

    app.add_plugins((
        DefaultPlugins.set(WindowPlugin {
            primary_window: Some(primary_win),
            ..default()
        }),
        PhysicsPlugins::default(),
        TnuaControllerPlugin::new(PhysicsSchedule),
        TnuaAvian3dPlugin::new(PhysicsSchedule),
        EguiPlugin,
    ))
    .add_event::<vfx::VfxBurstEvent>()
    .add_event::<audio::AudioEvent>()
    .insert_resource(ClearColor(Color::srgb(0.24, 0.26, 0.28)))
    .insert_resource(AmbientLight {
        color: Color::srgb(0.42, 0.44, 0.46),
        brightness: 115.0,
    })
    .insert_resource(WorldGenRes(gen))
    .insert_resource(OfflineNpcs(npc_agents))
    .insert_resource(ClientWorldState {
        seed,
        clock: TetraClock::default(),
        weather: WeatherState::default(),
        global_vilhaelmite_pct: 18.5,
        dev_mode: true,
        remote_players: Vec::new(),
        npcs: initial_npcs,
    })
    .insert_resource(LocalPlayerState {
        sheet,
        activity: ActivityLevel::Resting,
        net_move_timer: 0.0,
        sim_tick_timer: 0.0,
        rts_tick_timer: 0.0,
    })
    .insert_resource(ui::ScreenState::Title)
    .insert_resource(camera::ControlSettings::default())
    .insert_resource(camera::CursorLocked::default())
    .insert_resource(camera::GameCamera::default())
    .insert_resource(camera::CameraShake::default())
    .insert_resource(audio::AudioUnlocked::default())
    .insert_resource(physics::MovementState::default())
    .insert_resource(physics::BuildModeState::default())
    .insert_resource(physics::InteractTarget::default())
    .insert_resource(physics::JumpCooldown::default())
    .insert_resource(physics::ScavengedPieces::default())
    .insert_resource(terrain::ChunkRegistry::default())
    .insert_resource(terrain::PendingPieceRemovals::default())
    .insert_resource(ui::TerminalLog::default())
    .insert_resource(ui::IntroBanner::default())
    .insert_resource(ui::UiState::default())
    .insert_resource(ui::UiInputCaptured::default())
    .insert_resource(lighting::GraphicsSettings::default())
    .insert_resource(RemoteEntityMap::default())
    .insert_resource(NpcEntityMap::default())
    .insert_resource(net::LocalIdentity::load_or_create())
    .insert_non_send_resource(net::NetClient::idle(profile.server_url.clone()))
    .insert_resource(profile)
    .add_systems(
        Startup,
        (
            models::init_model_assets,
            audio::init_audio_bank,
            assets_ext::init_community_asset_catalog,
            setup_scene,
            lighting::spawn_weather_particles.after(models::init_model_assets),
            physics::spawn_blueprint_ghost.after(models::init_model_assets),
            spawn_local_player.after(models::init_model_assets),
        ),
    )
    .add_systems(
        PhysicsSchedule,
        physics::drive_tnua_controller.in_set(TnuaUserControlsSystemSet),
    )
    .add_systems(
        Update,
        (
            net::poll_network,
            ui::render_ui,
            camera::manage_cursor_lock.after(ui::render_ui),
            camera::update_camera_input.after(camera::manage_cursor_lock),
            physics::sync_tetra_gravity,
            physics::player_physics_control
                .after(ui::render_ui)
                .after(camera::update_camera_input),
            physics::enforce_solid_terrain_integrity.after(physics::player_physics_control),
            physics::update_build_ghost.after(physics::enforce_solid_terrain_integrity),
            physics::scan_interact_target.after(physics::update_build_ghost),
            physics::handle_contextual_interact.after(physics::scan_interact_target),
            physics::toss_physics_flare.after(ui::render_ui),
        ),
    )
    .add_systems(
        Update,
        (
            physics::tick_physics_flares,
            offline_metabolism_step,
            terrain::stream_chunks_and_water.after(physics::handle_contextual_interact),
            sync_remote_players,
            sync_npcs,
            models::animate_npc_rigs.after(sync_npcs),
            models::animate_player_rig.after(physics::player_physics_control),
            lighting::update_lighting_and_weather,
        ),
    )
    .add_systems(
        PostUpdate,
        camera::sync_camera_transform
            .after(PhysicsSet::Sync)
            .before(TransformSystem::TransformPropagate),
    )
    .add_systems(
        Update,
        (
            terrain::spawn_and_sync_macro_landmarks,
            terrain::apply_pending_piece_removals,
            terrain::animate_hinged_doors,
            lighting::sync_clunk_lights,
            physics::enforce_humanoid_separation.after(physics::player_physics_control),
            physics::handle_physical_toss.after(ui::render_ui),
            deform::sync_building_structural_integrity,
            deform::process_deformable_impacts,
            deform::tick_debris_lifetimes,
            vfx::spawn_vfx_bursts,
            vfx::tick_vfx_particles,
            audio::unlock_and_tick_ambient_audio,
            audio::play_audio_events,
            models::sync_local_player_appearance,
            chart_explored_ground,
        ),
    )
    .run();
}
