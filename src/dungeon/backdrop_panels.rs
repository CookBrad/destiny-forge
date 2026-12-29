use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureFormat};

use crate::graphics::environment_registry::{
    EnvironmentImages, EnvironmentRegistry, EnvironmentSetRecord,
};
use crate::graphics::world_transform;

use super::level::DungeonLayout;
use super::setup::DungeonEntity;
use super::sprites::DungeonArt;

const WALL_SET_ID: &str = "dungeon_floor1_wall";
const PANEL_EDGE_PADDING_PX: u32 = 16;
const WALL_BOTTOM_Y: f32 = 0.0;
const Z_WALL_PANEL: f32 = 0.0;
const Z_WALL_PANEL_BELOW: f32 = -0.01;

#[derive(Resource)]
pub(crate) struct WallPanels {
    panels: Vec<WallPanel>,
    padded: bool,
}

struct WallPanel {
    source: Handle<Image>,
    glow: Option<Handle<Image>>,
}

#[derive(Component)]
pub(crate) struct WallPanelGlow {
    panel: usize,
}

#[derive(Component)]
pub(crate) struct WallPanelSprite {
    panel: usize,
}

pub(crate) fn respawn_wall_panels_after_retry(
    panels: Query<(), With<WallPanelSprite>>,
    commands: Commands,
    registry: Option<Res<EnvironmentRegistry>>,
    environment: Option<ResMut<EnvironmentImages>>,
    asset_server: Res<AssetServer>,
    layout: Option<Res<DungeonLayout>>,
    art: Option<Res<DungeonArt>>,
    old_walls: Query<(Entity, &Sprite), With<DungeonEntity>>,
    camera: Query<&Transform, With<Camera2d>>,
) {
    if panels.is_empty() && art.is_some() {
        spawn_wall_panels(
            commands,
            registry,
            environment,
            asset_server,
            layout,
            art,
            old_walls,
            camera,
        );
    }
}

pub(crate) fn spawn_wall_panels(
    mut commands: Commands,
    registry: Option<Res<EnvironmentRegistry>>,
    environment: Option<ResMut<EnvironmentImages>>,
    asset_server: Res<AssetServer>,
    layout: Option<Res<DungeonLayout>>,
    art: Option<Res<DungeonArt>>,
    old_walls: Query<(Entity, &Sprite), With<DungeonEntity>>,
    camera: Query<&Transform, With<Camera2d>>,
) {
    let (Some(registry), Some(mut environment), Some(layout), Some(art)) =
        (registry, environment, layout, art)
    else {
        return;
    };
    let Some(set) = registry.set(WALL_SET_ID) else {
        return;
    };
    if set.frames.len() < 2 {
        return;
    }
    for (entity, sprite) in &old_walls {
        if sprite.image == art.wall {
            commands.entity(entity).despawn();
        }
    }
    let panels: Vec<WallPanel> = set
        .frames
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let source = environment.load(&asset_server, set, path);
            let glow = panel_glow_path(set, index)
                .map(|glow_path| environment.load(&asset_server, set, glow_path));
            WallPanel { source, glow }
        })
        .collect();
    let camera_x = camera_x_or_view_center(&camera, layout.floor.width_pixels());
    spawn_panel_grid(
        &mut commands,
        set,
        &panels,
        layout.floor.width_pixels(),
        camera_x,
    );
    commands.insert_resource(WallPanels {
        panels,
        padded: false,
    });
}

fn panel_glow_path(set: &EnvironmentSetRecord, index: usize) -> Option<&str> {
    let glow_frames = set.glow_frames.as_ref()?;
    if glow_frames.len() != set.frames.len() {
        return None;
    }
    glow_frames.get(index).map(String::as_str)
}

fn camera_x_or_view_center(camera: &Query<&Transform, With<Camera2d>>, floor_width: f32) -> f32 {
    camera
        .get_single()
        .map(|transform| transform.translation.x)
        .unwrap_or(floor_width * 0.5)
}

fn spawn_panel_grid(
    commands: &mut Commands,
    set: &EnvironmentSetRecord,
    panels: &[WallPanel],
    floor_width: f32,
    camera_x: f32,
) {
    let panel_count = panels.len();
    let panel_size = set.world_size();
    let repeat_width = panel_size.x * panel_count as f32;
    let first_repeat = -1;
    let last_repeat = (floor_width / repeat_width).ceil() as i32 + 1;
    for repeat in first_repeat..last_repeat {
        for panel in 0..panel_count {
            let left = repeat as f32 * repeat_width + panel as f32 * panel_size.x;
            let center_x = left + panel_size.x * 0.5;
            for (bottom, z) in [
                (WALL_BOTTOM_Y, Z_WALL_PANEL),
                (WALL_BOTTOM_Y - panel_size.y, Z_WALL_PANEL_BELOW),
            ] {
                let mut panel_entity = commands.spawn((
                    Sprite {
                        image: panels[panel].source.clone(),
                        custom_size: Some(panel_size),
                        ..default()
                    },
                    world_transform(Vec2::new(center_x, bottom + panel_size.y * 0.5), z),
                    WallPanelSprite { panel },
                    super::parallax::ParallaxLayer::new(set.parallax_factor(), center_x, camera_x),
                    DungeonEntity,
                ));
                if let Some(glow) = &panels[panel].glow {
                    let glow = glow.clone();
                    panel_entity.with_children(|children| {
                        children.spawn((
                            super::glow_layers::glow_layer(glow, panel_size),
                            WallPanelGlow { panel },
                        ));
                    });
                }
            }
        }
    }
}

pub(crate) fn pad_wall_panel_edges(
    panels: Option<ResMut<WallPanels>>,
    mut images: ResMut<Assets<Image>>,
    mut sprites: Query<(&WallPanelSprite, &mut Sprite)>,
    mut glows: Query<(&WallPanelGlow, &mut Sprite), Without<WallPanelSprite>>,
) {
    let Some(mut panels) = panels else {
        return;
    };
    if panels.padded {
        return;
    }
    let Some(sources) = loaded_panel_images(&images, panels.panels.iter().map(|panel| &panel.source))
    else {
        return;
    };
    let glow_sources = if panels.panels.iter().all(|panel| panel.glow.is_some()) {
        let loaded =
            loaded_panel_images(&images, panels.panels.iter().filter_map(|panel| panel.glow.as_ref()));
        let Some(loaded) = loaded else {
            return;
        };
        Some(loaded)
    } else {
        None
    };
    pad_panel_layer(&mut images, &sources, |index, handle, rect| {
        for (sprite_panel, mut sprite) in &mut sprites {
            if sprite_panel.panel == index {
                sprite.image = handle.clone();
                sprite.rect = Some(rect);
            }
        }
    });
    if let Some(glow_sources) = glow_sources {
        pad_panel_layer(&mut images, &glow_sources, |index, handle, rect| {
            for (glow_panel, mut sprite) in &mut glows {
                if glow_panel.panel == index {
                    sprite.image = handle.clone();
                    sprite.rect = Some(rect);
                }
            }
        });
    }
    panels.padded = true;
}

fn loaded_panel_images<'a>(
    images: &Assets<Image>,
    handles: impl Iterator<Item = &'a Handle<Image>>,
) -> Option<Vec<Image>> {
    handles.map(|handle| images.get(handle).cloned()).collect()
}

fn pad_panel_layer(
    images: &mut Assets<Image>,
    sources: &[Image],
    mut show_padded: impl FnMut(usize, &Handle<Image>, Rect),
) {
    let count = sources.len();
    for index in 0..count {
        let padded = padded_panel_image(
            &sources[index],
            &sources[(index + count - 1) % count],
            &sources[(index + 1) % count],
            PANEL_EDGE_PADDING_PX,
        );
        let rect = padded_panel_rect(&sources[index], PANEL_EDGE_PADDING_PX);
        let handle = images.add(padded);
        show_padded(index, &handle, rect);
    }
}

pub(crate) fn padded_panel_rect(source: &Image, padding: u32) -> Rect {
    let size = source.size();
    Rect::new(
        padding as f32,
        padding as f32,
        (padding + size.x) as f32,
        (padding + size.y) as f32,
    )
}

pub(crate) fn padded_panel_image(source: &Image, left: &Image, right: &Image, padding: u32) -> Image {
    let size = source.size();
    let width = size.x + padding * 2;
    let height = size.y + padding * 2;
    let mut data = vec![0; (width * height * 4) as usize];
    for y in 0..height {
        for x in 0..width {
            let pixel = padded_pixel(source, left, right, x, y, padding);
            let offset = ((y * width + x) * 4) as usize;
            data[offset..offset + 4].copy_from_slice(&pixel);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        source.texture_descriptor.format,
        source.asset_usage,
    );
    crate::graphics::painted_sprites::add_mip_chain(&mut image);
    image
}

fn padded_pixel(
    source: &Image,
    left: &Image,
    right: &Image,
    x: u32,
    y: u32,
    padding: u32,
) -> [u8; 4] {
    let size = source.size();
    let source_y = wrapped_index(y as i64 - padding as i64, size.y);
    let inner_x = x as i64 - padding as i64;
    if inner_x < 0 {
        return pixel_at(
            left,
            wrapped_index(inner_x + left.size().x as i64, left.size().x),
            source_y,
        );
    }
    if inner_x >= size.x as i64 {
        return pixel_at(right, (inner_x - size.x as i64) as u32, source_y);
    }
    pixel_at(source, inner_x as u32, source_y)
}

fn wrapped_index(value: i64, length: u32) -> u32 {
    value.rem_euclid(length as i64) as u32
}

fn pixel_at(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let width = image.size().x;
    let offset = ((y * width + x) * 4) as usize;
    let mut pixel = [0; 4];
    if image.texture_descriptor.format == TextureFormat::Rgba8Unorm
        || image.texture_descriptor.format == TextureFormat::Rgba8UnormSrgb
    {
        if let Some(bytes) = image.data.get(offset..offset + 4) {
            pixel.copy_from_slice(bytes);
        }
    }
    pixel
}

pub(crate) fn remove_wall_panels(mut commands: Commands) {
    commands.remove_resource::<WallPanels>();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::level::DungeonLayout;
    use crate::graphics::environment_registry::environment_registry_from_text;

    const WALL_SET: &str = r#"(sets: [(set_id: "dungeon_floor1_wall", frames: ["dungeon/environment/wall_panel_1.png", "dungeon/environment/wall_panel_2.png"], cell: (1792, 2016), source_scale: 0.357142857)])"#;

    fn dungeon_app(registry_text: &str) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(environment_registry_from_text(registry_text))
            .init_resource::<EnvironmentImages>()
            .add_systems(Startup, (load_art, spawn_old_wall_tile).chain())
            .add_systems(Startup, spawn_wall_panels.after(spawn_old_wall_tile));
        app.insert_resource(DungeonLayout {
            seed: 1,
            floor: crate::dungeon::floor1::floor_one(),
        });
        app.update();
        app
    }

    fn spawn_old_wall_tile(mut commands: Commands, art: Res<DungeonArt>) {
        commands.spawn((
            Sprite {
                image: art.wall.clone(),
                ..default()
            },
            DungeonEntity,
        ));
    }
    fn load_art(
        mut commands: Commands,
        asset_server: Res<AssetServer>,
        mut images: ResMut<Assets<Image>>,
    ) {
        commands.insert_resource(DungeonArt::load(&asset_server, &mut images));
    }

    fn panel_sprites(app: &mut App) -> Vec<(Vec2, Vec2, String)> {
        let asset_server = app.world().resource::<AssetServer>().clone();
        let mut query = app
            .world_mut()
            .query_filtered::<(&Sprite, &Transform), With<WallPanelSprite>>();
        let mut panels: Vec<(Vec2, Vec2, String)> = query
            .iter(app.world())
            .map(|(sprite, transform)| {
                (
                    transform.translation.truncate(),
                    sprite.custom_size.unwrap(),
                    asset_server
                        .get_path(sprite.image.id())
                        .unwrap()
                        .to_string(),
                )
            })
            .collect();
        panels.sort_by(|a, b| a.0.y.total_cmp(&b.0.y).then(a.0.x.total_cmp(&b.0.x)));
        panels
    }

    #[test]
    fn wall_panels_replace_the_old_wall_tiles_and_alternate_left_to_right() {
        let mut app = dungeon_app(WALL_SET);
        let old_walls = app
            .world_mut()
            .query::<&Sprite>()
            .iter(app.world())
            .filter(|sprite| {
                app.world()
                    .resource::<AssetServer>()
                    .get_path(sprite.image.id())
                    .is_some_and(|path| path.to_string() == "dungeon/environment/wall.png")
            })
            .count();
        assert_eq!(old_walls, 0);
        let panels = panel_sprites(&mut app);
        assert!(!panels.is_empty());
        for (_, size, _) in &panels {
            assert!((*size - Vec2::new(640.0, 720.0)).length() < 0.001);
        }
        let upper: Vec<&(Vec2, Vec2, String)> =
            panels.iter().filter(|panel| panel.0.y == 360.0).collect();
        let first = upper
            .iter()
            .find(|panel| panel.0.x == 320.0)
            .expect("panel 1 starts at the left edge of the floor");
        assert_eq!(first.2, "dungeon/environment/wall_panel_1.png");
        let second = upper.iter().find(|panel| panel.0.x == 960.0).unwrap();
        assert_eq!(second.2, "dungeon/environment/wall_panel_2.png");
        let third = upper.iter().find(|panel| panel.0.x == 1600.0).unwrap();
        assert_eq!(third.2, "dungeon/environment/wall_panel_1.png");
    }

    #[test]
    fn wall_panels_repeat_below_the_floor_to_cover_the_bottom_of_the_view() {
        let mut app = dungeon_app(WALL_SET);
        let panels = panel_sprites(&mut app);
        assert!(panels.iter().any(|panel| panel.0.y == -360.0));
        assert!(panels.iter().any(|panel| panel.0.x == -320.0));
    }

    #[test]
    fn without_wall_panels_in_the_registry_the_old_wall_tiles_stay() {
        let mut app = dungeon_app("(sets: [])");
        assert!(panel_sprites(&mut app).is_empty());
        let art_wall = app.world().resource::<DungeonArt>().wall.clone();
        let old_walls = app
            .world_mut()
            .query::<&Sprite>()
            .iter(app.world())
            .filter(|sprite| sprite.image == art_wall)
            .count();
        assert!(old_walls > 0);
        assert!(app.world().get_resource::<WallPanels>().is_none());
    }

    #[test]
    fn a_wall_set_with_fewer_than_two_panels_keeps_the_old_wall_tiles() {
        let mut app = dungeon_app(
            r#"(sets: [(set_id: "dungeon_floor1_wall", frames: ["dungeon/environment/wall_panel_1.png"], cell: (1792, 2016), source_scale: 0.357142857)])"#,
        );
        assert!(panel_sprites(&mut app).is_empty());
    }

    #[test]
    fn leaving_the_dungeon_drops_the_wall_panel_resource() {
        let app = dungeon_app(WALL_SET);
        assert!(app.world().get_resource::<WallPanels>().is_some());
        let mut exit = App::new();
        exit.add_plugins(MinimalPlugins)
            .insert_resource(WallPanels {
                panels: Vec::new(),
                padded: false,
            })
            .add_systems(Update, remove_wall_panels);
        exit.update();
        assert!(exit.world().get_resource::<WallPanels>().is_none());
    }

    fn striped_image(left: [u8; 4], right: [u8; 4]) -> Image {
        let mut data = Vec::new();
        for _ in 0..4 {
            data.extend_from_slice(&left);
            data.extend_from_slice(&right);
        }
        Image::new(
            Extent3d {
                width: 2,
                height: 4,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            data,
            TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        )
    }

    fn padded_pixel_of(image: &Image, x: u32, y: u32) -> [u8; 4] {
        pixel_at(image, x, y)
    }

    #[test]
    fn panel_padding_copies_the_neighbouring_panel_edges_and_wraps_vertically() {
        let source = striped_image([10, 0, 0, 255], [20, 0, 0, 255]);
        let left = striped_image([30, 0, 0, 255], [40, 0, 0, 255]);
        let right = striped_image([50, 0, 0, 255], [60, 0, 0, 255]);
        let padded = padded_panel_image(&source, &left, &right, 1);
        assert_eq!(padded.size(), UVec2::new(4, 6));
        assert_eq!(padded_pixel_of(&padded, 0, 1), [40, 0, 0, 255]);
        assert_eq!(padded_pixel_of(&padded, 1, 1), [10, 0, 0, 255]);
        assert_eq!(padded_pixel_of(&padded, 2, 1), [20, 0, 0, 255]);
        assert_eq!(padded_pixel_of(&padded, 3, 1), [50, 0, 0, 255]);
        assert_eq!(padded_pixel_of(&padded, 1, 0), [10, 0, 0, 255]);
        assert_eq!(padded_panel_rect(&source, 1), Rect::new(1.0, 1.0, 3.0, 5.0));
        assert!(padded.texture_descriptor.mip_level_count > 1);
    }

    #[test]
    fn loaded_wall_panels_are_swapped_for_padded_copies_once() {
        let mut app = dungeon_app(WALL_SET);
        app.add_systems(Update, pad_wall_panel_edges);
        let sources: Vec<Handle<Image>> = app
            .world()
            .resource::<WallPanels>()
            .panels
            .iter()
            .map(|panel| panel.source.clone())
            .collect();
        app.update();
        let before = panel_images(&mut app);
        assert!(before.iter().all(|image| sources.contains(image)));
        for source in &sources {
            let image = striped_image([10, 0, 0, 255], [20, 0, 0, 255]);
            app.world_mut()
                .resource_mut::<Assets<Image>>()
                .insert(source, image);
        }
        app.update();
        let after = panel_images(&mut app);
        assert!(after.iter().all(|image| !sources.contains(image)));
        let rects: Vec<Option<Rect>> = app
            .world_mut()
            .query_filtered::<&Sprite, With<WallPanelSprite>>()
            .iter(app.world())
            .map(|sprite| sprite.rect)
            .collect();
        assert!(rects
            .iter()
            .all(|rect| *rect == Some(Rect::new(16.0, 16.0, 18.0, 20.0))));
        app.update();
        assert_eq!(panel_images(&mut app), after);
    }

    fn panel_images(app: &mut App) -> Vec<Handle<Image>> {
        let mut images: Vec<Handle<Image>> = app
            .world_mut()
            .query_filtered::<&Sprite, With<WallPanelSprite>>()
            .iter(app.world())
            .map(|sprite| sprite.image.clone())
            .collect();
        images.sort_by_key(|image| format!("{image:?}"));
        images
    }

    const WALL_SET_WITH_GLOW: &str = r#"(sets: [(set_id: "dungeon_floor1_wall", frames: ["dungeon/environment/wall_panel_1.png", "dungeon/environment/wall_panel_2.png"], glow_frames: ["dungeon/environment/wall_panel_1_glow.png", "dungeon/environment/wall_panel_2_glow.png"], cell: (1792, 2016), source_scale: 0.357142857)])"#;

    fn glow_sprites(app: &mut App) -> Vec<(String, Vec2, f32, Option<Rect>)> {
        let asset_server = app.world().resource::<AssetServer>().clone();
        let mut query = app
            .world_mut()
            .query_filtered::<(&Sprite, &Parent), With<WallPanelGlow>>();
        let mut glows: Vec<(String, Vec2, f32, Option<Rect>)> = query
            .iter(app.world())
            .map(|(sprite, parent)| {
                let parent_x = app
                    .world()
                    .get::<Transform>(parent.get())
                    .unwrap()
                    .translation
                    .x;
                (
                    asset_server
                        .get_path(sprite.image.id())
                        .map(|path| path.to_string())
                        .unwrap_or_default(),
                    sprite.custom_size.unwrap(),
                    parent_x,
                    sprite.rect,
                )
            })
            .collect();
        glows.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        glows
    }

    #[test]
    fn each_wall_panel_carries_its_own_glow_layer_as_a_child() {
        let mut app = dungeon_app(WALL_SET_WITH_GLOW);
        let panels = app
            .world_mut()
            .query_filtered::<Entity, With<WallPanelSprite>>()
            .iter(app.world())
            .count();
        let glows = glow_sprites(&mut app);
        assert!(panels > 0);
        assert_eq!(glows.len(), panels);
        for (path, size, _, _) in &glows {
            assert!(path.starts_with("dungeon/environment/wall_panel_"));
            assert!(path.ends_with("_glow.png"));
            assert!((*size - Vec2::new(640.0, 720.0)).length() < 0.001);
        }
        let first = glows.iter().find(|glow| glow.2 == 320.0).unwrap();
        assert_eq!(first.0, "dungeon/environment/wall_panel_1_glow.png");
        let second = glows.iter().find(|glow| glow.2 == 960.0).unwrap();
        assert_eq!(second.0, "dungeon/environment/wall_panel_2_glow.png");
    }

    #[test]
    fn wall_panels_without_glow_files_get_no_glow_layer() {
        let mut app = dungeon_app(WALL_SET);
        assert!(glow_sprites(&mut app).is_empty());
        let mismatched = dungeon_app(
            r#"(sets: [(set_id: "dungeon_floor1_wall", frames: ["dungeon/environment/wall_panel_1.png", "dungeon/environment/wall_panel_2.png"], glow_frames: ["dungeon/environment/wall_panel_1_glow.png"], cell: (1792, 2016), source_scale: 0.357142857)])"#,
        );
        let mut mismatched = mismatched;
        assert!(glow_sprites(&mut mismatched).is_empty());
    }

    #[test]
    fn glow_layers_are_padded_with_neighbouring_glow_pixels_like_their_panels() {
        let mut app = dungeon_app(WALL_SET_WITH_GLOW);
        app.add_systems(Update, pad_wall_panel_edges);
        let glow_sources: Vec<Handle<Image>> = app
            .world()
            .resource::<WallPanels>()
            .panels
            .iter()
            .map(|panel| panel.glow.clone().unwrap())
            .collect();
        let sources: Vec<Handle<Image>> = app
            .world()
            .resource::<WallPanels>()
            .panels
            .iter()
            .map(|panel| panel.source.clone())
            .collect();
        for source in sources.iter().chain(glow_sources.iter()) {
            let image = striped_image([10, 0, 0, 255], [20, 0, 0, 255]);
            app.world_mut()
                .resource_mut::<Assets<Image>>()
                .insert(source, image);
        }
        app.update();
        let glows = glow_sprites(&mut app);
        assert!(!glows.is_empty());
        for (_, _, _, rect) in &glows {
            assert_eq!(*rect, Some(Rect::new(16.0, 16.0, 18.0, 20.0)));
        }
        let glow_images: Vec<Handle<Image>> = app
            .world_mut()
            .query_filtered::<&Sprite, With<WallPanelGlow>>()
            .iter(app.world())
            .map(|sprite| sprite.image.clone())
            .collect();
        assert!(glow_images
            .iter()
            .all(|image| !glow_sources.contains(image) && !sources.contains(image)));
    }

    #[test]
    fn padding_waits_until_the_glow_images_have_loaded() {
        let mut app = dungeon_app(WALL_SET_WITH_GLOW);
        app.add_systems(Update, pad_wall_panel_edges);
        let sources: Vec<Handle<Image>> = app
            .world()
            .resource::<WallPanels>()
            .panels
            .iter()
            .map(|panel| panel.source.clone())
            .collect();
        for source in &sources {
            let image = striped_image([10, 0, 0, 255], [20, 0, 0, 255]);
            app.world_mut()
                .resource_mut::<Assets<Image>>()
                .insert(source, image);
        }
        app.update();
        assert!(!app.world().resource::<WallPanels>().padded);
        assert!(panel_images(&mut app)
            .iter()
            .all(|image| sources.contains(image)));
    }

    #[test]
    fn padding_without_wall_panels_does_nothing() {
        let mut app = dungeon_app("(sets: [])");
        app.add_systems(Update, pad_wall_panel_edges);
        app.update();
        assert!(panel_images(&mut app).is_empty());
    }

    #[test]
    fn the_shipped_registry_lists_two_wall_panels_with_matching_glow_files_that_exist() {
        let registry = EnvironmentRegistry::load();
        let wall = registry.set("dungeon_floor1_wall").unwrap();
        assert_eq!(
            wall.frames,
            vec![
                "dungeon/environment/wall_panel_1.png".to_string(),
                "dungeon/environment/wall_panel_2.png".to_string()
            ]
        );
        let glow = wall.glow_frames.clone().unwrap();
        assert_eq!(glow.len(), wall.frames.len());
        for path in wall.frames.iter().chain(glow.iter()) {
            assert!(std::path::Path::new("assets").join(path).exists(), "{path}");
        }
        assert!((wall.world_size() - Vec2::new(640.0, 720.0)).length() < 0.001);
        assert!(wall.uses_linear_filtering());
        assert!(wall.uses_mipmaps());
    }

    #[test]
    fn the_shipped_wall_panels_replace_the_old_wall_in_the_dungeon() {
        let shipped =
            std::fs::read_to_string("assets/data/sprites.dungeon_floor1_env.ron").unwrap();
        let mut app = dungeon_app(&shipped);
        let panels = panel_sprites(&mut app);
        assert!(!panels.is_empty());
        assert!(panels
            .iter()
            .all(|panel| panel.2.starts_with("dungeon/environment/wall_panel_")));
    }
}
