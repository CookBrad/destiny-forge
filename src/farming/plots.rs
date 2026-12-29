use std::collections::HashSet;

use bevy::prelude::*;

use crate::graphics::{world_transform, TILE};
use crate::overworld::layout::{tile_center, OverworldEntity};
use crate::overworld::sprites::{OverworldArt, PLAYER_SPRITE_HEIGHT};

use crate::core::{SavedCropPlot, Season};
use crate::graphics::painted_sprites::PaintedSprites;

use super::crops::{advance_plot_day, CropKind, PlotStage};
use super::persist::restored_stage;

#[derive(Component, Clone, Debug)]
pub struct CropPlot {
    pub tile_x: u32,
    pub tile_y: u32,
    pub stage: PlotStage,
}

#[derive(Component)]
pub struct CropSoilSprite;

#[derive(Component)]
pub struct CropPlantSprite;

#[derive(Component)]
pub struct CropWaterSprite;

#[derive(Component, Default)]
pub(crate) struct CropPulse {
    pub(crate) elapsed_seconds: f32,
}

#[derive(Component)]
pub(crate) struct CropGlow;

#[derive(Component, Clone, Copy, Debug)]
pub struct PlayerFacing {
    pub dir: Vec2,
}

impl Default for PlayerFacing {
    fn default() -> Self {
        Self {
            dir: Vec2::new(0.0, -1.0),
        }
    }
}

pub fn spawn_crop_plots(
    commands: &mut Commands,
    art: &OverworldArt,
    field: Rect,
    saved: &[SavedCropPlot],
) {
    let min_tx = (field.min.x / TILE).floor() as u32;
    let max_tx = (field.max.x / TILE).ceil() as u32;
    let min_ty = (field.min.y / TILE).floor() as u32;
    let max_ty = (field.max.y / TILE).ceil() as u32;

    for ty in min_ty..max_ty {
        for tx in min_tx..max_tx {
            let center = tile_center(tx, ty);
            let stage = restored_stage(saved, tx, ty);
            spawn_one_plot(commands, art, tx, ty, center, stage);
        }
    }
}

fn spawn_one_plot(
    commands: &mut Commands,
    art: &OverworldArt,
    tx: u32,
    ty: u32,
    center: Vec2,
    stage: PlotStage,
) {
    commands
        .spawn((
            Sprite::default(),
            world_transform(center, 1.15),
            CropPlot {
                tile_x: tx,
                tile_y: ty,
                stage,
            },
            CropSoilSprite,
            OverworldEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Sprite {
                    image: art.grass.clone(),
                    color: Color::NONE,
                    ..default()
                },
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.2)),
                Visibility::Hidden,
                CropPlantSprite,
                CropPulse::default(),
                OverworldEntity,
            ));
            parent.spawn((
                Sprite::default(),
                Transform::from_translation(Vec3::new(0.0, 0.0, 0.35)),
                Visibility::Hidden,
                CropGlow,
                OverworldEntity,
            ));
            parent.spawn((
                Sprite {
                    image: art.path.clone(),
                    color: Color::srgba(0.35, 0.55, 0.85, 0.55),
                    ..default()
                },
                Transform::from_translation(Vec3::new(0.0, -TILE * 0.22, 0.3)),
                Visibility::Hidden,
                CropWaterSprite,
                OverworldEntity,
            ));
        });
}

pub fn advance_all_plots_on_sleep(plots: &mut Query<&mut CropPlot>) {
    for mut plot in plots.iter_mut() {
        plot.stage = advance_plot_day(plot.stage);
    }
}

pub fn target_plot_for_player<'a>(
    player_position: Vec2,
    facing: Vec2,
    plots: impl IntoIterator<Item = &'a CropPlot>,
) -> Option<(u32, u32)> {
    let feet = player_feet_position(player_position);
    let standing = tile_coords_from_world(feet);
    let faced = adjacent_tile(standing, facing);
    let mut best_facing = None;
    let mut best_standing = None;
    for plot in plots {
        let coords = (plot.tile_x, plot.tile_y);
        if faced == Some(coords) {
            best_facing = Some(coords);
        }
        if coords == standing {
            best_standing = Some(coords);
        }
    }
    best_facing.or(best_standing)
}

pub fn player_feet_position(player_position: Vec2) -> Vec2 {
    Vec2::new(
        player_position.x,
        player_position.y - PLAYER_SPRITE_HEIGHT * 0.5,
    )
}

pub fn tile_coords_from_world(position: Vec2) -> (u32, u32) {
    let tile_x = (position.x / TILE).floor().max(0.0) as u32;
    let tile_y = (position.y / TILE).floor().max(0.0) as u32;
    (tile_x, tile_y)
}

fn adjacent_tile(standing: (u32, u32), facing: Vec2) -> Option<(u32, u32)> {
    let (step_x, step_y) = cardinal_facing_step(facing);
    let tile_x = standing.0.checked_add_signed(step_x)?;
    let tile_y = standing.1.checked_add_signed(step_y)?;
    Some((tile_x, tile_y))
}

pub(crate) fn cardinal_facing_step(facing: Vec2) -> (i32, i32) {
    if facing.length_squared() < 0.01 {
        return (0, -1);
    }
    if facing.x.abs() >= facing.y.abs() {
        if facing.x >= 0.0 {
            (1, 0)
        } else {
            (-1, 0)
        }
    } else if facing.y >= 0.0 {
        (0, 1)
    } else {
        (0, -1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlantSpriteKind {
    None,
    Seed,
    Foliage,
}

struct LayerVisual {
    color: Color,
    offset_y: f32,
    visible: bool,
    sprite_kind: PlantSpriteKind,
}

fn watered_stage(stage: PlotStage) -> bool {
    matches!(stage, PlotStage::Growing { watered: true, .. })
}

fn plant_visual(stage: PlotStage) -> LayerVisual {
    match stage {
        PlotStage::Soil | PlotStage::Tilled { .. } => LayerVisual {
            color: Color::NONE,
            offset_y: 0.0,
            visible: false,
            sprite_kind: PlantSpriteKind::None,
        },
        PlotStage::Growing {
            crop,
            days,
            watered,
        } => growing_plant_visual(crop, days, watered),
        PlotStage::Ready { crop } => ready_plant_visual(crop),
    }
}

fn growing_plant_visual(crop: CropKind, days: u8, watered: bool) -> LayerVisual {
    if days == 0 {
        let tint = match crop {
            CropKind::Turnip if watered => Color::srgb(0.85, 0.7, 0.95),
            CropKind::Turnip => Color::srgb(0.95, 0.85, 1.0),
            CropKind::Potato if watered => Color::srgb(0.95, 0.85, 0.55),
            CropKind::Potato => Color::srgb(1.0, 0.95, 0.75),
        };
        return LayerVisual {
            color: tint,
            offset_y: -TILE * 0.02,
            visible: true,
            sprite_kind: PlantSpriteKind::Seed,
        };
    }

    let (color, offset_y) = match (crop, days) {
        (CropKind::Turnip, 1) => (Color::srgb(0.35, 0.72, 0.32), TILE * 0.08),
        (CropKind::Potato, 1) => (Color::srgb(0.28, 0.62, 0.28), TILE * 0.06),
        (CropKind::Potato, 2) => (Color::srgb(0.32, 0.7, 0.3), TILE * 0.12),
        (CropKind::Turnip, _) => (Color::srgb(0.4, 0.78, 0.35), TILE * 0.12),
        (CropKind::Potato, _) => (Color::srgb(0.35, 0.72, 0.32), TILE * 0.14),
    };
    LayerVisual {
        color,
        offset_y,
        visible: true,
        sprite_kind: PlantSpriteKind::Foliage,
    }
}

fn ready_plant_visual(crop: CropKind) -> LayerVisual {
    let color = match crop {
        CropKind::Turnip => Color::srgb(0.72, 0.42, 0.78),
        CropKind::Potato => Color::srgb(0.82, 0.68, 0.38),
    };
    LayerVisual {
        color,
        offset_y: TILE * 0.1,
        visible: true,
        sprite_kind: PlantSpriteKind::Foliage,
    }
}

pub(crate) type ChangedPlotSoils<'w, 's> = Query<
    'w,
    's,
    (&'static CropPlot, &'static Children),
    (With<CropSoilSprite>, Changed<CropPlot>),
>;

pub(crate) type PlotPlantLayers<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (
        With<CropPlantSprite>,
        Without<CropSoilSprite>,
        Without<CropWaterSprite>,
    ),
>;

pub(crate) type PlotWaterLayers<'w, 's> = Query<
    'w,
    's,
    (&'static mut Sprite, &'static mut Visibility),
    (
        With<CropWaterSprite>,
        Without<CropSoilSprite>,
        Without<CropPlantSprite>,
    ),
>;

pub fn sync_plot_visuals(
    art: Res<OverworldArt>,
    plots: ChangedPlotSoils,
    mut plants: PlotPlantLayers,
    mut waters: PlotWaterLayers,
) {
    for (plot, children) in &plots {
        let plant = plant_visual(plot.stage);
        let show_water = watered_stage(plot.stage);
        let plant_image = art.grass.clone();
        let _ = plant.sprite_kind;

        for child in children.iter() {
            if let Ok((mut sprite, mut transform, mut visibility)) = plants.get_mut(*child) {
                sprite.image = plant_image.clone();
                sprite.color = plant.color;
                transform.translation.y = plant.offset_y;
                *visibility = if plant.visible {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            if let Ok((mut sprite, mut visibility)) = waters.get_mut(*child) {
                sprite.color = if show_water {
                    Color::srgba(0.4, 0.65, 0.95, 0.65)
                } else {
                    Color::NONE
                };
                *visibility = if show_water {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

const WATERED_SOIL_TINT: Color = Color::srgb(0.68, 0.70, 0.75);

pub(crate) fn paint_plot_soil(
    painted: Option<Res<PaintedSprites>>,
    season: Option<Res<Season>>,
    mut plots: PlotSoilSprites,
) {
    let (Some(painted), Some(season)) = (painted, season) else {
        return;
    };
    if !season.is_changed() && !plots.iter().any(|(plot, _)| plot.is_changed()) {
        return;
    }
    let worked_plots = worked_plot_tiles(&plots);
    let field_plots = field_plot_tiles(&plots);
    for (plot, mut sprite) in &mut plots {
        let painting = match plot.stage {
            PlotStage::Soil => plot_soil_painting(&plot, *season, &field_plots),
            _ => tilled_field_painting(&plot, *season, &worked_plots, &field_plots),
        };
        painted.paint_sprite(&mut sprite, &painting.set_id, painting.variant);
        sprite.color = painting.color;
        sprite.flip_x = painting.flip_x;
        sprite.flip_y = painting.flip_y;
    }
}

type PlotSoilSprites<'w, 's> =
    Query<'w, 's, (Ref<'static, CropPlot>, &'static mut Sprite), With<CropSoilSprite>>;

fn worked_plot_tiles(plots: &PlotSoilSprites) -> HashSet<(u32, u32)> {
    plots
        .iter()
        .filter(|(plot, _)| !matches!(plot.stage, PlotStage::Soil))
        .map(|(plot, _)| (plot.tile_x, plot.tile_y))
        .collect()
}

fn field_plot_tiles(plots: &PlotSoilSprites) -> HashSet<(u32, u32)> {
    plots
        .iter()
        .map(|(plot, _)| (plot.tile_x, plot.tile_y))
        .collect()
}

struct PlotSoilPainting {
    set_id: String,
    variant: usize,
    color: Color,
    flip_x: bool,
    flip_y: bool,
}

impl PlotSoilPainting {
    fn unflipped(set_id: String, variant: usize, color: Color) -> Self {
        Self {
            set_id,
            variant,
            color,
            flip_x: false,
            flip_y: false,
        }
    }
}

fn tilled_field_painting(
    plot: &CropPlot,
    season: Season,
    worked_plots: &HashSet<(u32, u32)>,
    field_plots: &HashSet<(u32, u32)>,
) -> PlotSoilPainting {
    let mut painting = plot_soil_painting(plot, season, worked_plots);
    let worked = SurroundingPlots::around(plot, worked_plots);
    let Some(transition) = tilled_transition(&worked) else {
        return painting;
    };
    if tilled_transition(&SurroundingPlots::around(plot, field_plots)).is_some() {
        if watered_stage(plot.stage) {
            painting.color = WATERED_SOIL_TINT;
        }
        return painting;
    }
    let moisture = if watered_stage(plot.stage) {
        "_watered"
    } else {
        ""
    };
    painting.set_id = format!(
        "tile_{}_untilled_tilled{}_{}",
        transition.0,
        moisture,
        season_tile_name(season)
    );
    painting
}

fn plot_soil_painting(
    plot: &CropPlot,
    season: Season,
    neighboring_plots: &HashSet<(u32, u32)>,
) -> PlotSoilPainting {
    let season_name = season_tile_name(season);
    match plot.stage {
        PlotStage::Soil => blended_plot_painting(
            plot,
            PlotSoilPainting::unflipped(
                format!("tile_untilled_{season_name}"),
                plot_untilled_variant(plot.tile_x, plot.tile_y),
                Color::WHITE,
            ),
            "untilled",
            season,
            neighboring_plots,
        ),
        PlotStage::Growing { watered: true, .. } => blended_plot_painting(
            plot,
            PlotSoilPainting::unflipped(
                format!("tile_tilled_watered_{season_name}"),
                0,
                Color::WHITE,
            ),
            "tilled",
            season,
            neighboring_plots,
        ),
        PlotStage::Tilled { .. } | PlotStage::Growing { .. } | PlotStage::Ready { .. } => {
            blended_plot_painting(
                plot,
                PlotSoilPainting::unflipped(
                    format!("tile_tilled_dry_{season_name}"),
                    0,
                    Color::WHITE,
                ),
                "tilled",
                season,
                neighboring_plots,
            )
        }
    }
}

fn blended_plot_painting(
    plot: &CropPlot,
    interior: PlotSoilPainting,
    soil_name: &str,
    season: Season,
    neighboring_plots: &HashSet<(u32, u32)>,
) -> PlotSoilPainting {
    let surrounding = SurroundingPlots::around(plot, neighboring_plots);
    let Some(transition) = tilled_transition(&surrounding) else {
        return interior;
    };
    PlotSoilPainting {
        set_id: format!(
            "tile_{}_{}_{soil_name}_{}",
            transition.0,
            transition_ground_name(season),
            season_tile_name(season)
        ),
        variant: plot_transition_variant(plot.tile_x, plot.tile_y),
        color: interior.color,
        flip_x: transition.1,
        flip_y: transition.2,
    }
}

struct SurroundingPlots {
    north: bool,
    east: bool,
    south: bool,
    west: bool,
    north_east: bool,
    south_east: bool,
    south_west: bool,
    north_west: bool,
}

impl SurroundingPlots {
    fn around(plot: &CropPlot, worked_plots: &HashSet<(u32, u32)>) -> Self {
        let worked = |dx: i32, dy: i32| neighbor_is_worked(plot, dx, dy, worked_plots);
        Self {
            north: worked(0, 1),
            east: worked(1, 0),
            south: worked(0, -1),
            west: worked(-1, 0),
            north_east: worked(1, 1),
            south_east: worked(1, -1),
            south_west: worked(-1, -1),
            north_west: worked(-1, 1),
        }
    }
}

fn neighbor_is_worked(
    plot: &CropPlot,
    dx: i32,
    dy: i32,
    worked_plots: &HashSet<(u32, u32)>,
) -> bool {
    let neighbor_x = plot.tile_x as i32 + dx;
    let neighbor_y = plot.tile_y as i32 + dy;
    if neighbor_x < 0 || neighbor_y < 0 {
        return false;
    }
    worked_plots.contains(&(neighbor_x as u32, neighbor_y as u32))
}

type TilledTransition = (&'static str, bool, bool);

fn tilled_transition(surrounding: &SurroundingPlots) -> Option<TilledTransition> {
    outer_corner_transition(surrounding)
        .or_else(|| edge_transition(surrounding))
        .or_else(|| inner_corner_transition(surrounding))
}

fn outer_corner_transition(surrounding: &SurroundingPlots) -> Option<TilledTransition> {
    let (flip_x, flip_y) = match (
        surrounding.north,
        surrounding.east,
        surrounding.south,
        surrounding.west,
    ) {
        (false, _, _, false) => (false, false),
        (false, false, _, _) => (true, false),
        (_, _, false, false) => (false, true),
        (_, false, false, _) => (true, true),
        _ => return None,
    };
    Some(("corner_outer", flip_x, flip_y))
}

fn edge_transition(surrounding: &SurroundingPlots) -> Option<TilledTransition> {
    let (kind, flip_x, flip_y) = if !surrounding.north {
        ("edge", false, false)
    } else if !surrounding.south {
        ("edge", false, true)
    } else if !surrounding.west {
        ("edge_side", false, false)
    } else if !surrounding.east {
        ("edge_side", true, false)
    } else {
        return None;
    };
    Some((kind, flip_x, flip_y))
}

fn inner_corner_transition(surrounding: &SurroundingPlots) -> Option<TilledTransition> {
    let (flip_x, flip_y) = if !surrounding.north_west {
        (false, false)
    } else if !surrounding.north_east {
        (true, false)
    } else if !surrounding.south_west {
        (false, true)
    } else if !surrounding.south_east {
        (true, true)
    } else {
        return None;
    };
    Some(("corner_inner", flip_x, flip_y))
}

fn transition_ground_name(season: Season) -> &'static str {
    if season == Season::Winter {
        "snow"
    } else {
        "grass"
    }
}

fn plot_transition_variant(tile_x: u32, tile_y: u32) -> usize {
    ((tile_x.wrapping_mul(7) + tile_y.wrapping_mul(11)) % 2) as usize
}

fn season_tile_name(season: Season) -> &'static str {
    match season {
        Season::Spring => "spring",
        Season::Summer => "summer",
        Season::Fall => "autumn",
        Season::Winter => "winter",
    }
}

fn plot_untilled_variant(tile_x: u32, tile_y: u32) -> usize {
    (tile_x.wrapping_mul(7) + tile_y.wrapping_mul(11)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farming::crops::{
        advance_plot_day, harvest_plot, plant_plot, revert_empty_tilled_plot, till_plot, water_plot,
    };
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::{register_sprite_registry, SpriteRegistry};

    #[test]
    fn each_stage_has_distinct_plant_visibility() {
        assert!(!plant_visual(PlotStage::Soil).visible);
        assert!(!plant_visual(PlotStage::Tilled { empty_nights: 0 }).visible);
        assert!(
            plant_visual(PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 0,
                watered: false,
            })
            .visible
        );
        assert!(
            plant_visual(PlotStage::Ready {
                crop: CropKind::Potato
            })
            .visible
        );
    }

    #[test]
    fn planted_day_zero_uses_seed_sprite() {
        let planted = plant_visual(PlotStage::Growing {
            crop: CropKind::Turnip,
            days: 0,
            watered: false,
        });
        assert_eq!(planted.sprite_kind, PlantSpriteKind::Seed);
        let sprout = plant_visual(PlotStage::Growing {
            crop: CropKind::Turnip,
            days: 1,
            watered: true,
        });
        assert_eq!(sprout.sprite_kind, PlantSpriteKind::Foliage);
    }

    #[test]
    fn ready_crops_differ_by_kind_color() {
        let turnip = plant_visual(PlotStage::Ready {
            crop: CropKind::Turnip,
        });
        let potato = plant_visual(PlotStage::Ready {
            crop: CropKind::Potato,
        });
        assert_ne!(turnip.color, potato.color);
    }

    #[test]
    fn a_lone_unhoed_plot_shows_the_rounded_untilled_corner_without_a_tint() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Soil);
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_untilled_spring_a.png"
        );
        let sprite = app.world().get::<Sprite>(plot).unwrap();
        assert_eq!(sprite.color, Color::WHITE);
        assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE)));
    }

    fn painted_plot_app(season: Season) -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(season)
            .add_systems(Startup, load_painted_sprites)
            .add_systems(Update, paint_plot_soil);
        app
    }

    fn spawn_plot_soil(app: &mut App, tile_x: u32, tile_y: u32, stage: PlotStage) -> Entity {
        app.world_mut()
            .spawn((
                Sprite::default(),
                CropPlot {
                    tile_x,
                    tile_y,
                    stage,
                },
                CropSoilSprite,
            ))
            .id()
    }

    fn plot_image_path(app: &App, plot: Entity) -> String {
        let image = app.world().get::<Sprite>(plot).unwrap().image.clone();
        app.world()
            .resource::<AssetServer>()
            .get_path(image.id())
            .unwrap()
            .to_string()
    }

    #[test]
    fn an_unhoed_interior_plot_shows_an_untilled_painting_that_varies_by_cell() {
        let mut app = painted_plot_app(Season::Summer);
        let tiles: Vec<(u32, u32)> = (4..=8)
            .flat_map(|tile_x| (4..=8).map(move |tile_y| (tile_x, tile_y)))
            .collect();
        let patch = spawn_unhoed_patch(&mut app, &tiles);
        app.update();
        let interior: Vec<String> = [(5, 5), (5, 6), (5, 7)]
            .iter()
            .map(|cell| {
                let plot = patch[tiles.iter().position(|tile| tile == cell).unwrap()];
                assert_eq!(plot_flips(&app, plot), (false, false));
                assert_eq!(plot_color(&app, plot), Color::WHITE);
                plot_image_path(&app, plot)
            })
            .collect();
        assert_eq!(
            interior,
            [
                "homestead/tiles/tile_untilled_summer_a.png",
                "homestead/tiles/tile_untilled_summer_c.png",
                "homestead/tiles/tile_untilled_summer_b.png",
            ]
        );
        app.update();
        let center = patch[tiles.iter().position(|&tile| tile == (6, 6)).unwrap()];
        assert_eq!(
            plot_image_path(&app, center),
            "homestead/tiles/tile_untilled_summer_a.png"
        );
    }

    fn spawn_unhoed_patch(app: &mut App, tiles: &[(u32, u32)]) -> Vec<Entity> {
        tiles
            .iter()
            .map(|&(tile_x, tile_y)| spawn_plot_soil(app, tile_x, tile_y, PlotStage::Soil))
            .collect()
    }

    #[test]
    fn an_unhoed_plot_beside_grass_shows_the_untilled_transition_facing_the_grass() {
        let mut app = painted_plot_app(Season::Spring);
        let patch = spawn_unhoed_patch(&mut app, &three_by_three_patch());
        app.update();
        let actual: Vec<(String, (bool, bool))> = patch
            .iter()
            .map(|&plot| (plot_image_path(&app, plot), plot_flips(&app, plot)))
            .collect();
        let expected = [
            ("tile_corner_outer_grass_untilled_spring_a", (false, true)),
            ("tile_edge_side_grass_untilled_spring_b", (false, false)),
            ("tile_corner_outer_grass_untilled_spring_a", (false, false)),
            ("tile_edge_grass_untilled_spring_b", (false, true)),
            ("tile_untilled_spring_a", (false, false)),
            ("tile_edge_grass_untilled_spring_b", (false, false)),
            ("tile_corner_outer_grass_untilled_spring_a", (true, true)),
            ("tile_edge_side_grass_untilled_spring_b", (true, false)),
            ("tile_corner_outer_grass_untilled_spring_a", (true, false)),
        ]
        .map(|(name, flips)| (format!("homestead/tiles/{name}.png"), flips));
        assert_eq!(actual, expected);
    }

    #[test]
    fn an_unhoed_plot_beside_a_grass_notch_shows_the_untilled_inner_corner() {
        let mut app = painted_plot_app(Season::Fall);
        let mut tiles = three_by_three_patch();
        tiles.retain(|&tile| tile != (6, 6));
        let patch = spawn_unhoed_patch(&mut app, &tiles);
        let center = patch[tiles.iter().position(|&tile| tile == (5, 5)).unwrap()];
        app.update();
        assert_eq!(
            plot_image_path(&app, center),
            "homestead/tiles/tile_corner_inner_grass_untilled_autumn_a.png"
        );
        assert_eq!(plot_flips(&app, center), (true, false));
    }

    #[test]
    fn winter_unhoed_plots_show_winter_soil_and_snow_transitions() {
        let mut app = painted_plot_app(Season::Spring);
        let patch = spawn_unhoed_patch(&mut app, &three_by_three_patch());
        app.update();
        app.insert_resource(Season::Winter);
        app.update();
        let paths: Vec<String> = patch
            .iter()
            .map(|&plot| plot_image_path(&app, plot))
            .collect();
        assert_eq!(
            paths,
            [
                "tile_corner_outer_snow_untilled_winter_a",
                "tile_edge_side_snow_untilled_winter_b",
                "tile_corner_outer_snow_untilled_winter_a",
                "tile_edge_snow_untilled_winter_b",
                "tile_untilled_winter_a",
                "tile_edge_snow_untilled_winter_b",
                "tile_corner_outer_snow_untilled_winter_a",
                "tile_edge_side_snow_untilled_winter_b",
                "tile_corner_outer_snow_untilled_winter_a",
            ]
            .map(|name| format!("homestead/tiles/{name}.png"))
        );
        let notch = three_by_three_patch()
            .into_iter()
            .map(|(tile_x, tile_y)| (tile_x + 10, tile_y))
            .filter(|&tile| tile != (14, 6))
            .collect::<Vec<_>>();
        let notched = spawn_unhoed_patch(&mut app, &notch);
        app.update();
        let center = notched[notch.iter().position(|&tile| tile == (15, 5)).unwrap()];
        assert_eq!(
            plot_image_path(&app, center),
            "homestead/tiles/tile_corner_inner_snow_untilled_winter_a.png"
        );
    }

    #[test]
    fn tilling_the_middle_of_an_unhoed_field_leaves_the_untilled_neighbors_unchanged() {
        let mut app = painted_plot_app(Season::Spring);
        let patch = spawn_unhoed_patch(&mut app, &three_by_three_patch());
        app.update();
        app.world_mut().get_mut::<CropPlot>(patch[4]).unwrap().stage =
            PlotStage::Tilled { empty_nights: 0 };
        app.update();
        assert_eq!(
            plot_image_path(&app, patch[4]),
            "homestead/tiles/tile_corner_outer_untilled_tilled_spring_a.png"
        );
        assert_eq!(
            plot_image_path(&app, patch[1]),
            "homestead/tiles/tile_edge_side_grass_untilled_spring_b.png"
        );
        app.world_mut().get_mut::<CropPlot>(patch[4]).unwrap().stage = PlotStage::Soil;
        app.update();
        assert_eq!(
            plot_image_path(&app, patch[4]),
            "homestead/tiles/tile_untilled_spring_a.png"
        );
    }

    #[test]
    fn tilled_plots_blend_into_untilled_soil_and_keep_grass_edges_at_the_field_boundary() {
        let mut app = painted_plot_app(Season::Winter);
        let (tiles, patch) = spawn_field_with_tilled_center(&mut app);
        app.update();
        assert_eq!(
            center_patch_paths(&app, &tiles, &patch),
            [
                "tile_corner_outer_untilled_tilled_winter_a",
                "tile_edge_side_untilled_tilled_winter_b",
                "tile_corner_outer_untilled_tilled_winter_a",
                "tile_edge_untilled_tilled_winter_b",
                "tile_tilled_dry_winter",
                "tile_edge_untilled_tilled_winter_b",
                "tile_corner_outer_untilled_tilled_winter_a",
                "tile_edge_side_untilled_tilled_winter_b",
                "tile_corner_outer_untilled_tilled_winter_a",
            ]
        );
        for tile_y in 4..=6 {
            let boundary = patch[tiles.iter().position(|&tile| tile == (3, tile_y)).unwrap()];
            app.world_mut().get_mut::<CropPlot>(boundary).unwrap().stage =
                PlotStage::Tilled { empty_nights: 0 };
        }
        app.update();
        let boundary = patch[tiles.iter().position(|&tile| tile == (3, 5)).unwrap()];
        assert_eq!(
            plot_image_path(&app, boundary),
            "homestead/tiles/tile_edge_side_snow_tilled_winter_a.png"
        );
        let top = patch[tiles.iter().position(|&tile| tile == (4, 6)).unwrap()];
        app.world_mut().get_mut::<CropPlot>(top).unwrap().stage = PlotStage::Soil;
        app.update();
        let center = patch[tiles.iter().position(|&tile| tile == (5, 5)).unwrap()];
        assert_eq!(
            plot_image_path(&app, center),
            "homestead/tiles/tile_corner_inner_untilled_tilled_winter_a.png"
        );
        assert_eq!(plot_flips(&app, center), (false, false));
    }

    fn spawn_field_with_tilled_center(app: &mut App) -> (Vec<(u32, u32)>, Vec<Entity>) {
        let tiles: Vec<(u32, u32)> = (3..=7)
            .flat_map(|tile_x| (3..=7).map(move |tile_y| (tile_x, tile_y)))
            .collect();
        let patch = tiles
            .iter()
            .map(|&(tile_x, tile_y)| {
                let stage = if three_by_three_patch().contains(&(tile_x, tile_y)) {
                    PlotStage::Tilled { empty_nights: 0 }
                } else {
                    PlotStage::Soil
                };
                spawn_plot_soil(app, tile_x, tile_y, stage)
            })
            .collect();
        (tiles, patch)
    }

    fn center_patch_paths(app: &App, tiles: &[(u32, u32)], patch: &[Entity]) -> Vec<String> {
        three_by_three_patch()
            .iter()
            .map(|cell| {
                let plot = patch[tiles.iter().position(|tile| tile == cell).unwrap()];
                plot_image_path(app, plot)
                    .replace("homestead/tiles/", "")
                    .replace(".png", "")
            })
            .collect()
    }

    #[test]
    fn watered_plots_beside_untilled_soil_show_painted_watered_transitions_without_a_tint() {
        let mut app = painted_plot_app(Season::Fall);
        let (tiles, patch) = spawn_field_with_tilled_center(&mut app);
        let watered = PlotStage::Growing {
            crop: CropKind::Turnip,
            days: 1,
            watered: true,
        };
        for cell in three_by_three_patch() {
            let plot = patch[tiles.iter().position(|&tile| tile == cell).unwrap()];
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = watered;
        }
        app.update();
        assert_eq!(
            center_patch_paths(&app, &tiles, &patch),
            [
                "tile_corner_outer_untilled_tilled_watered_autumn_a",
                "tile_edge_side_untilled_tilled_watered_autumn_b",
                "tile_corner_outer_untilled_tilled_watered_autumn_a",
                "tile_edge_untilled_tilled_watered_autumn_b",
                "tile_tilled_watered_autumn",
                "tile_edge_untilled_tilled_watered_autumn_b",
                "tile_corner_outer_untilled_tilled_watered_autumn_a",
                "tile_edge_side_untilled_tilled_watered_autumn_b",
                "tile_corner_outer_untilled_tilled_watered_autumn_a",
            ]
        );
        let center = patch[tiles.iter().position(|&tile| tile == (5, 5)).unwrap()];
        let notch = patch[tiles.iter().position(|&tile| tile == (4, 6)).unwrap()];
        app.world_mut().get_mut::<CropPlot>(notch).unwrap().stage = PlotStage::Soil;
        app.update();
        assert_eq!(
            plot_image_path(&app, center),
            "homestead/tiles/tile_corner_inner_untilled_tilled_watered_autumn_a.png"
        );
        for &plot in &patch {
            assert_eq!(plot_color(&app, plot), Color::WHITE);
        }
        app.world_mut().get_mut::<CropPlot>(center).unwrap().stage = PlotStage::Ready {
            crop: CropKind::Turnip,
        };
        app.update();
        assert_eq!(
            plot_image_path(&app, center),
            "homestead/tiles/tile_corner_inner_untilled_tilled_autumn_a.png"
        );
    }

    #[test]
    fn every_season_has_shipped_untilled_to_tilled_transitions() {
        let app = painted_plot_app(Season::Spring);
        let registry = app.world().resource::<SpriteRegistry>();
        for season in ["spring", "summer", "autumn", "winter"] {
            for moisture in ["", "watered_"] {
                for kind in ["edge", "edge_side", "corner_inner", "corner_outer"] {
                    let set_id = format!("tile_{kind}_untilled_tilled_{moisture}{season}");
                    let set = registry
                        .sets
                        .iter()
                        .find(|set| set.set_id == set_id)
                        .unwrap();
                    assert_eq!(set.source_scale, 0.125);
                    assert_eq!(set.cell, [256, 256]);
                    assert_eq!(set.frames.len(), 2);
                    for frame in &set.frames {
                        let image = image::open(format!("assets/{frame}")).unwrap();
                        assert_eq!([image.width(), image.height()], set.cell);
                    }
                }
            }
        }
    }

    #[test]
    fn a_lone_tilled_plot_shows_the_rounded_outer_corner_painting() {
        let mut app = painted_plot_app(Season::Fall);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Tilled { empty_nights: 0 });
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_tilled_autumn_a.png"
        );
        let sprite = app.world().get::<Sprite>(plot).unwrap();
        assert!(!sprite.flip_x && !sprite.flip_y);
    }

    #[test]
    fn growing_plots_show_dry_or_watered_tilled_paintings() {
        let mut app = painted_plot_app(Season::Winter);
        let dry = spawn_plot_soil(
            &mut app,
            4,
            2,
            PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 1,
                watered: false,
            },
        );
        let watered = spawn_plot_soil(
            &mut app,
            5,
            2,
            PlotStage::Growing {
                crop: CropKind::Potato,
                days: 1,
                watered: true,
            },
        );
        app.update();
        assert_eq!(
            plot_image_path(&app, dry),
            "homestead/tiles/tile_corner_outer_snow_tilled_winter_a.png"
        );
        assert_eq!(
            plot_image_path(&app, watered),
            "homestead/tiles/tile_corner_outer_snow_tilled_winter_b.png"
        );
    }

    #[test]
    fn ready_plots_show_the_dry_tilled_painting() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(
            &mut app,
            4,
            2,
            PlotStage::Ready {
                crop: CropKind::Turnip,
            },
        );
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
        );
    }

    #[test]
    fn watering_an_edge_or_interior_plot_darkens_its_soil_and_dries_overnight() {
        let mut app = painted_plot_app(Season::Summer);
        let patch = spawn_worked_patch(&mut app, &three_by_three_patch());
        let edge = patch[0];
        let interior = patch[4];
        for plot in [edge, interior] {
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 0,
                watered: false,
            };
        }
        app.update();
        assert_eq!(
            plot_image_path(&app, edge),
            "homestead/tiles/tile_corner_outer_grass_tilled_summer_a.png"
        );
        assert_eq!(plot_color(&app, edge), Color::WHITE);
        assert_eq!(
            plot_image_path(&app, interior),
            "homestead/tiles/tile_tilled_dry_summer.png"
        );
        assert_eq!(plot_color(&app, interior), Color::WHITE);

        for plot in [edge, interior] {
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 0,
                watered: true,
            };
        }
        app.update();
        assert_eq!(
            plot_image_path(&app, edge),
            "homestead/tiles/tile_corner_outer_grass_tilled_summer_a.png"
        );
        assert_eq!(plot_color(&app, edge), WATERED_SOIL_TINT);
        assert_eq!(
            plot_image_path(&app, interior),
            "homestead/tiles/tile_tilled_watered_summer.png"
        );
        assert_eq!(plot_color(&app, interior), Color::WHITE);

        for plot in [edge, interior] {
            let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = advance_plot_day(stage);
        }
        app.update();
        assert_eq!(plot_color(&app, edge), Color::WHITE);
        assert_eq!(
            plot_image_path(&app, interior),
            "homestead/tiles/tile_tilled_dry_summer.png"
        );
        assert_eq!(plot_color(&app, interior), Color::WHITE);
    }

    fn plot_color(app: &App, plot: Entity) -> Color {
        app.world().get::<Sprite>(plot).unwrap().color
    }

    #[test]
    fn a_season_change_repaints_plots_painted_in_an_earlier_season() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Tilled { empty_nights: 0 });
        app.update();
        app.update();
        *app.world_mut().resource_mut::<Season>() = Season::Winter;
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_snow_tilled_winter_a.png"
        );
    }

    #[test]
    fn plots_keep_their_spawned_sprite_without_the_painted_sprites() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Season::Spring)
            .add_systems(Update, paint_plot_soil);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Soil);
        app.update();
        assert_eq!(
            app.world().get::<Sprite>(plot).unwrap().image,
            Handle::default()
        );
    }

    fn tilled_transition_set_id(kind: &str, season: Season) -> String {
        format!(
            "tile_{kind}_{}_tilled_{}",
            transition_ground_name(season),
            season_tile_name(season)
        )
    }

    fn spawn_worked_patch(app: &mut App, tiles: &[(u32, u32)]) -> Vec<Entity> {
        tiles
            .iter()
            .map(|&(tile_x, tile_y)| {
                spawn_plot_soil(app, tile_x, tile_y, PlotStage::Tilled { empty_nights: 0 })
            })
            .collect()
    }

    fn three_by_three_patch() -> Vec<(u32, u32)> {
        (4..=6)
            .flat_map(|tile_x| (4..=6).map(move |tile_y| (tile_x, tile_y)))
            .collect()
    }

    fn plot_flips(app: &App, plot: Entity) -> (bool, bool) {
        let sprite = app.world().get::<Sprite>(plot).unwrap();
        (sprite.flip_x, sprite.flip_y)
    }

    #[test]
    fn a_three_by_three_tilled_patch_blends_into_the_grass_with_rounded_edges() {
        let mut app = painted_plot_app(Season::Summer);
        let patch = spawn_worked_patch(&mut app, &three_by_three_patch());
        app.update();
        let paths: Vec<String> = patch
            .iter()
            .map(|&plot| plot_image_path(&app, plot))
            .collect();
        assert_eq!(
            paths,
            [
                "homestead/tiles/tile_corner_outer_grass_tilled_summer_a.png",
                "homestead/tiles/tile_edge_side_grass_tilled_summer_b.png",
                "homestead/tiles/tile_corner_outer_grass_tilled_summer_a.png",
                "homestead/tiles/tile_edge_grass_tilled_summer_b.png",
                "homestead/tiles/tile_tilled_dry_summer.png",
                "homestead/tiles/tile_edge_grass_tilled_summer_b.png",
                "homestead/tiles/tile_corner_outer_grass_tilled_summer_a.png",
                "homestead/tiles/tile_edge_side_grass_tilled_summer_b.png",
                "homestead/tiles/tile_corner_outer_grass_tilled_summer_a.png",
            ]
        );
        let flips: Vec<(bool, bool)> = patch.iter().map(|&plot| plot_flips(&app, plot)).collect();
        assert_eq!(
            flips,
            [
                (false, true),
                (false, false),
                (false, false),
                (false, true),
                (false, false),
                (false, false),
                (true, true),
                (true, false),
                (true, false),
            ]
        );
    }

    #[test]
    fn a_tilled_plot_beside_a_grass_notch_shows_the_inner_corner_painting() {
        let mut app = painted_plot_app(Season::Spring);
        let mut tiles = three_by_three_patch();
        tiles.retain(|&tile| tile != (4, 6));
        let patch = spawn_worked_patch(&mut app, &tiles);
        let notch_neighbor = patch[tiles.iter().position(|&tile| tile == (5, 5)).unwrap()];
        app.update();
        assert_eq!(
            plot_image_path(&app, notch_neighbor),
            "homestead/tiles/tile_corner_inner_grass_tilled_spring_a.png"
        );
        assert_eq!(plot_flips(&app, notch_neighbor), (false, false));
    }

    #[test]
    fn tilling_a_neighbor_repaints_the_edge_of_an_already_tilled_plot() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 5, 5, PlotStage::Tilled { empty_nights: 0 });
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
        );
        spawn_worked_patch(
            &mut app,
            &[
                (4, 4),
                (5, 4),
                (6, 4),
                (4, 5),
                (6, 5),
                (4, 6),
                (5, 6),
                (6, 6),
            ],
        );
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_tilled_dry_spring.png"
        );
    }

    #[test]
    fn a_planted_plot_stays_tilled_from_planting_through_ready() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Soil);
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_untilled_spring_a.png"
        );

        let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
        app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = till_plot(stage).0;
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
        );

        let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
        app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage =
            plant_plot(stage, CropKind::Turnip).0;
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
        );

        for _ in 0..2 {
            let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = water_plot(stage).0;
            app.update();
            assert_eq!(
                plot_image_path(&app, plot),
                "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
            );
            let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = advance_plot_day(stage);
            app.update();
            assert_eq!(
                plot_image_path(&app, plot),
                "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
            );
        }
        assert_eq!(
            app.world().get::<CropPlot>(plot).unwrap().stage,
            PlotStage::Ready {
                crop: CropKind::Turnip
            }
        );
    }

    fn set_plot_stage(app: &mut App, plot: Entity, stage: PlotStage) {
        app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = stage;
    }

    fn plot_stage_of(app: &App, plot: Entity) -> PlotStage {
        app.world().get::<CropPlot>(plot).unwrap().stage
    }

    #[test]
    fn a_harvested_plot_keeps_the_dry_tilled_painting_and_reverts_on_the_third_empty_night() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(
            &mut app,
            4,
            2,
            PlotStage::Ready {
                crop: CropKind::Turnip,
            },
        );
        let stage = plot_stage_of(&app, plot);
        set_plot_stage(&mut app, plot, harvest_plot(stage).0);
        app.update();
        assert_eq!(
            plot_stage_of(&app, plot),
            PlotStage::Tilled { empty_nights: 0 }
        );
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
        );

        for empty_nights in 1..=2 {
            let stage = plot_stage_of(&app, plot);
            set_plot_stage(&mut app, plot, advance_plot_day(stage));
            app.update();
            assert_eq!(
                plot_stage_of(&app, plot),
                PlotStage::Tilled { empty_nights }
            );
            assert_eq!(
                plot_image_path(&app, plot),
                "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
            );
        }

        let stage = plot_stage_of(&app, plot);
        set_plot_stage(&mut app, plot, advance_plot_day(stage));
        app.update();
        assert_eq!(plot_stage_of(&app, plot), PlotStage::Soil);
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_untilled_spring_a.png"
        );
    }

    #[test]
    fn a_pickaxe_hit_repaints_an_empty_tilled_plot_as_untilled_soil() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Tilled { empty_nights: 1 });
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_tilled_spring_a.png"
        );
        let stage = plot_stage_of(&app, plot);
        set_plot_stage(&mut app, plot, revert_empty_tilled_plot(stage).0);
        app.update();
        assert_eq!(plot_stage_of(&app, plot), PlotStage::Soil);
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_corner_outer_grass_untilled_spring_a.png"
        );
    }

    #[test]
    fn every_season_has_shipped_untilled_and_tilled_plot_paintings() {
        let app = painted_plot_app(Season::Spring);
        let registry = app.world().resource::<SpriteRegistry>();
        for season in [Season::Spring, Season::Summer, Season::Fall, Season::Winter] {
            let season_name = season_tile_name(season);
            for set_id in [
                format!("tile_untilled_{season_name}"),
                format!(
                    "tile_edge_{}_untilled_{season_name}",
                    transition_ground_name(season)
                ),
                format!(
                    "tile_edge_side_{}_untilled_{season_name}",
                    transition_ground_name(season)
                ),
                format!(
                    "tile_corner_inner_{}_untilled_{season_name}",
                    transition_ground_name(season)
                ),
                format!(
                    "tile_corner_outer_{}_untilled_{season_name}",
                    transition_ground_name(season)
                ),
                format!("tile_tilled_dry_{season_name}"),
                format!("tile_tilled_watered_{season_name}"),
                tilled_transition_set_id("edge", season),
                tilled_transition_set_id("edge_side", season),
                tilled_transition_set_id("corner_inner", season),
                tilled_transition_set_id("corner_outer", season),
            ] {
                let set = registry
                    .sets
                    .iter()
                    .find(|set| set.set_id == set_id)
                    .unwrap();
                assert_eq!(set.source_scale, 0.125);
                assert_eq!(set.cell, [256, 256]);
                for frame in &set.frames {
                    let image = image::open(format!("assets/{frame}")).unwrap();
                    assert_eq!([image.width(), image.height()], set.cell);
                }
            }
        }
    }

    #[test]
    fn watered_growing_turnip_keeps_the_ground_under_the_painting() {
        let mut app = app_with_homestead_art();
        let (plot, plant, water) = spawn_watered_growing_turnip(&mut app);
        app.update();

        let soil_image = app.world().get::<Sprite>(plot).unwrap().image.clone();
        let plant_sprite = app.world().get::<Sprite>(plant).unwrap();
        let plant_image = plant_sprite.image.clone();
        let plant_color = plant_sprite.color;
        let plant_offset_y = app.world().get::<Transform>(plant).unwrap().translation.y;
        let plant_visibility = *app.world().get::<Visibility>(plant).unwrap();
        let water_color = app.world().get::<Sprite>(water).unwrap().color;
        let water_visibility = *app.world().get::<Visibility>(water).unwrap();
        let grass = app.world().resource::<OverworldArt>().grass.clone();

        assert_eq!(soil_image, Handle::default());
        assert_eq!(plant_image, grass);
        assert_eq!(plant_color, Color::srgb(0.85, 0.7, 0.95));
        assert_eq!(plant_offset_y, -TILE * 0.02);
        assert_eq!(plant_visibility, Visibility::Visible);
        assert_eq!(water_color, Color::srgba(0.4, 0.65, 0.95, 0.65));
        assert_eq!(water_visibility, Visibility::Visible);
    }

    fn app_with_homestead_art() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .add_systems(Update, sync_plot_visuals);
        let art = app.world_mut().resource_scope(
            |world, mut layouts: Mut<Assets<TextureAtlasLayout>>| {
                world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
                    OverworldArt::load(world.resource::<AssetServer>(), &mut layouts, &mut images)
                })
            },
        );
        app.insert_resource(art);
        app
    }

    fn spawn_watered_growing_turnip(app: &mut App) -> (Entity, Entity, Entity) {
        let grass = app.world().resource::<OverworldArt>().grass.clone();
        let path = app.world().resource::<OverworldArt>().path.clone();
        let mut plant = Entity::PLACEHOLDER;
        let mut water = Entity::PLACEHOLDER;
        let plot = app
            .world_mut()
            .spawn((
                Sprite::default(),
                CropPlot {
                    tile_x: 4,
                    tile_y: 2,
                    stage: PlotStage::Soil,
                },
                CropSoilSprite,
            ))
            .with_children(|parent| {
                plant = parent
                    .spawn((
                        Sprite {
                            image: grass,
                            color: Color::NONE,
                            ..default()
                        },
                        Transform::from_translation(Vec3::new(0.0, 0.0, 0.2)),
                        Visibility::Hidden,
                        CropPlantSprite,
                    ))
                    .id();
                water = parent
                    .spawn((
                        Sprite {
                            image: path,
                            color: Color::srgba(0.35, 0.55, 0.85, 0.55),
                            ..default()
                        },
                        Transform::from_translation(Vec3::new(0.0, -TILE * 0.22, 0.3)),
                        Visibility::Hidden,
                        CropWaterSprite,
                    ))
                    .id();
            })
            .id();
        app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = PlotStage::Growing {
            crop: CropKind::Turnip,
            days: 0,
            watered: true,
        };
        (plot, plant, water)
    }
}
