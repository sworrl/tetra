use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StructMaterial {
    Concrete,
    Timber,
    Steel,
    StuccoBrick,
    Glass,
    ScrapSheet,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialProfile {
    pub density_kg_m3: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub yield_strain: f32,
    pub break_strain: f32,
    pub fracture_energy_j: f32,
    pub plastic_ratio: f32,
}

impl StructMaterial {
    pub fn profile(self) -> MaterialProfile {
        match self {
            StructMaterial::Steel => MaterialProfile {
                density_kg_m3: 7850.0,
                stiffness: 38_000.0,
                damping: 260.0,
                yield_strain: 0.015,
                break_strain: 0.14,
                fracture_energy_j: 420.0,
                plastic_ratio: 0.82,
            },
            StructMaterial::Concrete => MaterialProfile {
                density_kg_m3: 2400.0,
                stiffness: 42_000.0,
                damping: 340.0,
                yield_strain: 0.004,
                break_strain: 0.032,
                fracture_energy_j: 190.0,
                plastic_ratio: 0.15,
            },
            StructMaterial::StuccoBrick => MaterialProfile {
                density_kg_m3: 1850.0,
                stiffness: 30_000.0,
                damping: 240.0,
                yield_strain: 0.005,
                break_strain: 0.038,
                fracture_energy_j: 140.0,
                plastic_ratio: 0.18,
            },
            StructMaterial::Timber => MaterialProfile {
                density_kg_m3: 620.0,
                stiffness: 16_000.0,
                damping: 180.0,
                yield_strain: 0.012,
                break_strain: 0.085,
                fracture_energy_j: 160.0,
                plastic_ratio: 0.35,
            },
            StructMaterial::ScrapSheet => MaterialProfile {
                density_kg_m3: 3200.0,
                stiffness: 14_000.0,
                damping: 140.0,
                yield_strain: 0.010,
                break_strain: 0.16,
                fracture_energy_j: 210.0,
                plastic_ratio: 0.90,
            },
            StructMaterial::Glass => MaterialProfile {
                density_kg_m3: 2500.0,
                stiffness: 24_000.0,
                damping: 90.0,
                yield_strain: 0.001,
                break_strain: 0.012,
                fracture_energy_j: 45.0,
                plastic_ratio: 0.02,
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StructMaterial::Concrete => "Reinforced Concrete",
            StructMaterial::Timber => "Structural Timber",
            StructMaterial::Steel => "VEGAB Alloy Steel",
            StructMaterial::StuccoBrick => "Stucco Masonry",
            StructMaterial::Glass => "Tempered Glass",
            StructMaterial::ScrapSheet => "Corrugated Scrap Sheet",
        }
    }
}

#[derive(Debug, Clone)]
pub struct StructNode {
    pub pos: [f32; 3],
    pub rest_pos: [f32; 3],
    pub vel: [f32; 3],
    pub mass: f32,
    pub grounded: bool,
}

#[derive(Debug, Clone)]
pub struct StructBeam {
    pub a: usize,
    pub b: usize,
    pub rest_len: f32,
    pub current_rest_len: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub yield_strain: f32,
    pub break_strain: f32,
    pub plastic_ratio: f32,
    pub material: StructMaterial,
    pub intact: bool,
    pub strain: f32,
    pub plastic_deform: f32,
}

#[derive(Debug, Clone)]
pub struct BeamBreak {
    pub midpoint: [f32; 3],
    pub material: StructMaterial,
    pub energy: f32,
}

#[derive(Debug, Clone, Default)]
pub struct StructuralTruss {
    pub nodes: Vec<StructNode>,
    pub beams: Vec<StructBeam>,
}

impl StructuralTruss {
    pub fn add_node(&mut self, pos: [f32; 3], mass: f32, grounded: bool) -> usize {
        let idx = self.nodes.len();
        self.nodes.push(StructNode {
            pos,
            rest_pos: pos,
            vel: [0.0; 3],
            mass: mass.max(0.25),
            grounded,
        });
        idx
    }

    pub fn add_beam(&mut self, a: usize, b: usize, material: StructMaterial, scale: f32) -> usize {
        let pa = self.nodes[a].pos;
        let pb = self.nodes[b].pos;
        let dx = pb[0] - pa[0];
        let dy = pb[1] - pa[1];
        let dz = pb[2] - pa[2];
        let rest_len = (dx * dx + dy * dy + dz * dz).sqrt().max(0.05);
        let prof = material.profile();
        let idx = self.beams.len();
        self.beams.push(StructBeam {
            a,
            b,
            rest_len,
            current_rest_len: rest_len,
            stiffness: prof.stiffness * scale.max(0.1),
            damping: prof.damping * scale.max(0.1),
            yield_strain: prof.yield_strain,
            break_strain: prof.break_strain,
            plastic_ratio: prof.plastic_ratio,
            material,
            intact: true,
            strain: 0.0,
            plastic_deform: 0.0,
        });
        idx
    }

    /// Sub-stepped BeamNG-style axial spring + damper solver with plastic yield & fracture.
    pub fn step(&mut self, dt: f32, gravity: [f32; 3], substeps: usize) -> Vec<BeamBreak> {
        let mut breaks = Vec::new();
        let steps = substeps.max(1);
        let h = dt.clamp(0.0005, 0.05) / steps as f32;
        let n_nodes = self.nodes.len();
        let mut forces = vec![[0.0f32; 3]; n_nodes];

        for _ in 0..steps {
            for i in 0..n_nodes {
                let node = &self.nodes[i];
                if node.grounded {
                    forces[i] = [0.0; 3];
                } else {
                    forces[i] = [
                        gravity[0] * node.mass,
                        gravity[1] * node.mass,
                        gravity[2] * node.mass,
                    ];
                }
            }

            for beam in &mut self.beams {
                if !beam.intact {
                    continue;
                }
                let pa = self.nodes[beam.a].pos;
                let pb = self.nodes[beam.b].pos;
                let dx = pb[0] - pa[0];
                let dy = pb[1] - pa[1];
                let dz = pb[2] - pa[2];
                let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-5);
                let dir = [dx / dist, dy / dist, dz / dist];

                let strain = (dist - beam.current_rest_len) / beam.rest_len.max(0.05);
                beam.strain = strain;

                if strain.abs() > beam.break_strain {
                    beam.intact = false;
                    let energy = 0.5 * beam.stiffness * (dist - beam.current_rest_len).powi(2);
                    breaks.push(BeamBreak {
                        midpoint: [
                            (pa[0] + pb[0]) * 0.5,
                            (pa[1] + pb[1]) * 0.5,
                            (pa[2] + pb[2]) * 0.5,
                        ],
                        material: beam.material,
                        energy,
                    });
                    continue;
                }

                // Permanent plastic buckling/stretching beyond yield limit
                if strain.abs() > beam.yield_strain {
                    let excess = strain.abs() - beam.yield_strain;
                    let shift = strain.signum() * excess * beam.plastic_ratio * 0.35 * beam.rest_len;
                    beam.current_rest_len = (beam.current_rest_len + shift)
                        .clamp(beam.rest_len * 0.45, beam.rest_len * 1.45);
                    beam.plastic_deform += shift.abs() / beam.rest_len;
                }

                let va = self.nodes[beam.a].vel;
                let vb = self.nodes[beam.b].vel;
                let rel_v = [vb[0] - va[0], vb[1] - va[1], vb[2] - va[2]];
                let axial_v = rel_v[0] * dir[0] + rel_v[1] * dir[1] + rel_v[2] * dir[2];
                // Rigs-of-Rods style compressive buckling: columns lose 65% axial stiffness past 85% compressive yield
                let eff_stiffness = if strain < -beam.yield_strain * 0.85 {
                    beam.stiffness * 0.35
                } else {
                    beam.stiffness
                };
                let spring_f =
                    eff_stiffness * (dist - beam.current_rest_len) + beam.damping * axial_v;

                let f = [dir[0] * spring_f, dir[1] * spring_f, dir[2] * spring_f];
                forces[beam.a][0] += f[0];
                forces[beam.a][1] += f[1];
                forces[beam.a][2] += f[2];
                forces[beam.b][0] -= f[0];
                forces[beam.b][1] -= f[1];
                forces[beam.b][2] -= f[2];
            }

            for i in 0..n_nodes {
                let node = &mut self.nodes[i];
                if node.grounded {
                    node.vel = [0.0; 3];
                    continue;
                }
                let inv_m = 1.0 / node.mass;
                node.vel[0] = (node.vel[0] + forces[i][0] * inv_m * h) * 0.996;
                node.vel[1] = (node.vel[1] + forces[i][1] * inv_m * h) * 0.996;
                node.vel[2] = (node.vel[2] + forces[i][2] * inv_m * h) * 0.996;
                node.pos[0] += node.vel[0] * h;
                node.pos[1] += node.vel[1] * h;
                node.pos[2] += node.vel[2] * h;
            }
        }

        breaks
    }

    pub fn apply_impulse(&mut self, impact_pos: [f32; 3], radius: f32, impulse: [f32; 3]) {
        let r2 = (radius * radius).max(0.01);
        for node in &mut self.nodes {
            if node.grounded {
                continue;
            }
            let dx = node.pos[0] - impact_pos[0];
            let dy = node.pos[1] - impact_pos[1];
            let dz = node.pos[2] - impact_pos[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= r2 {
                let falloff = 1.0 - (d2 / r2).sqrt();
                let inv_m = 1.0 / node.mass;
                node.vel[0] += impulse[0] * falloff * inv_m;
                node.vel[1] += impulse[1] * falloff * inv_m;
                node.vel[2] += impulse[2] * falloff * inv_m;
            }
        }
    }

    pub fn apply_shockwave_impulse(&mut self, center: [f32; 3], radius: f32, magnitude: f32) {
        let r = radius.max(0.1);
        let r2 = r * r;
        for node in &mut self.nodes {
            if node.grounded {
                continue;
            }
            let dx = node.pos[0] - center[0];
            let dy = node.pos[1] - center[1];
            let dz = node.pos[2] - center[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= r2 {
                let d = d2.sqrt().max(0.05);
                let falloff = (1.0 - d / r) * magnitude / node.mass;
                node.vel[0] += (dx / d) * falloff;
                node.vel[1] += (dy / d + 0.35) * falloff;
                node.vel[2] += (dz / d) * falloff;
            }
        }
    }

    pub fn intact_beam_count(&self) -> usize {
        self.beams.iter().filter(|b| b.intact).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SupportStatus {
    pub intact_ratio: f32,
    pub sag_m: f32,
    pub tilt_axis: [f32; 3],
    pub collapsed: bool,
    pub unsupported_quadrants: u8,
}

#[derive(Debug, Clone)]
struct SupportPiece {
    quadrant_mask: u8,
    weight: f32,
    intact: bool,
    lx: f32,
    lz: f32,
}

/// Evaluates whether a multi-story structure has enough load-bearing ground-floor walls
/// and terrain foundation contact to stay upright without sagging or collapsing.
#[derive(Debug, Clone)]
pub struct BuildingSupportSolver {
    pieces: HashMap<u32, SupportPiece>,
    /// Ground support under NW (-x,-z), NE (+x,-z), SW (-x,+z), SE (+x,+z).
    corner_grounded: [bool; 4],
}

impl Default for BuildingSupportSolver {
    fn default() -> Self {
        Self {
            pieces: HashMap::new(),
            corner_grounded: [true; 4],
        }
    }
}

impl BuildingSupportSolver {
    pub fn register_support(
        &mut self,
        piece_id: u32,
        local_x: f32,
        local_z: f32,
        size_x: f32,
        size_z: f32,
        weight: f32,
    ) {
        let mut mask = 0u8;
        let min_x = local_x - size_x * 0.5;
        let max_x = local_x + size_x * 0.5;
        let min_z = local_z - size_z * 0.5;
        let max_z = local_z + size_z * 0.5;
        if min_x <= 0.4 && min_z <= 0.4 {
            mask |= 1; // NW
        }
        if max_x >= -0.4 && min_z <= 0.4 {
            mask |= 2; // NE
        }
        if min_x <= 0.4 && max_z >= -0.4 {
            mask |= 4; // SW
        }
        if max_x >= -0.4 && max_z >= -0.4 {
            mask |= 8; // SE
        }
        if mask == 0 {
            mask = 15;
        }
        self.pieces.insert(
            piece_id,
            SupportPiece {
                quadrant_mask: mask,
                weight: weight.max(0.1),
                intact: true,
                lx: local_x,
                lz: local_z,
            },
        );
    }

    pub fn set_piece_intact(&mut self, piece_id: u32, intact: bool) {
        if let Some(p) = self.pieces.get_mut(&piece_id) {
            p.intact = intact;
        }
    }

    pub fn set_corner_grounded(&mut self, corner_idx: usize, grounded: bool) {
        if let Some(slot) = self.corner_grounded.get_mut(corner_idx) {
            *slot = grounded;
        }
    }

    pub fn evaluate(&self) -> SupportStatus {
        let mut total_w = 0.0f32;
        let mut intact_w = 0.0f32;
        let mut quad_total = [0.0f32; 4];
        let mut quad_intact = [0.0f32; 4];
        let mut com_x = 0.0f32;
        let mut com_z = 0.0f32;
        let mut miss_x = 0.0f32;
        let mut miss_z = 0.0f32;

        for p in self.pieces.values() {
            total_w += p.weight;
            for q in 0..4 {
                if (p.quadrant_mask & (1 << q)) != 0 {
                    quad_total[q] += p.weight;
                    if p.intact && self.corner_grounded[q] {
                        quad_intact[q] += p.weight;
                    }
                }
            }
            if p.intact {
                intact_w += p.weight;
                com_x += p.lx * p.weight;
                com_z += p.lz * p.weight;
            } else {
                miss_x += p.lx * p.weight;
                miss_z += p.lz * p.weight;
            }
        }

        let grounded_corners = self.corner_grounded.iter().filter(|&&g| g).count();
        if total_w <= 0.001 {
            return SupportStatus {
                intact_ratio: if grounded_corners >= 3 { 1.0 } else { 0.0 },
                sag_m: 0.0,
                tilt_axis: [1.0, 0.0, 0.0],
                collapsed: grounded_corners <= 1,
                unsupported_quadrants: (4 - grounded_corners) as u8,
            };
        }

        let ground_factor = grounded_corners as f32 / 4.0;
        let intact_ratio = ((intact_w / total_w) * ground_factor.sqrt()).clamp(0.0, 1.0);

        let mut unsupported_quadrants = 0u8;
        let quad_offsets = [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
        for q in 0..4 {
            if !self.corner_grounded[q] {
                unsupported_quadrants += 1;
                miss_x += quad_offsets[q].0 * 2.5;
                miss_z += quad_offsets[q].1 * 2.5;
            } else if quad_total[q] > 0.05 && (quad_intact[q] / quad_total[q]) < 0.22 {
                unsupported_quadrants += 1;
            }
        }

        let dir_x = if miss_x.abs() + miss_z.abs() > 0.05 {
            miss_x
        } else if intact_w > 0.05 {
            -(com_x / intact_w)
        } else {
            0.3
        };
        let dir_z = if miss_x.abs() + miss_z.abs() > 0.05 {
            miss_z
        } else if intact_w > 0.05 {
            -(com_z / intact_w)
        } else {
            1.0
        };

        // Tipping around horizontal axis perpendicular to weak vector (+Y cross weak_dir)
        let len = (dir_x * dir_x + dir_z * dir_z).sqrt().max(0.001);
        let tilt_axis = [dir_z / len, 0.0, -dir_x / len];

        let collapsed = intact_ratio < 0.52 || unsupported_quadrants >= 2;
        let sag_m = if collapsed {
            0.35
        } else if intact_ratio < 0.92 || unsupported_quadrants > 0 {
            ((1.0 - intact_ratio) * 0.42 + unsupported_quadrants as f32 * 0.06).min(0.28)
        } else {
            0.0
        };

        SupportStatus {
            intact_ratio,
            sag_m,
            tilt_axis,
            collapsed,
            unsupported_quadrants,
        }
    }
}
