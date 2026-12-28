use bevy::prelude::*;
use serde::Deserialize;

use crate::core::data_load::load_ron_from_assets_or_embedded;

const SPRITE_REGISTRY_PATH: &str = "assets/data/sprites.ron";
const EMBEDDED_SPRITE_REGISTRY: &str = include_str!("../../assets/data/sprites.ron");

pub fn register_sprite_registry(app: &mut App) {
    app.insert_resource(SpriteRegistry::load())
        .add_systems(Startup, log_sprite_registry_set_count);
}

fn log_sprite_registry_set_count(registry: Res<SpriteRegistry>) {
    bevy::log::info!("sprite registry loaded {} sets", registry.set_count());
}

#[derive(Clone, Debug, Deserialize)]
struct SpriteRegistryFile {
    sets: Vec<SpriteSetRecord>,
}

#[derive(Clone, Debug, Deserialize)]
struct SpriteSetRecord {
    set_id: String,
    frames: Vec<String>,
}

#[derive(Resource, Clone, Debug)]
pub struct SpriteRegistry {
    sets: Vec<SpriteSetRecord>,
}

impl SpriteRegistry {
    pub fn load() -> Self {
        let file = load_ron_from_assets_or_embedded::<SpriteRegistryFile>(
            SPRITE_REGISTRY_PATH,
            EMBEDDED_SPRITE_REGISTRY,
            "sprite registry",
        );
        Self {
            sets: file
                .map(|file| keep_first_set(file.sets))
                .unwrap_or_default(),
        }
    }

    pub fn set_count(&self) -> usize {
        self.sets.len()
    }
}

fn keep_first_set(sets: Vec<SpriteSetRecord>) -> Vec<SpriteSetRecord> {
    let mut kept: Vec<SpriteSetRecord> = Vec::new();
    for set in sets {
        if set.set_id.is_empty() || set.frames.is_empty() {
            continue;
        }
        if kept.iter().any(|existing| existing.set_id == set.set_id) {
            continue;
        }
        kept.push(set);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_registry_loads_into_the_graphics_plugin() {
        let mut app = App::new();
        app.add_plugins(crate::graphics::GraphicsPlugin);
        let registry = app.world().resource::<SpriteRegistry>();
        for set in &registry.sets {
            assert!(!set.set_id.is_empty());
            assert!(!set.frames.is_empty());
        }
    }

    #[test]
    fn invalid_registry_text_is_rejected() {
        assert!(registry_from_ron("not ron").is_none());
    }

    #[test]
    fn an_empty_set_id_or_empty_frame_list_is_dropped() {
        let registry = registry_from_ron(
            r#"(sets: [(set_id: "", frames: ["a.png"]), (set_id: "blank", frames: [])])"#,
        )
        .unwrap();
        assert!(registry.sets.is_empty());
    }

    #[test]
    fn the_first_set_id_wins_when_the_registry_repeats_it() {
        let registry = registry_from_ron(
            r#"(sets: [(set_id: "crop_turnip", frames: ["first.png"]), (set_id: "crop_turnip", frames: ["second.png"])])"#,
        )
        .unwrap();
        assert_eq!(registry.sets.len(), 1);
        assert_eq!(registry.sets[0].frames, vec!["first.png".to_string()]);
    }

    #[test]
    fn a_registry_without_sets_loads_as_empty() {
        let registry = registry_from_ron("(sets: [])").unwrap();
        assert!(registry.sets.is_empty());
        assert_eq!(registry.set_count(), 0);
    }

    #[test]
    fn the_set_count_counts_each_kept_set_once() {
        let registry = registry_from_ron(
            r#"(sets: [(set_id: "a", frames: ["a.png"]), (set_id: "b", frames: ["b.png"]), (set_id: "a", frames: ["again.png"]), (set_id: "", frames: ["c.png"])])"#,
        )
        .unwrap();
        assert_eq!(registry.set_count(), 2);
    }

    #[test]
    fn the_startup_set_count_log_leaves_the_loaded_registry_in_place() {
        let mut app = App::new();
        app.add_plugins(crate::graphics::GraphicsPlugin);
        app.update();
        assert_eq!(
            app.world().resource::<SpriteRegistry>().set_count(),
            SpriteRegistry::load().set_count()
        );
    }

    fn registry_from_ron(source: &str) -> Option<SpriteRegistry> {
        ron::from_str::<SpriteRegistryFile>(source)
            .ok()
            .map(|file| SpriteRegistry {
                sets: keep_first_set(file.sets),
            })
    }
}
