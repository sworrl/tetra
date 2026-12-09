use bevy::prelude::*;
use std::collections::HashMap;

/// Optional community `.glb` scene handles loaded when present under `assets/models/`.
/// Missing files never panic; terrain and prop builders cleanly use procedural fallbacks.
#[derive(Resource, Default)]
pub struct CommunityAssetCatalog {
    pub scenes: HashMap<String, Handle<Scene>>,
}

impl CommunityAssetCatalog {
    #[allow(dead_code)]
    pub fn get(&self, key: &str) -> Option<&Handle<Scene>> {
        self.scenes.get(key)
    }
}

pub fn init_community_asset_catalog(
    mut commands: Commands,
    #[allow(unused_variables)] asset_server: Res<AssetServer>,
) {
    #[allow(unused_mut)]
    let mut catalog = CommunityAssetCatalog::default();

    #[cfg(not(target_arch = "wasm32"))]
    {
        let roots = [
            "assets/models/buildings/shells",
            "assets/models/buildings/modular",
            "assets/models/props",
        ];
        for dir in roots {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("glb") {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            let rel = format!(
                                "{}/{}",
                                dir.trim_start_matches("assets/"),
                                path.file_name().and_then(|n| n.to_str()).unwrap_or("")
                            );
                            let handle: Handle<Scene> =
                                asset_server.load(GltfAssetLabel::Scene(0).from_asset(rel));
                            catalog.scenes.insert(stem.to_string(), handle);
                        }
                    }
                }
            }
        }
    }

    commands.insert_resource(catalog);
}
