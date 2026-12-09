use avian3d::prelude::*;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy_tnua::prelude::*;
use tetra_core::{
    sample_tetra_gravity, try_cross_face_seam, ActivityLevel, BlueprintTarget, ChunkCoord,
    ChunkDelta, ChunkEdit, ClientMsg, Face, ItemKind, StructureKind, VoxelOp, WorldPos,
};
use tetra_sim::{
    advance_blueprint_or_collect, apply_edit, apply_voxel_op, deconstruct_interior_piece,
    engage_npc, use_item,
};
use tetra_worldgen::{sample_sdf_gradient, sample_world_sdf, InteriorPieceKind, PropKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    Standing,
    Crouching,
    Prone,
}

impl Stance {
    pub fn label(self) -> &'static str {
        match self {
            Stance::Standing => "STAND",
            Stance::Crouching => "CROUCH",
            Stance::Prone => "PRONE",
        }
    }
}

#[derive(Resource)]
pub struct MovementState {
    pub stance: Stance,
    pub pace_level: u8,
    pub auto_walk: bool,
    pub sprinting: bool,
    pub lantern_on: bool,
    pub active_slot: u8,
    pub swing_anim: f32,
    pub desired_vel: Vec3,
    pub desired_forward: Option<Dir3>,
    pub float_height: f32,
    pub wants_jump: bool,
    pub step_distance: f32,
}

impl Default for MovementState {
    fn default() -> Self {
        Self {
            stance: Stance::Standing,
            pace_level: 1,
            auto_walk: false,
            sprinting: false,
            lantern_on: true,
            active_slot: 0,
            swing_anim: 0.0,
            desired_vel: Vec3::ZERO,
            desired_forward: None,
            float_height: 1.05,
            wants_jump: false,
            step_distance: 0.0,
        }
    }
}

impl MovementState {
    pub fn pace_label(&self) -> &'static str {
        if self.sprinting {
            return "SPRINT";
        }
        match self.pace_level {
            0 => "CREEP",
            1 => "WALK",
            2 => "JOG",
            _ => "RUN",
        }
    }

    pub fn base_speed(&self) -> f32 {
        let pace = if self.sprinting {
            9.4
        } else {
            match self.pace_level {
                0 => 1.7,
                1 => 3.2,
                2 => 5.4,
                _ => 7.6,
            }
        };
        let stance_mult = match self.stance {
            Stance::Standing => 1.0,
            Stance::Crouching => 0.62,
            Stance::Prone => 0.28,
        };
        pace * stance_mult
    }
}

#[derive(Resource)]
pub struct BuildModeState {
    pub active: bool,
    pub selected: BlueprintTarget,
    pub yaw_deg: i16,
    pub aim_pos: Vec3,
    pub aim_coord: ChunkCoord,
    pub aim_lx: u8,
    pub aim_lz: u8,
}

impl Default for BuildModeState {
    fn default() -> Self {
        Self {
            active: false,
            selected: BlueprintTarget::BlackoutShelter,
            yaw_deg: 0,
            aim_pos: Vec3::ZERO,
            aim_coord: ChunkCoord::new(Face::Innangaard, 0, 0),
            aim_lx: 0,
            aim_lz: 0,
        }
    }
}

#[derive(Component)]
pub struct BlueprintGhostMarker;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InteractKind {
    TalkNpc(String),
    WaterPump,
    ForageTree,
    BreakBoulder,
    MineVilhaelmite,
    ScavengeHouse,
    PickupItem {
        entity: Entity,
        item: ItemKind,
    },
    HingedDoor {
        entity: Entity,
        open: bool,
    },
    LooseDeformable {
        entity: Entity,
        label: &'static str,
    },
    InteriorPiece {
        coord: ChunkCoord,
        piece_id: u32,
        kind: InteriorPieceKind,
        entity: Entity,
    },
    BlueprintSite,
    AutoMinerRig,
    OreRefineryRig,
    DigGround,
}

#[derive(Resource, Default)]
pub struct ScavengedPieces(pub std::collections::HashSet<u32>);

#[derive(Resource)]
pub struct InteractTarget {
    pub kind: Option<InteractKind>,
    pub prompt: String,
    pub coord: ChunkCoord,
    pub lx: u8,
    pub lz: u8,
    pub aim_hit: Option<Vec3>,
    pub aim_place: Option<Vec3>,
}

impl Default for InteractTarget {
    fn default() -> Self {
        Self {
            kind: None,
            prompt: String::new(),
            coord: ChunkCoord::new(Face::Innangaard, 0, 0),
            lx: 0,
            lz: 0,
            aim_hit: None,
            aim_place: None,
        }
    }
}

#[derive(Component)]
pub struct PhysicsFlare {
    pub life: f32,
}

#[derive(Resource, Default)]
pub struct JumpCooldown(pub f32);

pub fn sync_tetra_gravity(
    player_state: Res<crate::LocalPlayerState>,
    mut gravity: ResMut<Gravity>,
) {
    let p = &player_state.sheet.pos;
    let g = sample_tetra_gravity(p.face, p.x, p.z);
    let g_dir = Vec3::from_array(g.gravity_dir);
    gravity.0 = g_dir * (9.81 * g.effective_g);
}

pub fn player_physics_control(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: EventReader<MouseWheel>,
    screen: Res<crate::ui::ScreenState>,
    cam_cfg: Res<crate::camera::GameCamera>,
    ctrl: Res<crate::camera::ControlSettings>,
    ui_block: Res<crate::ui::UiInputCaptured>,
    mut movement: ResMut<MovementState>,
    mut build_mode: ResMut<BuildModeState>,
    mut jump_cd: ResMut<JumpCooldown>,
    mut net: NonSendMut<crate::net::NetClient>,
    mut player_state: ResMut<crate::LocalPlayerState>,
    mut logs: ResMut<crate::ui::TerminalLog>,
    mut ev_audio: EventWriter<crate::audio::AudioEvent>,
    mut q_player: Query<
        (&mut Transform, &mut Position, &mut Rotation, &mut LinearVelocity),
        With<crate::LocalPlayerMarker>,
    >,
) {
    let dt = time.delta_secs();
    movement.swing_anim = (movement.swing_anim - dt * 3.8).max(0.0);
    jump_cd.0 = (jump_cd.0 - dt).max(0.0);

    let Ok((mut tf, mut phys_pos, mut phys_rot, mut vel)) = q_player.get_single_mut() else {
        wheel.clear();
        return;
    };

    if *screen != crate::ui::ScreenState::Playing
        || !player_state.sheet.metabolism.alive
        || ui_block.keyboard
    {
        movement.desired_vel = Vec3::ZERO;
        movement.wants_jump = false;
        movement.float_height = 1.05;
        player_state.activity = ActivityLevel::Resting;
        movement.sprinting = false;
        wheel.clear();
        return;
    }

    for ev in wheel.read() {
        let dir = if ctrl.invert_scroll_pace { -ev.y } else { ev.y };
        if build_mode.active {
            let step = if dir > 0.0 { 15 } else { -15 };
            build_mode.yaw_deg = (build_mode.yaw_deg + step).rem_euclid(360);
        } else if dir > 0.0 {
            movement.pace_level = (movement.pace_level + 1).min(3);
        } else if dir < 0.0 {
            movement.pace_level = movement.pace_level.saturating_sub(1);
        }
    }

    if keys.just_pressed(KeyCode::Digit1) {
        movement.active_slot = 0;
    } else if keys.just_pressed(KeyCode::Digit2) {
        movement.active_slot = 1;
    } else if keys.just_pressed(KeyCode::Digit3) {
        movement.active_slot = 2;
    } else if keys.just_pressed(KeyCode::Digit4) {
        movement.active_slot = 3;
    } else if keys.just_pressed(KeyCode::Digit5) {
        movement.active_slot = 4;
    }

    if keys.just_pressed(KeyCode::KeyL) {
        movement.lantern_on = !movement.lantern_on;
        logs.push(if movement.lantern_on {
            "Lantern lit.".into()
        } else {
            "Lantern extinguished.".into()
        });
    }

    if keys.just_pressed(KeyCode::KeyB) {
        build_mode.active = !build_mode.active;
        logs.push(if build_mode.active {
            format!(
                "Build Mode: {} ([LMB] Place, [Wheel] Rotate, [R] Next).",
                build_mode.selected.label()
            )
        } else {
            "Exited Build Mode.".into()
        });
    }

    if keys.just_pressed(KeyCode::KeyC) {
        movement.stance = match movement.stance {
            Stance::Crouching => Stance::Standing,
            _ => Stance::Crouching,
        };
    }
    if keys.just_pressed(KeyCode::KeyX) {
        movement.stance = match movement.stance {
            Stance::Prone => Stance::Standing,
            _ => Stance::Prone,
        };
    }

    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if shift && keys.just_pressed(KeyCode::KeyW) {
        movement.auto_walk = !movement.auto_walk;
    } else if keys.just_pressed(KeyCode::KeyS) {
        movement.auto_walk = false;
    }

    let forward = Vec3::new(-cam_cfg.yaw.sin(), 0.0, -cam_cfg.yaw.cos()).normalize_or_zero();
    let right = Vec3::new(cam_cfg.yaw.cos(), 0.0, -cam_cfg.yaw.sin()).normalize_or_zero();

    let mut wish = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) || movement.auto_walk {
        wish += forward;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        wish -= forward;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        wish += right;
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        wish -= right;
    }

    let wants_move = wish.length_squared() > 0.01;
    movement.sprinting = wants_move
        && shift
        && movement.stance != Stance::Prone
        && player_state.sheet.metabolism.stamina_pct > 6.0;

    let enc = player_state
        .sheet
        .inventory
        .encumbrance(player_state.sheet.max_carry_kg());
    let g = sample_tetra_gravity(
        player_state.sheet.pos.face,
        tf.translation.x,
        tf.translation.z,
    );
    let slope_penalty = if g.in_breach_seam {
        0.94
    } else {
        (1.0 - (g.apparent_slope_deg / 65.0) * 0.72).clamp(0.18, 1.0)
    };
    let max_speed = movement.base_speed() * enc.speed_mult() * slope_penalty;

    let mut desired = if wants_move {
        let dir = wish.normalize();
        player_state.activity = if movement.sprinting || movement.pace_level >= 3 {
            ActivityLevel::Exerting
        } else {
            ActivityLevel::Walking
        };
        dir * max_speed
    } else {
        player_state.activity = ActivityLevel::Resting;
        Vec3::ZERO
    };

    // Core-gravity pullback along Olympus Mons edge ridges outside the Breakthrough Pass
    if !g.in_breach_seam && g.ridge_factor > 0.78 {
        let push = (g.ridge_factor - 0.78) * 18.0;
        desired.x += g.pullback_xz.0 * push;
        desired.z += g.pullback_xz.1 * push;
    }

    let body_yaw = (-cam_cfg.yaw.sin()).atan2(-cam_cfg.yaw.cos());
    player_state.sheet.yaw = body_yaw;
    let body_rot = Quat::from_rotation_y(body_yaw);
    tf.rotation = body_rot;
    phys_rot.0 = body_rot;
    movement.desired_forward = None;
    movement.desired_vel = Vec3::new(desired.x, 0.0, desired.z);
    movement.float_height = match movement.stance {
        Stance::Standing => 1.05,
        Stance::Crouching => 0.74,
        Stance::Prone => 0.50,
    };

    if keys.just_pressed(KeyCode::Space) && movement.stance != Stance::Standing {
        movement.stance = Stance::Standing;
        movement.wants_jump = false;
    } else {
        let want_jump = keys.pressed(KeyCode::Space) && movement.stance == Stance::Standing;
        if want_jump && !movement.wants_jump && jump_cd.0 <= 0.0 {
            ev_audio.send(crate::audio::AudioEvent(crate::audio::AudioKind::JumpThud));
            jump_cd.0 = 0.35;
        }
        movement.wants_jump = want_jump;
    }

    // Footstep stride cadence when grounded
    let horiz_speed = Vec2::new(vel.x, vel.z).length();
    if horiz_speed > 0.7 && vel.y.abs() < 1.6 {
        movement.step_distance += horiz_speed * dt;
        let stride = if movement.sprinting { 1.45 } else { 1.75 };
        if movement.step_distance >= stride {
            movement.step_distance = 0.0;
            ev_audio.send(crate::audio::AudioEvent(crate::audio::AudioKind::Footstep));
        }
    } else {
        movement.step_distance = 0.4;
    }

    let cur_world = WorldPos::new(
        player_state.sheet.pos.face,
        tf.translation.x,
        tf.translation.y - 0.96,
        tf.translation.z,
    );

    if let Some(crossed) = try_cross_face_seam(cur_world) {
        player_state.sheet.pos = crossed;
        let next = Vec3::new(crossed.x, crossed.y + 1.4, crossed.z);
        tf.translation = next;
        phys_pos.0 = next;
        vel.0 = Vec3::ZERO;
        logs.push(format!(
            "Crossed Breakthrough Seam onto {}.",
            crossed.face.display_name()
        ));
    } else {
        player_state.sheet.pos = cur_world;
    }

    player_state.net_move_timer += dt;
    if net.connected && player_state.net_move_timer >= 0.1 {
        player_state.net_move_timer = 0.0;
        net.send(&ClientMsg::Move {
            pos: player_state.sheet.pos,
            yaw: player_state.sheet.yaw,
        });
    }
}

/// Feeds `bevy-tnua` floating-capsule spring controller inside `TnuaUserControlsSystemSet`.
pub fn drive_tnua_controller(
    movement: Res<MovementState>,
    mut q_ctrl: Query<&mut TnuaController, With<crate::LocalPlayerMarker>>,
) {
    let Ok(mut controller) = q_ctrl.get_single_mut() else {
        return;
    };
    controller.basis(TnuaBuiltinWalk {
        desired_velocity: movement.desired_vel,
        desired_forward: movement.desired_forward,
        float_height: movement.float_height,
        cling_distance: 0.48,
        spring_strength: 520.0,
        spring_dampening: 1.15,
        acceleration: 44.0,
        air_acceleration: 15.0,
        coyote_time: 0.16,
        free_fall_extra_gravity: 24.0,
        max_slope: 52.0_f32.to_radians(),
        ..default()
    });
    if movement.wants_jump {
        controller.action(TnuaBuiltinJump {
            height: 1.45,
            takeoff_extra_gravity: 20.0,
            fall_extra_gravity: 22.0,
            shorten_extra_gravity: 36.0,
            input_buffer_time: 0.14,
            ..default()
        });
    }
}

/// Bulletproof SDF solid-terrain depenetration for player & dynamic physics flares.
/// Prevents falling through ground when carving caves/tunnels or building mounds.
pub fn enforce_solid_terrain_integrity(
    screen: Res<crate::ui::ScreenState>,
    gen_res: Res<crate::WorldGenRes>,
    chunks: Res<crate::terrain::ChunkRegistry>,
    mut player_state: ResMut<crate::LocalPlayerState>,
    mut q_player: Query<
        (&mut Transform, &mut Position, &mut LinearVelocity),
        With<crate::LocalPlayerMarker>,
    >,
    mut q_flares: Query<
        (&mut Transform, &mut LinearVelocity),
        (With<PhysicsFlare>, Without<crate::LocalPlayerMarker>),
    >,
) {
    if *screen != crate::ui::ScreenState::Playing {
        return;
    }

    let face = player_state.sheet.pos.face;
    if let Ok((mut tf, mut phys_pos, mut vel)) = q_player.get_single_mut() {
        let ops = crate::terrain::collect_nearby_voxel_ops(
            &chunks.deltas,
            face,
            tf.translation.x,
            tf.translation.z,
        );

        // Iterative depenetration across feet, shin, and waist height offsets
        for _ in 0..3 {
            let mut max_pen = 0.0f32;
            let mut pen_pt = tf.translation;
            for offset_y in [-0.88f32, -0.45, 0.0] {
                let py = tf.translation.y + offset_y;
                let (sdf, _) =
                    sample_world_sdf(&gen_res.0, face, tf.translation.x, py, tf.translation.z, &ops);
                if sdf < -max_pen {
                    max_pen = -sdf;
                    pen_pt = Vec3::new(tf.translation.x, py, tf.translation.z);
                }
            }
            if max_pen > 0.55 {
                let n = Vec3::from_array(sample_sdf_gradient(
                    &gen_res.0, face, pen_pt.x, pen_pt.y, pen_pt.z, &ops,
                ));
                let push = max_pen;
                if n.y > 0.35 {
                    tf.translation.y += (push / n.y.max(0.5)).min(push + 0.45);
                } else {
                    tf.translation += n * push;
                }
                phys_pos.0 = tf.translation;
                let vn = vel.0.dot(n);
                if vn < 0.0 {
                    vel.0 -= n * vn;
                }
            } else {
                break;
            }
        }

        player_state.sheet.pos.x = tf.translation.x;
        player_state.sheet.pos.y = tf.translation.y - 0.96;
        player_state.sheet.pos.z = tf.translation.z;
    }

    // Keep dynamic physics flares above solid SDF voxels as well
    for (mut ftf, mut fvel) in &mut q_flares {
        let ops = crate::terrain::collect_nearby_voxel_ops(
            &chunks.deltas,
            face,
            ftf.translation.x,
            ftf.translation.z,
        );
        let (sdf, _) = sample_world_sdf(
            &gen_res.0,
            face,
            ftf.translation.x,
            ftf.translation.y,
            ftf.translation.z,
            &ops,
        );
        if sdf < 0.18 {
            let n = Vec3::from_array(sample_sdf_gradient(
                &gen_res.0,
                face,
                ftf.translation.x,
                ftf.translation.y,
                ftf.translation.z,
                &ops,
            ));
            ftf.translation += n * (0.18 - sdf);
            let vn = fvel.0.dot(n);
            if vn < 0.0 {
                fvel.0 -= n * vn * 1.45;
            }
        }
    }
}

pub fn spawn_flare_from_player(
    commands: &mut Commands,
    cam_cfg: &crate::camera::GameCamera,
    assets: &crate::models::ModelAssets,
    player_pos: &WorldPos,
    logs: &mut crate::ui::TerminalLog,
) {
    let total_yaw = cam_cfg.yaw + cam_cfg.freelook_yaw;
    let total_pitch = (cam_cfg.pitch + cam_cfg.freelook_pitch + 0.18).clamp(-1.0, 1.2);
    let forward = Vec3::new(
        -total_yaw.sin() * total_pitch.cos(),
        total_pitch.sin(),
        -total_yaw.cos() * total_pitch.cos(),
    )
    .normalize_or_zero();
    let spawn_pos =
        Vec3::new(player_pos.x, player_pos.y + cam_cfg.eye_height * 0.85, player_pos.z)
            + forward * 0.85;
    let vel = forward * 14.0;

    commands
        .spawn((
            PhysicsFlare { life: 45.0 },
            RigidBody::Dynamic,
            Collider::sphere(0.20),
            Restitution::new(0.45),
            Friction::new(0.55),
            LinearVelocity(vel),
            Mesh3d(assets.sphere_mesh.clone()),
            MeshMaterial3d(assets.flare_mat.clone()),
            Transform::from_translation(spawn_pos).with_scale(Vec3::splat(0.36)),
        ))
        .with_children(|b| {
            b.spawn((
                PointLight {
                    color: Color::srgb(0.95, 0.30, 0.22),
                    intensity: 210_000.0,
                    range: 20.0,
                    shadows_enabled: false,
                    ..default()
                },
                Transform::default(),
            ));
        });
    logs.push("Tossed flare canister.".into());
}

pub fn toss_physics_flare(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<crate::ui::ScreenState>,
    ui_block: Res<crate::ui::UiInputCaptured>,
    cam_cfg: Res<crate::camera::GameCamera>,
    assets: Res<crate::models::ModelAssets>,
    player_state: Res<crate::LocalPlayerState>,
    mut logs: ResMut<crate::ui::TerminalLog>,
) {
    if *screen != crate::ui::ScreenState::Playing
        || ui_block.keyboard
        || !player_state.sheet.metabolism.alive
        || !keys.just_pressed(KeyCode::KeyG)
    {
        return;
    }
    spawn_flare_from_player(&mut commands, &cam_cfg, &assets, &player_state.sheet.pos, &mut logs);
}

pub fn tick_physics_flares(
    mut commands: Commands,
    time: Res<Time>,
    mut q_flares: Query<(Entity, &mut PhysicsFlare)>,
) {
    let dt = time.delta_secs();
    for (ent, mut f) in &mut q_flares {
        f.life -= dt;
        if f.life <= 0.0 {
            commands.entity(ent).despawn_recursive();
        }
    }
}

pub fn spawn_blueprint_ghost(mut commands: Commands, assets: Res<crate::models::ModelAssets>) {
    commands.spawn((
        BlueprintGhostMarker,
        Mesh3d(assets.unit_cube.clone()),
        MeshMaterial3d(assets.blueprint_ok_mat.clone()),
        Transform::default(),
        Visibility::Hidden,
    ));
}

pub fn update_build_ghost(
    screen: Res<crate::ui::ScreenState>,
    cam_cfg: Res<crate::camera::GameCamera>,
    player_state: Res<crate::LocalPlayerState>,
    gen_res: Res<crate::WorldGenRes>,
    chunks: Res<crate::terrain::ChunkRegistry>,
    mut build_mode: ResMut<BuildModeState>,
    mut q_ghost: Query<(&mut Transform, &mut Visibility), With<BlueprintGhostMarker>>,
) {
    let p = &player_state.sheet.pos;
    let total_yaw = cam_cfg.yaw + cam_cfg.freelook_yaw;
    let flat_fwd = Vec3::new(-total_yaw.sin(), 0.0, -total_yaw.cos()).normalize_or_zero();
    let dist = (4.5 - cam_cfg.pitch * 3.5).clamp(2.8, 9.0);
    let wx = p.x + flat_fwd.x * dist;
    let wz = p.z + flat_fwd.z * dist;

    let cc = ChunkCoord::from_world(p.face, wx, wz);
    let (lx, lz) = ChunkCoord::local_tile(wx, wz);
    let (tx, tz) = cc.tile_world_center(lx, lz);
    let gy = gen_res.0.sample_ground_height(p.face, tx, tz)
        + chunks
            .deltas
            .get(&cc)
            .map(|d| d.height_offset_at(lx, lz))
            .unwrap_or(0.0);

    build_mode.aim_pos = Vec3::new(tx, gy, tz);
    build_mode.aim_coord = cc;
    build_mode.aim_lx = lx;
    build_mode.aim_lz = lz;

    let Ok((mut tf, mut vis)) = q_ghost.get_single_mut() else {
        return;
    };

    if *screen != crate::ui::ScreenState::Playing || !build_mode.active {
        *vis = Visibility::Hidden;
        return;
    }

    *vis = Visibility::Visible;
    let scale = match build_mode.selected {
        BlueprintTarget::Foundation => Vec3::new(3.2, 0.45, 3.2),
        BlueprintTarget::Wall => Vec3::new(3.2, 2.6, 0.35),
        BlueprintTarget::DoorFrame => Vec3::new(3.2, 2.6, 0.35),
        BlueprintTarget::WindowWall => Vec3::new(3.2, 2.6, 0.35),
        BlueprintTarget::WoodShelf => Vec3::new(1.3, 1.85, 0.48),
        BlueprintTarget::MetalLocker => Vec3::new(1.1, 2.0, 0.58),
        BlueprintTarget::BedFrame => Vec3::new(1.95, 0.68, 1.05),
        BlueprintTarget::WorkTable => Vec3::new(1.35, 0.88, 0.78),
        BlueprintTarget::LanternPost => Vec3::new(0.55, 2.8, 0.55),
        BlueprintTarget::BlackoutShelter => Vec3::new(3.2, 2.4, 3.0),
        BlueprintTarget::VilhaelmiteGenerator => Vec3::new(1.8, 1.6, 1.2),
        BlueprintTarget::AutoMiner => Vec3::new(2.8, 3.0, 2.8),
        BlueprintTarget::OreRefinery => Vec3::new(4.2, 3.6, 3.4),
    };
    tf.translation = Vec3::new(tx, gy + scale.y * 0.5, tz);
    tf.rotation = Quat::from_rotation_y((build_mode.yaw_deg as f32).to_radians());
    tf.scale = scale;
}

/// Prevents the local player capsule from ever clipping through NPCs or remote players.
pub fn enforce_humanoid_separation(
    mut q_local: Query<
        (&mut Transform, &mut LinearVelocity),
        With<crate::LocalPlayerMarker>,
    >,
    q_others: Query<
        &Transform,
        (
            Or<(With<crate::NpcMarker>, With<crate::RemotePlayerMarker>)>,
            Without<crate::LocalPlayerMarker>,
        ),
    >,
) {
    let Ok((mut l_tf, mut l_vel)) = q_local.get_single_mut() else {
        return;
    };
    let min_sep = 0.78f32;
    for o_tf in &q_others {
        if (l_tf.translation.y - o_tf.translation.y).abs() > 1.8 {
            continue;
        }
        let delta = Vec2::new(
            l_tf.translation.x - o_tf.translation.x,
            l_tf.translation.z - o_tf.translation.z,
        );
        let d = delta.length();
        if d < min_sep {
            let push_dir = if d > 0.001 {
                delta / d
            } else {
                Vec2::new(1.0, 0.0)
            };
            let push = min_sep - d;
            l_tf.translation.x += push_dir.x * push;
            l_tf.translation.z += push_dir.y * push;
            let vn = l_vel.x * push_dir.x + l_vel.z * push_dir.y;
            if vn < 0.0 {
                l_vel.x -= push_dir.x * vn;
                l_vel.z -= push_dir.y * vn;
            }
        }
    }
}

pub fn scan_interact_target(
    screen: Res<crate::ui::ScreenState>,
    cam_cfg: Res<crate::camera::GameCamera>,
    movement: Res<MovementState>,
    build_mode: Res<BuildModeState>,
    player_state: Res<crate::LocalPlayerState>,
    world_state: Res<crate::ClientWorldState>,
    gen_res: Res<crate::WorldGenRes>,
    chunks: Res<crate::terrain::ChunkRegistry>,
    q_pieces: Query<(Entity, &GlobalTransform, &crate::terrain::InteriorPieceTag)>,
    q_doors: Query<(Entity, &GlobalTransform, &crate::terrain::HingedDoor)>,
    q_loose: Query<
        (Entity, &GlobalTransform, &crate::deform::DeformableBody),
        Without<crate::terrain::InteriorPieceTag>,
    >,
    mut target: ResMut<InteractTarget>,
) {
    target.kind = None;
    target.prompt.clear();
    target.aim_hit = None;
    target.aim_place = None;

    if *screen != crate::ui::ScreenState::Playing
        || build_mode.active
        || !player_state.sheet.metabolism.alive
    {
        return;
    }

    let p = &player_state.sheet.pos;
    let total_yaw = cam_cfg.yaw + cam_cfg.freelook_yaw;
    let total_pitch = (cam_cfg.pitch + cam_cfg.freelook_pitch).clamp(-1.3, 1.3);
    let eye = Vec3::new(p.x, p.y + cam_cfg.eye_height, p.z);
    let look = Vec3::new(
        -total_yaw.sin() * total_pitch.cos(),
        total_pitch.sin(),
        -total_yaw.cos() * total_pitch.cos(),
    )
    .normalize_or_zero();

    // 1) Ray-march 3D SDF along camera look vector for volumetric digging & mounds
    let ops = crate::terrain::collect_nearby_voxel_ops(&chunks.deltas, p.face, p.x, p.z);
    let mut prev_pt = eye + look * 1.4;
    let mut d = 0.8f32;
    while d <= 6.2 {
        let pt = eye + look * d;
        let (sdf, _) = sample_world_sdf(&gen_res.0, p.face, pt.x, pt.y, pt.z, &ops);
        if sdf <= 0.0 {
            target.aim_hit = Some(pt);
            target.aim_place = Some(prev_pt);
            break;
        }
        prev_pt = pt;
        d += 0.28;
    }

    let mut best_score = f32::MAX;

    // 2) Scan nearby autonomous NPCs
    for npc in &world_state.npcs {
        if npc.pos.face != p.face {
            continue;
        }
        let npos = Vec3::new(npc.pos.x, npc.pos.y + 1.35, npc.pos.z);
        let to = npos - eye;
        let dist = to.length();
        if dist > 4.6 || dist < 0.25 {
            continue;
        }
        let align = look.dot(to / dist);
        if align < 0.65 {
            continue;
        }
        let score = dist - align * 2.0;
        if score < best_score {
            best_score = score;
            target.kind = Some(InteractKind::TalkNpc(npc.id.clone()));
            target.prompt = format!("[F] Talk to {} ({})", npc.name, npc.role.label());
        }
    }

    // 3) Scan structures & props in neighboring chunks
    let center_cc = p.chunk_coord();
    for cc in center_cc.neighbors_radius(1) {
        if let Some(delta) = chunks.deltas.get(&cc) {
            for edit in &delta.edits {
                let (ex, ez) = cc.tile_world_center(edit.lx, edit.lz);
                let ey = gen_res.0.sample_ground_height(cc.face, ex, ez)
                    + delta.height_offset_at(edit.lx, edit.lz)
                    + 1.0;
                let to = Vec3::new(ex, ey, ez) - eye;
                let dist = to.length();
                if dist > 4.6 || dist < 0.2 {
                    continue;
                }
                let align = look.dot(to / dist);
                if align < 0.62 {
                    continue;
                }
                let (ik, prompt) = match &edit.kind {
                    StructureKind::Blueprint {
                        target: bt,
                        added,
                        required,
                        ..
                    } => (
                        InteractKind::BlueprintSite,
                        format!(
                            "[F] Add Material to {} ({}/{})",
                            bt.label(),
                            added,
                            required
                        ),
                    ),
                    StructureKind::AutoMiner {
                        stored_ore,
                        stored_rock,
                        ..
                    } => (
                        InteractKind::AutoMinerRig,
                        format!(
                            "[F] Collect Auto-Miner (Ore: {}, Rock: {})",
                            stored_ore, stored_rock
                        ),
                    ),
                    StructureKind::OreRefinery {
                        stored_ore,
                        stored_metal,
                        ..
                    } => (
                        InteractKind::OreRefineryRig,
                        format!(
                            "[F] Collect Refinery (Metal: {}, Ore: {})",
                            stored_metal, stored_ore
                        ),
                    ),
                    _ => continue,
                };
                let score = dist - align * 1.5;
                if score < best_score {
                    best_score = score;
                    target.kind = Some(ik);
                    target.prompt = prompt;
                    target.coord = cc;
                    target.lx = edit.lx;
                    target.lz = edit.lz;
                }
            }
        }

        let terrain = gen_res.0.generate_chunk(cc);
        let delta_opt = chunks.deltas.get(&cc);
        for prop in &terrain.props {
            let mined = delta_opt
                .map(|d| {
                    d.edits.iter().any(|e| {
                        e.lx == prop.lx
                            && e.lz == prop.lz
                            && matches!(e.kind, StructureKind::MinedVilhaelmite)
                    })
                })
                .unwrap_or(false);
            if mined && prop.kind == PropKind::VilhaelmiteNode {
                continue;
            }
            let (px, pz) = cc.tile_world_center(prop.lx, prop.lz);
            let py = prop.height
                + delta_opt
                    .map(|d| d.height_offset_at(prop.lx, prop.lz))
                    .unwrap_or(0.0)
                + 1.0;
            let to = Vec3::new(px + prop.offset_x, py, pz + prop.offset_z) - eye;
            let dist = to.length();
            if dist > 4.6 || dist < 0.2 {
                continue;
            }
            let align = look.dot(to / dist);
            if align < 0.60 {
                continue;
            }
            let (ik, prompt) = match prop.kind {
                PropKind::WaterPump => (InteractKind::WaterPump, "[F] Drink From Water Pump".into()),
                PropKind::PineTree | PropKind::CypressTree | PropKind::DryTree => {
                    (InteractKind::ForageTree, "[F] Forage Timber / Moss".into())
                }
                PropKind::Boulder => (
                    InteractKind::BreakBoulder,
                    "[F] Chip Stone / Quarry".into(),
                ),
                PropKind::VilhaelmiteNode => (
                    InteractKind::MineVilhaelmite,
                    "[F] Extract Raw Vilhaelmite".into(),
                ),
                PropKind::OldHouse
                | PropKind::EuroTenement
                | PropKind::BrutalistBlock
                | PropKind::AsterholmVilla
                | PropKind::SlumShanty
                | PropKind::FornFemChurch
                | PropKind::VegabBarracks => (
                    InteractKind::ScavengeHouse,
                    "[F] Scavenge Building / Rig".into(),
                ),
                PropKind::Streetlamp
                | PropKind::RoadSign
                | PropKind::TtvTower
                | PropKind::RailTrackSegment
                | PropKind::VegabTrainCar
                | PropKind::MiningDerrick
                | PropKind::CableCarPylon
                | PropKind::PowerPole => continue,
            };
            let score = dist - align * 1.5 + if ik == InteractKind::ScavengeHouse { 1.4 } else { 0.0 };
            if score < best_score {
                best_score = score;
                target.kind = Some(ik);
                target.prompt = prompt;
                target.coord = cc;
                target.lx = prop.lx;
                target.lz = prop.lz;
            }
        }
    }

    // 3b) Scan modular walk-in interior panels & furniture
    for (ent, gtf, tag) in &q_pieces {
        if tag.kind.is_structural_floor() {
            continue;
        }
        let to = gtf.translation() - eye;
        let dist = to.length();
        if dist > 3.2 || dist < 0.2 {
            continue;
        }
        let align = look.dot(to / dist);
        if align < 0.68 {
            continue;
        }
        let score = dist - align * 1.45;
        if score < best_score {
            best_score = score;
            let lbl = tag.kind.label();
            target.kind = Some(InteractKind::InteriorPiece {
                coord: tag.coord,
                piece_id: tag.piece_id,
                kind: tag.kind,
                entity: ent,
            });
            target.coord = tag.coord;
            target.prompt = if tag.kind.is_interactable() {
                format!("[F] Use/Search {lbl}  |  [V] Dismantle  |  [LMB] Smash/Dent")
            } else {
                format!("[V] Dismantle {lbl}  |  [LMB] Smash/Dent {lbl}")
            };
        }
    }

    // 3b-ii) Scan hinged doors on DoorFrames
    for (ent, gtf, door) in &q_doors {
        let door_center = gtf.translation() + gtf.rotation() * Vec3::new(0.60, 0.0, 0.0);
        let to = door_center - eye;
        let dist = to.length();
        if dist > 3.1 || dist < 0.2 {
            continue;
        }
        let align = look.dot(to / dist);
        if align < 0.65 {
            continue;
        }
        let score = dist - align * 1.65;
        if score < best_score {
            best_score = score;
            target.kind = Some(InteractKind::HingedDoor {
                entity: ent,
                open: door.open,
            });
            target.prompt = if door.open {
                "[F] Close Door".into()
            } else {
                "[F] Open Door".into()
            };
        }
    }

    // 3c) Scan loose physical crates, tossed items & collapsed rubble bays
    for (ent, gtf, body) in &q_loose {
        let to = gtf.translation() - eye;
        let dist = to.length();
        if dist > 4.2 || dist < 0.25 {
            continue;
        }
        let align = look.dot(to / dist);
        if align < 0.70 {
            continue;
        }
        let score = dist - align * 1.55;
        if score < best_score {
            best_score = score;
            if let Some(item) = body.pickup_item {
                target.kind = Some(InteractKind::PickupItem { entity: ent, item });
                target.prompt = format!("[F] Pick Up {}  |  [LMB] Smash", item.label());
            } else {
                target.kind = Some(InteractKind::LooseDeformable {
                    entity: ent,
                    label: body.material.label(),
                });
                target.prompt = format!("[LMB] Smash / Dent {}", body.material.label());
            }
        }
    }

    // 4) 3D Voxel Digging / Earthwork prompt when looking at terrain with Tool equipped
    if target.kind.is_none() && movement.active_slot == 0 && target.aim_hit.is_some() {
        target.kind = Some(InteractKind::DigGround);
        target.prompt = "[LMB] Carve Tunnel / Pit  |  [Shift+LMB] Pack Earth Mound".into();
    }
}

pub fn mark_chunk_and_border_dirty(
    chunks: &mut crate::terrain::ChunkRegistry,
    face: Face,
    wx: f32,
    wz: f32,
) {
    let cc = ChunkCoord::from_world(face, wx, wz);
    for n in cc.neighbors_radius(1) {
        chunks.dirty.insert(n);
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct InteractGate<'w> {
    pub screen: Res<'w, crate::ui::ScreenState>,
    pub cursor_locked: Res<'w, crate::camera::CursorLocked>,
    pub ui_block: Res<'w, crate::ui::UiInputCaptured>,
    pub offline_npcs: ResMut<'w, crate::OfflineNpcs>,
    pub scavenged: ResMut<'w, ScavengedPieces>,
    pub assets: Res<'w, crate::models::ModelAssets>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct DeformToolCtx<'w, 's> {
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub shake: ResMut<'w, crate::camera::CameraShake>,
    pub ev_vfx: EventWriter<'w, crate::vfx::VfxBurstEvent>,
    pub ev_audio: EventWriter<'w, crate::audio::AudioEvent>,
    pub q_doors: Query<'w, 's, &'static mut crate::terrain::HingedDoor>,
    pub q_deform: Query<
        'w,
        's,
        (
            &'static GlobalTransform,
            &'static Mesh3d,
            &'static MeshMaterial3d<StandardMaterial>,
            &'static mut crate::deform::DeformableBody,
            Option<&'static RigidBody>,
        ),
    >,
}

pub fn handle_contextual_interact(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    gate: InteractGate,
    cam_cfg: Res<crate::camera::GameCamera>,
    gen_res: Res<crate::WorldGenRes>,
    mut ui: ResMut<crate::ui::UiState>,
    mut movement: ResMut<MovementState>,
    mut build_mode: ResMut<BuildModeState>,
    target: Res<InteractTarget>,
    mut net: NonSendMut<crate::net::NetClient>,
    mut player_state: ResMut<crate::LocalPlayerState>,
    mut chunks: ResMut<crate::terrain::ChunkRegistry>,
    mut logs: ResMut<crate::ui::TerminalLog>,
    mut deform_ctx: DeformToolCtx,
) {
    if *gate.screen != crate::ui::ScreenState::Playing
        || !gate.cursor_locked.0
        || gate.ui_block.keyboard
        || gate.ui_block.pointer
        || !player_state.sheet.metabolism.alive
    {
        return;
    }
    let mut gate = gate;

    if build_mode.active {
        if keys.just_pressed(KeyCode::KeyR) {
            let all = BlueprintTarget::all();
            let pos = all.iter().position(|x| *x == build_mode.selected).unwrap_or(0);
            build_mode.selected = all[(pos + 1) % all.len()];
            logs.push(format!("Blueprint: {}", build_mode.selected.label()));
        }
        if mouse_buttons.just_pressed(MouseButton::Right) {
            build_mode.active = false;
            logs.push("Exited Build Mode.".into());
            return;
        }
        if mouse_buttons.just_pressed(MouseButton::Left) {
            let kind = StructureKind::Blueprint {
                target: build_mode.selected,
                added: 0,
                required: build_mode.selected.materials_needed(),
                yaw_deg: build_mode.yaw_deg,
            };
            let cc = build_mode.aim_coord;
            let lx = build_mode.aim_lx;
            let lz = build_mode.aim_lz;
            if net.connected {
                net.send(&ClientMsg::PlaceEdit { coord: cc, lx, lz, kind });
            } else {
                let entry = chunks
                    .deltas
                    .entry(cc)
                    .or_insert_with(|| ChunkDelta::empty(cc));
                match apply_edit(
                    entry,
                    ChunkEdit {
                        lx,
                        lz,
                        kind,
                        author: player_state.sheet.name.clone(),
                    },
                ) {
                    Ok(_) => {
                        chunks.dirty.insert(cc);
                        logs.push(format!(
                            "Placed {} blueprint. Press [F] with materials to build.",
                            build_mode.selected.label()
                        ));
                    }
                    Err(e) => logs.push(e),
                }
            }
            build_mode.active = false;
        }
        return;
    }

    if keys.just_pressed(KeyCode::KeyF) {
        if let Some(ref kind) = target.kind {
            match kind {
                InteractKind::TalkNpc(npc_id) => {
                    ui.active_npc_id = Some(npc_id.clone());
                    ui.dialogue_log.clear();
                    ui.npc_mood = crate::faces::NpcMood::Neutral;
                    ui.npc_talk_timer = 1.6;
                    if net.connected {
                        net.send(&ClientMsg::EngageNpc {
                            npc_id: npc_id.clone(),
                        });
                    } else {
                        let p = player_state.sheet.pos;
                        engage_npc(&mut gate.offline_npcs.0, npc_id, p.x, p.z);
                    }
                    return;
                }
                InteractKind::InteriorPiece {
                    piece_id,
                    kind: pk,
                    ..
                } => {
                    match pk {
                        InteriorPieceKind::BedFrame => {
                            player_state.sheet.metabolism.stamina_pct =
                                (player_state.sheet.metabolism.stamina_pct + 25.0).min(100.0);
                            logs.push("Rested on bed frame (+25% stamina).".into());
                        }
                        InteriorPieceKind::StoveHeater => {
                            player_state.sheet.metabolism.core_temp_c =
                                (player_state.sheet.metabolism.core_temp_c + 0.6).min(37.2);
                            logs.push("Warmed hands by the iron stove.".into());
                        }
                        InteriorPieceKind::WoodShelf
                        | InteriorPieceKind::MetalLocker
                        | InteriorPieceKind::KitchenCounter
                        | InteriorPieceKind::WorkTable => {
                            if gate.scavenged.0.contains(piece_id) {
                                logs.push(format!("{} is already picked clean.", pk.label()));
                            } else {
                                gate.scavenged.0.insert(*piece_id);
                                let loot = if *piece_id % 7 == 0 {
                                    ItemKind::RegionalMap
                                } else {
                                    match *piece_id % 5 {
                                        0 => ItemKind::Cloth,
                                        1 => ItemKind::CleanWater,
                                        2 => ItemKind::CannedRation,
                                        3 => ItemKind::ScrapMetal,
                                        _ => ItemKind::GlassVial,
                                    }
                                };
                                match player_state.sheet.inventory.add_item(loot, 1) {
                                    Ok(()) => logs.push(format!(
                                        "Searched {} and found 1x {}.",
                                        pk.label(),
                                        loot.label()
                                    )),
                                    Err(e) => logs.push(e),
                                }
                            }
                        }
                        _ => {}
                    }
                    return;
                }
                InteractKind::BlueprintSite
                | InteractKind::AutoMinerRig
                | InteractKind::OreRefineryRig => {
                    if net.connected {
                        net.send(&ClientMsg::InteractStructure {
                            coord: target.coord,
                            lx: target.lx,
                            lz: target.lz,
                        });
                    } else if let Some(delta) = chunks.deltas.get_mut(&target.coord) {
                        match advance_blueprint_or_collect(
                            delta,
                            target.lx,
                            target.lz,
                            &mut player_state.sheet.inventory,
                        ) {
                            Ok((_, msg)) => {
                                chunks.dirty.insert(target.coord);
                                logs.push(msg);
                            }
                            Err(e) => logs.push(e),
                        }
                    }
                }
                InteractKind::MineVilhaelmite => {
                    movement.swing_anim = 1.0;
                    if net.connected {
                        net.send(&ClientMsg::MineVilhaelmite {
                            coord: target.coord,
                            lx: target.lx,
                            lz: target.lz,
                        });
                    } else {
                        let entry = chunks
                            .deltas
                            .entry(target.coord)
                            .or_insert_with(|| ChunkDelta::empty(target.coord));
                        match apply_edit(
                            entry,
                            ChunkEdit {
                                lx: target.lx,
                                lz: target.lz,
                                kind: StructureKind::MinedVilhaelmite,
                                author: player_state.sheet.name.clone(),
                            },
                        ) {
                            Ok(_) => {
                                let _ = player_state
                                    .sheet
                                    .inventory
                                    .add_item(ItemKind::RawVilhaelmite, 1);
                                player_state.sheet.metabolism.radiation_msv += 6.0;
                                chunks.dirty.insert(target.coord);
                                logs.push("Extracted 1x Raw Vilhaelmite.".into());
                            }
                            Err(e) => logs.push(e),
                        }
                    }
                }
                InteractKind::WaterPump => {
                    if net.connected {
                        net.send(&ClientMsg::GatherNearby);
                    } else {
                        player_state.sheet.metabolism.water_ml =
                            (player_state.sheet.metabolism.water_ml + 420.0).min(4500.0);
                        let _ = player_state.sheet.inventory.add_item(ItemKind::CleanWater, 1);
                        logs.push("Drank from rusted pump and filled 1x Clean Water.".into());
                    }
                }
                InteractKind::ForageTree | InteractKind::ScavengeHouse => {
                    if net.connected {
                        net.send(&ClientMsg::GatherNearby);
                    } else {
                        let item = match kind {
                            InteractKind::ForageTree => ItemKind::Timber,
                            _ => ItemKind::ScrapMetal,
                        };
                        match player_state.sheet.inventory.add_item(item, 1) {
                            Ok(()) => logs.push(format!("Recovered 1x {}.", item.label())),
                            Err(e) => logs.push(e),
                        }
                    }
                }
                InteractKind::BreakBoulder => {
                    movement.swing_anim = 1.0;
                    if net.connected {
                        net.send(&ClientMsg::GatherNearby);
                    } else {
                        match player_state.sheet.inventory.add_item(ItemKind::ScrapRock, 1) {
                            Ok(()) => logs.push("Chipped 1x Scrap Rock.".into()),
                            Err(e) => logs.push(e),
                        }
                    }
                }
                InteractKind::PickupItem { entity, item } => {
                    match player_state.sheet.inventory.add_item(*item, 1) {
                        Ok(()) => {
                            commands.entity(*entity).despawn_recursive();
                            logs.push(format!("Picked up 1x {}.", item.label()));
                        }
                        Err(e) => logs.push(e),
                    }
                    return;
                }
                InteractKind::HingedDoor { entity, .. } => {
                    if let Ok(mut door) = deform_ctx.q_doors.get_mut(*entity) {
                        door.open = !door.open;
                        door.target_angle = if door.open { 1.65 } else { 0.0 };
                        deform_ctx
                            .ev_audio
                            .send(crate::audio::AudioEvent(crate::audio::AudioKind::DoorCreak));
                        logs.push(if door.open {
                            "Opened door.".into()
                        } else {
                            "Closed door.".into()
                        });
                    }
                    return;
                }
                InteractKind::LooseDeformable { .. } | InteractKind::DigGround => {
                    movement.swing_anim = 1.0;
                }
            }
        }
    }

    if keys.just_pressed(KeyCode::KeyV) {
        if let Some(InteractKind::InteriorPiece {
            coord,
            piece_id,
            kind,
            entity,
        }) = target.kind
        {
            if !kind.is_structural_floor() {
                movement.swing_anim = 1.0;
                if net.connected {
                    net.send(&ClientMsg::DeconstructPiece {
                        coord,
                        piece_id,
                        piece_label: kind.label().to_string(),
                    });
                } else {
                    let entry = chunks
                        .deltas
                        .entry(coord)
                        .or_insert_with(|| ChunkDelta::empty(coord));
                    match deconstruct_interior_piece(
                        entry,
                        piece_id,
                        kind.label(),
                        &mut player_state.sheet.inventory,
                    ) {
                        Ok(msg) => {
                            commands.entity(entity).despawn_recursive();
                            logs.push(msg);
                        }
                        Err(e) => logs.push(e),
                    }
                }
                return;
            }
        }
    }

    if mouse_buttons.just_pressed(MouseButton::Left) {
        match movement.active_slot {
            0 => {
                movement.swing_anim = 1.0;
                if matches!(target.kind, Some(InteractKind::MineVilhaelmite)) {
                    if net.connected {
                        net.send(&ClientMsg::MineVilhaelmite {
                            coord: target.coord,
                            lx: target.lx,
                            lz: target.lz,
                        });
                    } else {
                        let entry = chunks
                            .deltas
                            .entry(target.coord)
                            .or_insert_with(|| ChunkDelta::empty(target.coord));
                        if apply_edit(
                            entry,
                            ChunkEdit {
                                lx: target.lx,
                                lz: target.lz,
                                kind: StructureKind::MinedVilhaelmite,
                                author: player_state.sheet.name.clone(),
                            },
                        )
                        .is_ok()
                        {
                            let _ = player_state
                                .sheet
                                .inventory
                                .add_item(ItemKind::RawVilhaelmite, 1);
                            player_state.sheet.metabolism.radiation_msv += 6.0;
                            chunks.dirty.insert(target.coord);
                            logs.push("Extracted 1x Raw Vilhaelmite.".into());
                        }
                    }
                } else if let Some(
                    InteractKind::InteriorPiece { entity, .. }
                    | InteractKind::PickupItem { entity, .. }
                    | InteractKind::LooseDeformable { entity, .. },
                ) = target.kind
                {
                    let total_yaw = cam_cfg.yaw + cam_cfg.freelook_yaw;
                    let total_pitch = (cam_cfg.pitch + cam_cfg.freelook_pitch).clamp(-1.3, 1.3);
                    let look = Vec3::new(
                        -total_yaw.sin() * total_pitch.cos(),
                        total_pitch.sin(),
                        -total_yaw.cos() * total_pitch.cos(),
                    )
                    .normalize_or_zero();
                    let p = player_state.sheet.pos;
                    let hit_pt = Vec3::new(p.x, p.y + cam_cfg.eye_height, p.z) + look * 1.9;
                    if let Ok((gtf, mesh_h, mat_h, mut body, rb_opt)) =
                        deform_ctx.q_deform.get_mut(entity)
                    {
                        let is_static = matches!(rb_opt, Some(RigidBody::Static));
                        let (broke, msg) = crate::deform::strike_deformable_entity(
                            &mut commands,
                            &mut deform_ctx.meshes,
                            &mut deform_ctx.shake,
                            &mut deform_ctx.ev_vfx,
                            &mut deform_ctx.ev_audio,
                            entity,
                            hit_pt,
                            look,
                            gtf,
                            &mesh_h.0,
                            &mat_h.0,
                            &mut body,
                            is_static,
                        );
                        if broke && is_static {
                            commands.entity(entity).remove::<crate::terrain::InteriorPieceTag>();
                        }
                        logs.push(msg.to_string());
                    }
                } else {
                    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                    let pt = if shift {
                        target.aim_place.or(target.aim_hit).unwrap_or(build_mode.aim_pos)
                    } else {
                        target.aim_hit.unwrap_or(build_mode.aim_pos)
                    };
                    let op = VoxelOp {
                        x: pt.x,
                        y: pt.y,
                        z: pt.z,
                        radius: 1.65,
                        strength: if shift { 1.0 } else { -1.0 },
                    };
                    let face = player_state.sheet.pos.face;
                    let cc = ChunkCoord::from_world(face, op.x, op.z);
                    deform_ctx
                        .ev_audio
                        .send(crate::audio::AudioEvent(crate::audio::AudioKind::ToolHit));
                    deform_ctx.ev_vfx.send(crate::vfx::VfxBurstEvent {
                        pos: pt,
                        normal: Vec3::Y,
                        kind: crate::vfx::VfxKind::Dust,
                        count: 7,
                    });
                    deform_ctx.shake.add_trauma(0.14);

                    if net.connected {
                        net.send(&ClientMsg::VoxelEdit { coord: cc, op });
                    }
                    let entry = chunks
                        .deltas
                        .entry(cc)
                        .or_insert_with(|| ChunkDelta::empty(cc));
                    if let Ok((loot, rad, msg)) = apply_voxel_op(entry, op, &gen_res.0) {
                        if !net.connected {
                            for (k, q) in loot {
                                let _ = player_state.sheet.inventory.add_item(k, q);
                            }
                            player_state.sheet.metabolism.radiation_msv += rad;
                            logs.push(msg);
                        }
                        mark_chunk_and_border_dirty(&mut chunks, face, op.x, op.z);
                    }
                }
            }
            1 => {
                if net.connected {
                    net.send(&ClientMsg::UseItem {
                        item: ItemKind::CleanWater,
                    });
                } else {
                    match use_item(&mut player_state.sheet, ItemKind::CleanWater) {
                        Ok(ls) => {
                            for l in ls {
                                logs.push(l);
                            }
                        }
                        Err(e) => logs.push(e),
                    }
                }
            }
            2 => {
                let item = if player_state.sheet.inventory.count(ItemKind::NoodleSoup) > 0 {
                    ItemKind::NoodleSoup
                } else {
                    ItemKind::CannedRation
                };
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
            3 => {
                spawn_flare_from_player(
                    &mut commands,
                    &cam_cfg,
                    &gate.assets,
                    &player_state.sheet.pos,
                    &mut logs,
                );
            }
            _ => {
                movement.lantern_on = !movement.lantern_on;
            }
        }
    }
}

/// `[T]` tosses a real deformable physical item or timber test crate along the look ray.
pub fn handle_physical_toss(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<crate::ui::ScreenState>,
    cursor_locked: Res<crate::camera::CursorLocked>,
    ui_block: Res<crate::ui::UiInputCaptured>,
    cam_cfg: Res<crate::camera::GameCamera>,
    assets: Res<crate::models::ModelAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut player_state: ResMut<crate::LocalPlayerState>,
    mut logs: ResMut<crate::ui::TerminalLog>,
) {
    if *screen != crate::ui::ScreenState::Playing
        || !cursor_locked.0
        || ui_block.keyboard
        || !player_state.sheet.metabolism.alive
        || !keys.just_pressed(KeyCode::KeyT)
    {
        return;
    }

    let candidate = [
        ItemKind::RawVilhaelmite,
        ItemKind::ScrapMetal,
        ItemKind::Timber,
        ItemKind::CleanWater,
    ]
    .into_iter()
    .find(|k| player_state.sheet.inventory.consume_item(*k, 1));

    let total_yaw = cam_cfg.yaw + cam_cfg.freelook_yaw;
    let total_pitch = (cam_cfg.pitch + cam_cfg.freelook_pitch + 0.14).clamp(-1.0, 1.2);
    let forward = Vec3::new(
        -total_yaw.sin() * total_pitch.cos(),
        total_pitch.sin(),
        -total_yaw.cos() * total_pitch.cos(),
    )
    .normalize_or_zero();
    let p = player_state.sheet.pos;
    let spawn_pos = Vec3::new(p.x, p.y + cam_cfg.eye_height, p.z) + forward * 1.1;
    let throw_vel = forward * 11.5 + Vec3::Y * 2.2;

    crate::deform::spawn_tossed_physical_item(
        &mut commands,
        &mut meshes,
        &assets,
        spawn_pos,
        throw_vel,
        candidate,
    );
    logs.push(match candidate {
        Some(item) => format!("Tossed physical {} ([F] retrieve, [LMB] smash).", item.label()),
        None => "Tossed deformable timber crate ([LMB] smash).".to_string(),
    });
}
