use bevy::prelude::*;

pub const MAX_VFX_PARTICLES: usize = 140;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VfxKind {
    Dust,
    ConcreteDebris,
    WoodSplinter,
    Spark,
    CollapseCloud,
}

#[derive(Event, Debug, Clone, Copy)]
pub struct VfxBurstEvent {
    pub pos: Vec3,
    pub normal: Vec3,
    pub kind: VfxKind,
    pub count: u8,
}

#[derive(Component)]
pub struct VfxParticle {
    pub vel: Vec3,
    pub gravity: f32,
    pub life: f32,
    pub max_life: f32,
    pub start_scale: Vec3,
}

pub fn spawn_vfx_bursts(
    mut commands: Commands,
    mut events: EventReader<VfxBurstEvent>,
    assets: Res<crate::models::ModelAssets>,
    q_existing: Query<Entity, With<VfxParticle>>,
) {
    let mut active = q_existing.iter().count();
    for (ev_idx, ev) in events.read().enumerate() {
        let base_n = ev.normal.normalize_or_zero();
        let n = if base_n.length_squared() < 0.01 {
            Vec3::Y
        } else {
            base_n
        };
        let count = (ev.count as usize).clamp(1, 24);
        for i in 0..count {
            if active >= MAX_VFX_PARTICLES {
                break;
            }
            active += 1;
            let h = ((ev_idx * 131 + i * 73 + 17) as f32).sin();
            let h2 = ((ev_idx * 97 + i * 53 + 29) as f32).cos();
            let h3 = ((ev_idx * 61 + i * 41 + 11) as f32).sin();
            let spread = Vec3::new(h, h2.abs() + 0.25, h3).normalize_or_zero();

            let (mat, speed, grav, max_life, scale) = match ev.kind {
                VfxKind::Dust => (
                    assets.plaster_mat.clone(),
                    1.6 + h.abs() * 2.4,
                    2.5,
                    0.55 + h2.abs() * 0.35,
                    Vec3::splat(0.11),
                ),
                VfxKind::ConcreteDebris => (
                    assets.concrete_mat.clone(),
                    2.8 + h.abs() * 4.2,
                    11.0,
                    0.85 + h2.abs() * 0.5,
                    Vec3::new(0.10, 0.08, 0.12),
                ),
                VfxKind::WoodSplinter => (
                    assets.timber_mat.clone(),
                    3.0 + h.abs() * 3.8,
                    9.8,
                    0.75 + h2.abs() * 0.45,
                    Vec3::new(0.05, 0.05, 0.22),
                ),
                VfxKind::Spark => (
                    assets.flare_mat.clone(),
                    4.2 + h.abs() * 5.0,
                    7.5,
                    0.28 + h2.abs() * 0.22,
                    Vec3::splat(0.045),
                ),
                VfxKind::CollapseCloud => (
                    assets.plaster_mat.clone(),
                    2.2 + h.abs() * 3.5,
                    1.2,
                    1.25 + h2.abs() * 0.75,
                    Vec3::splat(0.32),
                ),
            };

            let dir = (n * 0.65 + spread * 0.85).normalize_or_zero();
            commands.spawn((
                VfxParticle {
                    vel: dir * speed,
                    gravity: grav,
                    life: max_life,
                    max_life,
                    start_scale: scale,
                },
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(mat),
                Transform::from_translation(ev.pos + dir * 0.08).with_scale(scale),
            ));
        }
    }
}

pub fn tick_vfx_particles(
    time: Res<Time>,
    mut commands: Commands,
    mut q: Query<(Entity, &mut VfxParticle, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (ent, mut p, mut tf) in &mut q {
        p.life -= dt;
        if p.life <= 0.0 {
            commands.entity(ent).despawn();
            continue;
        }
        p.vel.y -= p.gravity * dt;
        tf.translation += p.vel * dt;
        tf.rotate_y(dt * 3.2);
        tf.rotate_x(dt * 2.1);
        let t = (p.life / p.max_life).clamp(0.0, 1.0);
        tf.scale = p.start_scale * (0.25 + t * 0.75);
    }
}
