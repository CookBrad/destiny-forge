use bevy::prelude::*;

use crate::core::Season;
use crate::graphics::painted_sprites::PaintedSprites;
use crate::graphics::TILE;

use super::layout::{homestead_path, OverworldTile};

pub(crate) fn paint_homestead_ground(
    season: Res<Season>,
    painted: Res<PaintedSprites>,
    mut tiles: Query<(Ref<OverworldTile>, &Transform, &mut Sprite)>,
) {
    for (tile, transform, mut sprite) in &mut tiles {
        if !season.is_changed() && !tile.is_added() {
            continue;
        }
        let tile_x = (transform.translation.x / TILE) as u32;
        let tile_y = (transform.translation.y / TILE) as u32;
        let surface = if homestead_path(tile_x, tile_y) {
            "path"
        } else {
            "grass"
        };
        painted.paint_sprite(
            &mut sprite,
            &homestead_tile_set_id(surface, *season),
            homestead_tile_variant(tile_x, tile_y),
        );
    }
}

fn homestead_tile_set_id(surface: &str, season: Season) -> String {
    let season_name = match season {
        Season::Spring => "spring",
        Season::Summer => "summer",
        Season::Fall => "autumn",
        Season::Winter => "winter",
    };
    format!("tile_{surface}_{season_name}")
}

fn homestead_tile_variant(tile_x: u32, tile_y: u32) -> usize {
    (tile_x.wrapping_mul(7) + tile_y.wrapping_mul(11)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::{register_sprite_registry, SpriteRegistry};

    use super::super::layout::{tile_center, MAP_TILES_H, MAP_TILES_W};

    #[test]
    fn homestead_grass_and_path_tiles_show_the_season_painting() {
        let mut app = painted_homestead_app();
        let grass = spawn_ground_tile(&mut app, 10, 10);
        let path = spawn_ground_tile(&mut app, 25, 10);
        app.update();
        assert_eq!(
            tile_path(&app, grass),
            "homestead/tiles/tile_grass_spring_a.png"
        );
        assert_eq!(
            tile_path(&app, path),
            "homestead/tiles/tile_path_spring.png"
        );
        let sprite = app.world().get::<Sprite>(grass).unwrap();
        assert_eq!(sprite.color, Color::WHITE);
        assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE)));
    }

    fn painted_homestead_app() -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Season::Spring)
            .add_systems(Startup, load_painted_sprites)
            .add_systems(Update, paint_homestead_ground);
        app
    }

    fn spawn_ground_tile(app: &mut App, tile_x: u32, tile_y: u32) -> Entity {
        app.world_mut()
            .spawn((
                OverworldTile,
                Sprite {
                    color: Color::BLACK,
                    ..default()
                },
                Transform::from_translation(tile_center(tile_x, tile_y).extend(0.0)),
            ))
            .id()
    }

    fn tile_path(app: &App, entity: Entity) -> String {
        let handle = app.world().get::<Sprite>(entity).unwrap().image.clone();
        app.world()
            .resource::<AssetServer>()
            .get_path(handle.id())
            .unwrap()
            .to_string()
    }

    #[test]
    fn a_season_change_repaints_tiles_painted_in_an_earlier_season() {
        let mut app = painted_homestead_app();
        let path = spawn_ground_tile(&mut app, 25, 10);
        app.update();
        app.update();
        *app.world_mut().resource_mut::<Season>() = Season::Winter;
        app.update();
        assert_eq!(
            tile_path(&app, path),
            "homestead/tiles/tile_path_winter.png"
        );
    }

    #[test]
    fn a_ground_tile_added_later_is_painted_without_a_season_change() {
        let mut app = painted_homestead_app();
        app.update();
        app.update();
        let path = spawn_ground_tile(&mut app, 25, 10);
        app.update();
        assert_eq!(
            tile_path(&app, path),
            "homestead/tiles/tile_path_spring.png"
        );
    }

    #[test]
    fn a_painted_tile_is_left_alone_while_the_season_holds() {
        let mut app = painted_homestead_app();
        let path = spawn_ground_tile(&mut app, 25, 10);
        app.update();
        app.update();
        app.world_mut().get_mut::<Sprite>(path).unwrap().color = Color::BLACK;
        app.update();
        assert_eq!(app.world().get::<Sprite>(path).unwrap().color, Color::BLACK);
    }

    #[test]
    fn each_season_names_its_own_homestead_tile_set() {
        assert_eq!(
            homestead_tile_set_id("grass", Season::Spring),
            "tile_grass_spring"
        );
        assert_eq!(
            homestead_tile_set_id("path", Season::Summer),
            "tile_path_summer"
        );
        assert_eq!(
            homestead_tile_set_id("grass", Season::Fall),
            "tile_grass_autumn"
        );
        assert_eq!(
            homestead_tile_set_id("path", Season::Winter),
            "tile_path_winter"
        );
    }

    #[test]
    fn every_season_has_shipped_grass_and_path_tiles() {
        let app = painted_homestead_app();
        let registry = app.world().resource::<SpriteRegistry>();
        for season in [Season::Spring, Season::Summer, Season::Fall, Season::Winter] {
            for surface in ["grass", "path"] {
                let set_id = homestead_tile_set_id(surface, season);
                let set = registry
                    .sets
                    .iter()
                    .find(|set| set.set_id == set_id)
                    .unwrap();
                assert_eq!(set.source_scale, 0.125);
                for frame in &set.frames {
                    let image = image::open(format!("assets/{frame}")).unwrap();
                    assert_eq!([image.width(), image.height()], set.cell);
                }
            }
        }
    }

    #[test]
    fn neighboring_tiles_alternate_between_grass_paintings() {
        assert_eq!(homestead_tile_variant(0, 0), 0);
        assert_eq!(homestead_tile_variant(1, 0) % 3, 1);
        assert_eq!(homestead_tile_variant(0, 1) % 3, 2);
        assert_eq!(
            homestead_tile_variant(MAP_TILES_W - 1, MAP_TILES_H - 1),
            (51 * 7 + 39 * 11) as usize
        );
    }
}
