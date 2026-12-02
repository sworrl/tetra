use bevy::prelude::*;
use tetra_core::{Season, WeatherKind};

#[cfg(not(target_arch = "wasm32"))]
use bevy::{
    core_pipeline::bloom::Bloom,
    pbr::{
        FogVolume, ScreenSpaceAmbientOcclusion, ScreenSpaceReflections, VolumetricFog,
        VolumetricLight,
    },
};

#[derive(Resource)]
pub struct GraphicsSettings {
    pub volumetrics: bool,
    pub ssr: bool,
    pub ssao: bool,
    pub bloom: bool,
    pub shadows: bool,
    pub dirty: bool,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            volumetrics: true,
            ssr: true,
            ssao: true,
            bloom: true,
            shadows: true,
            dirty: false,
        }
    }
}

#[derive(Component)]
pub struct WeatherParticle {
    pub offset: Vec3,
    pub speed: f32,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Component)]
pub struct PlayerFogVolume;

pub fn spawn_weather_particles(
    mut commands: Commands,
    assets: Res<crate::models::ModelAssets>,
) {
    let mat = assets.precip_mat.clone();
    for i in 0..84 {
        let fx = ((i * 37 % 60) as f32) - 30.0;
        let fy = (i * 19 % 18) as f32;
        let fz = ((i * 53 % 60) as f32) - 30.0;
        commands.spawn((
            WeatherParticle {
                offset: Vec3::new(fx, fy, fz),
                speed: 8.0 + (i % 5) as f32 * 1.6,
            },
            Mesh3d(assets.unit_cube.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(fx, fy, fz).with_scale(Vec3::new(0.024, 0.42, 0.024)),
            Visibility::Hidden,
        ));
    }

    #[cfg(not(target_arch = "wasm32"))]
    commands.spawn((
        PlayerFogVolume,
        FogVolume {
            fog_color: Color::srgb(0.24, 0.27, 0.30),
            density_factor: 0.022,
            ..default()
        },
        Transform::from_xyz(0.0, 12.0, 0.0).with_scale(Vec3::new(150.0, 56.0, 150.0)),
    ));
}

pub fn sync_clunk_lights(
    world_state: Res<crate::ClientWorldState>,
    assets: Res<crate::models::ModelAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut q_clunk_lamps: Query<&mut SpotLight, With<crate::terrain::ClunkLight>>,
    mut q_clunk_beams: Query<
        &mut Visibility,
        (With<crate::terrain::ClunkLampBeam>, Without<WeatherParticle>),
    >,
) {
    let lights_energized =
        world_state.clock.season() == Season::Morker && world_state.clock.clunk_lights_on();
    for mut spot in &mut q_clunk_lamps {
        spot.intensity = if lights_energized { 280_000.0 } else { 0.0 };
    }
    for mut beam_vis in &mut q_clunk_beams {
        *beam_vis = if lights_energized {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Some(win_mat) = materials.get_mut(&assets.window_glow_mat) {
        if lights_energized {
            win_mat.emissive = LinearRgba::new(1.5, 1.05, 0.48, 1.0);
        } else {
            win_mat.emissive = LinearRgba::BLACK;
        }
    }
}

pub fn update_lighting_and_weather(
    time: Res<Time>,
    world_state: Res<crate::ClientWorldState>,
    player_state: Res<crate::LocalPlayerState>,
    movement: Res<crate::physics::MovementState>,
    #[allow(unused_mut)] mut gfx: ResMut<GraphicsSettings>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mut q_sun: Query<(&mut DirectionalLight, &mut Transform), Without<WeatherParticle>>,
    mut q_lantern: Query<&mut PointLight, With<crate::models::PlayerLanternLight>>,
    mut q_fog: Query<&mut DistanceFog, With<Camera3d>>,
    mut q_particles: Query<(&mut WeatherParticle, &mut Transform, &mut Visibility)>,
    #[cfg(not(target_arch = "wasm32"))] mut q_vol: Query<
        (&mut FogVolume, &mut Transform),
        (
            With<PlayerFogVolume>,
            Without<WeatherParticle>,
            Without<DirectionalLight>,
        ),
    >,
    #[cfg(not(target_arch = "wasm32"))] mut commands: Commands,
    #[cfg(not(target_arch = "wasm32"))] q_cam_ent: Query<Entity, With<Camera3d>>,
) {
    let face = player_state.sheet.pos.face;
    let season = world_state.clock.season();
    let weather = world_state.weather.effective_kind();
    let clunk = world_state.clock.clunk_lights_on();

    let (sky, amb_color, amb_bright, base_sun, fog_start, fog_end) = match season {
        Season::Bloom => match face {
            tetra_core::Face::Chasma => match weather {
                WeatherKind::ChasmaDust | WeatherKind::WildfireHaze => (
                    Color::srgb(0.46, 0.22, 0.14),
                    Color::srgb(0.68, 0.42, 0.30),
                    135.0,
                    14_000.0,
                    38.0,
                    160.0,
                ),
                _ => (
                    Color::srgb(0.48, 0.28, 0.20),
                    Color::srgb(0.72, 0.48, 0.38),
                    155.0,
                    20_500.0,
                    65.0,
                    240.0,
                ),
            },
            _ => match weather {
                WeatherKind::WildfireHaze => (
                    Color::srgb(0.48, 0.36, 0.26),
                    Color::srgb(0.70, 0.56, 0.44),
                    135.0,
                    14_000.0,
                    55.0,
                    210.0,
                ),
                WeatherKind::SmogBreak
                | WeatherKind::ColdMist
                | WeatherKind::MountainSnow
                | WeatherKind::ChasmaDust => (
                    Color::srgb(0.36, 0.41, 0.46),
                    Color::srgb(0.56, 0.62, 0.68),
                    120.0,
                    11_000.0,
                    48.0,
                    195.0,
                ),
                _ => (
                    Color::srgb(0.56, 0.64, 0.72),
                    Color::srgb(0.68, 0.74, 0.80),
                    185.0,
                    24_000.0,
                    95.0,
                    360.0,
                ),
            },
        },
        Season::Morker => {
            let amb = if clunk { 24.0 } else { 7.5 };
            (
                Color::srgb(0.008, 0.012, 0.024),
                Color::srgb(0.18, 0.24, 0.36),
                amb,
                0.0,
                45.0,
                185.0,
            )
        }
    };

    clear_color.0 = sky;
    ambient.color = amb_color;
    ambient.brightness = amb_bright;

    // Low-angle bleak Nordic sun arc driven by time_of_day
    let tod_angle = world_state.clock.time_of_day() * std::f32::consts::TAU;
    let sun_dir = Vec3::new(
        tod_angle.cos() * 60.0,
        24.0 + (tod_angle.sin().abs() * 20.0),
        tod_angle.sin() * 60.0,
    );
    let p_center = Vec3::new(
        player_state.sheet.pos.x,
        player_state.sheet.pos.y,
        player_state.sheet.pos.z,
    );

    if let Ok((mut sun, mut sun_tf)) = q_sun.get_single_mut() {
        sun.illuminance = base_sun * weather.sun_mult();
        sun.shadows_enabled = gfx.shadows;
        sun.color = if matches!(weather, WeatherKind::WildfireHaze) {
            Color::srgb(0.92, 0.72, 0.54)
        } else {
            Color::srgb(0.86, 0.88, 0.90)
        };
        *sun_tf = Transform::from_translation(p_center + sun_dir).looking_at(p_center, Vec3::Y);
    }

    for mut lantern in &mut q_lantern {
        lantern.intensity = if movement.lantern_on { 190_000.0 } else { 0.0 };
    }

    if let Ok(mut fog) = q_fog.get_single_mut() {
        fog.color = sky;
        fog.falloff = FogFalloff::Linear {
            start: fog_start,
            end: fog_end,
        };
    }

    // Update volumetric fog volume around player
    #[cfg(not(target_arch = "wasm32"))]
    if let Ok((mut fv, mut vtf)) = q_vol.get_single_mut() {
        vtf.translation = Vec3::new(
            player_state.sheet.pos.x,
            player_state.sheet.pos.y + 10.0,
            player_state.sheet.pos.z,
        );
        fv.fog_color = sky;
        fv.density_factor = if gfx.volumetrics {
            let scale = if season == Season::Bloom && matches!(weather, WeatherKind::BlisteringClear) {
                0.35
            } else {
                0.85
            };
            (weather.fog_density() * scale).max(0.004)
        } else {
            0.0
        };
    }

    // Sync live native graphics toggles on Camera3d
    #[cfg(not(target_arch = "wasm32"))]
    if gfx.dirty {
        gfx.dirty = false;
        if let Ok(cam_ent) = q_cam_ent.get_single() {
            let mut ec = commands.entity(cam_ent);
            if gfx.bloom {
                ec.insert(Bloom::NATURAL);
            } else {
                ec.remove::<Bloom>();
            }
            if gfx.ssr {
                ec.insert(ScreenSpaceReflections::default());
            } else {
                ec.remove::<ScreenSpaceReflections>();
            }
            if gfx.ssao {
                ec.insert(ScreenSpaceAmbientOcclusion::default());
            } else {
                ec.remove::<ScreenSpaceAmbientOcclusion>();
            }
            if gfx.volumetrics {
                ec.insert(VolumetricFog {
                    ambient_color: amb_color,
                    ambient_intensity: 0.14,
                    jitter: 0.5,
                    step_count: 64,
                });
            } else {
                ec.remove::<VolumetricFog>();
            }
        }
    }

    // Animate weather precipitation streaks (rain / snow / ash / dust)
    let show_precip = matches!(
        weather,
        WeatherKind::SmogBreak
            | WeatherKind::ColdMist
            | WeatherKind::MountainSnow
            | WeatherKind::ChasmaDust
            | WeatherKind::WildfireHaze
    );
    let dt = time.delta_secs();
    let wind = weather.wind_strength() * 4.5;
    for (mut wp, mut tf, mut vis) in &mut q_particles {
        if !show_precip {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Visible;
        wp.offset.y -= wp.speed * dt;
        wp.offset.x += wind * dt;
        if wp.offset.y < -1.0 {
            wp.offset.y = 18.0;
        }
        if wp.offset.x > 30.0 {
            wp.offset.x = -30.0;
        }
        tf.translation = p_center + wp.offset;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn attach_native_camera_effects(ec: &mut EntityCommands) {
    ec.insert((
        Camera {
            hdr: true,
            ..default()
        },
        Msaa::Off,
        Bloom::NATURAL,
        VolumetricFog {
            ambient_color: Color::srgb(0.45, 0.47, 0.52),
            ambient_intensity: 0.14,
            jitter: 0.5,
            step_count: 64,
        },
        ScreenSpaceReflections::default(),
        ScreenSpaceAmbientOcclusion::default(),
    ));
}

#[cfg(not(target_arch = "wasm32"))]
pub fn attach_native_sun_volumetric(ec: &mut EntityCommands) {
    ec.insert(VolumetricLight);
}
