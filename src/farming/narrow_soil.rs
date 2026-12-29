use std::collections::HashMap;

use bevy::prelude::*;
use bevy::sprite::Anchor;

use super::crops::PlotStage;
use super::plots::{
    plot_transition_variant, season_tile_name, watered_stage, CropPlot, CropSoilSprite,
};

use crate::core::Season;
use crate::graphics::painted_sprites::PaintedSprites;
use crate::overworld::layout::tile_center;

pub(super) fn paint_narrow_plot_soil(
    painted: Option<Res<PaintedSprites>>,
    season: Option<Res<Season>>,
    mut plots: Query<(&CropPlot, &mut Sprite, &mut Transform), With<CropSoilSprite>>,
) {
    let field = plot_field(&plots);
    for (plot, _, mut transform) in &mut plots {
        let aligned = tile_center(plot.tile_x, plot.tile_y).extend(soil_depth(plot));
        if transform.translation != aligned {
            transform.translation = aligned;
        }
    }
    let (Some(painted), Some(season)) = (painted, season) else {
        return;
    };
    for (plot, mut sprite, _) in &mut plots {
        if plot.stage == PlotStage::Soil {
            continue;
        }
        let Some(shape) = narrow_plot_shape(neighbor_bits(plot, &field)) else {
            continue;
        };
        let set_id = narrow_soil_set_id(shape, plot, *season, touches_field_boundary(plot, &field));
        painted.paint_sprite(
            &mut sprite,
            &set_id,
            plot_transition_variant(plot.tile_x, plot.tile_y),
        );
        sprite.flip_x = false;
        sprite.flip_y = false;
        sprite.color = Color::WHITE;
        sprite.anchor = Anchor::Center;
    }
}

fn plot_field(
    plots: &Query<(&CropPlot, &mut Sprite, &mut Transform), With<CropSoilSprite>>,
) -> HashMap<(i32, i32), bool> {
    plots
        .iter()
        .map(|(plot, _, _)| {
            (
                (plot.tile_x as i32, plot.tile_y as i32),
                plot.stage != PlotStage::Soil,
            )
        })
        .collect()
}

fn soil_depth(plot: &CropPlot) -> f32 {
    if plot.stage == PlotStage::Soil {
        UNTILLED_SOIL_DEPTH
    } else {
        WORKED_SOIL_DEPTH
    }
}

fn neighbor_bits(plot: &CropPlot, field: &HashMap<(i32, i32), bool>) -> u8 {
    let mut bits = 0;
    for (index, (offset_x, offset_y)) in NEIGHBOR_OFFSETS.iter().enumerate() {
        let neighbor = (plot.tile_x as i32 + offset_x, plot.tile_y as i32 + offset_y);
        if field.get(&neighbor) == Some(&true) {
            bits |= 1 << index;
        }
    }
    bits
}

fn touches_field_boundary(plot: &CropPlot, field: &HashMap<(i32, i32), bool>) -> bool {
    NEIGHBOR_OFFSETS.iter().any(|(offset_x, offset_y)| {
        let neighbor = (plot.tile_x as i32 + offset_x, plot.tile_y as i32 + offset_y);
        !field.contains_key(&neighbor)
    })
}

fn narrow_plot_shape(neighbor_bits: u8) -> Option<&'static str> {
    let cardinal = neighbor_bits & CARDINAL_BITS;
    match cardinal {
        0 => Some("single"),
        10 => Some("row_h"),
        5 => Some("row_v"),
        4 => Some("end_n"),
        1 => Some("end_s"),
        8 => Some("end_e"),
        2 => Some("end_w"),
        _ if narrow_corner_or_junction(cardinal, neighbor_bits) => {
            Some(fallback_end_shape(cardinal))
        }
        _ => None,
    }
}

fn narrow_corner_or_junction(cardinal: u8, neighbor_bits: u8) -> bool {
    match cardinal {
        3 => neighbor_bits & NORTH_EAST == 0,
        6 => neighbor_bits & SOUTH_EAST == 0,
        12 => neighbor_bits & SOUTH_WEST == 0,
        9 => neighbor_bits & NORTH_WEST == 0,
        7 => neighbor_bits & (NORTH_EAST | SOUTH_EAST) == 0,
        14 => neighbor_bits & (SOUTH_EAST | SOUTH_WEST) == 0,
        13 => neighbor_bits & (NORTH_WEST | SOUTH_WEST) == 0,
        11 => neighbor_bits & (NORTH_EAST | NORTH_WEST) == 0,
        _ => false,
    }
}

fn fallback_end_shape(cardinal: u8) -> &'static str {
    if cardinal & SOUTH != 0 {
        "end_n"
    } else if cardinal & NORTH != 0 {
        "end_s"
    } else if cardinal & WEST != 0 {
        "end_e"
    } else {
        "end_w"
    }
}

fn narrow_soil_set_id(shape: &str, plot: &CropPlot, season: Season, boundary: bool) -> String {
    let surround = if !boundary {
        "untilled"
    } else if season == Season::Winter {
        "snow"
    } else {
        "grass"
    };
    let moisture = if watered_stage(plot.stage) {
        "_watered"
    } else {
        ""
    };
    format!(
        "tile_tilled_{shape}_{surround}{moisture}_{}",
        season_tile_name(season)
    )
}

const UNTILLED_SOIL_DEPTH: f32 = 1.15;
const WORKED_SOIL_DEPTH: f32 = 1.16;
const CARDINAL_BITS: u8 = 0b0000_1111;
const NORTH: u8 = 1;
const SOUTH: u8 = 4;
const WEST: u8 = 8;
const NORTH_EAST: u8 = 1 << 4;
const NORTH_WEST: u8 = 1 << 5;
const SOUTH_EAST: u8 = 1 << 6;
const SOUTH_WEST: u8 = 1 << 7;
const NEIGHBOR_OFFSETS: [(i32, i32); 8] = [
    (0, 1),
    (1, 0),
    (0, -1),
    (-1, 0),
    (1, 1),
    (-1, 1),
    (1, -1),
    (-1, -1),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farming::plots::{spawn_crop_plots, PlayerFacing};
    use crate::farming::target_highlight::{
        spawn_plot_target_highlight, sync_plot_target_highlight, PlotTargetHighlight,
    };
    use crate::farming::ActionBar;
    use crate::graphics::sprite_registry::register_sprite_registry;
    use crate::graphics::TILE;
    use crate::items::{Inventory, MaterialId};
    use crate::overworld::layout::spawn_homestead;
    use crate::overworld::movement::OverworldPlayer;
    use crate::overworld::sprites::OverworldArt;

    const TILLED: PlotStage = PlotStage::Tilled { empty_nights: 0 };

    #[test]
    fn tilled_plot_highlight_and_ground_share_the_same_tile_center() {
        let mut app = soil_test_app();
        app.update();

        let (plot_transform, plot_sprite) = plot_at(&mut app, 7, 9);
        let mut highlight_query = app
            .world_mut()
            .query_filtered::<(&Transform, &Visibility), With<PlotTargetHighlight>>();
        let (highlight, visibility) = highlight_query.single(app.world());

        assert_eq!(*visibility, Visibility::Visible);
        assert_eq!(plot_transform.translation.truncate(), tile_center(7, 9));
        assert_eq!(highlight.translation.truncate(), tile_center(7, 9));
        assert_eq!(
            plot_transform.translation.truncate(),
            highlight.translation.truncate()
        );
        assert_eq!(plot_sprite.custom_size, Some(Vec2::splat(TILE)));
        assert_eq!(plot_sprite.anchor, Anchor::Center);
        assert!(highlight.translation.z > plot_transform.translation.z);
        assert!(plot_transform.translation.z > UNTILLED_SOIL_DEPTH);

        let ground = app
            .world_mut()
            .query_filtered::<&Transform, With<crate::overworld::layout::OverworldTile>>()
            .iter(app.world())
            .filter(|transform| transform.translation.truncate() == tile_center(7, 9))
            .count();
        assert_eq!(ground, 1);
    }

    #[test]
    fn a_lone_tilled_plot_shows_the_painted_single_tile_above_its_untilled_neighbors() {
        let mut app = soil_test_app();
        app.update();

        let (transform, _) = plot_at(&mut app, 7, 9);
        assert_eq!(
            plot_path(&mut app, 7, 9),
            "homestead/tiles/tile_tilled_single_untilled_spring_a.png"
        );
        let (neighbor, _) = plot_at(&mut app, 8, 9);
        assert!(transform.translation.z > neighbor.translation.z);
        assert_eq!(neighbor.translation.z, UNTILLED_SOIL_DEPTH);
        assert!(plot_path(&mut app, 8, 9).starts_with("homestead/tiles/tile_untilled_spring"));

        set_plot_stage(&mut app, 7, 9, PlotStage::Soil);
        app.update();
        let (transform, _) = plot_at(&mut app, 7, 9);
        assert_eq!(transform.translation.z, UNTILLED_SOIL_DEPTH);
        assert!(plot_path(&mut app, 7, 9).starts_with("homestead/tiles/tile_untilled_spring"));
    }

    #[test]
    fn straight_narrow_rows_and_columns_show_painted_ends_and_row_middles() {
        let mut app = soil_test_app();
        for tile_x in 7..=9 {
            set_plot_stage(&mut app, tile_x, 9, TILLED);
        }
        app.update();
        assert_eq!(
            plot_path(&mut app, 7, 9),
            "homestead/tiles/tile_tilled_end_w_untilled_spring_a.png"
        );
        assert_eq!(
            plot_path(&mut app, 8, 9),
            "homestead/tiles/tile_tilled_row_h_untilled_spring_b.png"
        );
        assert_eq!(
            plot_path(&mut app, 9, 9),
            "homestead/tiles/tile_tilled_end_e_untilled_spring_a.png"
        );

        for tile_x in 7..=9 {
            set_plot_stage(&mut app, tile_x, 9, PlotStage::Soil);
        }
        for tile_y in 9..=11 {
            set_plot_stage(&mut app, 12, tile_y, TILLED);
        }
        app.update();
        assert_eq!(
            plot_path(&mut app, 12, 11),
            "homestead/tiles/tile_tilled_end_n_untilled_spring_b.png"
        );
        assert_eq!(
            plot_path(&mut app, 12, 10),
            "homestead/tiles/tile_tilled_row_v_untilled_spring_a.png"
        );
        assert_eq!(
            plot_path(&mut app, 12, 9),
            "homestead/tiles/tile_tilled_end_s_untilled_spring_b.png"
        );
    }

    #[test]
    fn narrow_plots_follow_moisture_season_and_the_field_boundary() {
        let mut app = soil_test_app();
        set_plot_stage(
            &mut app,
            7,
            9,
            PlotStage::Growing {
                crop: crate::farming::crops::CropKind::Turnip,
                days: 1,
                watered: true,
            },
        );
        set_plot_stage(&mut app, 4, 9, TILLED);
        app.update();
        assert_eq!(
            plot_path(&mut app, 7, 9),
            "homestead/tiles/tile_tilled_single_untilled_watered_spring_a.png"
        );
        assert_eq!(
            plot_path(&mut app, 4, 9),
            "homestead/tiles/tile_tilled_single_grass_spring_b.png"
        );

        *app.world_mut().resource_mut::<Season>() = Season::Winter;
        app.update();
        assert_eq!(
            plot_path(&mut app, 7, 9),
            "homestead/tiles/tile_tilled_single_untilled_watered_winter_a.png"
        );
        assert_eq!(
            plot_path(&mut app, 4, 9),
            "homestead/tiles/tile_tilled_single_snow_winter_b.png"
        );

        *app.world_mut().resource_mut::<Season>() = Season::Fall;
        set_plot_stage(&mut app, 4, 9, PlotStage::Soil);
        app.update();
        assert_eq!(
            plot_path(&mut app, 7, 9),
            "homestead/tiles/tile_tilled_single_untilled_watered_autumn_a.png"
        );
    }

    #[test]
    fn narrow_corner_and_junction_masks_fall_back_to_the_end_tile_that_fits_best() {
        assert_eq!(narrow_plot_shape(0), Some("single"));
        assert_eq!(narrow_plot_shape(0b1010), Some("row_h"));
        assert_eq!(narrow_plot_shape(0b0101), Some("row_v"));
        assert_eq!(narrow_plot_shape(0b0100), Some("end_n"));
        assert_eq!(narrow_plot_shape(0b0001), Some("end_s"));
        assert_eq!(narrow_plot_shape(0b1000), Some("end_e"));
        assert_eq!(narrow_plot_shape(0b0010), Some("end_w"));

        assert_eq!(narrow_plot_shape(0b0011), Some("end_s"));
        assert_eq!(narrow_plot_shape(0b0110), Some("end_n"));
        assert_eq!(narrow_plot_shape(0b1100), Some("end_n"));
        assert_eq!(narrow_plot_shape(0b1001), Some("end_s"));

        assert_eq!(narrow_plot_shape(0b0111), Some("end_n"));
        assert_eq!(narrow_plot_shape(0b1110), Some("end_n"));
        assert_eq!(narrow_plot_shape(0b1101), Some("end_n"));
        assert_eq!(narrow_plot_shape(0b1011), Some("end_s"));
    }

    #[test]
    fn full_blocks_keep_the_existing_autotile_set() {
        assert_eq!(narrow_plot_shape(0b1111), None);
        assert_eq!(narrow_plot_shape(0b0011 | NORTH_EAST), None);
        assert_eq!(narrow_plot_shape(0b0110 | SOUTH_EAST), None);
        assert_eq!(narrow_plot_shape(0b1100 | SOUTH_WEST), None);
        assert_eq!(narrow_plot_shape(0b1001 | NORTH_WEST), None);
        assert_eq!(narrow_plot_shape(0b0111 | NORTH_EAST), None);
        assert_eq!(narrow_plot_shape(0b1110 | SOUTH_WEST), None);
        assert_eq!(narrow_plot_shape(0b1101 | SOUTH_WEST), None);
        assert_eq!(narrow_plot_shape(0b1011 | NORTH_WEST), None);

        let mut app = soil_test_app();
        for tile_x in 7..=9 {
            for tile_y in 9..=11 {
                set_plot_stage(&mut app, tile_x, tile_y, TILLED);
            }
        }
        app.update();
        assert_eq!(
            plot_path(&mut app, 7, 11),
            "homestead/tiles/tile_corner_outer_untilled_tilled_spring_a.png"
        );
        assert_eq!(
            plot_path(&mut app, 8, 11),
            "homestead/tiles/tile_edge_untilled_tilled_spring_b.png"
        );
        assert_eq!(
            plot_path(&mut app, 8, 10),
            "homestead/tiles/tile_tilled_dry_spring.png"
        );
    }

    #[test]
    fn a_narrow_corner_and_junction_in_the_field_show_the_fallback_end_tile() {
        let mut app = soil_test_app();
        for (tile_x, tile_y) in [(7, 9), (8, 9), (7, 10)] {
            set_plot_stage(&mut app, tile_x, tile_y, TILLED);
        }
        for (tile_x, tile_y) in [(12, 10), (13, 10), (14, 10), (13, 11)] {
            set_plot_stage(&mut app, tile_x, tile_y, TILLED);
        }
        app.update();
        assert_eq!(
            plot_path(&mut app, 7, 9),
            "homestead/tiles/tile_tilled_end_s_untilled_spring_a.png"
        );
        assert_eq!(
            plot_path(&mut app, 13, 10),
            "homestead/tiles/tile_tilled_end_s_untilled_spring_b.png"
        );
    }

    #[test]
    fn every_narrow_shape_has_shipped_painted_tiles_for_each_season() {
        let app = soil_test_app();
        let painted = app.world().resource::<PaintedSprites>();
        for shape in [
            "single", "row_h", "row_v", "end_n", "end_s", "end_e", "end_w",
        ] {
            for season in ["spring", "summer", "autumn"] {
                for surround in ["untilled", "grass"] {
                    for moisture in ["", "_watered"] {
                        let set_id = format!("tile_tilled_{shape}_{surround}{moisture}_{season}");
                        assert!(painted_set_exists(painted, &set_id), "{set_id}");
                    }
                }
            }
            for surround in ["untilled", "snow"] {
                for moisture in ["", "_watered"] {
                    let set_id = format!("tile_tilled_{shape}_{surround}{moisture}_winter");
                    assert!(painted_set_exists(painted, &set_id), "{set_id}");
                }
            }
        }
    }

    fn painted_set_exists(painted: &PaintedSprites, set_id: &str) -> bool {
        let mut sprite = Sprite::default();
        painted.paint_sprite(&mut sprite, set_id, 0);
        sprite.image != Handle::default()
    }

    fn soil_test_app() -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .insert_resource(Season::Spring)
            .insert_resource(crate::ui::inventory_window::InventoryWindowOpen(false))
            .insert_resource(crate::ui::forge_window::ForgeWindowOpen(false))
            .add_systems(
                Startup,
                crate::graphics::painted_sprites::load_painted_sprites,
            );
        let art = app.world_mut().resource_scope(
            |world, mut layouts: Mut<Assets<TextureAtlasLayout>>| {
                let server = world.resource::<AssetServer>().clone();
                let mut images = world.resource_mut::<Assets<Image>>();
                OverworldArt::load(&server, &mut layouts, &mut images)
            },
        );
        app.insert_resource(art);
        let mut inventory = Inventory::default();
        inventory.slots[0].material = Some(MaterialId::Hoe);
        inventory.slots[0].count = 1;
        let mut action_bar = ActionBar::default();
        assert_eq!(action_bar.assign_held_inventory_slot(0, 0), Ok(()));
        app.insert_resource(inventory).insert_resource(action_bar);
        app.world_mut().spawn((
            OverworldPlayer,
            Transform::from_translation(tile_center(6, 9).extend(5.0)),
            PlayerFacing { dir: Vec2::X },
        ));
        app.add_systems(
            Startup,
            (
                |mut commands: Commands, art: Res<OverworldArt>| {
                    spawn_homestead(&mut commands, &art);
                    spawn_crop_plots(
                        &mut commands,
                        &art,
                        crate::exploration::tile_rect(4, 7, 20, 17),
                        &[],
                    );
                },
                spawn_plot_target_highlight,
            ),
        );
        app.add_systems(
            Update,
            (
                super::super::plots::paint_plot_soil,
                paint_narrow_plot_soil,
                sync_plot_target_highlight,
            )
                .chain(),
        );
        app.update();
        set_plot_stage(&mut app, 7, 9, TILLED);
        app
    }

    fn set_plot_stage(app: &mut App, tile_x: u32, tile_y: u32, stage: PlotStage) {
        let mut plots = app.world_mut().query::<&mut CropPlot>();
        for mut plot in plots.iter_mut(app.world_mut()) {
            if plot.tile_x == tile_x && plot.tile_y == tile_y {
                plot.stage = stage;
            }
        }
    }

    fn plot_at(app: &mut App, tile_x: u32, tile_y: u32) -> (Transform, Sprite) {
        app.world_mut()
            .query_filtered::<(&CropPlot, &Transform, &Sprite), With<CropSoilSprite>>()
            .iter(app.world())
            .find(|(plot, _, _)| plot.tile_x == tile_x && plot.tile_y == tile_y)
            .map(|(_, transform, sprite)| (*transform, sprite.clone()))
            .expect("spawned crop plot")
    }

    fn plot_path(app: &mut App, tile_x: u32, tile_y: u32) -> String {
        let (_, sprite) = plot_at(app, tile_x, tile_y);
        app.world()
            .resource::<AssetServer>()
            .get_path(sprite.image.id())
            .unwrap()
            .to_string()
    }
}
