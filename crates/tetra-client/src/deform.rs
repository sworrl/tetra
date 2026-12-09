use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;
use tetra_core::{Face, ItemKind};
use tetra_sim::{BuildingSupportSolver, StructMaterial};
use tetra_worldgen::sample_world_sdf;

pub const MAX_ACTIVE_DEBRIS: usize = 96;

#[derive(Component, Clone)]
pub struct DeformableBody {
    pub size: Vec3,
    pub material: StructMaterial,
    pub integrity: f32,
    pub deform_amount: f32,
    pub dent_count: u32,
    pub fracturable: bool,
    pub pickup_item: Option<ItemKind>,
    pub lifetime: Option<f32>,
    pub last_vel: Vec3,
}

impl DeformableBody {
    pub fn new(size: Vec3, material: StructMaterial, fracturable: bool) -> Self {
        Self {
            size,
            material,
            integrity: 1.0,
            deform_amount: 0.0,
            dent_count: 0,
            fracturable,
            pickup_item: None,
            lifetime: None,
            last_vel: Vec3::ZERO,
        }
    }
}

#[derive(Component)]
pub struct DynamicDebrisMarker;

#[derive(Component)]
pub struct BuildingUpperSection {
    pub base_local_pos: Vec3,
    pub size: Vec3,
    pub material: StructMaterial,
    #[allow(dead_code)]
    pub mat_handle: Handle<StandardMaterial>,
}

#[derive(Component)]
pub struct BuildingStructuralRoot {
    pub face: Face,
    pub origin: Vec3,
    pub rot: Quat,
    pub width: f32,
    pub depth: f32,
    pub solver: BuildingSupportSolver,
    pub collapsed: bool,
    pub upper_sections: Vec<Entity>,
    pub ground_pieces: Vec<(u32, Entity)>,
    pub interior_light: Option<Entity>,
    pub check_timer: f32,
}

/// Builds a subdivided box mesh with baked 1:1 metric `size` so vertex deformation works in true meters.
pub fn build_deformable_box_mesh(size: Vec3, subdiv: u32) -> Mesh {
    let n = subdiv.clamp(2, 8) as usize;
    let hx = size.x * 0.5;
    let hy = size.y * 0.5;
    let hz = size.z * 0.5;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(6 * (n + 1) * (n + 1));
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(6 * (n + 1) * (n + 1));
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(6 * (n + 1) * (n + 1));
    let mut indices: Vec<u32> = Vec::with_capacity(6 * n * n * 6);

    // 6 faces: (+Z, -Z, +X, -X, +Y, -Y)
    let faces: [(Vec3, Vec3, Vec3); 6] = [
        (Vec3::Z * hz, Vec3::X * hx, Vec3::Y * hy),
        (-Vec3::Z * hz, -Vec3::X * hx, Vec3::Y * hy),
        (Vec3::X * hx, -Vec3::Z * hz, Vec3::Y * hy),
        (-Vec3::X * hx, Vec3::Z * hz, Vec3::Y * hy),
        (Vec3::Y * hy, Vec3::X * hx, -Vec3::Z * hz),
        (-Vec3::Y * hy, Vec3::X * hx, Vec3::Z * hz),
    ];

    for (center, right, up) in faces {
        let base = positions.len() as u32;
        let face_n = center.normalize_or_zero().to_array();
        for iy in 0..=n {
            let v = iy as f32 / n as f32;
            let sy = v * 2.0 - 1.0;
            for ix in 0..=n {
                let u = ix as f32 / n as f32;
                let sx = u * 2.0 - 1.0;
                let p = center + right * sx + up * sy;
                positions.push(p.to_array());
                normals.push(face_n);
                uvs.push([u, 1.0 - v]);
            }
        }
        let stride = (n + 1) as u32;
        for iy in 0..n as u32 {
            for ix in 0..n as u32 {
                let i0 = base + iy * stride + ix;
                let i1 = i0 + 1;
                let i2 = i0 + stride;
                let i3 = i2 + 1;
                indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
            }
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    let _ = mesh.generate_tangents();
    mesh
}

pub fn recompute_mesh_normals(mesh: &mut Mesh) {
    let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return;
    };
    let Some(Indices::U32(indices)) = mesh.indices() else {
        return;
    };

    let mut accum = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let a = Vec3::from_array(positions[tri[0] as usize]);
        let b = Vec3::from_array(positions[tri[1] as usize]);
        let c = Vec3::from_array(positions[tri[2] as usize]);
        let cross = (b - a).cross(c - a);
        accum[tri[0] as usize] += cross;
        accum[tri[1] as usize] += cross;
        accum[tri[2] as usize] += cross;
    }
    let out_norms: Vec<[f32; 3]> = accum
        .into_iter()
        .map(|v| v.normalize_or_zero().to_array())
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, out_norms);
    let _ = mesh.generate_tangents();
}

/// Applies BeamNG-style localized soft-body inward crush, lateral Poisson bulge, and masonry jaggedness.
pub fn apply_mesh_dent(
    mesh: &mut Mesh,
    local_hit: Vec3,
    local_dir: Vec3,
    radius: f32,
    depth: f32,
    material: StructMaterial,
) -> f32 {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    else {
        return 0.0;
    };

    let prof = material.profile();
    let dir = local_dir.normalize_or_zero();
    let r = radius.max(0.25);
    let mut moved = 0.0f32;

    for (idx, pos) in positions.iter_mut().enumerate() {
        let p = Vec3::from_array(*pos);
        let d_vec = p - local_hit;
        let dist = d_vec.length();
        if dist >= r {
            continue;
        }
        let t = 1.0 - dist / r;
        let w = t * t * (3.0 - 2.0 * t);

        // Lateral expansion perpendicular to impact axis proportional to ductility
        let radial = d_vec - dir * d_vec.dot(dir);
        let bulge = radial.normalize_or_zero() * (depth * prof.plastic_ratio * 0.38 * w);

        // Brittle concrete/brick/glass splinters jaggedly at edges
        let jitter = if prof.plastic_ratio < 0.25 {
            let h = (((idx as u32).wrapping_mul(747796405) ^ 0x9e37_79b9) % 100) as f32 / 100.0;
            (h - 0.5) * depth * 0.42 * w
        } else {
            0.0
        };

        let delta = dir * (depth * w + jitter) + bulge;
        let next = p + delta;
        *pos = next.to_array();
        moved = moved.max(delta.length());
    }

    recompute_mesh_normals(mesh);
    moved
}

/// Checks building load-bearing ground supports and foundation terrain contact every 0.20s.
/// Weakened structures visibly sag/tilt; failed structures detach into tumbling physics debris.
pub fn sync_building_structural_integrity(
    mut commands: Commands,
    time: Res<Time>,
    gen_res: Res<crate::WorldGenRes>,
    chunks: Res<crate::terrain::ChunkRegistry>,
    mut logs: ResMut<crate::ui::TerminalLog>,
    mut shake: ResMut<crate::camera::CameraShake>,
    mut ev_vfx: EventWriter<crate::vfx::VfxBurstEvent>,
    mut ev_audio: EventWriter<crate::audio::AudioEvent>,
    q_pieces: Query<&RigidBody, With<crate::terrain::InteriorPieceTag>>,
    mut q_roots: Query<(Entity, &GlobalTransform, &mut BuildingStructuralRoot)>,
    mut q_upper: Query<(
        &BuildingUpperSection,
        &mut Transform,
        &GlobalTransform,
    )>,
    q_all_ground: Query<(Entity, &GlobalTransform), Without<BuildingUpperSection>>,
    q_debris: Query<Entity, With<DynamicDebrisMarker>>,
) {
    let dt = time.delta_secs();
    let active_debris = q_debris.iter().count();

    for (_root_ent, _root_gtf, mut root) in &mut q_roots {
        if root.collapsed {
            continue;
        }
        root.check_timer += dt;
        if root.check_timer < 0.20 {
            continue;
        }
        root.check_timer = 0.0;

        // 1) Update ground-floor load-bearing piece status (missing OR knocked Dynamic = lost support)
        let piece_list = root.ground_pieces.clone();
        for (pid, pent) in piece_list {
            let intact = matches!(q_pieces.get(pent), Ok(RigidBody::Static));
            root.solver.set_piece_intact(pid, intact);
        }

        // 2) Sample actual SDF foundation support under the 4 building corners
        let ops = crate::terrain::collect_nearby_voxel_ops(
            &chunks.deltas,
            root.face,
            root.origin.x,
            root.origin.z,
        );
        let hx = root.width * 0.42;
        let hz = root.depth * 0.42;
        let corners = [
            (-hx, -hz),
            (hx, -hz),
            (-hx, hz),
            (hx, hz),
        ];
        for (c_idx, (lx, lz)) in corners.into_iter().enumerate() {
            let wpos = root.origin + root.rot * Vec3::new(lx, -0.45, lz);
            let (sdf, _) = sample_world_sdf(&gen_res.0, root.face, wpos.x, wpos.y, wpos.z, &ops);
            // If air (`sdf > 0.45`) extends beneath the slab corner, ground support under that corner is gone
            root.solver.set_corner_grounded(c_idx, sdf <= 0.45);
        }

        let status = root.solver.evaluate();
        if !status.collapsed {
            if status.sag_m > 0.001 {
                let tilt_ax = Vec3::from_array(status.tilt_axis).normalize_or_zero();
                let tilt_rad = (status.sag_m * 0.35).min(0.14);
                let tilt_q = if tilt_ax.length_squared() > 0.01 {
                    Quat::from_axis_angle(tilt_ax, tilt_rad)
                } else {
                    Quat::IDENTITY
                };
                for &u_ent in &root.upper_sections {
                    if let Ok((sec, mut tf, _)) = q_upper.get_mut(u_ent) {
                        tf.translation = sec.base_local_pos - Vec3::Y * status.sag_m;
                        tf.rotation = tilt_q;
                    }
                }
            }
            continue;
        }

        // 3) Full structural collapse! Convert upper stories + remaining ground walls into tumbling physics debris
        root.collapsed = true;
        if let Some(light_ent) = root.interior_light.take() {
            commands.entity(light_ent).despawn_recursive();
        }
        shake.add_trauma(0.75);
        ev_audio.send(crate::audio::AudioEvent(crate::audio::AudioKind::CollapseRumble));
        ev_vfx.send(crate::vfx::VfxBurstEvent {
            pos: root.origin + Vec3::Y * 1.8,
            normal: Vec3::Y,
            kind: crate::vfx::VfxKind::CollapseCloud,
            count: 18,
        });
        logs.push("STRUCTURAL COLLAPSE! Supports failed; building coming down.".into());

        let tilt_ax = Vec3::from_array(status.tilt_axis).normalize_or_zero();
        let fall_push = root.rot * Vec3::new(-tilt_ax.z, 0.0, tilt_ax.x) * 2.4;

        let mut spawned = 0usize;
        for &u_ent in &root.upper_sections {
            if let Ok((sec, _tf, u_gtf)) = q_upper.get(u_ent) {
                let w_pos = u_gtf.translation();
                let w_rot = u_gtf.to_scale_rotation_translation().1;
                let mut ec = commands.entity(u_ent);
                ec.remove_parent();
                if active_debris + spawned < MAX_ACTIVE_DEBRIS + 24 {
                    ec.insert((
                        Transform::from_translation(w_pos).with_rotation(w_rot),
                        RigidBody::Dynamic,
                        Collider::cuboid(sec.size.x, sec.size.y, sec.size.z),
                        Restitution::new(0.12),
                        Friction::new(0.78),
                        LinearVelocity(fall_push + Vec3::new(0.0, -1.6, 0.0)),
                        AngularVelocity(root.rot * tilt_ax * 0.85),
                        DeformableBody::new(sec.size, sec.material, true),
                        DynamicDebrisMarker,
                    ));
                    spawned += 1;
                } else {
                    ec.despawn_recursive();
                }
            }
        }

        for (i, &(_pid, g_ent)) in root.ground_pieces.iter().enumerate() {
            if let Ok((_, g_gtf)) = q_all_ground.get(g_ent) {
                let w_pos = g_gtf.translation();
                let w_rot = g_gtf.to_scale_rotation_translation().1;
                let out = (w_pos - root.origin).with_y(0.0).normalize_or_zero() * 2.2;
                let spin = ((i % 5) as f32 - 2.0) * 0.6;
                let mut ec = commands.entity(g_ent);
                ec.remove_parent();
                ec.insert((
                    Transform::from_translation(w_pos).with_rotation(w_rot),
                    RigidBody::Dynamic,
                    Restitution::new(0.16),
                    Friction::new(0.75),
                    LinearVelocity(out + Vec3::new(0.0, -0.8, 0.0)),
                    AngularVelocity(Vec3::new(spin, spin * 0.5, -spin)),
                    DynamicDebrisMarker,
                ));
            }
        }
    }
}

/// Applies BeamNG-style vertex denting and brittle fracturing whenever `DeformableBody` entities slam into anything.
pub fn process_deformable_impacts(
    mut commands: Commands,
    mut collisions: EventReader<CollisionStarted>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut shake: ResMut<crate::camera::CameraShake>,
    mut ev_vfx: EventWriter<crate::vfx::VfxBurstEvent>,
    mut ev_audio: EventWriter<crate::audio::AudioEvent>,
    mut q_bodies: Query<(
        &GlobalTransform,
        &Mesh3d,
        &MeshMaterial3d<StandardMaterial>,
        &mut DeformableBody,
        Option<&LinearVelocity>,
    )>,
    q_transforms: Query<&GlobalTransform>,
    q_debris: Query<Entity, With<DynamicDebrisMarker>>,
) {
    let mut active_debris = q_debris.iter().count();

    for CollisionStarted(a, b) in collisions.read() {
        for (target, other) in [(*a, *b), (*b, *a)] {
            let Ok(other_gtf) = q_transforms.get(other) else {
                continue;
            };
            let Ok((gtf, mesh_h, mat_h, mut body, vel_opt)) = q_bodies.get_mut(target) else {
                continue;
            };
            let speed = vel_opt
                .map(|v| v.0.length())
                .unwrap_or(0.0)
                .max(body.last_vel.length());
            if speed < 2.6 {
                continue;
            }
            let world_hit_dir = (gtf.translation() - other_gtf.translation()).normalize_or_zero();
            let (_, rot, _) = gtf.to_scale_rotation_translation();
            let local_dir = rot.inverse() * world_hit_dir;
            let local_hit = rot.inverse() * (other_gtf.translation() - gtf.translation());
            let clamped_hit = Vec3::new(
                local_hit.x.clamp(-body.size.x * 0.5, body.size.x * 0.5),
                local_hit.y.clamp(-body.size.y * 0.5, body.size.y * 0.5),
                local_hit.z.clamp(-body.size.z * 0.5, body.size.z * 0.5),
            );
            let depth = ((speed - 2.2) * 0.065).clamp(0.06, 0.42);
            let radius = (body.size.min_element() * 0.85).clamp(0.45, 2.2);

            if let Some(mesh) = meshes.get_mut(&mesh_h.0) {
                let moved =
                    apply_mesh_dent(mesh, clamped_hit, local_dir, radius, depth, body.material);
                body.deform_amount += moved;
                body.dent_count += 1;
            }
            body.integrity -= (speed * 0.08).clamp(0.12, 0.55);
            shake.add_trauma((speed * 0.035).clamp(0.06, 0.35));
            ev_audio.send(crate::audio::AudioEvent(crate::audio::AudioKind::ToolHit));
            let vfx_kind = match body.material {
                StructMaterial::Timber => crate::vfx::VfxKind::WoodSplinter,
                StructMaterial::Steel | StructMaterial::ScrapSheet => crate::vfx::VfxKind::Spark,
                _ => crate::vfx::VfxKind::ConcreteDebris,
            };
            ev_vfx.send(crate::vfx::VfxBurstEvent {
                pos: gtf.translation(),
                normal: world_hit_dir,
                kind: vfx_kind,
                count: 6,
            });

            if body.integrity <= 0.0 && body.fracturable && body.size.max_element() > 0.65 {
                let base_pos = gtf.translation();
                let mat_clone = mat_h.0.clone();
                let b_sz = body.size;
                let b_mat = body.material;
                commands.entity(target).despawn_recursive();
                if active_debris + 3 <= MAX_ACTIVE_DEBRIS {
                    spawn_rubble_shards(&mut commands, &mut meshes, base_pos, b_sz, b_mat, mat_clone);
                    active_debris += 3;
                }
            }
        }
    }

    for (_, _, _, mut body, vel_opt) in &mut q_bodies {
        if let Some(v) = vel_opt {
            body.last_vel = v.0;
        }
    }
}

pub fn spawn_rubble_shards(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    center: Vec3,
    parent_size: Vec3,
    material: StructMaterial,
    mat_handle: Handle<StandardMaterial>,
) {
    let shard_sz = Vec3::new(
        (parent_size.x * 0.42).clamp(0.28, 1.4),
        (parent_size.y * 0.36).clamp(0.24, 1.2),
        (parent_size.z * 0.42).clamp(0.28, 1.4),
    );
    let offsets = [
        Vec3::new(-0.35, 0.15, -0.25),
        Vec3::new(0.35, 0.25, 0.20),
        Vec3::new(0.0, 0.35, -0.35),
    ];
    for (idx, off) in offsets.into_iter().enumerate() {
        let mut mesh = build_deformable_box_mesh(shard_sz, 2);
        let _ = apply_mesh_dent(
            &mut mesh,
            Vec3::new(0.0, shard_sz.y * 0.25, 0.0),
            Vec3::new(0.4, -0.8, 0.3),
            shard_sz.max_element(),
            0.09,
            material,
        );
        let vel = Vec3::new((idx as f32 - 1.0) * 2.2, 2.4, ((idx % 2) as f32 - 0.5) * 2.0);
        let mut body = DeformableBody::new(shard_sz, material, false);
        body.lifetime = Some(45.0);
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat_handle.clone()),
            Transform::from_translation(center + off),
            RigidBody::Dynamic,
            Collider::cuboid(shard_sz.x, shard_sz.y, shard_sz.z),
            Restitution::new(0.18),
            Friction::new(0.75),
            LinearVelocity(vel),
            AngularVelocity(Vec3::new(2.2, -1.6, 1.9)),
            body,
            DynamicDebrisMarker,
        ));
    }
}

/// Applies a direct `[LMB]` melee / tool strike dent onto a deformable piece or loose dynamic object.
/// Returns `true` if the target broke free or shattered into debris.
pub fn strike_deformable_entity(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    shake: &mut crate::camera::CameraShake,
    ev_vfx: &mut EventWriter<crate::vfx::VfxBurstEvent>,
    ev_audio: &mut EventWriter<crate::audio::AudioEvent>,
    target: Entity,
    world_hit: Vec3,
    hit_dir: Vec3,
    gtf: &GlobalTransform,
    mesh_handle: &Handle<Mesh>,
    mat_handle: &Handle<StandardMaterial>,
    body: &mut DeformableBody,
    is_static: bool,
) -> (bool, &'static str) {
    let (_, rot, _) = gtf.to_scale_rotation_translation();
    let local_dir = (rot.inverse() * hit_dir).normalize_or_zero();
    let local_hit = rot.inverse() * (world_hit - gtf.translation());
    let radius = (body.size.min_element() * 1.15).clamp(0.48, 1.85);

    if let Some(mesh) = meshes.get_mut(mesh_handle) {
        let moved = apply_mesh_dent(mesh, local_hit, local_dir, radius, 0.16, body.material);
        body.deform_amount += moved;
        body.dent_count += 1;
    }

    let vfx_kind = match body.material {
        StructMaterial::Timber => crate::vfx::VfxKind::WoodSplinter,
        StructMaterial::Steel | StructMaterial::ScrapSheet => crate::vfx::VfxKind::Spark,
        _ => crate::vfx::VfxKind::ConcreteDebris,
    };
    ev_vfx.send(crate::vfx::VfxBurstEvent {
        pos: world_hit,
        normal: -hit_dir,
        kind: vfx_kind,
        count: 8,
    });
    ev_audio.send(crate::audio::AudioEvent(crate::audio::AudioKind::ToolHit));
    shake.add_trauma(0.24);

    let damage = match body.material {
        StructMaterial::Glass => 1.0,
        StructMaterial::Timber | StructMaterial::ScrapSheet => 0.45,
        StructMaterial::StuccoBrick => 0.36,
        StructMaterial::Concrete | StructMaterial::Steel => 0.28,
    };
    body.integrity -= damage;

    if body.integrity <= 0.0 {
        shake.add_trauma(0.42);
        ev_audio.send(crate::audio::AudioEvent(crate::audio::AudioKind::Deconstruct));
        ev_vfx.send(crate::vfx::VfxBurstEvent {
            pos: gtf.translation(),
            normal: Vec3::Y,
            kind: crate::vfx::VfxKind::Dust,
            count: 10,
        });
        if is_static {
            // Knock wall / furniture / section loose into live tumbling physics debris
            let w_pos = gtf.translation();
            let w_rot = rot;
            commands.entity(target).remove_parent();
            commands.entity(target).insert((
                Transform::from_translation(w_pos).with_rotation(w_rot),
                RigidBody::Dynamic,
                Restitution::new(0.18),
                Friction::new(0.74),
                LinearVelocity(hit_dir * 3.8 + Vec3::new(0.0, 1.4, 0.0)),
                AngularVelocity(Vec3::new(1.8, -2.4, 1.2)),
                DynamicDebrisMarker,
            ));
            return (true, "Smashed loose into tumbling physics debris!");
        } else if body.fracturable {
            let pos = gtf.translation();
            let sz = body.size;
            let mat = body.material;
            let mh = mat_handle.clone();
            commands.entity(target).despawn_recursive();
            spawn_rubble_shards(commands, meshes, pos, sz, mat, mh);
            return (true, "Shattered object into rubble shards!");
        }
    }

    (false, "Dented and buckled structure!")
}

/// Spawns a real physical tossed crate / inventory item with soft-body vertex deformation.
pub fn spawn_tossed_physical_item(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &crate::models::ModelAssets,
    spawn_pos: Vec3,
    throw_vel: Vec3,
    item: Option<ItemKind>,
) {
    let (size, material, mat_handle) = match item {
        Some(ItemKind::RawVilhaelmite) => (
            Vec3::new(0.42, 0.42, 0.42),
            StructMaterial::Concrete,
            assets.vilhaelmite_mat.clone(),
        ),
        Some(ItemKind::ScrapMetal) | Some(ItemKind::Wrench) | Some(ItemKind::Pickaxe) => (
            Vec3::new(0.48, 0.30, 0.44),
            StructMaterial::Steel,
            assets.vegab_steel_mat.clone(),
        ),
        Some(ItemKind::CleanWater) | Some(ItemKind::GlassVial) => (
            Vec3::new(0.28, 0.42, 0.28),
            StructMaterial::Glass,
            assets.glass_curtain_mat.clone(),
        ),
        _ => (
            Vec3::new(0.54, 0.44, 0.54),
            StructMaterial::Timber,
            assets.timber_mat.clone(),
        ),
    };
    let mesh = build_deformable_box_mesh(size, 3);
    let mut body = DeformableBody::new(size, material, item.is_none());
    body.pickup_item = item;
    if item.is_none() {
        body.lifetime = Some(60.0);
    }

    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(mat_handle),
        Transform::from_translation(spawn_pos),
        RigidBody::Dynamic,
        Collider::cuboid(size.x, size.y, size.z),
        Restitution::new(0.28),
        Friction::new(0.68),
        LinearVelocity(throw_vel),
        AngularVelocity(Vec3::new(4.2, 2.8, -3.5)),
        body,
        DynamicDebrisMarker,
    ));
}

pub fn tick_debris_lifetimes(
    mut commands: Commands,
    time: Res<Time>,
    mut q_debris: Query<(Entity, &mut DeformableBody), With<DynamicDebrisMarker>>,
) {
    let dt = time.delta_secs();
    for (ent, mut body) in &mut q_debris {
        if let Some(ref mut life) = body.lifetime {
            *life -= dt;
            if *life <= 0.0 {
                commands.entity(ent).despawn_recursive();
            }
        }
    }
}
