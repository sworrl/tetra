use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, PrimaryWindow};
use tetra_core::sample_tetra_gravity;
use tetra_worldgen::sample_world_sdf;

#[derive(Resource, Default)]
pub struct CameraShake {
    pub trauma: f32,
    pub smoothed_pos: Option<Vec3>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct CameraReadCtx<'w> {
    pub screen: Res<'w, crate::ui::ScreenState>,
    pub ui_block: Res<'w, crate::ui::UiInputCaptured>,
    pub cursor_locked: Res<'w, CursorLocked>,
    pub ctrl: Res<'w, ControlSettings>,
    pub movement: Res<'w, crate::physics::MovementState>,
    pub build_mode: Res<'w, crate::physics::BuildModeState>,
}

impl CameraShake {
    pub fn add_trauma(&mut self, amount: f32) {
        self.trauma = (self.trauma + amount).clamp(0.0, 1.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    ThirdPerson,
    FirstPerson,
}

#[derive(Resource)]
pub struct ControlSettings {
    pub mouse_sensitivity: f32,
    pub invert_y: bool,
    pub invert_scroll_pace: bool,
    pub fov_deg: f32,
}

impl Default for ControlSettings {
    fn default() -> Self {
        Self {
            mouse_sensitivity: 0.0024,
            invert_y: false,
            invert_scroll_pace: false,
            fov_deg: 72.0,
        }
    }
}

#[derive(Resource, Default)]
pub struct CursorLocked(pub bool);

#[derive(Resource)]
pub struct GameCamera {
    pub mode: CameraMode,
    pub yaw: f32,
    pub pitch: f32,
    pub freelook_yaw: f32,
    pub freelook_pitch: f32,
    pub lean: f32,
    pub distance: f32,
    pub shoulder_offset: f32,
    pub focus_zoom: f32,
    pub eye_height: f32,
    pub title_orbit: f32,
}

impl Default for GameCamera {
    fn default() -> Self {
        Self {
            mode: CameraMode::ThirdPerson,
            yaw: std::f32::consts::FRAC_PI_4,
            pitch: -0.12,
            freelook_yaw: 0.0,
            freelook_pitch: 0.0,
            lean: 0.0,
            distance: 3.4,
            shoulder_offset: 0.46,
            focus_zoom: 0.0,
            eye_height: 1.62,
            title_orbit: 0.0,
        }
    }
}

pub fn manage_cursor_lock(
    screen: Res<crate::ui::ScreenState>,
    ui: Res<crate::ui::UiState>,
    player_state: Res<crate::LocalPlayerState>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut cursor_locked: ResMut<CursorLocked>,
    mut q_win: Query<&mut Window, With<PrimaryWindow>>,
) {
    let Ok(mut win) = q_win.get_single_mut() else {
        return;
    };

    let want_lock = *screen == crate::ui::ScreenState::Playing
        && !ui.panel_open
        && ui.active_npc_id.is_none()
        && player_state.sheet.metabolism.alive
        && win.focused;

    if want_lock {
        let should_engage = !cursor_locked.0
            || mouse_buttons.just_pressed(MouseButton::Left)
            || win.cursor_options.grab_mode != CursorGrabMode::Locked;
        if should_engage {
            win.cursor_options.grab_mode = CursorGrabMode::Locked;
            win.cursor_options.visible = false;
            cursor_locked.0 = true;
        }
    } else if cursor_locked.0 || win.cursor_options.grab_mode != CursorGrabMode::None {
        win.cursor_options.grab_mode = CursorGrabMode::None;
        win.cursor_options.visible = true;
        cursor_locked.0 = false;
    }
}

pub fn update_camera(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    ctx: CameraReadCtx,
    chunks: Res<crate::terrain::ChunkRegistry>,
    spatial_query: SpatialQuery,
    mut shake: ResMut<CameraShake>,
    mut cam_cfg: ResMut<GameCamera>,
    mut q_cam: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
    q_player_ent: Query<Entity, With<crate::LocalPlayerMarker>>,
    player_state: Res<crate::LocalPlayerState>,
    gen_res: Res<crate::WorldGenRes>,
) {
    let dt = time.delta_secs();

    if matches!(
        *ctx.screen,
        crate::ui::ScreenState::Title | crate::ui::ScreenState::Intake
    ) {
        mouse_motion.clear();
        wheel.clear();
        cam_cfg.title_orbit += dt * 0.08;
        let p = &player_state.sheet.pos;
        let center = Vec3::new(p.x, p.y + 1.4, p.z);
        let r = 8.5;
        let cx = center.x + cam_cfg.title_orbit.cos() * r;
        let cz = center.z + cam_cfg.title_orbit.sin() * r;
        let cy = gen_res
            .0
            .sample_ground_height(p.face, cx, cz)
            .max(p.y)
            + 2.4;

        if let Ok((mut tf, _)) = q_cam.get_single_mut() {
            tf.translation = Vec3::new(cx, cy, cz);
            tf.look_at(center + Vec3::new(0.0, 0.8, 0.0), Vec3::Y);
        }
        return;
    }

    if *ctx.screen != crate::ui::ScreenState::Playing || ctx.ui_block.keyboard {
        mouse_motion.clear();
        wheel.clear();
    } else {
        if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::F5) {
            cam_cfg.mode = match cam_cfg.mode {
                CameraMode::ThirdPerson => CameraMode::FirstPerson,
                CameraMode::FirstPerson => CameraMode::ThirdPerson,
            };
        }

        if ctx.cursor_locked.0 {
            let mut dx = 0.0f32;
            let mut dy = 0.0f32;
            for ev in mouse_motion.read() {
                dx += ev.delta.x;
                dy += ev.delta.y;
            }
            let y_sign = if ctx.ctrl.invert_y { 1.0 } else { -1.0 };
            if keys.pressed(KeyCode::AltLeft) {
                cam_cfg.freelook_yaw =
                    (cam_cfg.freelook_yaw - dx * ctx.ctrl.mouse_sensitivity).clamp(-1.85, 1.85);
                cam_cfg.freelook_pitch = (cam_cfg.freelook_pitch
                    + dy * ctx.ctrl.mouse_sensitivity * y_sign)
                    .clamp(-1.15, 1.15);
            } else {
                cam_cfg.yaw -= dx * ctx.ctrl.mouse_sensitivity;
                cam_cfg.pitch =
                    (cam_cfg.pitch + dy * ctx.ctrl.mouse_sensitivity * y_sign).clamp(-1.28, 1.25);
            }
        } else {
            mouse_motion.clear();
        }

        if !keys.pressed(KeyCode::AltLeft) {
            let decay = (dt * 12.0).min(1.0);
            cam_cfg.freelook_yaw += (0.0 - cam_cfg.freelook_yaw) * decay;
            cam_cfg.freelook_pitch += (0.0 - cam_cfg.freelook_pitch) * decay;
        }

        let target_lean = if keys.pressed(KeyCode::KeyQ) {
            -1.0
        } else if keys.pressed(KeyCode::KeyE) {
            1.0
        } else {
            0.0
        };
        cam_cfg.lean += (target_lean - cam_cfg.lean) * (dt * 10.0).min(1.0);

        let target_focus = if mouse_buttons.pressed(MouseButton::Right)
            && ctx.cursor_locked.0
            && !ctx.build_mode.active
        {
            1.0
        } else {
            0.0
        };
        cam_cfg.focus_zoom += (target_focus - cam_cfg.focus_zoom) * (dt * 10.0).min(1.0);
    }

    wheel.clear();

    let target_eye_h = match ctx.movement.stance {
        crate::physics::Stance::Standing => 1.62,
        crate::physics::Stance::Crouching => 1.08,
        crate::physics::Stance::Prone => 0.42,
    };
    cam_cfg.eye_height += (target_eye_h - cam_cfg.eye_height) * (dt * 12.0).min(1.0);

    let total_yaw = cam_cfg.yaw + cam_cfg.freelook_yaw;
    let total_pitch = (cam_cfg.pitch + cam_cfg.freelook_pitch).clamp(-1.32, 1.32);

    let look_dir = Vec3::new(
        -total_yaw.sin() * total_pitch.cos(),
        total_pitch.sin(),
        -total_yaw.cos() * total_pitch.cos(),
    )
    .normalize_or_zero();

    let cam_right = Vec3::new(total_yaw.cos(), 0.0, -total_yaw.sin()).normalize_or_zero();

    // True warped tetrahedral gravity horizon: blend camera up toward opposite core-gravity vector
    let p = &player_state.sheet.pos;
    let g = sample_tetra_gravity(p.face, p.x, p.z);
    let core_up = (-Vec3::from_array(g.gravity_dir)).normalize_or_zero();
    let warp_blend = (g.apparent_slope_deg / 58.0).clamp(0.0, 1.0) * 0.62;
    let world_up = Vec3::Y.lerp(core_up, warp_blend).normalize_or_zero();

    let eye = Vec3::new(p.x, p.y + cam_cfg.eye_height, p.z) + cam_right * (cam_cfg.lean * 0.38);

    if let Ok((mut tf, mut proj)) = q_cam.get_single_mut() {
        if let Projection::Perspective(ref mut persp) = *proj {
            let base_fov = ctx.ctrl.fov_deg.clamp(55.0, 100.0).to_radians();
            let zoom_fov = 46.0_f32.to_radians();
            persp.fov = base_fov + (zoom_fov - base_fov) * cam_cfg.focus_zoom;
        }

        let desired_pos = match cam_cfg.mode {
            CameraMode::FirstPerson => eye,
            CameraMode::ThirdPerson => {
                let raw = eye + cam_right * cam_cfg.shoulder_offset - look_dir * cam_cfg.distance;
                let mut collided = raw;
                let arm_vec = raw - eye;
                let arm_len = arm_vec.length();
                if arm_len > 0.25 {
                    if let Ok(arm_dir) = Dir3::new(arm_vec / arm_len) {
                        let filter = if let Ok(p_ent) = q_player_ent.get_single() {
                            SpatialQueryFilter::from_excluded_entities([p_ent])
                        } else {
                            SpatialQueryFilter::default()
                        };
                        if let Some(hit) = spatial_query.cast_ray(eye, arm_dir, arm_len, true, &filter) {
                            let safe_d = (hit.distance - 0.28).clamp(0.45, arm_len);
                            collided = eye + *arm_dir * safe_d;
                        }
                    }
                }
                let ops =
                    crate::terrain::collect_nearby_voxel_ops(&chunks.deltas, p.face, collided.x, collided.z);
                let (sdf_cam, _) =
                    sample_world_sdf(&gen_res.0, p.face, collided.x, collided.y, collided.z, &ops);
                if sdf_cam < 0.35 {
                    collided + Vec3::Y * (0.35 - sdf_cam)
                } else {
                    collided
                }
            }
        };

        let target_pos = if matches!(cam_cfg.mode, CameraMode::ThirdPerson) {
            let prev = shake.smoothed_pos.unwrap_or(desired_pos);
            let next = if prev.distance_squared(desired_pos) > 36.0 {
                desired_pos
            } else {
                prev.lerp(desired_pos, (dt * 22.0).clamp(0.15, 1.0))
            };
            shake.smoothed_pos = Some(next);
            next
        } else {
            shake.smoothed_pos = Some(desired_pos);
            desired_pos
        };

        shake.trauma = (shake.trauma - dt * 2.4).max(0.0);
        let shake_amp = shake.trauma * shake.trauma * 0.14;
        let t_sec = time.elapsed_secs();
        let shake_off = if shake_amp > 0.0005 {
            Vec3::new(
                (t_sec * 47.0).sin() * shake_amp,
                (t_sec * 61.0).cos() * shake_amp * 0.8,
                (t_sec * 39.0).sin() * shake_amp,
            )
        } else {
            Vec3::ZERO
        };

        tf.translation = target_pos + shake_off;
        tf.look_at(target_pos + look_dir * 8.0, world_up);
        tf.rotate_local_z(-cam_cfg.lean * 0.095);
    }
}
