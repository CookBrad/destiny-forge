use bevy::prelude::*;

use crate::graphics::environment_registry::{
    EnvironmentImages, EnvironmentRegistry, EnvironmentSetRecord,
};
use crate::graphics::world_transform;

use super::level::DungeonLayout;
use super::setup::DungeonEntity;
use super::sprites::DungeonArt;

const WALL_SET_ID: &str = "dungeon_floor1_wall";
const WALL_BOTTOM_Y: f32 = 0.0;
const Z_WALL_PANEL: f32 = 0.0;
const Z_WALL_PANEL_BELOW: f32 = -0.01;

#[derive(Resource)]
pub(crate) struct WallPanels {
    panels: Vec<WallPanel>,
}

struct WallPanel {
    source: Handle<Image>,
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
        .map(|path| {
            let source = environment.load(&asset_server, set, path);
            WallPanel { source }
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
    commands.insert_resource(WallPanels { panels });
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
                commands.spawn((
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
            }
        }
    }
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
            .add_systems(Update, spawn_wall_panels);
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
            .insert_resource(WallPanels { panels: Vec::new() })
            .add_systems(Update, remove_wall_panels);
        exit.update();
        assert!(exit.world().get_resource::<WallPanels>().is_none());
    }
}
