use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use serde::Deserialize;

const SHIPPED_SPRITES_RON: &str = include_str!("../../assets/data/sprites.ron");

pub(crate) fn register_sprite_registry(app: &mut App) {
    app.init_resource::<PaintedMipmapQueue>()
        .insert_resource(SpriteRegistry::load())
        .add_systems(Startup, log_sprite_registry_set_count)
        .add_systems(Update, fill_painted_mipmaps);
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
    #[serde(default = "default_crop_sampler")]
    pub(crate) sampler: SpriteSamplerKind,
    pub(crate) source_scale: f32,
    pub(crate) cell: [u32; 2],
    pub(crate) frames: Vec<String>,
}

fn default_crop_sampler() -> SpriteSamplerKind {
    SpriteSamplerKind::LinearMipmap
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum SpriteSamplerKind {
    Nearest,
    LinearMipmap,
}

impl SpriteRegistry {
    pub(crate) fn load() -> Self {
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

    pub(crate) fn set(&self, set_id: &str) -> Option<&SpriteSetRecord> {
        self.sets.iter().find(|set| set.set_id == set_id)
    }
}

#[derive(Resource, Default)]
pub(crate) struct PaintedMipmapQueue {
    handles: Vec<Handle<Image>>,
}

fn fill_painted_mipmaps(
    mut images: ResMut<Assets<Image>>,
    mut queue: ResMut<PaintedMipmapQueue>,
) {
    queue.handles.retain(|handle| match images.get_mut(handle) {
        Some(image) => write_mip_chain(image) == MipmapWrite::Waiting,
        None => true,
    });
}

fn write_mip_chain(image: &mut Image) -> MipmapWrite {
    if image.texture_descriptor.mip_level_count > 1 {
        return MipmapWrite::Ready;
    }
    let width = image.texture_descriptor.size.width;
    let height = image.texture_descriptor.size.height;
    if width == 0 || height == 0 || image.data.is_empty() {
        return MipmapWrite::Waiting;
    }
    let rgba8 = matches!(
        image.texture_descriptor.format,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
    );
    let base_bytes = (width as usize) * (height as usize) * 4;
    if !rgba8 || image.data.len() != base_bytes {
        return MipmapWrite::Skipped;
    }
    if width == 1 && height == 1 {
        return MipmapWrite::Ready;
    }

    let mut chain = image.data.clone();
    let mut level = image.data.clone();
    let mut level_width = width;
    let mut level_height = height;
    let mut levels = 1u32;
    while level_width > 1 || level_height > 1 {
        level = downsample_box(&level, level_width, level_height);
        level_width = (level_width / 2).max(1);
        level_height = (level_height / 2).max(1);
        chain.extend_from_slice(&level);
        levels += 1;
    }
    image.data = chain;
    image.texture_descriptor.mip_level_count = levels;
    MipmapWrite::Ready
}

fn downsample_box(source: &[u8], width: u32, height: u32) -> Vec<u8> {
    let next_width = (width / 2).max(1);
    let next_height = (height / 2).max(1);
    let buffer = image::RgbaImage::from_raw(width, height, source.to_vec()).expect("rgba8 sprite");
    image::imageops::resize(
        &buffer,
        next_width,
        next_height,
        image::imageops::FilterType::Triangle,
    )
    .into_raw()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MipmapWrite {
    Waiting,
    Ready,
    Skipped,
}

pub(crate) fn load_sprite_frame(
    asset_server: &AssetServer,
    queue: &mut PaintedMipmapQueue,
    path: impl Into<String>,
    sampler: SpriteSamplerKind,
) -> Handle<Image> {
    let image_sampler = image_sampler(sampler);
    let handle =
        asset_server.load_with_settings(path.into(), move |settings: &mut ImageLoaderSettings| {
            settings.sampler = image_sampler.clone();
        });
    if sampler == SpriteSamplerKind::LinearMipmap {
        queue.handles.push(handle.clone());
    }
    handle
}

fn image_sampler(kind: SpriteSamplerKind) -> ImageSampler {
    match kind {
        SpriteSamplerKind::Nearest => ImageSampler::nearest(),
        SpriteSamplerKind::LinearMipmap => ImageSampler::linear(),
    }
}

pub(crate) fn painted_sprite_transform(position: Vec2, z: f32, source_scale: f32) -> Transform {
    Transform::from_xyz(position.x, position.y, z)
        .with_scale(Vec3::splat(world_scale_from_source(source_scale)))
}

fn world_scale_from_source(source_scale: f32) -> f32 {
    if source_scale.is_finite() && source_scale > 0.0 {
        source_scale
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;
    use bevy::image::ImageFilterMode;
    use bevy::render::render_asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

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
            r#"(sets: [(set_id: "crop_turnip", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["a.png"])])"#,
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
            r#"(sets: [(set_id: "", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["a.png"]), (set_id: "blank", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: [])])"#,
        )
        .unwrap();
        assert_eq!(registry.set_count(), 0);
    }

    #[test]
    fn the_first_set_id_wins_when_the_registry_repeats_it() {
        let registry = parse_sprite_registry(
            r#"(sets: [(set_id: "crop_turnip", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["first.png"]), (set_id: "crop_turnip", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["second.png"])])"#,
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
                sampler: SpriteSamplerKind::LinearMipmap,
                source_scale: 0.125,
                cell: [128, 128],
                frames: vec!["first.png".to_string()],
            },
            SpriteSetRecord {
                set_id: "crop_turnip".to_string(),
                sampler: SpriteSamplerKind::LinearMipmap,
                source_scale: 0.125,
                cell: [128, 128],
                frames: vec!["second.png".to_string()],
            },
            SpriteSetRecord {
                set_id: "blank".to_string(),
                sampler: SpriteSamplerKind::Nearest,
                source_scale: 1.0,
                cell: [128, 128],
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
            sampler: SpriteSamplerKind::LinearMipmap,
            source_scale: 0.125,
            cell: [128, 128],
            frames: vec!["a.png".to_string()],
        };
        let unnamed = SpriteSetRecord {
            set_id: String::new(),
            sampler: SpriteSamplerKind::Nearest,
            source_scale: 1.0,
            cell: [128, 128],
            frames: vec!["a.png".to_string()],
        };
        let frameless = SpriteSetRecord {
            set_id: "blank".to_string(),
            sampler: SpriteSamplerKind::Nearest,
            source_scale: 1.0,
            cell: [128, 128],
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
            sampler: SpriteSamplerKind::LinearMipmap,
            source_scale: 0.125,
            cell: [128, 128],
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
            r#"(sets: [(set_id: "crop_turnip", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["a.png"])])"#,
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
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_plugins(crate::graphics::GraphicsPlugin);
        app.update();
        assert_eq!(
            app.world().resource::<SpriteRegistry>().set_count(),
            SpriteRegistry::load().set_count()
        );
    }

    #[test]
    fn the_set_count_counts_each_kept_set_once() {
        let registry = parse_sprite_registry(
            r#"(sets: [(set_id: "a", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["a.png"]), (set_id: "b", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["b.png"]), (set_id: "a", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["again.png"]), (set_id: "", sampler: LinearMipmap, source_scale: 0.125, cell: (128, 128), frames: ["c.png"])])"#,
        )
        .unwrap();
        assert_eq!(registry.set_count(), 2);
    }

    #[test]
    fn a_known_set_id_finds_its_record_and_an_unknown_one_finds_nothing() {
        let registry = SpriteRegistry::load();
        let seed = registry.set("crop_turnip_seed").unwrap();
        assert_eq!(seed.frames, vec!["homestead/crops/crop_turnip_seed.png".to_string()]);
        assert!(registry.set("crop_missing").is_none());
    }

    #[test]
    fn every_shipped_crop_set_is_painted_with_linear_mipmaps_and_its_file_exists() {
        let registry = SpriteRegistry::load();
        assert_eq!(registry.set_count(), 28);
        for set in &registry.sets {
            assert_eq!(set.sampler, SpriteSamplerKind::LinearMipmap);
            assert!(set.source_scale > 0.0 && set.source_scale < 1.0);
            for path in &set.frames {
                assert!(std::path::Path::new("assets").join(path).is_file(), "{path}");
            }
        }
    }

    #[test]
    fn only_a_linear_mipmap_frame_waits_for_a_mip_chain() {
        let mut app = mipmap_app();
        app.world_mut()
            .resource_scope(|world, server: Mut<AssetServer>| {
                let mut queue = world.resource_mut::<PaintedMipmapQueue>();
                let _painted = load_sprite_frame(
                    &server,
                    &mut queue,
                    "painted/missing.png",
                    SpriteSamplerKind::LinearMipmap,
                );
                let _pixel = load_sprite_frame(
                    &server,
                    &mut queue,
                    "pixel/missing.png",
                    SpriteSamplerKind::Nearest,
                );
                assert_eq!(queue.handles.len(), 1);
            });
    }

    #[test]
    fn a_painted_sampler_filters_linearly_and_a_pixel_sampler_stays_nearest() {
        assert_eq!(
            filter_modes(image_sampler(SpriteSamplerKind::LinearMipmap)),
            ["linear", "linear", "linear"]
        );
        assert_eq!(
            filter_modes(image_sampler(SpriteSamplerKind::Nearest)),
            ["nearest", "nearest", "nearest"]
        );
    }

    #[test]
    fn painted_mipmaps_are_written_when_the_image_is_ready() {
        let mut app = mipmap_app();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(solid_rgba(8, 8));
        app.world_mut()
            .resource_mut::<PaintedMipmapQueue>()
            .handles
            .push(handle.clone());
        app.update();
        let image = app.world().resource::<Assets<Image>>().get(&handle).unwrap();
        assert_eq!(image.texture_descriptor.mip_level_count, 4);
        assert_eq!(image.data.len(), 256 + 64 + 16 + 4);
        assert!(app
            .world()
            .resource::<PaintedMipmapQueue>()
            .handles
            .is_empty());
    }

    #[test]
    fn an_image_that_is_not_loaded_yet_stays_queued() {
        let mut app = mipmap_app();
        let handle = Handle::<Image>::weak_from_u128(9);
        app.world_mut()
            .resource_mut::<PaintedMipmapQueue>()
            .handles
            .push(handle);
        app.update();
        assert_eq!(app.world().resource::<PaintedMipmapQueue>().handles.len(), 1);
    }

    #[test]
    fn a_one_pixel_image_needs_no_extra_mip_level() {
        let mut image = solid_rgba(1, 1);
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Ready);
        assert_eq!(image.texture_descriptor.mip_level_count, 1);
        assert_eq!(image.data.len(), 4);
    }

    #[test]
    fn an_odd_image_still_builds_a_mip_chain() {
        let mut image = solid_rgba(5, 3);
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Ready);
        assert!(image.texture_descriptor.mip_level_count > 1);
    }

    #[test]
    fn empty_image_bytes_wait_instead_of_writing_mips() {
        let mut image = solid_rgba(4, 4);
        image.data.clear();
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Waiting);
    }

    #[test]
    fn a_non_rgba_image_is_skipped_and_leaves_the_queue() {
        let mut app = mipmap_app();
        let mut image = solid_rgba(4, 4);
        image.texture_descriptor.format = TextureFormat::R8Unorm;
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Skipped);
        let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
        app.world_mut()
            .resource_mut::<PaintedMipmapQueue>()
            .handles
            .push(handle);
        app.update();
        assert!(app
            .world()
            .resource::<PaintedMipmapQueue>()
            .handles
            .is_empty());
    }

    #[test]
    fn a_short_rgba_buffer_is_skipped() {
        let mut image = solid_rgba(4, 4);
        image.data.truncate(8);
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Skipped);
    }

    #[test]
    fn source_scale_sets_the_painted_sprite_scale_and_a_bad_scale_falls_back_to_one() {
        let transform = painted_sprite_transform(Vec2::new(4.0, 8.0), 2.0, 0.125);
        assert_eq!(transform.scale, Vec3::splat(0.125));
        assert_eq!(transform.translation, Vec3::new(4.0, 8.0, 2.0));
        assert_eq!(world_scale_from_source(0.286), 0.286);
        assert_eq!(world_scale_from_source(0.0), 1.0);
        assert_eq!(world_scale_from_source(-2.0), 1.0);
        assert_eq!(world_scale_from_source(f32::NAN), 1.0);
    }

    fn mipmap_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<PaintedMipmapQueue>()
            .add_systems(Update, fill_painted_mipmaps);
        app
    }

    fn solid_rgba(width: u32, height: u32) -> Image {
        Image::new_fill(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[255, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }

    fn filter_modes(sampler: ImageSampler) -> [&'static str; 3] {
        let ImageSampler::Descriptor(descriptor) = sampler else {
            panic!("a registry sampler names its filters");
        };
        [
            filter_word(descriptor.mag_filter),
            filter_word(descriptor.min_filter),
            filter_word(descriptor.mipmap_filter),
        ]
    }

    fn filter_word(mode: ImageFilterMode) -> &'static str {
        match mode {
            ImageFilterMode::Nearest => "nearest",
            ImageFilterMode::Linear => "linear",
        }
    }
}
