use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use tetra_core::{HumanoidAppearance, NpcRole};

#[derive(Resource)]
pub struct ModelAssets {
    // Shared primitives
    pub unit_cube: Handle<Mesh>,
    pub pole_cyl: Handle<Mesh>,
    pub cone_mesh: Handle<Mesh>,
    pub sphere_mesh: Handle<Mesh>,
    pub light_cone: Handle<Mesh>,

    // PBR Materials
    pub ground_mat: Handle<StandardMaterial>,
    pub water_mat: Handle<StandardMaterial>,
    pub coat_local_mat: Handle<StandardMaterial>,
    pub coat_remote_mat: Handle<StandardMaterial>,
    pub coat_mats: [Handle<StandardMaterial>; 5],
    pub npc_warden_mat: Handle<StandardMaterial>,
    pub npc_cleric_mat: Handle<StandardMaterial>,
    pub npc_trader_mat: Handle<StandardMaterial>,
    pub npc_miner_mat: Handle<StandardMaterial>,
    pub trousers_mat: Handle<StandardMaterial>,
    pub boot_mat: Handle<StandardMaterial>,
    pub collar_mat: Handle<StandardMaterial>,
    pub pack_mat: Handle<StandardMaterial>,
    #[allow(dead_code)]
    pub skin_mat: Handle<StandardMaterial>,
    pub skin_mats: [Handle<StandardMaterial>; 5],
    pub hair_mats: [Handle<StandardMaterial>; 5],
    pub dark_iron_mat: Handle<StandardMaterial>,
    pub rust_tin_mat: Handle<StandardMaterial>,
    pub timber_mat: Handle<StandardMaterial>,
    pub concrete_mat: Handle<StandardMaterial>,
    pub foliage_mat: Handle<StandardMaterial>,
    pub rock_mat: Handle<StandardMaterial>,
    pub plaster_mat: Handle<StandardMaterial>,
    pub terracotta_mat: Handle<StandardMaterial>,
    pub vegab_steel_mat: Handle<StandardMaterial>,
    pub euro_ochre_mat: Handle<StandardMaterial>,
    pub euro_sage_mat: Handle<StandardMaterial>,
    pub euro_rose_mat: Handle<StandardMaterial>,
    pub brutalist_facade_mat: Handle<StandardMaterial>,
    pub asterholm_marble_mat: Handle<StandardMaterial>,
    pub glass_curtain_mat: Handle<StandardMaterial>,
    pub window_glow_mat: Handle<StandardMaterial>,
    pub red_beacon_mat: Handle<StandardMaterial>,
    #[allow(dead_code)]
    pub asphalt_mat: Handle<StandardMaterial>,
    pub cypress_mat: Handle<StandardMaterial>,
    pub face_player_mat: Handle<StandardMaterial>,
    pub face_mats: HashMap<NpcRole, Handle<StandardMaterial>>,
    pub blueprint_ok_mat: Handle<StandardMaterial>,
    pub blueprint_frame_mat: Handle<StandardMaterial>,
    pub vilhaelmite_mat: Handle<StandardMaterial>,
    pub lantern_glow_mat: Handle<StandardMaterial>,
    pub light_cone_mat: Handle<StandardMaterial>,
    pub flare_mat: Handle<StandardMaterial>,
    pub corpse_mat: Handle<StandardMaterial>,
    pub precip_mat: Handle<StandardMaterial>,

    // Embedded artwork handles
    pub hero_tex: Handle<Image>,
    #[allow(dead_code)]
    pub icon_tex: Handle<Image>,
}

#[derive(Component)]
pub struct PlayerLanternLight;

#[derive(Component)]
pub struct NpcRig {
    pub id: String,
    #[allow(dead_code)]
    pub pelvis: Entity,
    pub spine: Entity,
    pub head: Entity,
    pub left_hip: Entity,
    pub left_knee: Entity,
    pub right_hip: Entity,
    pub right_knee: Entity,
    pub left_shoulder: Entity,
    pub left_elbow: Entity,
    pub right_shoulder: Entity,
    pub right_elbow: Entity,
    pub lantern_light: Option<Entity>,
    pub walk_phase: f32,
}

#[derive(Component)]
pub struct PlayerRig {
    pub appearance: HumanoidAppearance,
    pub pelvis: Entity,
    pub spine: Entity,
    pub head: Entity,
    pub left_hip: Entity,
    pub left_knee: Entity,
    pub right_hip: Entity,
    pub right_knee: Entity,
    pub left_shoulder: Entity,
    pub left_elbow: Entity,
    pub right_shoulder: Entity,
    pub right_elbow: Entity,
    pub hidden_parts: Vec<Entity>,
    pub walk_phase: f32,
}

#[inline]
fn hash2d(ix: i32, iy: i32, seed: u32) -> f32 {
    let mut h = (ix as u32)
        .wrapping_mul(374761393)
        ^ (iy as u32).wrapping_mul(668265263)
        ^ seed.wrapping_mul(1274126177);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

fn value_noise(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);

    let a = hash2d(ix, iy, seed);
    let b = hash2d(ix + 1, iy, seed);
    let c = hash2d(ix, iy + 1, seed);
    let d = hash2d(ix + 1, iy + 1, seed);

    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uy
}

fn linear_texture_from_bytes(size: usize, data: Vec<u8>) -> Image {
    let mut img = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::linear();
    img
}

fn build_normal_and_roughness_from_height(
    heights: &[f32],
    size: usize,
    strength: f32,
) -> (Image, Image) {
    let mut norm_bytes = vec![0u8; size * size * 4];
    let mut mr_bytes = vec![0u8; size * size * 4];

    for y in 0..size {
        let ym = (y + size - 1) % size;
        let yp = (y + 1) % size;
        for x in 0..size {
            let xm = (x + size - 1) % size;
            let xp = (x + 1) % size;
            let h_l = heights[y * size + xm];
            let h_r = heights[y * size + xp];
            let h_u = heights[ym * size + x];
            let h_d = heights[yp * size + x];
            let h_c = heights[y * size + x];

            let dx = (h_l - h_r) * strength;
            let dy = (h_u - h_d) * strength;
            let n = Vec3::new(dx, dy, 1.0).normalize_or_zero();

            let idx = (y * size + x) * 4;
            norm_bytes[idx] = ((n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            norm_bytes[idx + 1] = ((n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            norm_bytes[idx + 2] = ((n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0) as u8;
            norm_bytes[idx + 3] = 255;

            // glTF / Bevy MetallicRoughness: G = roughness multiplier, B = metallic multiplier
            let rough = (0.90 + (0.5 - h_c) * 0.22).clamp(0.62, 1.0);
            mr_bytes[idx] = 255;
            mr_bytes[idx + 1] = (rough * 255.0) as u8;
            mr_bytes[idx + 2] = 255;
            mr_bytes[idx + 3] = 255;
        }
    }

    (
        linear_texture_from_bytes(size, norm_bytes),
        linear_texture_from_bytes(size, mr_bytes),
    )
}

fn make_weathered_pbr(
    base: [u8; 3],
    contrast: f32,
    streak_y: bool,
    bump_strength: f32,
    seed: u32,
) -> (Image, Image, Image) {
    let size = if cfg!(target_arch = "wasm32") { 64usize } else { 128usize };
    let mut data = vec![0u8; size * size * 4];
    let mut heights = vec![0.5f32; size * size];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32;
            let fy = y as f32;
            let scale_x = if streak_y { 0.08 } else { 0.14 };
            let scale_y = if streak_y { 0.24 } else { 0.14 };
            let n1 = value_noise(fx * scale_x, fy * scale_y, seed);
            let n2 = value_noise(fx * scale_x * 2.7, fy * scale_y * 2.7, seed ^ 0x55a1);
            let micro = hash2d(x as i32, y as i32, seed ^ 0x91e3);

            let h = (n1 * 0.55 + n2 * 0.30 + micro * 0.15).clamp(0.0, 1.0);
            heights[y * size + x] = h;
            let delta = (h - 0.5) * contrast;

            let edge = ((fx / size as f32 - 0.5).abs().max((fy / size as f32 - 0.5).abs()) * 2.0)
                .powf(4.0);
            let grime = 1.0 - edge * 0.14;

            let r = ((base[0] as f32 + delta) * grime).clamp(0.0, 255.0) as u8;
            let g = ((base[1] as f32 + delta) * grime).clamp(0.0, 255.0) as u8;
            let b = ((base[2] as f32 + delta) * grime).clamp(0.0, 255.0) as u8;

            let idx = (y * size + x) * 4;
            data[idx] = r;
            data[idx + 1] = g;
            data[idx + 2] = b;
            data[idx + 3] = 255;
        }
    }
    let mut albedo = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    albedo.sampler = ImageSampler::linear();
    let (norm, mr) = build_normal_and_roughness_from_height(&heights, size, bump_strength);
    (albedo, norm, mr)
}

/// Procedural multi-story masonry/concrete facade texture with recessed windows, normal depth & roughness.
fn make_facade_pbr(
    wall: [u8; 3],
    window: [u8; 3],
    trim: [u8; 3],
    cols: usize,
    rows: usize,
    seed: u32,
) -> (Image, Image, Image) {
    let size = 128usize;
    let mut data = vec![0u8; size * size * 4];
    let mut heights = vec![0.55f32; size * size];
    let cell_w = (size / cols.max(1)).max(8);
    let cell_h = (size / rows.max(1)).max(8);

    for y in 0..size {
        let ry = y % cell_h;
        let row_idx = y / cell_h;
        for x in 0..size {
            let rx = x % cell_w;
            let col_idx = x / cell_w;
            let n = value_noise(x as f32 * 0.16, y as f32 * 0.16, seed) - 0.5;
            let noise = n * 18.0;

            let margin_x = cell_w / 4;
            let margin_y = cell_h / 4;
            let in_win_x = rx >= margin_x && rx < cell_w - margin_x;
            let in_win_y = ry >= margin_y && ry < cell_h - margin_y;
            let on_sill = in_win_x && (ry == cell_h - margin_y || ry + 1 == margin_y);
            let on_band = ry == 0 || ry == 1;

            let (base, h) = if in_win_x && in_win_y {
                let pane_hash = hash2d(col_idx as i32, row_idx as i32, seed ^ 0x4b1d);
                let shimmer = if pane_hash > 0.72 { 18.0 } else { -8.0 };
                (
                    [
                        (window[0] as f32 + shimmer).clamp(0.0, 255.0) as u8,
                        (window[1] as f32 + shimmer).clamp(0.0, 255.0) as u8,
                        (window[2] as f32 + shimmer).clamp(0.0, 255.0) as u8,
                    ],
                    0.18,
                )
            } else if on_sill || on_band {
                (
                    [
                        (trim[0] as f32 + noise * 0.5).clamp(0.0, 255.0) as u8,
                        (trim[1] as f32 + noise * 0.5).clamp(0.0, 255.0) as u8,
                        (trim[2] as f32 + noise * 0.5).clamp(0.0, 255.0) as u8,
                    ],
                    0.82 + n * 0.1,
                )
            } else {
                (
                    [
                        (wall[0] as f32 + noise).clamp(0.0, 255.0) as u8,
                        (wall[1] as f32 + noise).clamp(0.0, 255.0) as u8,
                        (wall[2] as f32 + noise).clamp(0.0, 255.0) as u8,
                    ],
                    0.56 + n * 0.18,
                )
            };

            heights[y * size + x] = h.clamp(0.0, 1.0);
            let idx = (y * size + x) * 4;
            data[idx] = base[0];
            data[idx + 1] = base[1];
            data[idx + 2] = base[2];
            data[idx + 3] = 255;
        }
    }

    let mut albedo = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    albedo.sampler = ImageSampler::linear();
    let (norm, mr) = build_normal_and_roughness_from_height(&heights, size, 3.4);
    (albedo, norm, mr)
}

fn load_embedded_image(bytes: &[u8], ext: &str) -> Image {
    Image::from_buffer(
        bytes,
        ImageType::Extension(ext),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .expect("embedded image valid")
}

pub fn init_model_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let unit_cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let pole_cyl = meshes.add(Cylinder::new(0.5, 1.0));
    let cone_mesh = meshes.add(Cone::new(0.5, 1.0));
    let sphere_mesh = meshes.add(Sphere::new(0.5));
    let light_cone = meshes.add(Cone::new(1.0, 1.0));

    let hero_tex = images.add(load_embedded_image(
        include_bytes!("../../../assets/branding/tetra-hero.png"),
        "png",
    ));
    let icon_tex = images.add(load_embedded_image(
        include_bytes!("../../../assets/branding/icons/tetra-128.png"),
        "png",
    ));

    let mut pbr_mat = |pbr: (Image, Image, Image), metallic: f32, roughness: f32, reflectance: f32| {
        let a = images.add(pbr.0);
        let n = images.add(pbr.1);
        let mr = images.add(pbr.2);
        materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(a),
            normal_map_texture: Some(n),
            metallic_roughness_texture: Some(mr),
            metallic,
            perceptual_roughness: roughness,
            reflectance,
            ..default()
        })
    };

    let ground_mat = pbr_mat(make_weathered_pbr([236, 234, 228], 24.0, false, 3.2, 11), 0.0, 0.94, 0.16);
    let rust_tin_mat = pbr_mat(make_weathered_pbr([78, 80, 82], 30.0, true, 3.8, 33), 0.44, 0.66, 0.45);
    let timber_mat = pbr_mat(make_weathered_pbr([66, 54, 42], 24.0, true, 3.0, 22), 0.0, 0.92, 0.25);
    let concrete_mat = pbr_mat(make_weathered_pbr([92, 90, 86], 26.0, false, 3.4, 44), 0.0, 0.92, 0.25);
    let rock_mat = pbr_mat(make_weathered_pbr([46, 47, 50], 28.0, false, 4.2, 66), 0.04, 0.88, 0.30);
    let plaster_mat = pbr_mat(make_weathered_pbr([158, 148, 134], 22.0, false, 2.8, 77), 0.0, 0.90, 0.28);
    let terracotta_mat = pbr_mat(make_weathered_pbr([118, 66, 52], 24.0, true, 3.4, 88), 0.0, 0.88, 0.28);
    let vegab_steel_mat = pbr_mat(make_weathered_pbr([138, 108, 48], 26.0, true, 3.6, 99), 0.52, 0.60, 0.55);
    let euro_ochre_mat = pbr_mat(make_facade_pbr([176, 142, 96], [28, 34, 42], [134, 108, 76], 4, 4, 111), 0.05, 0.88, 0.35);
    let euro_sage_mat = pbr_mat(make_facade_pbr([124, 140, 126], [30, 36, 40], [98, 112, 100], 4, 4, 222), 0.05, 0.88, 0.35);
    let euro_rose_mat = pbr_mat(make_facade_pbr([164, 116, 102], [28, 32, 40], [130, 92, 82], 3, 4, 333), 0.05, 0.88, 0.35);
    let brutalist_facade_mat = pbr_mat(make_facade_pbr([108, 110, 114], [22, 26, 32], [82, 84, 88], 4, 5, 444), 0.08, 0.92, 0.30);
    let asterholm_marble_mat = pbr_mat(make_facade_pbr([214, 212, 206], [42, 58, 72], [176, 174, 168], 4, 4, 555), 0.14, 0.44, 0.58);
    let asphalt_mat = pbr_mat(make_weathered_pbr([58, 58, 62], 18.0, false, 3.1, 666), 0.0, 0.90, 0.25);
    drop(pbr_mat);
    let foliage_tex = images.add(make_weathered_pbr([34, 44, 28], 22.0, false, 2.2, 55).0);
    let foliage_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(foliage_tex),
        perceptual_roughness: 0.94,
        ..default()
    });

    let water_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.04, 0.08, 0.10, 0.94),
        perceptual_roughness: 0.05,
        metallic: 0.22,
        reflectance: 0.88,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    let coat_local_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.21, 0.16),
        perceptual_roughness: 0.88,
        ..default()
    });
    let coat_remote_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.17, 0.22, 0.27),
        perceptual_roughness: 0.88,
        ..default()
    });
    let npc_warden_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.28, 0.14),
        perceptual_roughness: 0.82,
        ..default()
    });
    let npc_cleric_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.28, 0.14, 0.18),
        perceptual_roughness: 0.86,
        ..default()
    });
    let npc_trader_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.26, 0.26, 0.22),
        perceptual_roughness: 0.88,
        ..default()
    });
    let npc_miner_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.22, 0.15),
        perceptual_roughness: 0.90,
        ..default()
    });
    let trousers_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.12, 0.13),
        perceptual_roughness: 0.92,
        ..default()
    });
    let pack_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.16, 0.14, 0.11),
        perceptual_roughness: 0.90,
        ..default()
    });
    let skin_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.64, 0.54, 0.46),
        perceptual_roughness: 0.84,
        ..default()
    });
    let dark_iron_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.12, 0.13),
        metallic: 0.55,
        perceptual_roughness: 0.58,
        ..default()
    });
    let glass_curtain_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.14, 0.24, 0.32, 0.88),
        metallic: 0.52,
        perceptual_roughness: 0.12,
        reflectance: 0.85,
        ..default()
    });
    let window_glow_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.24, 0.26),
        emissive: LinearRgba::BLACK,
        perceptual_roughness: 0.28,
        ..default()
    });
    let red_beacon_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.92, 0.18, 0.16),
        emissive: LinearRgba::new(2.8, 0.25, 0.20, 1.0),
        perceptual_roughness: 0.3,
        ..default()
    });
    let blueprint_ok_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.24, 0.82, 0.48, 0.36),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let blueprint_frame_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.76, 0.68, 0.44, 0.55),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    // Obsidian-graphite ore with faint Cherenkov glint
    let vilhaelmite_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.18, 0.19),
        emissive: LinearRgba::new(0.08, 0.42, 0.46, 1.0),
        perceptual_roughness: 0.24,
        metallic: 0.35,
        ..default()
    });
    let lantern_glow_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.92, 0.72, 0.38),
        emissive: LinearRgba::new(2.8, 1.7, 0.55, 1.0),
        perceptual_roughness: 0.25,
        ..default()
    });
    let light_cone_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.90, 0.74, 0.46, 0.045),
        emissive: LinearRgba::new(0.16, 0.11, 0.03, 1.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let flare_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.24, 0.18),
        emissive: LinearRgba::new(3.8, 0.75, 0.42, 1.0),
        perceptual_roughness: 0.3,
        ..default()
    });
    let corpse_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.16, 0.14),
        perceptual_roughness: 0.9,
        ..default()
    });
    let precip_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.62, 0.68, 0.74, 0.34),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let cypress_tex = images.add(make_weathered_pbr([26, 46, 24], 20.0, true, 2.5, 777).0);
    let cypress_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(cypress_tex),
        perceptual_roughness: 0.94,
        ..default()
    });

    let player_face_tex = images.add(crate::faces::make_3d_face_texture(
        &crate::faces::face_recipe_for_npc("local_player", NpcRole::MolstadtCitizen),
    ));
    let face_player_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(player_face_tex),
        perceptual_roughness: 0.78,
        ..default()
    });
    let mut face_mats = HashMap::new();
    for role in [
        NpcRole::MolstadtCitizen,
        NpcRole::Shopkeeper,
        NpcRole::FornFemCleric,
        NpcRole::SlumScavenger,
        NpcRole::VegabWarden,
        NpcRole::ChasmaMiner,
        NpcRole::FjellvikHoldout,
        NpcRole::VaagiDrifter,
    ] {
        let tex = images.add(crate::faces::make_3d_face_texture(
            &crate::faces::face_recipe_for_npc("default", role),
        ));
        let mat = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(tex),
            perceptual_roughness: 0.78,
            ..default()
        });
        face_mats.insert(role, mat);
    }

    let coat_mats = [
        coat_local_mat.clone(),
        coat_remote_mat.clone(),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.28, 0.23, 0.18),
            perceptual_roughness: 0.88,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.22, 0.24, 0.25),
            perceptual_roughness: 0.85,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.32, 0.26, 0.21),
            perceptual_roughness: 0.88,
            ..default()
        }),
    ];
    let boot_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.09),
        perceptual_roughness: 0.72,
        ..default()
    });
    let collar_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.62, 0.58, 0.50),
        perceptual_roughness: 0.90,
        ..default()
    });
    let skin_mats = [
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.84, 0.70, 0.60),
            perceptual_roughness: 0.82,
            ..default()
        }),
        skin_mat.clone(),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.72, 0.55, 0.42),
            perceptual_roughness: 0.84,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.55, 0.39, 0.29),
            perceptual_roughness: 0.85,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.38, 0.27, 0.20),
            perceptual_roughness: 0.86,
            ..default()
        }),
    ];
    let hair_mats = [
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.14, 0.12, 0.11),
            perceptual_roughness: 0.92,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.34, 0.24, 0.16),
            perceptual_roughness: 0.92,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.68, 0.56, 0.32),
            perceptual_roughness: 0.88,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.50, 0.24, 0.16),
            perceptual_roughness: 0.90,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.56, 0.57, 0.59),
            perceptual_roughness: 0.90,
            ..default()
        }),
    ];

    commands.insert_resource(ModelAssets {
        unit_cube,
        pole_cyl,
        cone_mesh,
        sphere_mesh,
        light_cone,
        ground_mat,
        water_mat,
        coat_local_mat,
        coat_remote_mat,
        coat_mats,
        npc_warden_mat,
        npc_cleric_mat,
        npc_trader_mat,
        npc_miner_mat,
        trousers_mat,
        boot_mat,
        collar_mat,
        pack_mat,
        skin_mat,
        skin_mats,
        hair_mats,
        dark_iron_mat,
        rust_tin_mat,
        timber_mat,
        concrete_mat,
        foliage_mat,
        rock_mat,
        plaster_mat,
        terracotta_mat,
        vegab_steel_mat,
        euro_ochre_mat,
        euro_sage_mat,
        euro_rose_mat,
        brutalist_facade_mat,
        asterholm_marble_mat,
        glass_curtain_mat,
        window_glow_mat,
        red_beacon_mat,
        asphalt_mat,
        cypress_mat,
        face_player_mat,
        face_mats,
        blueprint_ok_mat,
        blueprint_frame_mat,
        vilhaelmite_mat,
        lantern_glow_mat,
        light_cone_mat,
        flare_mat,
        corpse_mat,
        precip_mat,
        hero_tex,
        icon_tex,
    });
}

struct HumanoidParts {
    pelvis: Entity,
    spine: Entity,
    head: Entity,
    left_hip: Entity,
    left_knee: Entity,
    right_hip: Entity,
    right_knee: Entity,
    left_shoulder: Entity,
    left_elbow: Entity,
    right_shoulder: Entity,
    right_elbow: Entity,
    hidden_parts: Vec<Entity>,
    lantern_light: Option<Entity>,
}

pub fn appearance_for_npc(id: &str, role: NpcRole) -> HumanoidAppearance {
    let mut h = 0x517c_c1b7_2722_0a95u64;
    for b in id.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    HumanoidAppearance {
        height_scale: 0.95 + ((h & 0xff) as f32 / 255.0) * 0.12,
        build_scale: match role {
            NpcRole::VegabWarden | NpcRole::ChasmaMiner => 1.06,
            NpcRole::FornFemCleric => 0.96,
            _ => 0.94 + (((h >> 8) & 0xff) as f32 / 255.0) * 0.16,
        },
        skin_tone: ((h >> 16) % 5) as u8,
        hair_style: match role {
            NpcRole::VegabWarden => 3,
            NpcRole::ChasmaMiner => 4,
            NpcRole::FornFemCleric => 2,
            _ => ((h >> 19) % 5) as u8,
        },
        hair_color: ((h >> 22) % 5) as u8,
        coat_style: ((h >> 25) % 5) as u8,
        facial_hair: if matches!(role, NpcRole::FornFemCleric | NpcRole::ChasmaMiner) {
            2
        } else {
            ((h >> 28) % 4) as u8
        },
    }
}

fn spawn_humanoid_parts(
    parent: &mut ChildBuilder,
    assets: &ModelAssets,
    coat_override: Option<Handle<StandardMaterial>>,
    face_mat: Handle<StandardMaterial>,
    appearance: &HumanoidAppearance,
    with_pack: bool,
    with_player_lantern_marker: bool,
    with_lantern_light: bool,
) -> HumanoidParts {
    let h_sc = appearance.height_scale.clamp(0.88, 1.15);
    let b_sc = appearance.build_scale.clamp(0.85, 1.22);
    let coat = coat_override.unwrap_or_else(|| {
        assets.coat_mats[(appearance.coat_style as usize) % assets.coat_mats.len()].clone()
    });
    let skin = assets.skin_mats[(appearance.skin_tone as usize) % assets.skin_mats.len()].clone();
    let hair = assets.hair_mats[(appearance.hair_color as usize) % assets.hair_mats.len()].clone();

    let mut hidden_parts = Vec::new();
    let mut spine = Entity::PLACEHOLDER;
    let mut head = Entity::PLACEHOLDER;
    let mut left_hip = Entity::PLACEHOLDER;
    let mut left_knee = Entity::PLACEHOLDER;
    let mut right_hip = Entity::PLACEHOLDER;
    let mut right_knee = Entity::PLACEHOLDER;
    let mut left_shoulder = Entity::PLACEHOLDER;
    let mut left_elbow = Entity::PLACEHOLDER;
    let mut right_shoulder = Entity::PLACEHOLDER;
    let mut right_elbow = Entity::PLACEHOLDER;
    let mut lantern_light = None;

    // Articulated skeletal root centered on the hip/pelvis line (`y = -0.10` under the 1.84m capsule)
    let pelvis = parent
        .spawn((
            Transform::from_xyz(0.0, -0.10 * h_sc, 0.0).with_scale(Vec3::new(b_sc, h_sc, b_sc)),
            Visibility::Inherited,
        ))
        .with_children(|pelvis_node| {
            // Pelvis / belt mesh
            let pelvis_mesh = pelvis_node
                .spawn((
                    Mesh3d(assets.unit_cube.clone()),
                    MeshMaterial3d(assets.trousers_mat.clone()),
                    Transform::from_xyz(0.0, 0.02, 0.0).with_scale(Vec3::new(0.40, 0.16, 0.24)),
                ))
                .id();
            hidden_parts.push(pelvis_mesh);
            let belt_mesh = pelvis_node
                .spawn((
                    Mesh3d(assets.unit_cube.clone()),
                    MeshMaterial3d(assets.dark_iron_mat.clone()),
                    Transform::from_xyz(0.0, 0.07, 0.0).with_scale(Vec3::new(0.43, 0.06, 0.26)),
                ))
                .id();
            hidden_parts.push(belt_mesh);

            // Spine -> Chest -> Collar -> Pack -> Neck -> Sculpted Head + Hair + Face -> Shoulders -> Elbows
            spine = pelvis_node
                .spawn((Transform::from_xyz(0.0, 0.08, 0.0), Visibility::Inherited))
                .with_children(|sp| {
                    // Lower waist coat skirt
                    sp.spawn((
                        Mesh3d(assets.unit_cube.clone()),
                        MeshMaterial3d(coat.clone()),
                        Transform::from_xyz(0.0, 0.12, 0.0)
                            .with_scale(Vec3::new(0.42, 0.24, 0.25)),
                    ));
                    // Upper ribbed chest jacket
                    sp.spawn((
                        Mesh3d(assets.unit_cube.clone()),
                        MeshMaterial3d(coat.clone()),
                        Transform::from_xyz(0.0, 0.36, 0.0)
                            .with_scale(Vec3::new(0.50, 0.36, 0.29)),
                    ));
                    // Lapel / shirt collar
                    sp.spawn((
                        Mesh3d(assets.unit_cube.clone()),
                        MeshMaterial3d(assets.collar_mat.clone()),
                        Transform::from_xyz(0.0, 0.53, 0.08)
                            .with_scale(Vec3::new(0.24, 0.10, 0.16)),
                    ));
                    if with_pack {
                        sp.spawn((
                            Mesh3d(assets.unit_cube.clone()),
                            MeshMaterial3d(assets.pack_mat.clone()),
                            Transform::from_xyz(0.0, 0.32, -0.23)
                                .with_scale(Vec3::new(0.36, 0.44, 0.18)),
                        ));
                        sp.spawn((
                            Mesh3d(assets.pole_cyl.clone()),
                            MeshMaterial3d(assets.collar_mat.clone()),
                            Transform::from_xyz(0.0, 0.56, -0.22)
                                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                                .with_scale(Vec3::new(0.14, 0.34, 0.14)),
                        ));
                    }

                    // Neck & Sculpted Cranium + Hair/Facial-Hair + Face Plate
                    head = sp
                        .spawn((Transform::from_xyz(0.0, 0.56, 0.0), Visibility::Inherited))
                        .with_children(|h| {
                            h.spawn((
                                Mesh3d(assets.pole_cyl.clone()),
                                MeshMaterial3d(skin.clone()),
                                Transform::from_xyz(0.0, 0.05, 0.0)
                                    .with_scale(Vec3::new(0.13, 0.12, 0.13)),
                            ));
                            // Cranium ellipsoid
                            h.spawn((
                                Mesh3d(assets.sphere_mesh.clone()),
                                MeshMaterial3d(skin.clone()),
                                Transform::from_xyz(0.0, 0.21, 0.0)
                                    .with_scale(Vec3::new(0.30, 0.34, 0.31)),
                            ));
                            // Sculpted nose bridge facing +Z
                            h.spawn((
                                Mesh3d(assets.unit_cube.clone()),
                                MeshMaterial3d(skin.clone()),
                                Transform::from_xyz(0.0, 0.20, 0.155)
                                    .with_scale(Vec3::new(0.05, 0.09, 0.06)),
                            ));
                            // Painted artistic face plate facing +Z
                            h.spawn((
                                Mesh3d(assets.unit_cube.clone()),
                                MeshMaterial3d(face_mat),
                                Transform::from_xyz(0.0, 0.21, 0.145)
                                    .with_scale(Vec3::new(0.24, 0.26, 0.03)),
                            ));
                            // Hair / Headgear variants
                            match appearance.hair_style % 5 {
                                0 => {
                                    // Short cropped cap
                                    h.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(hair.clone()),
                                        Transform::from_xyz(0.0, 0.28, -0.02)
                                            .with_scale(Vec3::new(0.31, 0.22, 0.31)),
                                    ));
                                }
                                1 => {
                                    // Swept crown
                                    h.spawn((
                                        Mesh3d(assets.unit_cube.clone()),
                                        MeshMaterial3d(hair.clone()),
                                        Transform::from_xyz(0.0, 0.35, -0.01)
                                            .with_rotation(Quat::from_rotation_x(-0.14))
                                            .with_scale(Vec3::new(0.30, 0.12, 0.30)),
                                    ));
                                }
                                2 => {
                                    // Nordic bun / cowl
                                    h.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(hair.clone()),
                                        Transform::from_xyz(0.0, 0.27, -0.02)
                                            .with_scale(Vec3::new(0.31, 0.22, 0.31)),
                                    ));
                                    h.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(hair.clone()),
                                        Transform::from_xyz(0.0, 0.33, -0.17)
                                            .with_scale(Vec3::splat(0.14)),
                                    ));
                                }
                                3 => {
                                    // Knit cap / brimmed patrol cap
                                    h.spawn((
                                        Mesh3d(assets.unit_cube.clone()),
                                        MeshMaterial3d(coat.clone()),
                                        Transform::from_xyz(0.0, 0.34, 0.02)
                                            .with_scale(Vec3::new(0.33, 0.12, 0.36)),
                                    ));
                                }
                                _ => {
                                    // Utility miner helmet / brim
                                    h.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(coat.clone()),
                                        Transform::from_xyz(0.0, 0.29, 0.0)
                                            .with_scale(Vec3::new(0.35, 0.22, 0.36)),
                                    ));
                                    h.spawn((
                                        Mesh3d(assets.unit_cube.clone()),
                                        MeshMaterial3d(assets.lantern_glow_mat.clone()),
                                        Transform::from_xyz(0.0, 0.31, 0.18)
                                            .with_scale(Vec3::new(0.07, 0.05, 0.04)),
                                    ));
                                }
                            }
                            if appearance.facial_hair >= 2 {
                                h.spawn((
                                    Mesh3d(assets.unit_cube.clone()),
                                    MeshMaterial3d(hair.clone()),
                                    Transform::from_xyz(0.0, 0.10, 0.09)
                                        .with_scale(Vec3::new(0.22, 0.13, 0.15)),
                                ));
                            }
                        })
                        .id();
                    hidden_parts.push(head);

                    // Left Shoulder -> Upper Arm -> Elbow Joint -> Forearm -> Hand
                    left_shoulder = sp
                        .spawn((Transform::from_xyz(-0.31, 0.48, 0.0), Visibility::Inherited))
                        .with_children(|ls| {
                            ls.spawn((
                                Mesh3d(assets.sphere_mesh.clone()),
                                MeshMaterial3d(coat.clone()),
                                Transform::from_xyz(0.0, -0.02, 0.0).with_scale(Vec3::splat(0.16)),
                            ));
                            ls.spawn((
                                Mesh3d(assets.pole_cyl.clone()),
                                MeshMaterial3d(coat.clone()),
                                Transform::from_xyz(0.0, -0.17, 0.0)
                                    .with_scale(Vec3::new(0.14, 0.30, 0.14)),
                            ));
                            left_elbow = ls
                                .spawn((Transform::from_xyz(0.0, -0.32, 0.0), Visibility::Inherited))
                                .with_children(|le| {
                                    le.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(coat.clone()),
                                        Transform::IDENTITY.with_scale(Vec3::splat(0.12)),
                                    ));
                                    le.spawn((
                                        Mesh3d(assets.pole_cyl.clone()),
                                        MeshMaterial3d(coat.clone()),
                                        Transform::from_xyz(0.0, -0.14, 0.0)
                                            .with_scale(Vec3::new(0.12, 0.26, 0.12)),
                                    ));
                                    le.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(skin.clone()),
                                        Transform::from_xyz(0.0, -0.28, 0.0)
                                            .with_scale(Vec3::splat(0.11)),
                                    ));
                                })
                                .id();
                        })
                        .id();
                    hidden_parts.push(left_shoulder);

                    // Right Shoulder -> Upper Arm -> Elbow Joint -> Forearm -> Hand + Lantern
                    right_shoulder = sp
                        .spawn((Transform::from_xyz(0.31, 0.48, 0.0), Visibility::Inherited))
                        .with_children(|rs| {
                            rs.spawn((
                                Mesh3d(assets.sphere_mesh.clone()),
                                MeshMaterial3d(coat.clone()),
                                Transform::from_xyz(0.0, -0.02, 0.0).with_scale(Vec3::splat(0.16)),
                            ));
                            rs.spawn((
                                Mesh3d(assets.pole_cyl.clone()),
                                MeshMaterial3d(coat.clone()),
                                Transform::from_xyz(0.0, -0.17, 0.0)
                                    .with_scale(Vec3::new(0.14, 0.30, 0.14)),
                            ));
                            right_elbow = rs
                                .spawn((Transform::from_xyz(0.0, -0.32, 0.0), Visibility::Inherited))
                                .with_children(|re| {
                                    re.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(coat.clone()),
                                        Transform::IDENTITY.with_scale(Vec3::splat(0.12)),
                                    ));
                                    re.spawn((
                                        Mesh3d(assets.pole_cyl.clone()),
                                        MeshMaterial3d(coat.clone()),
                                        Transform::from_xyz(0.0, -0.14, 0.0)
                                            .with_scale(Vec3::new(0.12, 0.26, 0.12)),
                                    ));
                                    re.spawn((
                                        Mesh3d(assets.sphere_mesh.clone()),
                                        MeshMaterial3d(skin.clone()),
                                        Transform::from_xyz(0.0, -0.28, 0.0)
                                            .with_scale(Vec3::splat(0.11)),
                                    ));
                                    re.spawn((
                                        Mesh3d(assets.pole_cyl.clone()),
                                        MeshMaterial3d(assets.dark_iron_mat.clone()),
                                        Transform::from_xyz(0.0, -0.38, 0.14)
                                            .with_scale(Vec3::new(0.13, 0.20, 0.13)),
                                    ));
                                    re.spawn((
                                        Mesh3d(assets.unit_cube.clone()),
                                        MeshMaterial3d(assets.lantern_glow_mat.clone()),
                                        Transform::from_xyz(0.0, -0.38, 0.14)
                                            .with_scale(Vec3::new(0.08, 0.11, 0.08)),
                                    ));
                                    if with_lantern_light {
                                        let mut lc = re.spawn((
                                            PointLight {
                                                color: Color::srgb(0.96, 0.74, 0.38),
                                                intensity: 190_000.0,
                                                range: 20.0,
                                                shadows_enabled: false,
                                                ..default()
                                            },
                                            Transform::from_xyz(0.0, -0.34, 0.28),
                                        ));
                                        if with_player_lantern_marker {
                                            lc.insert(PlayerLanternLight);
                                        }
                                        lantern_light = Some(lc.id());
                                    }
                                })
                                .id();
                        })
                        .id();
                })
                .id();
            hidden_parts.push(spine);

            // Hips -> Thighs -> Knee Joints -> Calves -> Boots
            for (is_left, x_off) in [(true, -0.12f32), (false, 0.12f32)] {
                let mut knee_ent = Entity::PLACEHOLDER;
                let hip_ent = pelvis_node
                    .spawn((Transform::from_xyz(x_off, -0.02, 0.0), Visibility::Inherited))
                    .with_children(|hip| {
                        hip.spawn((
                            Mesh3d(assets.sphere_mesh.clone()),
                            MeshMaterial3d(assets.trousers_mat.clone()),
                            Transform::IDENTITY.with_scale(Vec3::splat(0.18)),
                        ));
                        hip.spawn((
                            Mesh3d(assets.pole_cyl.clone()),
                            MeshMaterial3d(assets.trousers_mat.clone()),
                            Transform::from_xyz(0.0, -0.20, 0.0)
                                .with_scale(Vec3::new(0.18, 0.38, 0.18)),
                        ));
                        knee_ent = hip
                            .spawn((Transform::from_xyz(0.0, -0.40, 0.0), Visibility::Inherited))
                            .with_children(|knee| {
                                knee.spawn((
                                    Mesh3d(assets.sphere_mesh.clone()),
                                    MeshMaterial3d(assets.trousers_mat.clone()),
                                    Transform::IDENTITY.with_scale(Vec3::splat(0.15)),
                                ));
                                knee.spawn((
                                    Mesh3d(assets.pole_cyl.clone()),
                                    MeshMaterial3d(assets.trousers_mat.clone()),
                                    Transform::from_xyz(0.0, -0.17, 0.0)
                                        .with_scale(Vec3::new(0.15, 0.34, 0.15)),
                                ));
                                // Boot ankle & sole
                                knee.spawn((
                                    Mesh3d(assets.unit_cube.clone()),
                                    MeshMaterial3d(assets.boot_mat.clone()),
                                    Transform::from_xyz(0.0, -0.37, 0.04)
                                        .with_scale(Vec3::new(0.16, 0.12, 0.25)),
                                ));
                            })
                            .id();
                    })
                    .id();
                hidden_parts.push(hip_ent);
                if is_left {
                    left_hip = hip_ent;
                    left_knee = knee_ent;
                } else {
                    right_hip = hip_ent;
                    right_knee = knee_ent;
                }
            }
        })
        .id();

    HumanoidParts {
        pelvis,
        spine,
        head,
        left_hip,
        left_knee,
        right_hip,
        right_knee,
        left_shoulder,
        left_elbow,
        right_shoulder,
        right_elbow,
        hidden_parts,
        lantern_light,
    }
}

/// Spawns an articulated multi-joint 3D character rig as children of `parent`.
pub fn spawn_player_rig_children(
    parent: &mut ChildBuilder,
    assets: &ModelAssets,
    appearance: &HumanoidAppearance,
    local: bool,
    with_lantern_light: bool,
) -> PlayerRig {
    let coat_override = if local {
        None
    } else {
        Some(assets.coat_remote_mat.clone())
    };
    let parts = spawn_humanoid_parts(
        parent,
        assets,
        coat_override,
        assets.face_player_mat.clone(),
        appearance,
        true,
        with_lantern_light,
        with_lantern_light,
    );
    PlayerRig {
        appearance: appearance.clone(),
        pelvis: parts.pelvis,
        spine: parts.spine,
        head: parts.head,
        left_hip: parts.left_hip,
        left_knee: parts.left_knee,
        right_hip: parts.right_hip,
        right_knee: parts.right_knee,
        left_shoulder: parts.left_shoulder,
        left_elbow: parts.left_elbow,
        right_shoulder: parts.right_shoulder,
        right_elbow: parts.right_elbow,
        hidden_parts: parts.hidden_parts,
        walk_phase: 0.0,
    }
}

pub fn spawn_npc_rig_children(
    parent: &mut ChildBuilder,
    assets: &ModelAssets,
    id: String,
    role: tetra_core::NpcRole,
    appearance: &HumanoidAppearance,
) -> NpcRig {
    let coat = match role {
        tetra_core::NpcRole::VegabWarden => assets.npc_warden_mat.clone(),
        tetra_core::NpcRole::FornFemCleric => assets.npc_cleric_mat.clone(),
        tetra_core::NpcRole::Shopkeeper => assets.npc_trader_mat.clone(),
        tetra_core::NpcRole::ChasmaMiner => assets.npc_miner_mat.clone(),
        tetra_core::NpcRole::MolstadtCitizen | tetra_core::NpcRole::FjellvikHoldout => {
            assets.coat_remote_mat.clone()
        }
        tetra_core::NpcRole::SlumScavenger | tetra_core::NpcRole::VaagiDrifter => {
            assets.coat_local_mat.clone()
        }
    };
    let face_mat = assets
        .face_mats
        .get(&role)
        .cloned()
        .unwrap_or_else(|| assets.face_player_mat.clone());
    let parts = spawn_humanoid_parts(
        parent,
        assets,
        Some(coat),
        face_mat,
        appearance,
        true,
        false,
        true,
    );
    NpcRig {
        id,
        pelvis: parts.pelvis,
        spine: parts.spine,
        head: parts.head,
        left_hip: parts.left_hip,
        left_knee: parts.left_knee,
        right_hip: parts.right_hip,
        right_knee: parts.right_knee,
        left_shoulder: parts.left_shoulder,
        left_elbow: parts.left_elbow,
        right_shoulder: parts.right_shoulder,
        right_elbow: parts.right_elbow,
        lantern_light: parts.lantern_light,
        walk_phase: 0.0,
    }
}

pub fn animate_npc_rigs(
    time: Res<Time>,
    world_state: Res<crate::ClientWorldState>,
    mut q_rigs: Query<&mut NpcRig>,
    mut q_tf: Query<&mut Transform>,
    mut q_light: Query<&mut PointLight, Without<PlayerLanternLight>>,
) {
    let dt = time.delta_secs();
    let elapsed = time.elapsed_secs();
    for mut rig in &mut q_rigs {
        let snap_opt = world_state.npcs.iter().find(|n| n.id == rig.id);
        let (moving, talking, lantern_on) = snap_opt
            .map(|n| {
                (
                    matches!(
                        n.state,
                        tetra_core::NpcBehaviorState::Patrolling
                            | tetra_core::NpcBehaviorState::Working
                    ),
                    n.state == tetra_core::NpcBehaviorState::Talking,
                    n.lantern_on,
                )
            })
            .unwrap_or((false, false, false));

        if moving {
            rig.walk_phase += dt * 6.5;
        } else {
            rig.walk_phase *= 0.85;
        }
        let swing = rig.walk_phase.sin() * if moving { 0.44 } else { 0.0 };
        let l_knee = (-rig.walk_phase.sin()).max(0.0) * if moving { 0.55 } else { 0.08 };
        let r_knee = (rig.walk_phase.sin()).max(0.0) * if moving { 0.55 } else { 0.08 };
        let talk_gesture = if talking {
            (elapsed * 3.8).sin() * 0.20
        } else {
            0.0
        };

        for (ent, rot) in [
            (rig.left_hip, swing),
            (rig.right_hip, -swing),
            (rig.left_knee, l_knee),
            (rig.right_knee, r_knee),
            (
                rig.left_shoulder,
                if talking {
                    -0.32 + talk_gesture
                } else {
                    -swing * 0.65
                },
            ),
            (
                rig.left_elbow,
                if talking { -0.58 + talk_gesture * 0.5 } else { -0.22 },
            ),
            (rig.right_shoulder, swing * 0.35 - 0.25),
            (rig.right_elbow, -0.42),
        ] {
            if let Ok(mut tf) = q_tf.get_mut(ent) {
                tf.rotation = Quat::from_rotation_x(rot);
            }
        }
        if let Ok(mut stf) = q_tf.get_mut(rig.spine) {
            stf.rotation = Quat::from_rotation_y(if talking {
                (elapsed * 1.4).sin() * 0.05
            } else {
                0.0
            });
        }
        if let Ok(mut htf) = q_tf.get_mut(rig.head) {
            htf.rotation = if talking {
                Quat::from_euler(
                    EulerRot::YXZ,
                    (elapsed * 1.7).cos() * 0.08,
                    (elapsed * 2.6).sin() * 0.06,
                    0.0,
                )
            } else {
                Quat::IDENTITY
            };
        }
        if let Some(lent) = rig.lantern_light {
            if let Ok(mut pl) = q_light.get_mut(lent) {
                pl.intensity = if lantern_on { 120_000.0 } else { 0.0 };
            }
        }
    }
}

pub fn animate_player_rig(
    time: Res<Time>,
    cam_cfg: Res<crate::camera::GameCamera>,
    movement: Res<crate::physics::MovementState>,
    mut q_rigs: Query<(&mut PlayerRig, Option<&crate::LocalPlayerMarker>)>,
    mut q_tf: Query<(&mut Transform, &mut Visibility)>,
    player_state: Res<crate::LocalPlayerState>,
) {
    let dt = time.delta_secs();
    for (mut rig, is_local) in &mut q_rigs {
        let local = is_local.is_some();
        let moving = if local {
            player_state.activity != tetra_core::ActivityLevel::Resting
        } else {
            false
        };

        let pace_mult = if !local {
            1.0
        } else if movement.sprinting {
            1.65
        } else {
            match movement.pace_level {
                0 => 0.55,
                1 => 0.90,
                2 => 1.25,
                _ => 1.50,
            }
        };

        if moving {
            rig.walk_phase += dt * 8.5 * pace_mult;
        } else {
            rig.walk_phase *= 0.85;
        }

        let swing = rig.walk_phase.sin() * if moving { 0.48 } else { 0.0 };
        let l_knee = (-rig.walk_phase.sin()).max(0.0) * if moving { 0.62 } else { 0.05 };
        let r_knee = (rig.walk_phase.sin()).max(0.0) * if moving { 0.62 } else { 0.05 };
        let shiver = if local && player_state.sheet.metabolism.shivering {
            (time.elapsed_secs() * 35.0).sin() * 0.025
        } else {
            0.0
        };

        let stance = if local {
            movement.stance
        } else {
            crate::physics::Stance::Standing
        };
        let lean_roll = if local { -cam_cfg.lean * 0.24 } else { 0.0 };
        let tool_swing = if local { movement.swing_anim } else { 0.0 };
        let h_sc = rig.appearance.height_scale.clamp(0.88, 1.15);

        let hide_body = local && cam_cfg.mode == crate::camera::CameraMode::FirstPerson;
        let vis = if hide_body {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };

        for ent in &rig.hidden_parts {
            if let Ok((_, mut v)) = q_tf.get_mut(*ent) {
                *v = vis;
            }
        }
        if let Ok((_, mut v)) = q_tf.get_mut(rig.right_shoulder) {
            *v = if hide_body && tool_swing <= 0.02 {
                Visibility::Hidden
            } else {
                Visibility::Visible
            };
        }

        match stance {
            crate::physics::Stance::Standing => {
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.pelvis) {
                    tf.translation = Vec3::new(shiver, -0.10 * h_sc, 0.0);
                    tf.rotation = Quat::IDENTITY;
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.spine) {
                    tf.rotation = Quat::from_euler(
                        EulerRot::YXZ,
                        0.0,
                        if movement.sprinting { 0.14 } else { 0.0 },
                        lean_roll,
                    );
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.head) {
                    tf.rotation = Quat::from_rotation_z(-lean_roll * 0.25);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_hip) {
                    tf.rotation = Quat::from_rotation_x(swing);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_knee) {
                    tf.rotation = Quat::from_rotation_x(l_knee);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_hip) {
                    tf.rotation = Quat::from_rotation_x(-swing);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_knee) {
                    tf.rotation = Quat::from_rotation_x(r_knee);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_shoulder) {
                    tf.rotation = Quat::from_rotation_x(-swing * 0.75);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_elbow) {
                    tf.rotation = Quat::from_rotation_x(-0.24);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_shoulder) {
                    tf.rotation = Quat::from_rotation_x(swing * 0.4 - 0.28 - tool_swing * 1.15);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_elbow) {
                    tf.rotation = Quat::from_rotation_x(-0.42 - tool_swing * 0.35);
                }
            }
            crate::physics::Stance::Crouching => {
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.pelvis) {
                    tf.translation = Vec3::new(shiver, -0.36 * h_sc, -0.04);
                    tf.rotation = Quat::IDENTITY;
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.spine) {
                    tf.rotation = Quat::from_euler(EulerRot::YXZ, 0.0, 0.34, lean_roll);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.head) {
                    tf.rotation = Quat::from_rotation_x(-0.22);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_hip) {
                    tf.rotation = Quat::from_rotation_x(-0.78 + swing * 0.55);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_knee) {
                    tf.rotation = Quat::from_rotation_x(1.12);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_hip) {
                    tf.rotation = Quat::from_rotation_x(-0.78 - swing * 0.55);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_knee) {
                    tf.rotation = Quat::from_rotation_x(1.12);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_shoulder) {
                    tf.rotation = Quat::from_rotation_x(-0.35 - swing * 0.4);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_elbow) {
                    tf.rotation = Quat::from_rotation_x(-0.55);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_shoulder) {
                    tf.rotation = Quat::from_rotation_x(-0.35 - tool_swing * 1.15);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_elbow) {
                    tf.rotation = Quat::from_rotation_x(-0.55 - tool_swing * 0.35);
                }
            }
            crate::physics::Stance::Prone => {
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.pelvis) {
                    tf.translation = Vec3::new(shiver, -0.74, -0.05);
                    tf.rotation = Quat::from_rotation_x(1.48);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.spine) {
                    tf.rotation = Quat::IDENTITY;
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.head) {
                    tf.rotation = Quat::from_rotation_x(-1.18);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_hip) {
                    tf.rotation = Quat::from_rotation_x(swing * 0.25);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_knee) {
                    tf.rotation = Quat::from_rotation_x(0.08);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_hip) {
                    tf.rotation = Quat::from_rotation_x(-swing * 0.25);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_knee) {
                    tf.rotation = Quat::from_rotation_x(0.08);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_shoulder) {
                    tf.rotation = Quat::from_rotation_x(-0.55 + swing * 0.35);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.left_elbow) {
                    tf.rotation = Quat::from_rotation_x(-0.75);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_shoulder) {
                    tf.rotation = Quat::from_rotation_x(-0.55 - tool_swing * 0.85);
                }
                if let Ok((mut tf, _)) = q_tf.get_mut(rig.right_elbow) {
                    tf.rotation = Quat::from_rotation_x(-0.75);
                }
            }
        }
    }
}

pub fn sync_local_player_appearance(
    mut commands: Commands,
    assets: Res<ModelAssets>,
    player_state: Res<crate::LocalPlayerState>,
    mut q_local: Query<(Entity, &PlayerRig, &Children), With<crate::LocalPlayerMarker>>,
) {
    let Ok((ent, rig, children)) = q_local.get_single_mut() else {
        return;
    };
    if rig.appearance == player_state.sheet.appearance {
        return;
    }
    for &c in children.iter() {
        commands.entity(c).despawn_recursive();
    }
    let mut new_rig = None;
    commands.entity(ent).with_children(|parent| {
        new_rig = Some(spawn_player_rig_children(
            parent,
            &assets,
            &player_state.sheet.appearance,
            true,
            true,
        ));
    });
    if let Some(r) = new_rig {
        commands.entity(ent).insert(r);
    }
}
