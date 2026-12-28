use bevy::prelude::*;

use crate::graphics::{world_transform, TILE};
use crate::overworld::layout::{tile_center, OverworldEntity};
use crate::overworld::sprites::OverworldArt;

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

pub fn tile_coords_from_world(position: Vec2) -> (u32, u32) {
    let tx = (position.x / TILE).floor().max(0.0) as u32;
    let ty = (position.y / TILE).floor().max(0.0) as u32;
    (tx, ty)
}

pub fn facing_tile(player_pos: Vec2, facing: Vec2) -> (u32, u32) {
    let dir = if facing.length_squared() < 0.01 {
        Vec2::new(0.0, -1.0)
    } else {
        facing.normalize()
    };
    let target = player_pos + dir * TILE * 0.85;
    tile_coords_from_world(target)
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
        PlotStage::Soil | PlotStage::Tilled => LayerVisual {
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

pub(crate) fn paint_plot_soil(
    painted: Option<Res<PaintedSprites>>,
    season: Option<Res<Season>>,
    mut plots: Query<(Ref<CropPlot>, &mut Sprite), With<CropSoilSprite>>,
) {
    let (Some(painted), Some(season)) = (painted, season) else {
        return;
    };
    for (plot, mut sprite) in &mut plots {
        if !season.is_changed() && !plot.is_changed() {
            continue;
        }
        let (set_id, variant) = plot_soil_painting(&plot, *season);
        painted.paint_sprite(&mut sprite, &set_id, variant);
    }
}

fn plot_soil_painting(plot: &CropPlot, season: Season) -> (String, usize) {
    let season_name = season_tile_name(season);
    match plot.stage {
        PlotStage::Soil => (
            format!("tile_grass_{season_name}"),
            plot_grass_variant(plot.tile_x, plot.tile_y),
        ),
        PlotStage::Growing { watered: true, .. } => {
            (format!("tile_tilled_watered_{season_name}"), 0)
        }
        PlotStage::Tilled | PlotStage::Growing { .. } | PlotStage::Ready { .. } => {
            (format!("tile_tilled_dry_{season_name}"), 0)
        }
    }
}

fn season_tile_name(season: Season) -> &'static str {
    match season {
        Season::Spring => "spring",
        Season::Summer => "summer",
        Season::Fall => "autumn",
        Season::Winter => "winter",
    }
}

fn plot_grass_variant(tile_x: u32, tile_y: u32) -> usize {
    (tile_x.wrapping_mul(7) + tile_y.wrapping_mul(11)) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farming::crops::{plant_plot, till_plot, water_plot};
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::{register_sprite_registry, SpriteRegistry};

    #[test]
    fn each_stage_has_distinct_plant_visibility() {
        assert!(!plant_visual(PlotStage::Soil).visible);
        assert!(!plant_visual(PlotStage::Tilled).visible);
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
    fn unhoed_soil_shows_the_seasonal_grass_painting_without_a_tint() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Soil);
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_grass_spring_c.png"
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
    fn neighboring_unhoed_plots_alternate_between_grass_paintings() {
        let mut app = painted_plot_app(Season::Summer);
        let first = spawn_plot_soil(&mut app, 4, 2, PlotStage::Soil);
        let second = spawn_plot_soil(&mut app, 5, 2, PlotStage::Soil);
        app.update();
        assert_eq!(
            plot_image_path(&app, first),
            "homestead/tiles/tile_grass_summer_c.png"
        );
        assert_eq!(
            plot_image_path(&app, second),
            "homestead/tiles/tile_grass_summer_a.png"
        );
    }

    #[test]
    fn tilled_plots_show_the_dry_tilled_painting() {
        let mut app = painted_plot_app(Season::Fall);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Tilled);
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_tilled_dry_autumn.png"
        );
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
            "homestead/tiles/tile_tilled_dry_winter.png"
        );
        assert_eq!(
            plot_image_path(&app, watered),
            "homestead/tiles/tile_tilled_watered_winter.png"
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
            "homestead/tiles/tile_tilled_dry_spring.png"
        );
    }

    #[test]
    fn watering_a_growing_plot_swaps_it_to_the_watered_painting() {
        let mut app = painted_plot_app(Season::Summer);
        let plot = spawn_plot_soil(
            &mut app,
            4,
            2,
            PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 0,
                watered: false,
            },
        );
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_tilled_dry_summer.png"
        );
        app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = PlotStage::Growing {
            crop: CropKind::Turnip,
            days: 0,
            watered: true,
        };
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_tilled_watered_summer.png"
        );
    }

    #[test]
    fn a_season_change_repaints_plots_painted_in_an_earlier_season() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Tilled);
        app.update();
        app.update();
        *app.world_mut().resource_mut::<Season>() = Season::Winter;
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_tilled_dry_winter.png"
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

    #[test]
    fn a_planted_plot_stays_tilled_from_planting_through_ready() {
        let mut app = painted_plot_app(Season::Spring);
        let plot = spawn_plot_soil(&mut app, 4, 2, PlotStage::Soil);
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_grass_spring_c.png"
        );

        let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
        app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = till_plot(stage).0;
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_tilled_dry_spring.png"
        );

        let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
        app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage =
            plant_plot(stage, CropKind::Turnip).0;
        app.update();
        assert_eq!(
            plot_image_path(&app, plot),
            "homestead/tiles/tile_tilled_dry_spring.png"
        );

        for _ in 0..2 {
            let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = water_plot(stage).0;
            app.update();
            assert_eq!(
                plot_image_path(&app, plot),
                "homestead/tiles/tile_tilled_watered_spring.png"
            );
            let stage = app.world().get::<CropPlot>(plot).unwrap().stage;
            app.world_mut().get_mut::<CropPlot>(plot).unwrap().stage = advance_plot_day(stage);
            app.update();
            assert_eq!(
                plot_image_path(&app, plot),
                "homestead/tiles/tile_tilled_dry_spring.png"
            );
        }
        assert_eq!(
            app.world().get::<CropPlot>(plot).unwrap().stage,
            PlotStage::Ready {
                crop: CropKind::Turnip
            }
        );
    }

    #[test]
    fn every_season_has_shipped_grass_and_tilled_plot_paintings() {
        let app = painted_plot_app(Season::Spring);
        let registry = app.world().resource::<SpriteRegistry>();
        for season in [Season::Spring, Season::Summer, Season::Fall, Season::Winter] {
            let season_name = season_tile_name(season);
            for set_id in [
                format!("tile_grass_{season_name}"),
                format!("tile_tilled_dry_{season_name}"),
                format!("tile_tilled_watered_{season_name}"),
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
