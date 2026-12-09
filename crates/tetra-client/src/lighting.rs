use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{CascadeShadowConfigBuilder, NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;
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
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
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
            shadows: !cfg!(target_arch = "wasm32"),
            dirty: false,
        }
    }
}

#[derive(Component)]
pub struct WeatherParticle {
    pub offset: Vec3,
    pub speed: f32,
}

#[derive(Component)]
pub struct SkyDomeMarker;

#[derive(Component)]
pub struct SunDiscMarker;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Component)]
pub struct PlayerFogVolume;

fn build_inward_sky_dome(radius: f32, slices: usize, stacks: usize) -> Mesh {
    let mut positions = Vec::with_capacity((stacks + 1) * (slices + 1));
    let mut normals = Vec::with_capacity((stacks + 1) * (slices + 1));
    let mut colors = Vec::with_capacity((stacks + 1) * (slices + 1));
    let mut indices = Vec::with_capacity(stacks * slices * 6);

    for iy in 0..=stacks {
        let v = iy as f32 / stacks as f32;
        let phi = (v - 0.25) * std::f32::consts::PI; // -pi/4 below horizon up to +3pi/4
        let phi = phi.clamp(-0.35, std::f32::consts::FRAC_PI_2);
        let sin_p = phi.sin();
        let cos_p = phi.cos();
        for ix in 0..=slices {
            let u = ix as f32 / slices as f32;
            let theta = u * std::f32::consts::TAU;
            let x = cos_p * theta.cos() * radius;
            let y = sin_p * radius;
            let z = cos_p * theta.sin() * radius;
            positions.push([x, y, z]);
            normals.push([-x / radius, -y / radius, -z / radius]);
            colors.push([0.35, 0.45, 0.58, 1.0]);
        }
    }
    let stride = (slices + 1) as u32;
    for iy in 0..stacks as u32 {
        for ix in 0..slices as u32 {
            let i0 = iy * stride + ix;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            // Reverse winding for inward-facing dome
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

pub fn spawn_weather_particles(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<crate::models::ModelAssets>,
) {
    let sky_mesh = meshes.add(build_inward_sky_dome(440.0, 24, 12));
    let sky_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        SkyDomeMarker,
        Mesh3d(sky_mesh),
        MeshMaterial3d(sky_mat),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
    ));

    let sun_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.94, 0.80),
        emissive: LinearRgba::new(5.5, 4.4, 2.8, 1.0),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    commands.spawn((
        SunDiscMarker,
        Mesh3d(assets.sphere_mesh.clone()),
        MeshMaterial3d(sun_mat),
        Transform::from_xyz(120.0, 140.0, 80.0).with_scale(Vec3::splat(22.0)),
        NotShadowCaster,
        NotShadowReceiver,
    ));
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

#[derive(bevy::ecs::system::SystemParam)]
pub struct LightingReadCtx<'w> {
    pub time: Res<'w, Time>,
    pub world_state: Res<'w, crate::ClientWorldState>,
    pub player_state: Res<'w, crate::LocalPlayerState>,
    pub movement: Res<'w, crate::physics::MovementState>,
}

pub fn update_lighting_and_weather(
    lctx: LightingReadCtx,
    mut last_sky_key: Local<Option<(Season, tetra_core::Face, WeatherKind)>>,
    #[allow(unused_mut)] mut gfx: ResMut<GraphicsSettings>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<AmbientLight>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q_sun: Query<
        (&mut DirectionalLight, &mut Transform),
        (
            Without<WeatherParticle>,
            Without<SkyDomeMarker>,
            Without<SunDiscMarker>,
        ),
    >,
    mut q_sky: Query<
        (&Mesh3d, &mut Transform),
        (
            With<SkyDomeMarker>,
            Without<WeatherParticle>,
            Without<SunDiscMarker>,
        ),
    >,
    mut q_sundisc: Query<
        (&mut Transform, &mut Visibility),
        (
            With<SunDiscMarker>,
            Without<WeatherParticle>,
            Without<SkyDomeMarker>,
        ),
    >,
    mut q_lantern: Query<&mut PointLight, With<crate::models::PlayerLanternLight>>,
    mut q_fog: Query<&mut DistanceFog, With<Camera3d>>,
    mut q_particles: Query<
        (&mut WeatherParticle, &mut Transform, &mut Visibility),
        Without<SunDiscMarker>,
    >,
    #[cfg(not(target_arch = "wasm32"))] mut q_vol: Query<
        (&mut FogVolume, &mut Transform),
        (
            With<PlayerFogVolume>,
            Without<WeatherParticle>,
            Without<DirectionalLight>,
            Without<SkyDomeMarker>,
            Without<SunDiscMarker>,
        ),
    >,
    #[cfg(not(target_arch = "wasm32"))] mut commands: Commands,
    #[cfg(not(target_arch = "wasm32"))] q_cam_ent: Query<Entity, With<Camera3d>>,
) {
    let face = lctx.player_state.sheet.pos.face;
    let season = lctx.world_state.clock.season();
    let weather = lctx.world_state.weather.effective_kind();
    let clunk = lctx.world_state.clock.clunk_lights_on();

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
    let tod_angle = lctx.world_state.clock.time_of_day() * std::f32::consts::TAU;
    let sun_dir = Vec3::new(
        tod_angle.cos() * 60.0,
        24.0 + (tod_angle.sin().abs() * 20.0),
        tod_angle.sin() * 60.0,
    );
    let p_center = Vec3::new(
        lctx.player_state.sheet.pos.x,
        lctx.player_state.sheet.pos.y,
        lctx.player_state.sheet.pos.z,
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

    let sky_lin = sky.to_linear();
    let zenith_lin = if season == Season::Morker {
        LinearRgba::new(0.010, 0.015, 0.028, 1.0)
    } else if face == tetra_core::Face::Chasma {
        LinearRgba::new(0.18, 0.08, 0.06, 1.0)
    } else {
        LinearRgba::new(0.14, 0.25, 0.42, 1.0)
    };
    if let Ok((sky_mesh_h, mut sky_tf)) = q_sky.get_single_mut() {
        sky_tf.translation = p_center;
        let sky_key = (season, face, weather);
        if *last_sky_key != Some(sky_key) {
            *last_sky_key = Some(sky_key);
            if let Some(mesh) = meshes.get_mut(&sky_mesh_h.0) {
                let y_vals: Vec<f32> = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .and_then(|a| match a {
                        VertexAttributeValues::Float32x3(p) => {
                            Some(p.iter().map(|v| (v[1] / 440.0).clamp(0.0, 1.0)).collect())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
                if !y_vals.is_empty() {
                    let cols: Vec<[f32; 4]> = y_vals
                        .into_iter()
                        .map(|t| {
                            let k = t.powf(0.58);
                            [
                                sky_lin.red * (1.0 - k) + zenith_lin.red * k,
                                sky_lin.green * (1.0 - k) + zenith_lin.green * k,
                                sky_lin.blue * (1.0 - k) + zenith_lin.blue * k,
                                1.0,
                            ]
                        })
                        .collect();
                    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, cols);
                }
            }
        }
    }
    if let Ok((mut disc_tf, mut disc_vis)) = q_sundisc.get_single_mut() {
        if season == Season::Morker {
            *disc_vis = Visibility::Hidden;
        } else {
            *disc_vis = Visibility::Visible;
            disc_tf.translation = p_center + sun_dir.normalize_or_zero() * 370.0;
        }
    }

    for mut lantern in &mut q_lantern {
        lantern.intensity = if lctx.movement.lantern_on { 190_000.0 } else { 0.0 };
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
            lctx.player_state.sheet.pos.x,
            lctx.player_state.sheet.pos.y + 10.0,
            lctx.player_state.sheet.pos.z,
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
    let dt = lctx.time.delta_secs();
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

pub fn attach_common_camera_effects(ec: &mut EntityCommands) {
    ec.insert((Tonemapping::TonyMcMapface,));
    #[cfg(target_arch = "wasm32")]
    ec.insert(Msaa::Off);
}

pub fn build_sun_cascade_config() -> bevy::pbr::CascadeShadowConfig {
    if cfg!(target_arch = "wasm32") {
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.3,
            maximum_distance: 65.0,
            first_cascade_far_bound: 65.0,
            overlap_proportion: 0.2,
        }
        .build()
    } else {
        CascadeShadowConfigBuilder {
            num_cascades: 3,
            minimum_distance: 0.2,
            maximum_distance: 135.0,
            first_cascade_far_bound: 14.0,
            overlap_proportion: 0.25,
        }
        .build()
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
