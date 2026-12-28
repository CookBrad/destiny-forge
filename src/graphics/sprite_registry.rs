use bevy::prelude::*;
use serde::Deserialize;

const SHIPPED_SPRITES_RON: &str = include_str!("../../assets/data/sprites.ron");

pub(crate) fn register_sprite_registry(app: &mut App) {
    app.insert_resource(SpriteRegistry::load())
        .add_systems(Startup, log_sprite_registry_set_count);
}

#[derive(Resource, Clone, Debug)]
pub(crate) struct SpriteRegistry {
    pub(crate) sets: Vec<SpriteSetRecord>,
}

#[derive(Clone, Debug, Deserialize)]
struct SpriteRegistryFile {
    sets: Vec<SpriteSetRecord>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct SpriteSetRecord {
    pub(crate) set_id: String,
    pub(crate) source_scale: f32,
    pub(crate) cell: [u32; 2],
    pub(crate) frames: Vec<String>,
}

impl SpriteRegistry {
    fn load() -> Self {
        parse_sprite_registry_or_empty(SHIPPED_SPRITES_RON)
    }
}

fn parse_sprite_registry_or_empty(text: &str) -> SpriteRegistry {
    parse_sprite_registry(text).unwrap_or(SpriteRegistry { sets: Vec::new() })
}

fn parse_sprite_registry(text: &str) -> Result<SpriteRegistry, ron::Error> {
    let file = ron::from_str::<SpriteRegistryFile>(text)?;
    Ok(SpriteRegistry {
        sets: keep_usable_sprite_sets(file.sets),
    })
}

fn keep_usable_sprite_sets(sets: Vec<SpriteSetRecord>) -> Vec<SpriteSetRecord> {
    let mut kept: Vec<SpriteSetRecord> = Vec::new();
    for set in sets {
        if is_complete_sprite_set(&set) && !is_sprite_set_id_taken(&kept, &set.set_id) {
            kept.push(set);
        }
    }
    kept
}

fn is_complete_sprite_set(set: &SpriteSetRecord) -> bool {
    !set.set_id.is_empty() && !set.frames.is_empty()
}

fn is_sprite_set_id_taken(kept: &[SpriteSetRecord], set_id: &str) -> bool {
    kept.iter().any(|existing| existing.set_id == set_id)
}

fn log_sprite_registry_set_count(registry: Res<SpriteRegistry>) {
    info!("sprite registry loaded {} sets", registry.set_count());
}

impl SpriteRegistry {
    fn set_count(&self) -> usize {
        self.sets.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registering_the_sprite_registry_inserts_it_into_the_app() {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        assert!(app.world().contains_resource::<SpriteRegistry>());
    }

    #[test]
    fn loading_the_registry_matches_the_shipped_sprites_file() {
        let shipped = parse_sprite_registry(SHIPPED_SPRITES_RON).unwrap();
        assert_eq!(SpriteRegistry::load().set_count(), shipped.set_count());
    }

    #[test]
    fn the_shipped_sprites_file_parses_without_error() {
        assert!(parse_sprite_registry(SHIPPED_SPRITES_RON).is_ok());
        let on_disk = std::fs::read_to_string("assets/data/sprites.ron").unwrap();
        assert!(parse_sprite_registry(&on_disk).is_ok());
    }

    #[test]
    fn valid_registry_text_loads_its_sets() {
        let registry = parse_sprite_registry_or_empty(
            r#"(sets: [(set_id: "crop_turnip", source_scale: 0.125, cell: (256, 256), frames: ["a.png"])])"#,
        );
        assert_eq!(registry.set_count(), 1);
        assert_eq!(registry.sets[0].set_id, "crop_turnip");
        assert_eq!(registry.sets[0].frames, vec!["a.png".to_string()]);
    }

    #[test]
    fn invalid_registry_text_falls_back_to_an_empty_registry() {
        assert_eq!(parse_sprite_registry_or_empty("not ron").set_count(), 0);
        assert_eq!(parse_sprite_registry_or_empty("").set_count(), 0);
    }

    #[test]
    fn invalid_registry_text_is_a_parse_error() {
        assert!(parse_sprite_registry("not ron").is_err());
        assert!(parse_sprite_registry("()").is_err());
    }

    #[test]
    fn a_registry_without_sets_parses_as_empty() {
        let registry = parse_sprite_registry("(sets: [])").unwrap();
        assert_eq!(registry.set_count(), 0);
    }

    #[test]
    fn an_empty_set_id_or_empty_frame_list_is_dropped() {
        let registry = parse_sprite_registry(
            r#"(sets: [(set_id: "", source_scale: 0.125, cell: (256, 256), frames: ["a.png"]), (set_id: "blank", source_scale: 0.125, cell: (256, 256), frames: [])])"#,
        )
        .unwrap();
        assert_eq!(registry.set_count(), 0);
    }

    #[test]
    fn the_first_set_id_wins_when_the_registry_repeats_it() {
        let registry = parse_sprite_registry(
            r#"(sets: [(set_id: "crop_turnip", source_scale: 0.125, cell: (256, 256), frames: ["first.png"]), (set_id: "crop_turnip", source_scale: 0.125, cell: (256, 256), frames: ["second.png"])])"#,
        )
        .unwrap();
        assert_eq!(registry.set_count(), 1);
        assert_eq!(registry.sets[0].frames, vec!["first.png".to_string()]);
    }

    #[test]
    fn only_complete_and_unrepeated_sprite_sets_are_kept() {
        let kept = keep_usable_sprite_sets(vec![
            SpriteSetRecord {
                set_id: "crop_turnip".to_string(),
                source_scale: 0.125,
                cell: [256, 256],
                frames: vec!["first.png".to_string()],
            },
            SpriteSetRecord {
                set_id: "crop_turnip".to_string(),
                source_scale: 0.125,
                cell: [256, 256],
                frames: vec!["second.png".to_string()],
            },
            SpriteSetRecord {
                set_id: "blank".to_string(),
                source_scale: 0.125,
                cell: [256, 256],
                frames: Vec::new(),
            },
        ]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].frames, vec!["first.png".to_string()]);
        assert!(keep_usable_sprite_sets(Vec::new()).is_empty());
    }

    #[test]
    fn a_sprite_set_is_complete_only_with_an_id_and_a_frame() {
        let complete = SpriteSetRecord {
            set_id: "crop_turnip".to_string(),
            source_scale: 0.125,
            cell: [256, 256],
            frames: vec!["a.png".to_string()],
        };
        let unnamed = SpriteSetRecord {
            set_id: String::new(),
            source_scale: 0.125,
            cell: [256, 256],
            frames: vec!["a.png".to_string()],
        };
        let frameless = SpriteSetRecord {
            set_id: "blank".to_string(),
            source_scale: 0.125,
            cell: [256, 256],
            frames: Vec::new(),
        };
        assert!(is_complete_sprite_set(&complete));
        assert!(!is_complete_sprite_set(&unnamed));
        assert!(!is_complete_sprite_set(&frameless));
    }

    #[test]
    fn a_sprite_set_id_is_taken_only_when_a_kept_set_uses_it() {
        let kept = [SpriteSetRecord {
            set_id: "crop_turnip".to_string(),
            source_scale: 0.125,
            cell: [256, 256],
            frames: vec!["a.png".to_string()],
        }];
        assert!(is_sprite_set_id_taken(&kept, "crop_turnip"));
        assert!(!is_sprite_set_id_taken(&kept, "crop_potato"));
        assert!(!is_sprite_set_id_taken(&[], "crop_turnip"));
    }

    #[test]
    fn the_startup_set_count_log_leaves_the_loaded_sets_in_place() {
        let mut app = App::new();
        app.insert_resource(parse_sprite_registry_or_empty(
            r#"(sets: [(set_id: "crop_turnip", source_scale: 0.125, cell: (256, 256), frames: ["a.png"])])"#,
        ))
        .add_systems(Startup, log_sprite_registry_set_count);
        app.update();
        let registry = app.world().resource::<SpriteRegistry>();
        assert_eq!(registry.set_count(), 1);
        assert_eq!(registry.sets[0].set_id, "crop_turnip");
    }

    #[test]
    fn the_graphics_plugin_smoke_test_keeps_the_shipped_registry() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            crate::graphics::GraphicsPlugin,
        ))
        .init_asset::<Image>();
        app.update();
        assert_eq!(
            app.world().resource::<SpriteRegistry>().set_count(),
            SpriteRegistry::load().set_count()
        );
    }

    #[test]
    fn the_set_count_counts_each_kept_set_once() {
        let registry = parse_sprite_registry(
            r#"(sets: [(set_id: "a", source_scale: 0.125, cell: (256, 256), frames: ["a.png"]), (set_id: "b", source_scale: 0.125, cell: (256, 256), frames: ["b.png"]), (set_id: "a", source_scale: 0.125, cell: (256, 256), frames: ["again.png"]), (set_id: "", source_scale: 0.125, cell: (256, 256), frames: ["c.png"])])"#,
        )
        .unwrap();
        assert_eq!(registry.set_count(), 2);
    }
}
