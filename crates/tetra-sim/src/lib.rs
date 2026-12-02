pub mod character;
pub mod crafting;
pub mod delta_rules;
pub mod dialogue;
pub mod gravity_move;
pub mod npc;
pub mod radiation;
pub mod structural;
pub mod survival;
pub mod water;

pub use character::*;
pub use crafting::*;
pub use delta_rules::*;
pub use dialogue::*;
pub use gravity_move::*;
pub use npc::*;
pub use radiation::*;
pub use structural::*;
pub use survival::*;
pub use water::*;

#[cfg(test)]
mod tests {
    use super::*;
    use tetra_core::{
        ActivityLevel, ChunkCoord, ChunkDelta, ChunkEdit, Disposition, EncumbranceTier, Face,
        Faction, ItemKind, RecipeId, RegionChoice, Season, StructureKind,
    };
    use tetra_worldgen::WorldGenerator;

    #[test]
    fn roll_character_is_valid_and_spawn_gated() {
        let gen = WorldGenerator::new(4207374);
        let c = roll_character(
            4207374,
            1,
            "Corine".into(),
            RegionChoice::MolstadtOutskirts,
            Disposition::Mystic,
            &gen,
        );
        assert!(c.metabolism.alive);
        assert!(c.inventory.has_working_tool(ItemKind::Pickaxe));
        assert!(c.inventory.count(ItemKind::CleanWater) >= 1);
        assert!(!c.reputation.is_empty());
    }

    #[test]
    fn terrain_deform_and_double_mine_conflict() {
        let mut delta = ChunkDelta::empty(ChunkCoord::new(Face::Innangaard, 0, 0));
        let (deform, loot, _) = apply_terrain_deform(&mut delta, 4, 5, -1.5).unwrap();
        assert!((deform.dh + 1.5).abs() < 1e-6);
        assert!(deform.dug_rock);
        assert!(loot.iter().any(|(k, _)| *k == ItemKind::ScrapRock));

        let edit = ChunkEdit {
            lx: 2,
            lz: 2,
            kind: StructureKind::MinedVilhaelmite,
            author: "A".into(),
        };
        assert!(apply_edit(&mut delta, edit.clone()).unwrap());
        assert!(apply_edit(&mut delta, edit).is_err());
    }

    #[test]
    fn zomboid_craft_and_scum_chelation() {
        let gen = WorldGenerator::new(4207374);
        let mut c = roll_character(
            4207374,
            7,
            "Jaan".into(),
            RegionChoice::ChasmaFrontier,
            Disposition::Analytical,
            &gen,
        );
        c.skills.alchemy = 30;
        let msg = craft_recipe(&mut c, RecipeId::ChelationTincture, false, false).unwrap();
        assert!(msg.contains("Chelation Tincture"));
        c.metabolism.radiation_msv = 160.0;
        let logs = use_item(&mut c, ItemKind::ChelationTincture).unwrap();
        assert!(!logs.is_empty());
        assert!(c.metabolism.radiation_msv < 160.0);
    }

    #[test]
    fn scum_metabolism_heatstroke_permadeath_and_radiation_achronia() {
        let gen = WorldGenerator::new(4207374);
        let mut c = roll_character(
            4207374,
            3,
            "Mina".into(),
            RegionChoice::LowerThird,
            Disposition::Compassionate,
            &gen,
        );
        let env_rad = EnvironmentSample {
            season: Season::Morker,
            weather: tetra_core::WeatherKind::DeadCalmDark,
            ambient_temp_c: 12.0,
            in_shelter: true,
            in_light: true,
            near_water: false,
            radiation_msv_hr: 18.0,
            generator_heat: true,
            activity: ActivityLevel::Resting,
            encumbrance: EncumbranceTier::None,
        };
        let out = step_metabolism(
            &mut c.metabolism,
            &c.attributes,
            &c.traits,
            &env_rad,
            3600.0 * 4.0,
            11,
        );
        assert!(c.metabolism.achronia_stage >= 1);
        assert!(!out.logs.is_empty());

        let env_bake = EnvironmentSample {
            season: Season::Bloom,
            weather: tetra_core::WeatherKind::BlisteringClear,
            ambient_temp_c: 55.0,
            in_shelter: false,
            in_light: true,
            near_water: false,
            radiation_msv_hr: 0.0,
            generator_heat: false,
            activity: ActivityLevel::Exerting,
            encumbrance: EncumbranceTier::Heavy,
        };
        let mut died = false;
        for _ in 0..30 {
            let res = step_metabolism(
                &mut c.metabolism,
                &c.attributes,
                &c.traits,
                &env_bake,
                3600.0 * 2.0,
                99,
            );
            if res.died_cause.is_some() {
                died = true;
                break;
            }
        }
        assert!(died);
        assert!(!c.metabolism.alive);
    }

    #[test]
    fn fnv_dialogue_skill_check_and_rep() {
        let gen = WorldGenerator::new(4207374);
        let mut c = roll_character(
            4207374,
            2,
            "Sven".into(),
            RegionChoice::RailCorridor,
            Disposition::Ambitious,
            &gen,
        );
        c.skills.mechanics = 30;
        let opts = vegab_contract_terminal_options();
        let before = c.faction_score(Faction::FjellvikHoldouts);
        let (ok, _) = evaluate_option(&mut c, &opts[1]);
        assert!(ok);
        assert_eq!(c.faction_score(Faction::FjellvikHoldouts), before + 10);
    }

    #[test]
    fn gravity_blocks_perata_edge_but_allows_chasma_seam() {
        let edge_north = tetra_core::breach_seam_edge_x(600.0);
        let cliff_pos = tetra_core::WorldPos::new(Face::Innangaard, edge_north - 2.2, 0.0, 600.0);
        let (next, g, crossed) = apply_gravity_movement(cliff_pos, (1.0, 0.0), 8.5, 0.5);
        assert!(!crossed);
        assert!(g.dist_to_edge_m >= 1.5);
        assert!(next.x <= cliff_pos.x + 0.5);

        let pass_edge_x = tetra_core::breach_seam_edge_x(0.0);
        let seam_pos =
            tetra_core::WorldPos::new(Face::Innangaard, pass_edge_x - 3.0, 0.0, 0.0);
        let (next_seam, _, crossed_seam) =
            apply_gravity_movement(seam_pos, (1.0, 0.0), 8.5, 0.5);
        assert!(crossed_seam);
        assert_eq!(next_seam.face, Face::Chasma);
    }

    #[test]
    fn spatial_radiation_and_water_flow_into_dug_pit() {
        let src = [RadiationSource {
            x: 10.0,
            z: 10.0,
            strength_msv_hr: 40.0,
            radius_m: 15.0,
        }];
        let near = sample_radiation_msv_hr(Face::Innangaard, 10.5, 10.0, &src, 0);
        let far = sample_radiation_msv_hr(Face::Innangaard, 20.0, 10.0, &src, 0);
        let pocket = sample_radiation_msv_hr(Face::Innangaard, 50.0, 50.0, &src, 2);
        assert!(near > far);
        assert!(pocket > 4.0);

        let gen = WorldGenerator::new(4207374);
        let cc = ChunkCoord::new(Face::Innangaard, 0, 0);
        let terrain = gen.generate_chunk(cc);
        let mut delta = ChunkDelta::empty(cc);
        let _ = apply_terrain_deform(&mut delta, 6, 5, -3.0).unwrap();

        let mut water = WaterChunk::init_from_terrain(&terrain, Some(&delta));
        water.depths[5 * tetra_core::CHUNK_SIZE + 5] = 0.8;
        let before_pit = water.depth_at(6, 5);
        for _ in 0..8 {
            step_water_chunk(
                &mut water,
                &terrain,
                Some(&delta),
                tetra_core::WeatherKind::SmogBreak,
                Season::Bloom,
                0.25,
            );
        }
        assert!(water.depth_at(6, 5) > before_pit);
    }

    #[test]
    fn scum_blueprint_and_tiberian_auto_miner_pipeline() {
        let gen = WorldGenerator::new(4207374);
        let mut c = roll_character(
            4207374,
            9,
            "Klara".into(),
            RegionChoice::ChasmaFrontier,
            Disposition::Ambitious,
            &gen,
        );
        let _ = c.inventory.add_item(ItemKind::ScrapMetal, 6);
        let cc = ChunkCoord::new(Face::Chasma, 0, 0);
        let mut chunks = std::collections::HashMap::new();
        let mut delta = ChunkDelta::empty(cc);
        let _ = apply_edit(
            &mut delta,
            ChunkEdit {
                lx: 4,
                lz: 4,
                kind: StructureKind::Blueprint {
                    target: tetra_core::BlueprintTarget::AutoMiner,
                    added: 4,
                    required: 6,
                    yaw_deg: 90,
                },
                author: "Klara".into(),
            },
        )
        .unwrap();

        let (e1, _) = advance_blueprint_or_collect(&mut delta, 4, 4, &mut c.inventory).unwrap();
        assert!(matches!(e1.kind, StructureKind::Blueprint { added: 5, .. }));
        let (e2, msg2) = advance_blueprint_or_collect(&mut delta, 4, 4, &mut c.inventory).unwrap();
        assert!(msg2.contains("Completed"));
        assert!(matches!(e2.kind, StructureKind::AutoMiner { active: true, .. }));

        // Place an OreRefinery within 38m (provides power + pulls mined rock/ore)
        let _ = apply_edit(
            &mut delta,
            ChunkEdit {
                lx: 8,
                lz: 4,
                kind: StructureKind::OreRefinery {
                    stored_ore: 0,
                    stored_metal: 0,
                    yaw_deg: 0,
                },
                author: "Klara".into(),
            },
        )
        .unwrap();
        chunks.insert(cc, delta);

        for _ in 0..3 {
            let (_patched, used) = tick_industrial_automation(&mut chunks, &gen);
            assert!(used > 0.0);
        }

        let d_after = chunks.get_mut(&cc).unwrap();
        let (_, col_msg) = advance_blueprint_or_collect(d_after, 8, 4, &mut c.inventory).unwrap();
        assert!(col_msg.contains("Collected"));
        assert!(c.inventory.count(ItemKind::RawVilhaelmite) >= 1);
        assert!(c.inventory.count(ItemKind::ScrapMetal) >= 1);
    }

    #[test]
    fn npcs_spawn_in_valid_districts_and_shelter_in_morker() {
        let gen = WorldGenerator::new(4207374);
        let mut npcs = spawn_world_npcs(4207374, &gen);
        assert!(npcs.len() >= 15);
        assert!(npcs.iter().any(|n| n.snap.role == tetra_core::NpcRole::ChasmaMiner));
        assert!(npcs.iter().any(|n| n.snap.role == tetra_core::NpcRole::VegabWarden));

        let mut clock = tetra_core::TetraClock::default();
        clock.dev_season_override = Some(Season::Morker);
        step_npcs(&mut npcs, &clock, tetra_core::WeatherKind::ColdMist, &gen, 1.0);

        let citizen = npcs
            .iter()
            .find(|n| n.snap.role == tetra_core::NpcRole::MolstadtCitizen)
            .unwrap();
        assert_eq!(citizen.snap.state, tetra_core::NpcBehaviorState::Sheltering);
    }

    #[test]
    fn npc_stops_and_faces_player_when_engaged() {
        let gen = WorldGenerator::new(4207374);
        let mut npcs = spawn_world_npcs(4207374, &gen);
        let citizen_pos = npcs
            .iter()
            .find(|n| n.snap.id == "npc_linnea")
            .unwrap()
            .snap
            .pos;
        assert!(engage_npc(
            &mut npcs,
            "npc_linnea",
            citizen_pos.x + 3.0,
            citizen_pos.z
        ));

        let clock = tetra_core::TetraClock::default();
        step_npcs(&mut npcs, &clock, tetra_core::WeatherKind::BlisteringClear, &gen, 2.0);
        let engaged = npcs.iter().find(|n| n.snap.id == "npc_linnea").unwrap();
        assert_eq!(engaged.snap.state, tetra_core::NpcBehaviorState::Talking);
        assert!((engaged.snap.pos.x - citizen_pos.x).abs() < 1e-4);
        assert!((engaged.snap.pos.z - citizen_pos.z).abs() < 1e-4);
        assert!(engaged.snap.yaw > 0.5);

        disengage_npc(&mut npcs, "npc_linnea");
        let after = npcs.iter().find(|n| n.snap.id == "npc_linnea").unwrap();
        assert_eq!(after.snap.state, tetra_core::NpcBehaviorState::Patrolling);
    }

    #[test]
    fn character_starts_with_home_backstory_and_background_map() {
        let gen = WorldGenerator::new(4207374);
        let sheet = roll_character(
            4207374,
            12,
            "Soren Lindqvist".into(),
            RegionChoice::MolstadtOutskirts,
            Disposition::Analytical,
            &gen,
        );
        assert!(sheet.age_years >= 22 && sheet.age_years <= 52);
        assert!(sheet.home_pos.is_some());
        assert!(!sheet.home_label.is_empty());
        assert!(!sheet.backstory.is_empty());
        assert!(!sheet.known_zones.is_empty());
    }

    #[test]
    fn node_beam_truss_plastically_deforms_steel_and_fractures_concrete() {
        let mut steel = StructuralTruss::default();
        let s0 = steel.add_node([0.0, 2.0, 0.0], 10.0, true);
        let s1 = steel.add_node([0.0, 0.0, 0.0], 20.0, false);
        let b_steel = steel.add_beam(s0, s1, StructMaterial::Steel, 1.0);
        steel.apply_impulse([0.0, 0.0, 0.0], 1.0, [0.0, -90.0, 0.0]);
        for _ in 0..40 {
            let _ = steel.step(0.016, [0.0, -9.81, 0.0], 4);
        }
        assert!(steel.beams[b_steel].intact, "ductile steel should yield before breaking");
        assert!(
            steel.beams[b_steel].plastic_deform > 0.0,
            "steel should keep permanent plastic stretch"
        );

        let mut concrete = StructuralTruss::default();
        let c0 = concrete.add_node([0.0, 2.0, 0.0], 10.0, true);
        let c1 = concrete.add_node([0.0, 0.0, 0.0], 20.0, false);
        concrete.add_beam(c0, c1, StructMaterial::Concrete, 1.0);
        concrete.apply_impulse([0.0, 0.0, 0.0], 1.0, [0.0, -220.0, 0.0]);
        let mut broken = 0usize;
        for _ in 0..40 {
            broken += concrete.step(0.016, [0.0, -9.81, 0.0], 4).len();
        }
        assert!(broken > 0, "brittle concrete should fracture under high impulse");
        assert_eq!(concrete.intact_beam_count(), 0);
    }

    #[test]
    fn building_support_solver_sags_then_collapses_when_ground_walls_removed() {
        let mut solver = BuildingSupportSolver::default();
        solver.register_support(1, -2.5, -2.0, 2.5, 0.3, 1.0);
        solver.register_support(2, 2.5, -2.0, 2.5, 0.3, 1.0);
        solver.register_support(3, -2.5, 2.0, 2.5, 0.3, 1.0);
        solver.register_support(4, 2.5, 2.0, 2.5, 0.3, 1.0);

        let initial = solver.evaluate();
        assert!(!initial.collapsed);
        assert_eq!(initial.sag_m, 0.0);

        solver.set_piece_intact(3, false);
        let weakened = solver.evaluate();
        assert!(!weakened.collapsed);
        assert!(weakened.sag_m > 0.0);

        solver.set_piece_intact(4, false);
        let failed = solver.evaluate();
        assert!(failed.collapsed);
        assert!(failed.unsupported_quadrants >= 2);
    }
}
