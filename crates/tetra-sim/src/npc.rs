use tetra_core::{
    breach_seam_edge_x, Face, Faction, NpcBehaviorState, NpcRole, NpcSnapshot, Saint, Season,
    TetraClock, WeatherKind, WorldPos,
};
use tetra_worldgen::WorldGenerator;

#[derive(Debug, Clone)]
pub struct NpcAgent {
    pub snap: NpcSnapshot,
    pub waypoints: Vec<(f32, f32)>,
    pub wp_idx: usize,
    pub pause_timer: f32,
    pub talking_timer: f32,
    pub talk_target_yaw: Option<f32>,
}

fn make_agent(
    id: &str,
    name: &str,
    role: NpcRole,
    saint: Saint,
    faction: Faction,
    face: Face,
    home_x: f32,
    home_z: f32,
    waypoints: Vec<(f32, f32)>,
    gen: &WorldGenerator,
) -> NpcAgent {
    let (sx, sz) = waypoints.first().copied().unwrap_or((home_x, home_z));
    let sy = gen.sample_ground_height(face, sx, sz);
    NpcAgent {
        snap: NpcSnapshot {
            id: id.to_string(),
            name: name.to_string(),
            role,
            saint,
            faction,
            pos: WorldPos::new(face, sx, sy, sz),
            yaw: 0.0,
            home_x,
            home_z,
            state: NpcBehaviorState::Patrolling,
            lantern_on: matches!(role, NpcRole::VegabWarden | NpcRole::ChasmaMiner),
            hostile: false,
        },
        waypoints,
        wp_idx: 0,
        pause_timer: 0.0,
        talking_timer: 0.0,
        talk_target_yaw: None,
    }
}

pub fn engage_npc(agents: &mut [NpcAgent], npc_id: &str, player_x: f32, player_z: f32) -> bool {
    let Some(npc) = agents.iter_mut().find(|n| n.snap.id == npc_id) else {
        return false;
    };
    let dx = player_x - npc.snap.pos.x;
    let dz = player_z - npc.snap.pos.z;
    let yaw = if dx * dx + dz * dz > 1e-4 {
        dx.atan2(dz)
    } else {
        npc.snap.yaw
    };
    npc.talking_timer = 25.0;
    npc.talk_target_yaw = Some(yaw);
    npc.snap.yaw = yaw;
    npc.snap.state = NpcBehaviorState::Talking;
    true
}

pub fn disengage_npc(agents: &mut [NpcAgent], npc_id: &str) {
    if let Some(npc) = agents.iter_mut().find(|n| n.snap.id == npc_id) {
        npc.talking_timer = 0.0;
        npc.talk_target_yaw = None;
        npc.pause_timer = 1.5;
        npc.snap.state = NpcBehaviorState::Patrolling;
    }
}

pub fn spawn_world_npcs(_seed: u64, gen: &WorldGenerator) -> Vec<NpcAgent> {
    vec![
        // Molstadt Plaza & Grid
        make_agent(
            "npc_astrid",
            "Astrid Lind",
            NpcRole::Shopkeeper,
            Saint::Valeda,
            Faction::MolstadtUnderground,
            Face::Innangaard,
            -6.0,
            34.0,
            vec![(-6.0, 34.0), (4.0, 34.0)],
            gen,
        ),
        make_agent(
            "npc_soren",
            "Brother Soren",
            NpcRole::FornFemCleric,
            Saint::Milena,
            Faction::FornFemClergy,
            Face::Innangaard,
            8.0,
            26.0,
            vec![(8.0, 26.0), (2.0, 42.0)],
            gen,
        ),
        make_agent(
            "npc_linnea",
            "Linnea Holm",
            NpcRole::MolstadtCitizen,
            Saint::Milena,
            Faction::PoliticalCouncil,
            Face::Innangaard,
            -16.0,
            40.0,
            vec![(-16.0, 40.0), (14.0, 40.0), (14.0, 62.0), (-16.0, 62.0)],
            gen,
        ),
        make_agent(
            "npc_matteo",
            "Matteo Bellini",
            NpcRole::MolstadtCitizen,
            Saint::Vlad,
            Faction::MolstadtUnderground,
            Face::Innangaard,
            -44.0,
            12.0,
            vec![(-44.0, 12.0), (-44.0, 64.0), (-16.0, 64.0)],
            gen,
        ),
        make_agent(
            "npc_katrin",
            "Katrin Vogel",
            NpcRole::MolstadtCitizen,
            Saint::Valeda,
            Faction::PoliticalCouncil,
            Face::Innangaard,
            -70.0,
            92.0,
            vec![(-70.0, 92.0), (-44.0, 92.0), (-44.0, 120.0)],
            gen,
        ),
        make_agent(
            "npc_erik",
            "Erik Nyman",
            NpcRole::MolstadtCitizen,
            Saint::Phobos,
            Faction::Vegab,
            Face::Innangaard,
            12.0,
            88.0,
            vec![(12.0, 88.0), (12.0, 118.0), (-16.0, 118.0)],
            gen,
        ),
        // Lower Third Slums
        make_agent(
            "npc_mira",
            "Mira Kovan",
            NpcRole::SlumScavenger,
            Saint::Unassigned,
            Faction::MolstadtUnderground,
            Face::Innangaard,
            -24.0,
            -88.0,
            vec![(-24.0, -88.0), (-46.0, -88.0), (-24.0, -120.0)],
            gen,
        ),
        make_agent(
            "npc_tomas",
            "Tomas Rez",
            NpcRole::SlumScavenger,
            Saint::Vlad,
            Faction::MolstadtUnderground,
            Face::Innangaard,
            -12.0,
            -148.0,
            vec![(-12.0, -148.0), (-34.0, -148.0), (-24.0, -118.0)],
            gen,
        ),
        make_agent(
            "npc_ines",
            "Ines Navarro",
            NpcRole::SlumScavenger,
            Saint::Unassigned,
            Faction::MolstadtUnderground,
            Face::Innangaard,
            18.0,
            -92.0,
            vec![(18.0, -92.0), (-20.0, -92.0), (-20.0, -64.0)],
            gen,
        ),
        // VEGAB Rail Yard & Breakthrough Tunnel Gate
        make_agent(
            "npc_henrik",
            "Warden Henrik",
            NpcRole::VegabWarden,
            Saint::Phobos,
            Faction::Vegab,
            Face::Innangaard,
            54.0,
            10.0,
            vec![(54.0, -12.0), (54.0, 32.0), (62.0, 32.0), (62.0, -12.0)],
            gen,
        ),
        make_agent(
            "npc_ulrika",
            "Warden Ulrika",
            NpcRole::VegabWarden,
            Saint::Valeda,
            Faction::Vegab,
            Face::Innangaard,
            breach_seam_edge_x(0.0) - 90.0,
            -6.0,
            vec![
                (breach_seam_edge_x(0.0) - 105.0, -8.0),
                (breach_seam_edge_x(0.0) - 65.0, -8.0),
                (breach_seam_edge_x(0.0) - 65.0, 8.0),
                (breach_seam_edge_x(0.0) - 105.0, 8.0),
            ],
            gen,
        ),
        make_agent(
            "npc_stellan",
            "Supervisor Stellan",
            NpcRole::VegabWarden,
            Saint::Phobos,
            Faction::Vegab,
            Face::Chasma,
            breach_seam_edge_x(0.0) - 65.0,
            4.0,
            vec![
                (breach_seam_edge_x(0.0) - 85.0, 6.0),
                (breach_seam_edge_x(0.0) - 45.0, 6.0),
                (breach_seam_edge_x(0.0) - 45.0, -6.0),
            ],
            gen,
        ),
        // Fjellvik Rock Spire (perched atop excavated quarry pillar at (880, 180))
        make_agent(
            "npc_olaf",
            "Olaf Berg",
            NpcRole::FjellvikHoldout,
            Saint::Vlad,
            Faction::FjellvikHoldouts,
            Face::Innangaard,
            876.0,
            180.0,
            vec![(864.0, 180.0), (892.0, 180.0), (880.0, 194.0)],
            gen,
        ),
        make_agent(
            "npc_freja",
            "Freja Sorensson",
            NpcRole::FjellvikHoldout,
            Saint::Milena,
            Faction::FjellvikHoldouts,
            Face::Innangaard,
            886.0,
            172.0,
            vec![(886.0, 172.0), (872.0, 170.0), (872.0, 188.0)],
            gen,
        ),
        // Asterholm Upper-Third Capital (z ~ 4920m)
        make_agent(
            "npc_ingrid",
            "Council Clerk Ingrid",
            NpcRole::Shopkeeper,
            Saint::Milena,
            Faction::PoliticalCouncil,
            Face::Innangaard,
            -16.0,
            4_920.0,
            vec![(-16.0, 4_920.0), (-4.0, 4_920.0), (-4.0, 4_936.0)],
            gen,
        ),
        make_agent(
            "npc_viktor",
            "Viktor Lindqvist",
            NpcRole::MolstadtCitizen,
            Saint::Valeda,
            Faction::PoliticalCouncil,
            Face::Innangaard,
            24.0,
            4_940.0,
            vec![(24.0, 4_940.0), (24.0, 4_912.0), (-6.0, 4_912.0)],
            gen,
        ),
        // Chasma VEGAB Oil-Rig Compounds
        make_agent(
            "npc_javier",
            "Javier Ortega",
            NpcRole::ChasmaMiner,
            Saint::Vlad,
            Faction::Vegab,
            Face::Chasma,
            6_720.0,
            -32.0,
            vec![(6_712.0, -40.0), (6_728.0, -24.0), (6_712.0, -24.0)],
            gen,
        ),
        make_agent(
            "npc_beka",
            "Beka Lindstrom",
            NpcRole::ChasmaMiner,
            Saint::TheFifth,
            Faction::Vegab,
            Face::Chasma,
            5_400.0,
            620.0,
            vec![(5_392.0, 612.0), (5_408.0, 628.0)],
            gen,
        ),
        make_agent(
            "npc_raul",
            "Raul Mendoza",
            NpcRole::ChasmaMiner,
            Saint::Phobos,
            Faction::Vegab,
            Face::Chasma,
            340.0,
            -36.0,
            vec![(332.0, -44.0), (348.0, -28.0)],
            gen,
        ),
        // Desert Highway Drifter
        make_agent(
            "npc_corvus",
            "Silent Voss",
            NpcRole::VaagiDrifter,
            Saint::TheFifth,
            Faction::FjellvikHoldouts,
            Face::Innangaard,
            110.0,
            -140.0,
            vec![(90.0, -140.0), (138.0, -90.0), (138.0, -170.0)],
            gen,
        ),
    ]
}

pub fn step_npcs(
    agents: &mut [NpcAgent],
    clock: &TetraClock,
    weather: WeatherKind,
    gen: &WorldGenerator,
    dt: f32,
) {
    let harsh_dark = clock.season() == Season::Morker
        || matches!(
            weather,
            WeatherKind::SmogBreak | WeatherKind::MountainSnow | WeatherKind::ChasmaDust
        );

    for npc in agents.iter_mut() {
        let is_worker = matches!(npc.snap.role, NpcRole::VegabWarden | NpcRole::ChasmaMiner);
        npc.snap.lantern_on = clock.season() == Season::Morker || clock.clunk_lights_on() || is_worker;

        // Hold still and turn to face player during active conversation
        if npc.talking_timer > 0.0 {
            npc.talking_timer = (npc.talking_timer - dt).max(0.0);
            npc.snap.state = NpcBehaviorState::Talking;
            if let Some(yaw) = npc.talk_target_yaw {
                npc.snap.yaw = yaw;
            }
            if npc.talking_timer <= 0.0 {
                npc.talk_target_yaw = None;
            }
            continue;
        }

        let (tx, tz, speed, target_state) = if harsh_dark && !is_worker {
            (
                npc.snap.home_x,
                npc.snap.home_z,
                2.4f32,
                NpcBehaviorState::Sheltering,
            )
        } else {
            let wp = npc
                .waypoints
                .get(npc.wp_idx)
                .copied()
                .unwrap_or((npc.snap.home_x, npc.snap.home_z));
            let st = if matches!(npc.snap.role, NpcRole::ChasmaMiner | NpcRole::Shopkeeper) {
                NpcBehaviorState::Working
            } else {
                NpcBehaviorState::Patrolling
            };
            (wp.0, wp.1, 1.85f32, st)
        };

        if npc.pause_timer > 0.0 && target_state != NpcBehaviorState::Sheltering {
            npc.pause_timer = (npc.pause_timer - dt).max(0.0);
            npc.snap.state = target_state;
            continue;
        }

        let dx = tx - npc.snap.pos.x;
        let dz = tz - npc.snap.pos.z;
        let dist = (dx * dx + dz * dz).sqrt();

        if dist < 1.1 {
            npc.snap.state = target_state;
            if target_state != NpcBehaviorState::Sheltering && !npc.waypoints.is_empty() {
                npc.wp_idx = (npc.wp_idx + 1) % npc.waypoints.len();
                npc.pause_timer = 2.5;
            }
        } else {
            let step = (speed * dt).min(dist);
            npc.snap.pos.x += (dx / dist) * step;
            npc.snap.pos.z += (dz / dist) * step;
            npc.snap.pos.y =
                gen.sample_ground_height(npc.snap.pos.face, npc.snap.pos.x, npc.snap.pos.z);
            npc.snap.yaw = (dx / dist).atan2(dz / dist);
            npc.snap.state = target_state;
        }
    }
}
