use tetra_core::{
    sample_tetra_gravity, ChunkCoord, ChunkDelta, Face, Season, WeatherKind, CHUNK_SIZE,
};
use tetra_worldgen::{ChunkTerrain, GroundKind, PropKind};

#[derive(Debug, Clone)]
pub struct WaterChunk {
    pub coord: ChunkCoord,
    pub depths: Vec<f32>,
}

impl WaterChunk {
    pub fn init_from_terrain(terrain: &ChunkTerrain, delta: Option<&ChunkDelta>) -> Self {
        let mut depths = vec![0.0_f32; CHUNK_SIZE * CHUNK_SIZE];
        if terrain.coord.face == Face::Chasma {
            return Self {
                coord: terrain.coord,
                depths,
            };
        }

        for lz in 0..CHUNK_SIZE {
            for lx in 0..CHUNK_SIZE {
                let idx = lz * CHUNK_SIZE + lx;
                if terrain.ground[idx] == GroundKind::Water {
                    depths[idx] = 0.9;
                }
            }
        }
        for prop in &terrain.props {
            if prop.kind == PropKind::WaterPump {
                let idx = prop.lz as usize * CHUNK_SIZE + prop.lx as usize;
                depths[idx] = depths[idx].max(0.28);
            }
        }
        if let Some(d) = delta {
            for def in &d.height_deltas {
                if def.dh < -2.0 && terrain.coord.face == Face::Innangaard {
                    let idx = def.lz as usize * CHUNK_SIZE + def.lx as usize;
                    depths[idx] = depths[idx].max(0.12);
                }
            }
        }

        Self {
            coord: terrain.coord,
            depths,
        }
    }

    pub fn depth_at(&self, lx: usize, lz: usize) -> f32 {
        self.depths[lz * CHUNK_SIZE + lx]
    }
}

fn tile_ground_height(terrain: &ChunkTerrain, delta: Option<&ChunkDelta>, lx: usize, lz: usize) -> f32 {
    let side = CHUNK_SIZE + 1;
    let h00 = terrain.heights[lz * side + lx];
    let h10 = terrain.heights[lz * side + lx + 1];
    let h01 = terrain.heights[(lz + 1) * side + lx];
    let h11 = terrain.heights[(lz + 1) * side + lx + 1];
    let base = (h00 + h10 + h01 + h11) * 0.25;
    let dh = delta
        .map(|d| d.height_offset_at(lx as u8, lz as u8))
        .unwrap_or(0.0);
    base + dh
}

/// Steps cellular shallow water flow biased by tetrahedral gravity and weather precipitation/evaporation.
pub fn step_water_chunk(
    water: &mut WaterChunk,
    terrain: &ChunkTerrain,
    delta: Option<&ChunkDelta>,
    weather: WeatherKind,
    season: Season,
    dt_secs: f32,
) {
    let dt = dt_secs.clamp(0.0, 1.0);
    if dt <= 0.0 {
        return;
    }

    let rain = if terrain.coord.face == Face::Chasma {
        0.0
    } else {
        weather.precipitation_rate() * dt
    };
    let evap = match season {
        Season::Bloom => 0.0045 * dt,
        Season::Morker => 0.0008 * dt,
    };

    let mut next = water.depths.clone();
    let (ox, oz) = water.coord.world_origin();
    let grav = sample_tetra_gravity(water.coord.face, ox + 16.0, oz + 16.0);

    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let idx = lz * CHUNK_SIZE + lx;
            let cur_d = (water.depths[idx] + rain - evap).clamp(0.0, 4.0);
            next[idx] = cur_d;
        }
    }

    let snapshot = next.clone();
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            let idx = lz * CHUNK_SIZE + lx;
            let d = snapshot[idx];
            if d < 0.02 {
                continue;
            }
            let h_here = tile_ground_height(terrain, delta, lx, lz) + d;

            let neighbors = [
                (lx.wrapping_sub(1), lz, -1.0_f32, 0.0_f32),
                (lx + 1, lz, 1.0, 0.0),
                (lx, lz.wrapping_sub(1), 0.0, -1.0),
                (lx, lz + 1, 0.0, 1.0),
            ];

            let mut total_drop = 0.0_f32;
            let mut drops = [0.0_f32; 4];
            for (i, &(nx, nz, dir_x, dir_z)) in neighbors.iter().enumerate() {
                if nx >= CHUNK_SIZE || nz >= CHUNK_SIZE {
                    continue;
                }
                let nidx = nz * CHUNK_SIZE + nx;
                // Tetrahedral gravity bias tilts effective head along pullback_xz
                let grav_bias = (dir_x * grav.pullback_xz.0 + dir_z * grav.pullback_xz.1) * 0.12;
                let h_there = tile_ground_height(terrain, delta, nx, nz) + snapshot[nidx];
                let diff = (h_here + grav_bias) - h_there;
                if diff > 0.005 {
                    drops[i] = diff;
                    total_drop += diff;
                }
            }

            if total_drop > 0.0 {
                let outflow = (d * 0.45 * dt * 4.0).min(d * 0.8);
                next[idx] = (next[idx] - outflow).max(0.0);
                for (i, &(nx, nz, _, _)) in neighbors.iter().enumerate() {
                    if drops[i] > 0.0 {
                        let nidx = nz * CHUNK_SIZE + nx;
                        next[nidx] += outflow * (drops[i] / total_drop);
                    }
                }
            }
        }
    }

    water.depths = next;
}
