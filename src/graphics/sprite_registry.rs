use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use serde::Deserialize;

use crate::core::data_load::load_ron_from_assets_or_embedded;

const SPRITE_REGISTRY_PATH: &str = "assets/data/sprites.ron";
const EMBEDDED_SPRITE_REGISTRY: &str = include_str!("../../assets/data/sprites.ron");

pub fn register_sprite_registry(app: &mut App) {
    app.init_resource::<PaintedMipmapQueue>()
        .insert_resource(SpriteRegistry::load())
        .add_systems(Update, fill_painted_mipmaps);
}

pub fn fill_painted_mipmaps(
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

#[derive(Resource, Default)]
pub struct PaintedMipmapQueue {
    handles: Vec<Handle<Image>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SpriteSamplerKind {
    Nearest,
    LinearMipmap,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SpriteSetRecord {
    pub set_id: String,
    pub sampler: SpriteSamplerKind,
    pub source_scale: f32,
    pub frame_seconds: f32,
    pub cell: [u32; 2],
    pub frames: Vec<String>,
    pub glow_frames: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct SpriteRegistryFile {
    sets: Vec<SpriteSetRecord>,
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

    pub fn set(&self, set_id: &str) -> Option<&SpriteSetRecord> {
        self.sets.iter().find(|set| set.set_id == set_id)
    }

    pub fn empty() -> Self {
        Self { sets: Vec::new() }
    }
}

fn keep_first_set(sets: Vec<SpriteSetRecord>) -> Vec<SpriteSetRecord> {
    let mut kept = Vec::new();
    for set in sets {
        if set.set_id.is_empty() || set.frames.is_empty() {
            continue;
        }
        if kept
            .iter()
            .any(|existing: &SpriteSetRecord| existing.set_id == set.set_id)
        {
            continue;
        }
        kept.push(set);
    }
    kept
}

pub fn image_sampler(kind: SpriteSamplerKind) -> ImageSampler {
    match kind {
        SpriteSamplerKind::Nearest => ImageSampler::nearest(),
        SpriteSamplerKind::LinearMipmap => ImageSampler::linear(),
    }
}

pub fn load_sprite_frame(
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

pub fn world_scale_from_source(source_scale: f32) -> f32 {
    if source_scale.is_finite() && source_scale > 0.0 {
        source_scale
    } else {
        1.0
    }
}

pub fn painted_sprite_transform(position: Vec2, z: f32, source_scale: f32) -> Transform {
    Transform::from_xyz(position.x, position.y, z)
        .with_scale(Vec3::splat(world_scale_from_source(source_scale)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::AssetPlugin;
    use bevy::image::ImageFilterMode;
    use bevy::render::render_asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension};
    use std::path::Path;

    #[test]
    fn the_shipped_registry_parses_and_leaves_dungeon_art_alone() {
        let registry = SpriteRegistry::load();
        for set in &registry.sets {
            assert!(!set.set_id.is_empty());
            assert!(!set.frames.is_empty());
            assert!(set.cell[0] > 0 && set.cell[1] > 0);
            for path in set.frames.iter().chain(set.glow_frames.iter()) {
                assert!(!path.starts_with("dungeon/"), "{path}");
                assert!(!path.contains("floor_ground"), "{path}");
                let file = Path::new("assets").join(path);
                assert!(file.is_file(), "{}", file.display());
                let size = png_size(&file).expect("png header");
                assert_eq!(size, (set.cell[0], set.cell[1]));
            }
        }
    }

    #[test]
    fn invalid_registry_text_is_rejected() {
        assert!(registry_from_ron("not ron").is_none());
    }

    #[test]
    fn a_missing_set_id_resolves_to_nothing() {
        let registry = registry_from_ron("(sets: [])").unwrap();
        assert!(registry.set("crop_turnip").is_none());
    }

    #[test]
    fn an_empty_set_id_or_empty_frame_list_is_dropped() {
        let registry = registry_from_ron(
            "(sets: [(set_id: \"\", sampler: Nearest, source_scale: 1.0, frame_seconds: 0.0, cell: (1, 1), frames: [\"a.png\"], glow_frames: []), (set_id: \"blank\", sampler: Nearest, source_scale: 1.0, frame_seconds: 0.0, cell: (1, 1), frames: [], glow_frames: [])])",
        )
        .unwrap();
        assert!(registry.sets.is_empty());
    }

    #[test]
    fn the_first_set_id_wins_when_the_registry_repeats_it() {
        let registry = registry_from_ron(
            "(sets: [(set_id: \"crop_turnip\", sampler: LinearMipmap, source_scale: 1.0, frame_seconds: 0.15, cell: (128, 128), frames: [\"first.png\"], glow_frames: []), (set_id: \"crop_turnip\", sampler: Nearest, source_scale: 0.125, frame_seconds: 0.1, cell: (8, 8), frames: [\"second.png\"], glow_frames: [])])",
        )
        .unwrap();
        let set = registry.set("crop_turnip").unwrap();
        assert_eq!(set.frames, vec!["first.png".to_string()]);
        assert_eq!(set.sampler, SpriteSamplerKind::LinearMipmap);
        assert_eq!(set.source_scale, 1.0);
    }

    #[test]
    fn a_painted_entry_keeps_linear_mipmaps_and_source_scale() {
        let registry = sample_registry();
        let set = registry.set("crop_turnip").unwrap();
        assert_eq!(set.sampler, SpriteSamplerKind::LinearMipmap);
        assert_eq!(set.source_scale, 0.125);
        assert_eq!(set.frame_seconds, 0.15);
        assert_eq!(set.cell, [128, 128]);
        assert_eq!(set.frames[5 % set.frames.len()], "f1.png");
        assert_eq!(set.glow_frames[0], "f0_glow.png");
        assert_eq!(
            filter_modes(image_sampler(set.sampler)),
            ["linear", "linear", "linear"]
        );
    }

    #[test]
    fn a_nearest_registry_entry_stays_nearest_on_every_filter() {
        assert_eq!(
            filter_modes(image_sampler(SpriteSamplerKind::Nearest)),
            ["nearest", "nearest", "nearest"]
        );
    }

    #[test]
    fn the_global_image_plugin_stays_nearest_for_legacy_pixel_art() {
        let plugin = ImagePlugin::default_nearest();
        assert_eq!(
            [
                filter_word(plugin.default_sampler.mag_filter),
                filter_word(plugin.default_sampler.min_filter),
                filter_word(plugin.default_sampler.mipmap_filter),
            ],
            ["nearest", "nearest", "nearest"]
        );
        assert!(matches!(ImageSampler::default(), ImageSampler::Default));
    }

    #[test]
    fn source_scale_one_keeps_each_painted_pixel_as_one_world_unit() {
        assert_eq!(world_scale_from_source(1.0), 1.0);
        assert_eq!(128.0 * world_scale_from_source(1.0), 128.0);
        let transform = painted_sprite_transform(Vec2::new(4.0, 8.0), 2.0, 1.0);
        assert_eq!(transform.scale, Vec3::ONE);
        assert_eq!(transform.translation, Vec3::new(4.0, 8.0, 2.0));
    }

    #[test]
    fn source_scale_one_eighth_matches_eight_pixels_per_world_unit() {
        assert_eq!(world_scale_from_source(0.125), 0.125);
        assert_eq!(128.0 * world_scale_from_source(0.125), 16.0);
        assert_eq!(320.0 * world_scale_from_source(0.125), 40.0);
        let transform = painted_sprite_transform(Vec2::ZERO, 0.0, 0.125);
        assert_eq!(transform.scale, Vec3::splat(0.125));
    }

    #[test]
    fn a_non_positive_source_scale_falls_back_to_one() {
        assert_eq!(world_scale_from_source(0.0), 1.0);
        assert_eq!(world_scale_from_source(-2.0), 1.0);
        assert_eq!(world_scale_from_source(f32::NAN), 1.0);
        assert_eq!(world_scale_from_source(f32::INFINITY), 1.0);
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
        let image = app
            .world()
            .resource::<Assets<Image>>()
            .get(&handle)
            .unwrap();
        assert_eq!(image.texture_descriptor.mip_level_count, 4);
        assert_eq!(image.data.len(), 256 + 64 + 16 + 4);
        assert!(app
            .world()
            .resource::<PaintedMipmapQueue>()
            .handles
            .is_empty());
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
    fn an_image_that_is_not_loaded_yet_stays_queued() {
        let mut app = mipmap_app();
        let handle = Handle::<Image>::weak_from_u128(9);
        app.world_mut()
            .resource_mut::<PaintedMipmapQueue>()
            .handles
            .push(handle);
        app.update();
        assert_eq!(
            app.world().resource::<PaintedMipmapQueue>().handles.len(),
            1
        );
    }

    #[test]
    fn empty_image_bytes_wait_instead_of_writing_mips() {
        let mut image = solid_rgba(4, 4);
        image.data.clear();
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Waiting);
        assert_eq!(image.texture_descriptor.mip_level_count, 1);
    }

    #[test]
    fn a_non_rgba_image_is_skipped() {
        let mut image = solid_rgba(4, 4);
        image.texture_descriptor.format = TextureFormat::R8Unorm;
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Skipped);
        assert_eq!(image.texture_descriptor.mip_level_count, 1);
    }

    #[test]
    fn a_short_rgba_buffer_is_skipped() {
        let mut image = solid_rgba(4, 4);
        image.data.truncate(8);
        assert_eq!(write_mip_chain(&mut image), MipmapWrite::Skipped);
    }

    #[test]
    fn a_skipped_image_leaves_the_queue() {
        let mut app = mipmap_app();
        let mut image = solid_rgba(4, 4);
        image.texture_descriptor.format = TextureFormat::R8Unorm;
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

    fn sample_registry() -> SpriteRegistry {
        registry_from_ron(
            "(sets: [(set_id: \"crop_turnip\", sampler: LinearMipmap, source_scale: 0.125, frame_seconds: 0.15, cell: (128, 128), frames: [\"f0.png\", \"f1.png\", \"f2.png\", \"f3.png\"], glow_frames: [\"f0_glow.png\"])])",
        )
        .unwrap()
    }

    fn registry_from_ron(source: &str) -> Option<SpriteRegistry> {
        ron::from_str::<SpriteRegistryFile>(source)
            .ok()
            .map(|file| SpriteRegistry {
                sets: keep_first_set(file.sets),
            })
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

    fn png_size(path: &Path) -> Option<(u32, u32)> {
        let bytes = std::fs::read(path).ok()?;
        if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" || &bytes[12..16] != b"IHDR" {
            return None;
        }
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        Some((width, height))
    }
}
