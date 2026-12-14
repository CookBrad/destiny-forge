use bevy::prelude::*;

use crate::graphics::{world_transform, TILE};
use crate::overworld::layout::{tile_center, OverworldEntity};
use crate::overworld::sprites::OverworldArt;

use super::crop_art::{CropGlow, CropPulse};

use crate::core::SavedCropPlot;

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
    let soil = soil_visual(stage);
    commands
        .spawn((
            Sprite {
                image: art.soil.clone(),
                color: soil.color,
                ..default()
            },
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
                Sprite {
                    image: art.grass.clone(),
                    color: Color::WHITE,
                    ..default()
                },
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

fn soil_layer(color: Color) -> LayerVisual {
    LayerVisual {
        color,
        offset_y: 0.0,
        visible: true,
        sprite_kind: PlantSpriteKind::None,
    }
}

fn soil_visual(stage: PlotStage) -> LayerVisual {
    match stage {
        PlotStage::Soil => soil_layer(Color::srgb(0.42, 0.32, 0.2)),
        PlotStage::Tilled => soil_layer(Color::srgb(0.22, 0.14, 0.08)),
        PlotStage::Growing { watered: true, .. } => soil_layer(Color::srgb(0.16, 0.14, 0.18)),
        PlotStage::Growing { watered: false, .. } | PlotStage::Ready { .. } => {
            soil_layer(Color::srgb(0.24, 0.15, 0.09))
        }
    }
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
    (&'static CropPlot, &'static Children, &'static mut Sprite),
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
    mut plots: ChangedPlotSoils,
    mut plants: PlotPlantLayers,
    mut waters: PlotWaterLayers,
) {
    for (plot, children, mut soil_sprite) in &mut plots {
        let soil = soil_visual(plot.stage);
        soil_sprite.color = soil.color;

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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn tilled_soil_darker_than_untilled() {
        let soil = soil_visual(PlotStage::Soil);
        let tilled = soil_visual(PlotStage::Tilled);
        assert!(tilled.color.to_srgba().red < soil.color.to_srgba().red);
    }

    #[test]
    fn watered_growing_turnip_shows_dark_soil_a_seed_and_water() {
        let mut app = app_with_homestead_art();
        let (plot, plant, water) = spawn_watered_growing_turnip(&mut app);
        app.update();

        let soil_color = app.world().get::<Sprite>(plot).unwrap().color;
        let plant_sprite = app.world().get::<Sprite>(plant).unwrap();
        let plant_image = plant_sprite.image.clone();
        let plant_color = plant_sprite.color;
        let plant_offset_y = app.world().get::<Transform>(plant).unwrap().translation.y;
        let plant_visibility = *app.world().get::<Visibility>(plant).unwrap();
        let water_color = app.world().get::<Sprite>(water).unwrap().color;
        let water_visibility = *app.world().get::<Visibility>(water).unwrap();
        let expected = painted_seed_frame(&mut app);

        assert_eq!(soil_color, Color::srgb(0.16, 0.14, 0.18));
        assert_eq!(plant_image, expected);
        assert_eq!(plant_color, Color::WHITE);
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
            .init_resource::<crate::graphics::sprite_registry::PaintedMipmapQueue>()
            .insert_resource(crate::graphics::sprite_registry::SpriteRegistry::load())
            .insert_resource(crate::core::Season::Spring)
            .add_systems(
                Update,
                (
                    sync_plot_visuals,
                    crate::farming::crop_art::show_painted_crops,
                )
                    .chain(),
            );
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
        let soil = app.world().resource::<OverworldArt>().soil.clone();
        let grass = app.world().resource::<OverworldArt>().grass.clone();
        let path = app.world().resource::<OverworldArt>().path.clone();
        let mut plant = Entity::PLACEHOLDER;
        let mut water = Entity::PLACEHOLDER;
        let plot = app
            .world_mut()
            .spawn((
                Sprite {
                    image: soil,
                    ..default()
                },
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
                        crate::farming::crop_art::CropPulse::default(),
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

    fn painted_seed_frame(app: &mut App) -> Handle<Image> {
        app.world_mut()
            .resource_scope(|world, server: Mut<AssetServer>| {
                let registry = world
                    .resource::<crate::graphics::sprite_registry::SpriteRegistry>()
                    .clone();
                let mut mipmaps =
                    world.resource_mut::<crate::graphics::sprite_registry::PaintedMipmapQueue>();
                crate::farming::crop_art::painted_crop_frame(
                    &registry,
                    &server,
                    &mut mipmaps,
                    crate::core::Season::Spring,
                    PlotStage::Growing {
                        crop: CropKind::Turnip,
                        days: 0,
                        watered: true,
                    },
                    0.0,
                )
                .expect("seed painting")
                .image
            })
    }
}
