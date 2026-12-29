use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use serde::Deserialize;

const SHIPPED_ENVIRONMENT_RON: &str =
    include_str!("../../assets/data/sprites.dungeon_floor1_env.ron");

#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct EnvironmentRegistry {
    pub(crate) sets: Vec<EnvironmentSetRecord>,
}

#[derive(Clone, Debug, Deserialize)]
struct EnvironmentRegistryFile {
    sets: Vec<EnvironmentSetRecord>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct EnvironmentSetRecord {
    pub(crate) set_id: String,
    pub(crate) frames: Vec<String>,
    #[cfg(test)]
    pub(crate) glow: Option<String>,
    pub(crate) glow_frames: Option<Vec<String>>,
    pub(crate) cell: [u32; 2],
    pub(crate) source_scale: f32,
    pub(crate) filter: Option<EnvironmentFilter>,
    pub(crate) mipmaps: Option<bool>,
    pub(crate) parallax: Option<f32>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(crate) enum EnvironmentFilter {
    Linear,
    Nearest,
}

impl EnvironmentRegistry {
    pub(crate) fn load() -> Self {
        parse_environment_registry(SHIPPED_ENVIRONMENT_RON).unwrap_or_default()
    }

    pub(crate) fn set(&self, set_id: &str) -> Option<&EnvironmentSetRecord> {
        self.sets.iter().find(|set| set.set_id == set_id)
    }
}

#[cfg(test)]
pub(crate) fn environment_registry_from_text(text: &str) -> EnvironmentRegistry {
    parse_environment_registry(text).unwrap()
}

fn parse_environment_registry(text: &str) -> Result<EnvironmentRegistry, ron::Error> {
    let file = ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
        .from_str::<EnvironmentRegistryFile>(text)?;
    Ok(EnvironmentRegistry { sets: file.sets })
}

impl EnvironmentSetRecord {
    pub(crate) fn world_size(&self) -> Vec2 {
        UVec2::from(self.cell).as_vec2() * self.source_scale
    }

    #[cfg(test)]
    pub(crate) fn source_pixels_per_world_unit(&self) -> f32 {
        1.0 / self.source_scale
    }

    pub(crate) fn uses_linear_filtering(&self) -> bool {
        self.filter != Some(EnvironmentFilter::Nearest)
    }

    pub(crate) fn uses_mipmaps(&self) -> bool {
        self.mipmaps.unwrap_or(true)
    }

    pub(crate) fn parallax_factor(&self) -> f32 {
        self.parallax.unwrap_or(1.0)
    }
}

pub(crate) fn load_environment_image(
    asset_server: &AssetServer,
    set: &EnvironmentSetRecord,
    path: &str,
) -> Handle<Image> {
    if set.uses_linear_filtering() {
        return asset_server.load_with_settings(path.to_string(), use_linear_filtering);
    }
    asset_server.load(path.to_string())
}

fn use_linear_filtering(settings: &mut ImageLoaderSettings) {
    settings.sampler = ImageSampler::linear();
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE_SET: &str = r#"(sets: [(set_id: "dungeon_floor1_pillar", frames: ["dungeon/environment/pillar.png"], glow: Some("dungeon/environment/pillar_glow.png"), cell: (512, 4096), source_scale: 0.125)])"#;

    #[test]
    fn the_shipped_environment_registry_parses_from_the_binary_and_from_disk() {
        assert!(parse_environment_registry(SHIPPED_ENVIRONMENT_RON).is_ok());
        let on_disk =
            std::fs::read_to_string("assets/data/sprites.dungeon_floor1_env.ron").unwrap();
        assert!(parse_environment_registry(&on_disk).is_ok());
        assert_eq!(
            EnvironmentRegistry::load().sets.len(),
            parse_environment_registry(&on_disk).unwrap().sets.len()
        );
    }

    #[test]
    fn invalid_environment_registry_text_loads_as_no_sets() {
        assert!(parse_environment_registry("not ron").is_err());
        assert!(parse_environment_registry("(sets: [(set_id: 3)])").is_err());
    }

    #[test]
    fn an_environment_set_keeps_its_files_and_its_own_source_scale() {
        let registry = parse_environment_registry(ONE_SET).unwrap();
        let pillar = registry.set("dungeon_floor1_pillar").unwrap();
        assert_eq!(
            pillar.frames,
            vec!["dungeon/environment/pillar.png".to_string()]
        );
        assert_eq!(
            pillar.glow.as_deref(),
            Some("dungeon/environment/pillar_glow.png")
        );
        assert_eq!(pillar.world_size(), Vec2::new(64.0, 512.0));
        assert_eq!(pillar.source_pixels_per_world_unit(), 8.0);
        assert!(registry.set("missing").is_none());
    }

    #[test]
    fn a_set_without_a_glow_or_filter_has_no_glow_and_filters_linearly_with_mipmaps() {
        let registry = parse_environment_registry(
            r#"(sets: [(set_id: "chain", frames: ["chain.png"], cell: (128, 1280), source_scale: 0.125)])"#,
        )
        .unwrap();
        let chain = registry.set("chain").unwrap();
        assert_eq!(chain.glow, None);
        assert!(chain.uses_linear_filtering());
        assert!(chain.uses_mipmaps());
    }

    #[test]
    fn a_set_can_ask_for_nearest_filtering_and_no_mipmaps() {
        let registry = parse_environment_registry(
            r#"(sets: [(set_id: "chain", frames: ["chain.png"], cell: (128, 1280), source_scale: 0.125, filter: Nearest, mipmaps: false)])"#,
        )
        .unwrap();
        let chain = registry.set("chain").unwrap();
        assert!(!chain.uses_linear_filtering());
        assert!(!chain.uses_mipmaps());
        let linear = parse_environment_registry(
            r#"(sets: [(set_id: "chain", frames: ["chain.png"], cell: (128, 1280), source_scale: 0.125, filter: Linear, mipmaps: true)])"#,
        )
        .unwrap();
        assert!(linear.set("chain").unwrap().uses_linear_filtering());
        assert!(linear.set("chain").unwrap().uses_mipmaps());
    }

    #[test]
    fn a_wall_panel_scale_draws_each_panel_at_640_by_720_world_units() {
        let registry = parse_environment_registry(
            r#"(sets: [(set_id: "wall", frames: ["wall_panel_1.png"], cell: (1792, 2016), source_scale: 0.357142857)])"#,
        )
        .unwrap();
        let wall = registry.set("wall").unwrap();
        assert!((wall.world_size() - Vec2::new(640.0, 720.0)).length() < 0.001);
    }

    fn solid_image(width: u32, height: u32) -> Image {
        Image::new_fill(
            bevy::render::render_resource::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            &[90, 70, 50, 255],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        )
    }

    fn prepared_mip_levels(mipmaps_text: &str) -> u32 {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<EnvironmentImages>()
            .add_systems(Update, prepare_environment_images);
        let registry = parse_environment_registry(&format!(
            r#"(sets: [(set_id: "p", frames: ["p.png"], cell: (8, 4), source_scale: 0.125{mipmaps_text})])"#
        ))
        .unwrap();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(solid_image(8, 4));
        app.world_mut()
            .resource_mut::<EnvironmentImages>()
            .loaded
            .push(LoadedEnvironmentImage {
                handle: handle.clone(),
                mipmaps: registry.set("p").unwrap().uses_mipmaps(),
                prepared: false,
            });
        app.update();
        app.update();
        app.world()
            .resource::<Assets<Image>>()
            .get(&handle)
            .unwrap()
            .texture_descriptor
            .mip_level_count
    }

    #[test]
    fn a_loaded_environment_image_gets_mipmaps_unless_its_set_turns_them_off() {
        assert_eq!(prepared_mip_levels(""), 4);
        assert_eq!(prepared_mip_levels(", mipmaps: false"), 1);
    }

    #[test]
    fn preparing_environment_images_waits_for_images_that_are_still_loading() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<EnvironmentImages>()
            .add_systems(Update, prepare_environment_images);
        let registry = parse_environment_registry(ONE_SET).unwrap();
        let pillar = registry.set("dungeon_floor1_pillar").unwrap();
        let asset_server = app.world().resource::<AssetServer>().clone();
        let handle = app.world_mut().resource_mut::<EnvironmentImages>().load(
            &asset_server,
            pillar,
            &pillar.frames[0],
        );
        app.update();
        assert!(!app.world().resource::<EnvironmentImages>().loaded[0].prepared);
        let loaded = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(solid_image(8, 4));
        app.world_mut().resource_mut::<EnvironmentImages>().loaded[0].handle = loaded.clone();
        app.update();
        assert!(app.world().resource::<EnvironmentImages>().loaded[0].prepared);
        assert_eq!(
            app.world()
                .resource::<Assets<Image>>()
                .get(&loaded)
                .unwrap()
                .texture_descriptor
                .mip_level_count,
            4
        );
        assert_ne!(handle, loaded);
    }

    fn loaded_path(app: &App, handle: &Handle<Image>) -> String {
        app.world()
            .resource::<AssetServer>()
            .get_path(handle.id())
            .unwrap()
            .to_string()
    }

    #[test]
    fn environment_images_load_from_their_listed_path_with_the_sets_filtering() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let registry = parse_environment_registry(ONE_SET).unwrap();
        let pillar = registry.set("dungeon_floor1_pillar").unwrap();
        let asset_server = app.world().resource::<AssetServer>();
        let linear = load_environment_image(asset_server, pillar, &pillar.frames[0]);
        let nearest_registry = parse_environment_registry(
            r#"(sets: [(set_id: "p", frames: ["dungeon/environment/pillar.png"], cell: (512, 4096), source_scale: 0.125, filter: Nearest)])"#,
        )
        .unwrap();
        let nearest = load_environment_image(
            asset_server,
            nearest_registry.set("p").unwrap(),
            "dungeon/environment/chain.png",
        );
        assert_eq!(loaded_path(&app, &linear), "dungeon/environment/pillar.png");
        assert_eq!(loaded_path(&app, &nearest), "dungeon/environment/chain.png");
    }

    #[test]
    fn linear_environment_images_sample_linearly_on_every_level() {
        let mut settings = ImageLoaderSettings::default();
        use_linear_filtering(&mut settings);
        let ImageSampler::Descriptor(descriptor) = &settings.sampler else {
            panic!("linear filtering uses a sampler descriptor");
        };
        let ImageSampler::Descriptor(expected) = ImageSampler::linear() else {
            panic!("linear filtering uses a sampler descriptor");
        };
        assert_eq!(
            format!("{:?} {:?}", descriptor.mag_filter, descriptor.min_filter),
            format!("{:?} {:?}", expected.mag_filter, expected.min_filter)
        );
    }
}

#[derive(Resource, Default)]
pub(crate) struct EnvironmentImages {
    loaded: Vec<LoadedEnvironmentImage>,
}

struct LoadedEnvironmentImage {
    handle: Handle<Image>,
    mipmaps: bool,
    prepared: bool,
}

impl EnvironmentImages {
    pub(crate) fn load(
        &mut self,
        asset_server: &AssetServer,
        set: &EnvironmentSetRecord,
        path: &str,
    ) -> Handle<Image> {
        let handle = load_environment_image(asset_server, set, path);
        self.loaded.push(LoadedEnvironmentImage {
            handle: handle.clone(),
            mipmaps: set.uses_mipmaps(),
            prepared: false,
        });
        handle
    }
}

pub(crate) fn prepare_environment_images(
    mut environment: ResMut<EnvironmentImages>,
    mut images: ResMut<Assets<Image>>,
) {
    for loaded in &mut environment.loaded {
        if loaded.prepared {
            continue;
        }
        let Some(image) = images.get_mut(&loaded.handle) else {
            continue;
        };
        if loaded.mipmaps {
            super::painted_sprites::add_mip_chain(image);
        }
        loaded.prepared = true;
    }
}
