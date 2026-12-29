use bevy::prelude::*;

use crate::graphics::environment_registry::{
    EnvironmentImages, EnvironmentRegistry, EnvironmentSetRecord,
};
use crate::graphics::{world_transform, DUNGEON_FLOOR_Y};

use super::backdrop_panels::{padded_panel_image, padded_panel_rect};
use super::glow_layers::glow_layer;
use super::level::DungeonLayout;
use super::parallax::ParallaxLayer;
use super::setup::DungeonEntity;

const MID_SET_ID: &str = "dungeon_floor1_backdrop_mid";
const MID_BOTTOM_BELOW_FLOOR: f32 = 40.0;
const MID_EDGE_PADDING_PX: u32 = 16;
const MID_MARGIN_COPIES: i32 = 3;
const Z_BACKDROP_MID: f32 = 0.05;

#[derive(Resource)]
pub(crate) struct MidBackdrop {
    source: Handle<Image>,
    glow: Option<Handle<Image>>,
    padded: bool,
}

#[derive(Component)]
pub(crate) struct MidBackdropSprite;

#[derive(Component)]
pub(crate) struct MidBackdropGlow;

pub(crate) fn respawn_mid_backdrop_after_retry(
    layers: Query<(), With<MidBackdropSprite>>,
    commands: Commands,
    registry: Option<Res<EnvironmentRegistry>>,
    environment: Option<ResMut<EnvironmentImages>>,
    asset_server: Res<AssetServer>,
    layout: Option<Res<DungeonLayout>>,
    camera: Query<&Transform, With<Camera2d>>,
) {
    if layers.is_empty() && layout.is_some() {
        spawn_mid_backdrop(
            commands,
            registry,
            environment,
            asset_server,
            layout,
            camera,
        );
    }
}

pub(crate) fn spawn_mid_backdrop(
    mut commands: Commands,
    registry: Option<Res<EnvironmentRegistry>>,
    environment: Option<ResMut<EnvironmentImages>>,
    asset_server: Res<AssetServer>,
    layout: Option<Res<DungeonLayout>>,
    camera: Query<&Transform, With<Camera2d>>,
) {
    let (Some(registry), Some(mut environment), Some(layout)) = (registry, environment, layout)
    else {
        return;
    };
    let Some(set) = registry.set(MID_SET_ID) else {
        return;
    };
    let Some(path) = set.frames.first() else {
        return;
    };
    let source = environment.load(&asset_server, set, path);
    let glow = set
        .glow
        .as_ref()
        .map(|glow_path| environment.load(&asset_server, set, glow_path));
    let camera_x = camera
        .get_single()
        .map(|transform| transform.translation.x)
        .unwrap_or(layout.floor.width_pixels() * 0.5);
    spawn_mid_copies(
        &mut commands,
        set,
        &source,
        glow.as_ref(),
        layout.floor.width_pixels(),
        camera_x,
    );
    commands.insert_resource(MidBackdrop {
        source,
        glow,
        padded: false,
    });
}

fn spawn_mid_copies(
    commands: &mut Commands,
    set: &EnvironmentSetRecord,
    source: &Handle<Image>,
    glow: Option<&Handle<Image>>,
    floor_width: f32,
    camera_x: f32,
) {
    let size = set.world_size();
    let center_y = DUNGEON_FLOOR_Y - MID_BOTTOM_BELOW_FLOOR + size.y * 0.5;
    let copies = (floor_width / size.x).ceil() as i32;
    for copy in -MID_MARGIN_COPIES..copies + MID_MARGIN_COPIES {
        let center_x = copy as f32 * size.x + size.x * 0.5;
        let mut layer = commands.spawn((
            Sprite {
                image: source.clone(),
                custom_size: Some(size),
                ..default()
            },
            world_transform(Vec2::new(center_x, center_y), Z_BACKDROP_MID),
            MidBackdropSprite,
            ParallaxLayer::new(set.parallax_factor(), center_x, camera_x),
            DungeonEntity,
        ));
        if let Some(glow) = glow {
            let glow = glow.clone();
            layer.with_children(|children| {
                children.spawn((glow_layer(glow, size), MidBackdropGlow));
            });
        }
    }
}

pub(crate) fn pad_mid_backdrop_edges(
    backdrop: Option<ResMut<MidBackdrop>>,
    mut images: ResMut<Assets<Image>>,
    mut layers: Query<&mut Sprite, (With<MidBackdropSprite>, Without<MidBackdropGlow>)>,
    mut glows: Query<&mut Sprite, (With<MidBackdropGlow>, Without<MidBackdropSprite>)>,
) {
    let Some(mut backdrop) = backdrop else {
        return;
    };
    if backdrop.padded {
        return;
    }
    let Some(source) = images.get(&backdrop.source).cloned() else {
        return;
    };
    let glow_source = match &backdrop.glow {
        Some(glow) => {
            let Some(glow_image) = images.get(glow).cloned() else {
                return;
            };
            Some(glow_image)
        }
        None => None,
    };
    let rect = padded_panel_rect(&source, MID_EDGE_PADDING_PX);
    let padded = images.add(padded_panel_image(
        &source,
        &source,
        &source,
        MID_EDGE_PADDING_PX,
    ));
    for mut sprite in &mut layers {
        sprite.image = padded.clone();
        sprite.rect = Some(rect);
    }
    if let Some(glow_source) = glow_source {
        let glow_rect = padded_panel_rect(&glow_source, MID_EDGE_PADDING_PX);
        let padded_glow = images.add(padded_panel_image(
            &glow_source,
            &glow_source,
            &glow_source,
            MID_EDGE_PADDING_PX,
        ));
        for mut sprite in &mut glows {
            sprite.image = padded_glow.clone();
            sprite.rect = Some(glow_rect);
        }
    }
    backdrop.padded = true;
}

pub(crate) fn remove_mid_backdrop(mut commands: Commands) {
    commands.remove_resource::<MidBackdrop>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::environment_registry::environment_registry_from_text;

    const MID_SET: &str = r#"(sets: [(set_id: "dungeon_floor1_backdrop_mid", frames: ["dungeon/environment/backdrop_mid.png"], glow: "dungeon/environment/backdrop_mid_glow.png", cell: (2048, 2048), source_scale: 0.125, parallax: 0.6)])"#;

    fn mid_app(registry_text: &str) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(environment_registry_from_text(registry_text))
            .init_resource::<EnvironmentImages>()
            .insert_resource(DungeonLayout {
                seed: 1,
                floor: crate::dungeon::floor1::floor_one(),
            })
            .add_systems(Startup, spawn_mid_backdrop);
        app.world_mut()
            .spawn((Camera2d, Transform::from_xyz(640.0, 328.0, 0.0)));
        app.update();
        app
    }

    fn path_of(app: &App, image: &Handle<Image>) -> String {
        app.world()
            .resource::<AssetServer>()
            .get_path(image.id())
            .map(|path| path.to_string())
            .unwrap_or_default()
    }

    fn mid_layers(app: &mut App) -> Vec<(Vec2, Vec2)> {
        let mut query = app
            .world_mut()
            .query_filtered::<(&Sprite, &Transform), With<MidBackdropSprite>>();
        let mut layers: Vec<(Vec2, Vec2)> = query
            .iter(app.world())
            .map(|(sprite, transform)| {
                (
                    transform.translation.truncate(),
                    sprite.custom_size.unwrap(),
                )
            })
            .collect();
        layers.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        layers
    }

    #[test]
    fn the_mid_backdrop_repeats_every_256_world_units_with_its_bottom_40_below_the_floor() {
        let mut app = mid_app(MID_SET);
        let layers = mid_layers(&mut app);
        let floor_width = crate::dungeon::floor1::floor_one().width_pixels();
        assert!(layers.len() as i32 >= (floor_width / 256.0).ceil() as i32 + 6);
        for (center, size) in &layers {
            assert!((*size - Vec2::splat(256.0)).length() < 0.001);
            assert!((center.y - (DUNGEON_FLOOR_Y - 40.0 + 128.0)).abs() < 0.001);
        }
        assert!(layers.iter().any(|layer| layer.0.x == 128.0));
        assert!(layers.iter().any(|layer| layer.0.x == 384.0));
        assert!(layers.iter().any(|layer| layer.0.x == -128.0));
        assert!(layers.iter().any(|layer| layer.0.x > floor_width));
        let bottom = layers[0].0.y - layers[0].1.y * 0.5;
        assert!((bottom - 24.0).abs() < 0.001);
    }

    #[test]
    fn each_mid_backdrop_copy_carries_its_glow_layer_and_scrolls_at_parallax_0_6() {
        let mut app = mid_app(MID_SET);
        let layers = mid_layers(&mut app);
        let glows: Vec<String> = app
            .world_mut()
            .query_filtered::<&Sprite, With<MidBackdropGlow>>()
            .iter(app.world())
            .map(|sprite| path_of(&app, &sprite.image))
            .collect();
        assert_eq!(glows.len(), layers.len());
        assert!(glows
            .iter()
            .all(|path| path == "dungeon/environment/backdrop_mid_glow.png"));
        let before = mid_layers(&mut app);
        app.world_mut()
            .query_filtered::<&mut Transform, With<Camera2d>>()
            .single_mut(app.world_mut())
            .translation
            .x += 100.0;
        app.add_systems(Update, super::super::parallax::scroll_parallax_layers);
        app.update();
        let after = mid_layers(&mut app);
        for (start, moved) in before.iter().zip(after.iter()) {
            assert!((moved.0.x - start.0.x - 40.0).abs() < 0.001);
        }
    }

    #[test]
    fn without_a_mid_backdrop_set_nothing_is_spawned() {
        let mut app = mid_app("(sets: [])");
        assert!(mid_layers(&mut app).is_empty());
        assert!(app.world().get_resource::<MidBackdrop>().is_none());
    }

    #[test]
    fn a_retry_respawns_the_mid_backdrop_only_when_it_is_missing() {
        let mut app = mid_app(MID_SET);
        let before = mid_layers(&mut app).len();
        app.add_systems(Update, respawn_mid_backdrop_after_retry);
        app.update();
        assert_eq!(mid_layers(&mut app).len(), before);
        let entities: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<MidBackdropSprite>>()
            .iter(app.world())
            .collect();
        for entity in entities {
            app.world_mut().entity_mut(entity).despawn();
        }
        assert!(mid_layers(&mut app).is_empty());
        app.update();
        assert_eq!(mid_layers(&mut app).len(), before);
    }

    #[test]
    fn leaving_the_dungeon_drops_the_mid_backdrop_resource() {
        let mut exit = App::new();
        exit.add_plugins(MinimalPlugins)
            .insert_resource(MidBackdrop {
                source: Handle::default(),
                glow: None,
                padded: false,
            })
            .add_systems(Update, remove_mid_backdrop);
        exit.update();
        assert!(exit.world().get_resource::<MidBackdrop>().is_none());
    }

    fn striped_image() -> Image {
        let mut data = Vec::new();
        for row in 0..4u8 {
            for column in 0..2u8 {
                data.extend_from_slice(&[column * 10 + row, 0, 0, 255]);
            }
        }
        Image::new(
            bevy::render::render_resource::Extent3d {
                width: 2,
                height: 4,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            data,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        )
    }

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let offset = ((y * image.size().x + x) * 4) as usize;
        let mut pixel = [0; 4];
        pixel.copy_from_slice(&image.data[offset..offset + 4]);
        pixel
    }

    #[test]
    fn wrapped_padding_surrounds_the_image_with_its_own_opposite_edges() {
        let padded = padded_panel_image(&striped_image(), &striped_image(), &striped_image(), 1);
        assert_eq!(padded.size(), UVec2::new(4, 6));
        assert_eq!(pixel(&padded, 0, 1), [10, 0, 0, 255]);
        assert_eq!(pixel(&padded, 1, 1), [0, 0, 0, 255]);
        assert_eq!(pixel(&padded, 2, 1), [10, 0, 0, 255]);
        assert_eq!(pixel(&padded, 3, 1), [0, 0, 0, 255]);
        assert_eq!(pixel(&padded, 1, 0), [3, 0, 0, 255]);
        assert_eq!(pixel(&padded, 1, 5), [0, 0, 0, 255]);
        assert_eq!(
            padded_panel_rect(&striped_image(), 1),
            Rect::new(1.0, 1.0, 3.0, 5.0)
        );
        assert!(padded.texture_descriptor.mip_level_count > 1);
    }

    fn load_test_images(app: &mut App, glow: bool) {
        let backdrop = app.world().resource::<MidBackdrop>();
        let handles: Vec<Handle<Image>> = std::iter::once(backdrop.source.clone())
            .chain(backdrop.glow.clone().filter(|_| glow))
            .collect();
        for handle in handles {
            app.world_mut()
                .resource_mut::<Assets<Image>>()
                .insert(&handle, striped_image());
        }
    }

    #[test]
    fn loaded_mid_backdrop_and_glow_are_swapped_for_wrapped_padded_copies_once() {
        let mut app = mid_app(MID_SET);
        app.add_systems(Update, pad_mid_backdrop_edges);
        let source = app.world().resource::<MidBackdrop>().source.clone();
        app.update();
        assert!(!app.world().resource::<MidBackdrop>().padded);
        load_test_images(&mut app, false);
        app.update();
        assert!(!app.world().resource::<MidBackdrop>().padded);
        load_test_images(&mut app, true);
        app.update();
        assert!(app.world().resource::<MidBackdrop>().padded);
        let sprites: Vec<(Handle<Image>, Option<Rect>)> = app
            .world_mut()
            .query_filtered::<&Sprite, Or<(With<MidBackdropSprite>, With<MidBackdropGlow>)>>()
            .iter(app.world())
            .map(|sprite| (sprite.image.clone(), sprite.rect))
            .collect();
        assert!(!sprites.is_empty());
        for (image, rect) in &sprites {
            assert_ne!(*image, source);
            assert_eq!(*rect, Some(Rect::new(16.0, 16.0, 18.0, 20.0)));
        }
        app.update();
        let afterwards: Vec<(Handle<Image>, Option<Rect>)> = app
            .world_mut()
            .query_filtered::<&Sprite, Or<(With<MidBackdropSprite>, With<MidBackdropGlow>)>>()
            .iter(app.world())
            .map(|sprite| (sprite.image.clone(), sprite.rect))
            .collect();
        assert_eq!(afterwards.len(), sprites.len());
        assert!(afterwards.iter().all(|sprite| sprites.contains(sprite)));
    }

    #[test]
    fn padding_without_a_mid_backdrop_does_nothing() {
        let mut app = mid_app("(sets: [])");
        app.add_systems(Update, pad_mid_backdrop_edges);
        app.update();
        assert!(mid_layers(&mut app).is_empty());
    }

    #[test]
    fn the_shipped_registry_lists_the_mid_backdrop_with_its_glow_and_both_files_exist() {
        let registry = EnvironmentRegistry::load();
        let mid = registry.set(MID_SET_ID).unwrap();
        assert_eq!(
            mid.frames,
            vec!["dungeon/environment/backdrop_mid.png".to_string()]
        );
        assert_eq!(
            mid.glow.as_deref(),
            Some("dungeon/environment/backdrop_mid_glow.png")
        );
        for path in mid.frames.iter().chain(mid.glow.iter()) {
            assert!(std::path::Path::new("assets").join(path).exists(), "{path}");
        }
        assert_eq!(mid.world_size(), Vec2::splat(256.0));
        assert_eq!(mid.parallax_factor(), 0.6);
        assert!(mid.uses_linear_filtering());
        assert!(mid.uses_mipmaps());
    }
}
