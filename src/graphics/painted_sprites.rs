use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::utils::HashMap;

use super::sprite_registry::SpriteRegistry;

pub(crate) fn load_painted_sprites(
    mut commands: Commands,
    registry: Res<SpriteRegistry>,
    asset_server: Res<AssetServer>,
) {
    let mut painted = PaintedSprites::default();
    for set in &registry.sets {
        let frames: Vec<Handle<Image>> = set
            .frames
            .iter()
            .map(|path| load_linear_image(&asset_server, path))
            .collect();
        painted.waiting_for_mipmaps.extend(frames.iter().cloned());
        painted.sets.insert(
            set.set_id.clone(),
            PaintedSpriteSet {
                frames,
                world_size: UVec2::from(set.cell).as_vec2() * set.source_scale,
            },
        );
    }
    commands.insert_resource(painted);
}

#[derive(Resource, Default)]
pub(crate) struct PaintedSprites {
    sets: HashMap<String, PaintedSpriteSet>,
    waiting_for_mipmaps: Vec<Handle<Image>>,
}

struct PaintedSpriteSet {
    frames: Vec<Handle<Image>>,
    world_size: Vec2,
}

fn load_linear_image(asset_server: &AssetServer, path: &str) -> Handle<Image> {
    asset_server.load_with_settings(path.to_string(), use_linear_filtering)
}

fn use_linear_filtering(settings: &mut ImageLoaderSettings) {
    settings.sampler = ImageSampler::linear();
}

impl PaintedSprites {
    pub(crate) fn paint_sprite(&self, sprite: &mut Sprite, set_id: &str, variant: usize) {
        let Some(set) = self.sets.get(set_id) else {
            return;
        };
        sprite.image = set.frames[variant % set.frames.len()].clone();
        sprite.color = Color::WHITE;
        sprite.custom_size = Some(set.world_size);
    }

    pub(crate) fn soil_image(&self, set_id: &str) -> Option<Handle<Image>> {
        self.sets.get(set_id)?.frames.first().cloned()
    }

    #[cfg(test)]
    pub(crate) fn for_soil_tests(images: &mut Assets<Image>) -> Self {
        let mut painted = Self::default();
        for (set_id, color) in [
            ("tile_tilled_dry_spring", [40, 20, 10, 255]),
            ("tile_tilled_watered_spring", [20, 10, 5, 255]),
            ("tile_untilled_spring", [140, 120, 100, 255]),
            ("tile_grass_spring", [80, 100, 40, 255]),
        ] {
            let image = images.add(Image::new_fill(
                bevy::render::render_resource::Extent3d {
                    width: 32,
                    height: 32,
                    depth_or_array_layers: 1,
                },
                bevy::render::render_resource::TextureDimension::D2,
                &color,
                TextureFormat::Rgba8UnormSrgb,
                bevy::asset::RenderAssetUsages::default(),
            ));
            painted.sets.insert(
                set_id.to_string(),
                PaintedSpriteSet {
                    frames: vec![image],
                    world_size: Vec2::splat(32.0),
                },
            );
        }
        painted
    }
}

pub(crate) fn generate_painted_mipmaps(
    mut painted: ResMut<PaintedSprites>,
    mut images: ResMut<Assets<Image>>,
) {
    painted.waiting_for_mipmaps.retain(|handle| {
        let Some(image) = images.get_mut(handle) else {
            return true;
        };
        add_mip_chain(image);
        false
    });
}

pub(crate) fn add_mip_chain(image: &mut Image) {
    let descriptor = &image.texture_descriptor;
    if descriptor.mip_level_count > 1
        || !matches!(
            descriptor.format,
            TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
        )
    {
        return;
    }
    let size = descriptor.size;
    let Some(mut level) = image::RgbaImage::from_raw(size.width, size.height, image.data.clone())
    else {
        return;
    };
    while level.width() > 1 || level.height() > 1 {
        level = half_size_mip_level(&level);
        image.data.extend_from_slice(level.as_raw());
        image.texture_descriptor.mip_level_count += 1;
    }
}

fn half_size_mip_level(level: &image::RgbaImage) -> image::RgbaImage {
    image::imageops::resize(
        level,
        (level.width() / 2).max(1),
        (level.height() / 2).max(1),
        image::imageops::FilterType::Triangle,
    )
}

#[cfg(test)]
mod tests {
    use super::super::sprite_registry::register_sprite_registry;
    use super::*;
    use bevy::render::render_asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    #[test]
    fn loading_the_shipped_registry_queues_every_homestead_tile_for_mipmaps() {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_systems(Startup, load_painted_sprites);
        app.update();
        let painted = app.world().resource::<PaintedSprites>();
        assert_eq!(painted.sets.len(), 143);
        assert_eq!(painted.waiting_for_mipmaps.len(), 259);
        let grass = &painted.sets["tile_grass_spring"];
        assert_eq!(grass.frames.len(), 3);
        assert_eq!(grass.world_size, Vec2::splat(32.0));
        assert_eq!(
            asset_path(&app, &grass.frames[1]),
            "homestead/tiles/tile_grass_spring_b.png"
        );
    }

    fn asset_path(app: &App, handle: &Handle<Image>) -> String {
        app.world()
            .resource::<AssetServer>()
            .get_path(handle.id())
            .unwrap()
            .to_string()
    }

    #[test]
    fn a_linear_image_keeps_its_path() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let handle = load_linear_image(
            app.world().resource::<AssetServer>(),
            "homestead/tiles/tile_path_winter.png",
        );
        assert_eq!(
            asset_path(&app, &handle),
            "homestead/tiles/tile_path_winter.png"
        );
    }

    #[test]
    fn painted_images_load_with_linear_filtering_on_every_level() {
        let mut settings = ImageLoaderSettings::default();
        use_linear_filtering(&mut settings);
        assert_eq!(
            format!("{:?}", settings.sampler),
            format!("{:?}", ImageSampler::linear())
        );
    }

    #[test]
    fn painting_a_sprite_uses_the_variant_frame_at_its_scaled_world_size() {
        let painted = one_painted_set();
        let mut sprite = Sprite {
            color: Color::BLACK,
            ..default()
        };
        painted.paint_sprite(&mut sprite, "meadow", 3);
        assert_eq!(sprite.image, Handle::<Image>::weak_from_u128(2));
        assert_eq!(sprite.color, Color::WHITE);
        assert_eq!(sprite.custom_size, Some(Vec2::splat(32.0)));
    }

    fn one_painted_set() -> PaintedSprites {
        let mut painted = PaintedSprites::default();
        painted.sets.insert(
            "meadow".to_string(),
            PaintedSpriteSet {
                frames: vec![Handle::weak_from_u128(1), Handle::weak_from_u128(2)],
                world_size: Vec2::splat(32.0),
            },
        );
        painted
    }

    #[test]
    fn painting_an_unknown_sprite_set_leaves_the_sprite_unchanged() {
        let painted = one_painted_set();
        let mut sprite = Sprite {
            color: Color::BLACK,
            ..default()
        };
        painted.paint_sprite(&mut sprite, "missing", 0);
        assert_eq!(sprite.image, Handle::<Image>::default());
        assert_eq!(sprite.color, Color::BLACK);
        assert_eq!(sprite.custom_size, None);
    }

    #[test]
    fn a_loaded_painted_image_receives_its_mip_chain() {
        let mut app = mipmap_app();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(solid_image(8, 4, TextureFormat::Rgba8UnormSrgb));
        app.world_mut()
            .resource_mut::<PaintedSprites>()
            .waiting_for_mipmaps
            .push(handle.clone());
        app.update();
        let image = app
            .world()
            .resource::<Assets<Image>>()
            .get(&handle)
            .unwrap();
        assert_eq!(image.texture_descriptor.mip_level_count, 4);
        assert_eq!(image.data.len(), (32 + 8 + 2 + 1) * 4);
        assert!(app
            .world()
            .resource::<PaintedSprites>()
            .waiting_for_mipmaps
            .is_empty());
    }

    fn mipmap_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<PaintedSprites>()
            .add_systems(PostUpdate, generate_painted_mipmaps);
        app
    }

    fn solid_image(width: u32, height: u32, format: TextureFormat) -> Image {
        Image::new_fill(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[200, 100, 50, 255],
            format,
            RenderAssetUsages::default(),
        )
    }

    #[test]
    fn an_image_that_has_not_loaded_keeps_waiting_for_mipmaps() {
        let mut app = mipmap_app();
        app.world_mut()
            .resource_mut::<PaintedSprites>()
            .waiting_for_mipmaps
            .push(Handle::weak_from_u128(9));
        app.update();
        assert_eq!(
            app.world()
                .resource::<PaintedSprites>()
                .waiting_for_mipmaps
                .len(),
            1
        );
    }

    #[test]
    fn an_image_no_painted_set_uses_keeps_a_single_level() {
        let mut app = mipmap_app();
        let handle = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(solid_image(4, 4, TextureFormat::Rgba8UnormSrgb));
        app.update();
        let image = app
            .world()
            .resource::<Assets<Image>>()
            .get(&handle)
            .unwrap();
        assert_eq!(image.texture_descriptor.mip_level_count, 1);
    }

    #[test]
    fn a_single_pixel_image_gains_no_extra_mip_level() {
        let mut image = solid_image(1, 1, TextureFormat::Rgba8Unorm);
        add_mip_chain(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 1);
        assert_eq!(image.data.len(), 4);
    }

    #[test]
    fn an_existing_mip_chain_is_not_extended_again() {
        let mut image = solid_image(4, 4, TextureFormat::Rgba8Unorm);
        add_mip_chain(&mut image);
        let chain_length = image.data.len();
        add_mip_chain(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 3);
        assert_eq!(image.data.len(), chain_length);
    }

    #[test]
    fn an_unsupported_or_truncated_image_gets_no_mip_chain() {
        let mut unsupported = solid_image(4, 4, TextureFormat::Rgba8Unorm);
        unsupported.texture_descriptor.format = TextureFormat::R8Unorm;
        add_mip_chain(&mut unsupported);
        assert_eq!(unsupported.texture_descriptor.mip_level_count, 1);
        let mut truncated = solid_image(4, 4, TextureFormat::Rgba8Unorm);
        truncated.data.truncate(8);
        add_mip_chain(&mut truncated);
        assert_eq!(truncated.texture_descriptor.mip_level_count, 1);
    }

    #[test]
    fn the_next_mip_level_is_half_as_wide_and_tall() {
        let level = image::RgbaImage::from_pixel(8, 6, image::Rgba([10, 20, 30, 255]));
        let next = half_size_mip_level(&level);
        assert_eq!(next.dimensions(), (4, 3));
        assert_eq!(next.get_pixel(0, 0), &image::Rgba([10, 20, 30, 255]));
    }

    #[test]
    fn a_one_pixel_side_stays_one_pixel_in_the_next_mip_level() {
        let level = image::RgbaImage::new(1, 5);
        assert_eq!(half_size_mip_level(&level).dimensions(), (1, 2));
    }
}
