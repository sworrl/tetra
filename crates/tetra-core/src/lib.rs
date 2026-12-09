pub mod admin_auth;
pub mod auth;
pub mod clock;
pub mod coords;
pub mod delta;
pub mod gravity;
pub mod items;
pub mod lore;
pub mod metabolism;
pub mod npc;
pub mod protocol;
pub mod rpg;
pub mod weather;

pub use admin_auth::*;
pub use auth::*;
pub use clock::*;
pub use coords::*;
pub use delta::*;
pub use gravity::*;
pub use items::*;
pub use lore::*;
pub use metabolism::*;
pub use npc::*;
pub use protocol::*;
pub use rpg::*;
pub use weather::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_bloom_morker_and_holidays() {
        let mut clock = TetraClock::default();
        assert_eq!(clock.tetra_year(), 1);
        assert_eq!(clock.day_of_year(), 0);
        assert_eq!(clock.season(), Season::Bloom);
        assert_eq!(clock.holiday(), Holiday::SigurdagFest);
        assert_eq!(clock.hours_until_season_shift(), 8760 - 6);
        assert!(!clock.clunk_lights_on());

        let real_secs_for_365_sim_days = (365.0 * SIM_SECONDS_PER_DAY) / 3.0;
        clock.advance(real_secs_for_365_sim_days);
        assert_eq!(clock.day_of_year(), 365);
        assert_eq!(clock.season(), Season::Morker);
        assert_eq!(clock.holiday(), Holiday::SamhainNacht);
        assert_eq!(clock.hours_until_season_shift(), 17520 - 6);
        assert!(clock.clunk_lights_on());
    }

    #[test]
    fn chunk_coords_and_delta_roundtrip() {
        let c = ChunkCoord::from_world(Face::Innangaard, -1.0, 33.0);
        assert_eq!(c, ChunkCoord::new(Face::Innangaard, -1, 1));
        assert_eq!(ChunkCoord::local_tile(-1.0, 33.0), (15, 0));

        let delta = ChunkDelta {
            coord: c,
            version: 4,
            edits: vec![ChunkEdit {
                lx: 3,
                lz: 7,
                kind: StructureKind::VilhaelmiteGenerator {
                    active: true,
                    fuel: 87.5,
                },
                author: "Corine".into(),
            }],
            height_deltas: vec![TerrainDeform {
                lx: 3,
                lz: 7,
                dh: -2.5,
                dug_rock: true,
            }],
            voxel_ops: Vec::new(),
            removed_pieces: Vec::new(),
        };
        assert!((delta.height_offset_at(3, 7) + 2.5).abs() < 1e-6);
        let bytes = delta.compress_bytes().unwrap();
        let restored = ChunkDelta::decompress_bytes(&bytes).unwrap();
        assert_eq!(delta, restored);
    }

    #[test]
    fn zomboid_inventory_weight_reduction_and_spoilage() {
        let mut inv = Inventory::default_starter_containers();
        inv.add_item(ItemKind::Pickaxe, 1).unwrap();
        inv.add_item(ItemKind::NoodleSoup, 2).unwrap();

        let eff = inv.total_effective_weight_kg();
        assert!((eff - 2.55).abs() < 1e-4, "expected 2.55, got {eff}");

        inv.tick_spoilage(86_400.0, 36.0);
        let soup = inv.containers[2]
            .items
            .iter()
            .find(|i| i.kind == ItemKind::NoodleSoup)
            .unwrap();
        assert!(soup.freshness.unwrap() < 1.0);
    }

    #[test]
    fn zero_pii_recovery_phrase_is_deterministic() {
        let words = generate_phrase([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        let raw = format!("  {}  ", words.join("   ").to_uppercase());
        let norm = normalize_and_validate_phrase(&raw).unwrap();
        let id1 = derive_account_id(&norm);
        let id2 = derive_account_id(&phrase_to_string(&words));
        assert_eq!(id1, id2);
        assert_eq!(id1.len(), 32);

        let key = derive_auth_key(&norm);
        assert_eq!(key.len(), 64);
        assert_ne!(id1, &key[..32]);

        let proof = compute_challenge_proof(&key, "nonce123");
        assert_eq!(proof.len(), 64);
        assert!(normalize_and_validate_phrase("only three words").is_err());
        assert!(normalize_and_validate_phrase("amber anchor anvil arch ash aspen atlas axle badge bale bark zzzzznotaword").is_err());
    }

    #[test]
    fn tetrahedral_gravity_and_breach_seam_physics() {
        let center = sample_tetra_gravity(Face::Innangaard, 0.0, 0.0);
        assert!(center.apparent_slope_deg < 0.1);
        assert!(!center.in_breach_seam);

        // North apex tip is much narrower than the wide southern base
        let apex_edge = breach_seam_edge_x(9600.0);
        let base_edge = breach_seam_edge_x(-4500.0);
        assert!(
            base_edge > apex_edge * 5.0,
            "expected wide southern base vs converging apex, base_edge={base_edge}, apex_edge={apex_edge}"
        );

        // Edge outside the breach seam (z = 600 on NE slope) hits ~54.7 deg tilt
        let ne_edge_x = breach_seam_edge_x(600.0);
        let cliff_edge = sample_tetra_gravity(Face::Innangaard, ne_edge_x, 600.0);
        assert!(cliff_edge.apparent_slope_deg > 50.0);
        assert!(!cliff_edge.in_breach_seam);
        assert!(try_cross_face_seam(WorldPos::new(
            Face::Innangaard,
            ne_edge_x,
            0.0,
            600.0
        ))
        .is_none());

        // Inside the Innangaard <-> Chasma geological fluke tunnel seam (z = 0)
        let pass_x = breach_seam_edge_x(0.0) - 2.0;
        let seam = sample_tetra_gravity(Face::Innangaard, pass_x, 0.0);
        assert!(seam.in_breach_seam);
        assert!(seam.apparent_slope_deg <= 8.1);
        assert_eq!(seam.nearest_face, Face::Chasma);

        let crossed = try_cross_face_seam(WorldPos::new(
            Face::Innangaard,
            pass_x,
            0.0,
            0.0,
        ))
        .expect("should cross Innangaard -> Chasma through seam");
        assert_eq!(crossed.face, Face::Chasma);

        // Non-breach NW Perata edge cannot cross
        assert!(try_cross_face_seam(WorldPos::new(
            Face::Innangaard,
            -breach_seam_edge_x(0.0),
            0.0,
            0.0
        ))
        .is_none());
    }

    #[test]
    fn weather_presets_match_bloom_and_morker() {
        assert!(WeatherKind::BlisteringClear.temp_offset_c() > 0.0);
        assert!(WeatherKind::BlisteringClear.sun_mult() > 1.0);
        assert_eq!(WeatherKind::ColdMist.sun_mult(), 0.0);
        assert!(WeatherKind::ColdMist.precipitation_rate() > 0.0);
        assert!(WeatherKind::SmogBreak.precipitation_rate() > 0.0);
    }

    #[test]
    fn lore_compendium_entries_are_valid_and_canon_consistent() {
        let entries = lore_compendium();
        assert!(entries.len() >= 25);
        let mut ids = std::collections::HashSet::new();
        let mut has_canon = false;
        let mut has_comm = false;
        let mut has_post = false;
        for entry in entries {
            assert!(ids.insert(entry.id), "duplicate lore id: {}", entry.id);
            assert!(!entry.title.trim().is_empty());
            assert!(!entry.attribution.trim().is_empty());
            assert!(!entry.summary.trim().is_empty());
            assert!(!entry.details.trim().is_empty());
            assert!(!entry.summary.contains('\u{2014}'));
            assert!(!entry.details.contains('\u{2014}'));
            match entry.tier {
                LoreTier::OfficialCanon => has_canon = true,
                LoreTier::CommunitySubCanon => has_comm = true,
                LoreTier::PostulatedGameLore => has_post = true,
            }
        }
        assert!(has_canon && has_comm && has_post);
        let religion = entries
            .iter()
            .find(|e| e.id == "canon-fornfemism-saints")
            .expect("canon Fornfemism entry missing");
        assert!(religion.title.contains("Fornfemism"));
        assert!(religion.summary.contains("Forn"));
    }
}
