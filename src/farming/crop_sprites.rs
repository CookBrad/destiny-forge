use bevy::prelude::*;

use crate::core::Season;
use crate::graphics::painted_sprites::PaintedSprites;

use super::crops::{CropKind, PlotStage};
use super::plots::{CropPlantSprite, CropPlot, CropSoilSprite, CropWaterSprite};

type CropPlantLayer<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<CropPlantSprite>, Without<CropWaterSprite>),
>;

pub(crate) fn show_crop_sprites(
    painted: Option<Res<PaintedSprites>>,
    season: Option<Res<Season>>,
    plots: Query<(&CropPlot, &Children), With<CropSoilSprite>>,
    images: Res<Assets<Image>>,
    mut plants: CropPlantLayer,
    mut water: Query<&mut Visibility, With<CropWaterSprite>>,
) {
    let (Some(painted), Some(season)) = (painted.as_deref(), season.as_deref()) else {
        return;
    };
    for (plot, children) in &plots {
        let Some(set_id) = crop_set_for_stage(*season, plot.stage) else {
            continue;
        };
        for child in children.iter().copied() {
            if let Ok((mut sprite, mut transform, mut visibility)) = plants.get_mut(child) {
                painted.paint_sprite(&mut sprite, &set_id, 0);
                center_crop_on_its_tile(&mut sprite, &mut transform, &images);
                *visibility = Visibility::Visible;
            }
            if let Ok(mut visibility) = water.get_mut(child) {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

pub(super) fn center_crop_on_its_tile(
    sprite: &mut Sprite,
    transform: &mut Transform,
    images: &Assets<Image>,
) {
    transform.translation.x = 0.0;
    transform.translation.y = 0.0;
    if let Some(anchor) = visible_crop_center_anchor(images.get(&sprite.image)) {
        sprite.anchor = anchor;
    }
}

fn visible_crop_center_anchor(image: Option<&Image>) -> Option<bevy::sprite::Anchor> {
    let image = image?;
    let width = image.width() as usize;
    let height = image.height() as usize;
    let pixels = image.data.get(..width * height * 4)?;
    if width == 0 || height == 0 {
        return None;
    }
    let mut left = width;
    let mut right = 0;
    let mut top = height;
    let mut bottom = 0;
    for (index, pixel) in pixels.chunks_exact(4).enumerate() {
        if pixel[3] <= VISIBLE_ALPHA_THRESHOLD {
            continue;
        }
        let column = index % width;
        let row = index / width;
        left = left.min(column);
        right = right.max(column + 1);
        top = top.min(row);
        bottom = bottom.max(row + 1);
    }
    if left >= right || top >= bottom {
        return None;
    }
    let center_x = (left + right) as f32 / 2.0 / width as f32;
    let center_y = (top + bottom) as f32 / 2.0 / height as f32;
    Some(bevy::sprite::Anchor::Custom(Vec2::new(
        center_x - 0.5,
        0.5 - center_y,
    )))
}

const VISIBLE_ALPHA_THRESHOLD: u8 = 16;

fn crop_set_for_stage(season: Season, stage: PlotStage) -> Option<String> {
    let (crop, stage_name) = crop_pose(stage)?;
    Some(crop_set_id(crop, season, stage_name))
}

fn crop_pose(stage: PlotStage) -> Option<(CropKind, &'static str)> {
    match stage {
        PlotStage::Soil | PlotStage::Tilled { .. } => None,
        PlotStage::Growing { crop, days, .. } => {
            Some((crop, growth_stage_name(days, crop.days_to_mature())))
        }
        PlotStage::Ready { crop } => Some((crop, "ready")),
    }
}

pub(crate) fn growth_stage_name(days: u8, days_to_mature: u8) -> &'static str {
    ["seed", "sprout", "growing", "mature"][growth_frame_index(days, days_to_mature)]
}

fn growth_frame_index(days: u8, days_to_mature: u8) -> usize {
    if days == 0 || days_to_mature <= 1 {
        return 0;
    }
    if days >= days_to_mature {
        return 3;
    }
    let intermediate_days = (days_to_mature - 1) as usize;
    if intermediate_days == 1 {
        return 1;
    }
    let step = (days - 1) as usize;
    1 + (step * 2 / intermediate_days).min(1)
}

pub(crate) fn crop_set_id(crop: CropKind, season: Season, stage_name: &str) -> String {
    let crop_name = match crop {
        CropKind::Turnip => "turnip",
        CropKind::Potato => "potato",
    };
    let frost = if season == Season::Winter {
        "_frost"
    } else {
        ""
    };
    format!("crop_{crop_name}_{stage_name}{frost}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farming::crops::{advance_plot_day, plant_plot, water_plot};
    use crate::farming::plots::{CropPlot, CropSoilSprite};
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::{register_sprite_registry, SpriteRegistry};

    #[test]
    fn show_crop_sprites_paints_the_crop_and_hides_water() {
        let mut app = painted_crop_app();
        let (plant, water) = spawn_turnip_plot(&mut app, 0, false);
        app.update();
        let sprite = app.world().entity(plant).get::<Sprite>().unwrap().clone();
        assert_eq!(
            sprite_path(&app, &sprite.image),
            "homestead/crops/crop_turnip_seed.png"
        );
        assert_eq!(sprite.color, Color::WHITE);
        assert_ne!(sprite.anchor, bevy::sprite::Anchor::BottomCenter);
        let size = sprite.custom_size.unwrap();
        assert!((size.x - 128.0 * 0.286).abs() < 0.001);
        assert!((size.y - 128.0 * 0.286).abs() < 0.001);
        assert_eq!(
            app.world().entity(plant).get::<Visibility>().copied(),
            Some(Visibility::Visible)
        );
        assert_eq!(
            app.world().entity(water).get::<Visibility>().copied(),
            Some(Visibility::Hidden)
        );
    }

    fn painted_crop_app() -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Season::Spring)
            .add_systems(Startup, load_painted_sprites)
            .add_systems(Update, show_crop_sprites);
        app
    }

    fn spawn_watered_turnip_plot(app: &mut App, days: u8) -> (Entity, Entity) {
        spawn_turnip_plot(app, days, true)
    }

    fn spawn_turnip_plot(app: &mut App, days: u8, watered: bool) -> (Entity, Entity) {
        let soil = app
            .world_mut()
            .spawn((
                CropSoilSprite,
                CropPlot {
                    tile_x: 6,
                    tile_y: 10,
                    stage: PlotStage::Growing {
                        crop: CropKind::Turnip,
                        days,
                        watered,
                    },
                },
            ))
            .id();
        let plant = app
            .world_mut()
            .spawn((
                CropPlantSprite,
                Sprite {
                    color: Color::srgb(0.2, 0.8, 0.2),
                    ..default()
                },
                Visibility::Hidden,
            ))
            .id();
        let water = app
            .world_mut()
            .spawn((CropWaterSprite, Visibility::Visible))
            .id();
        app.world_mut()
            .entity_mut(soil)
            .add_children(&[plant, water]);
        (plant, water)
    }

    fn sprite_path(app: &App, image: &Handle<Image>) -> String {
        app.world()
            .resource::<AssetServer>()
            .get_path(image.id())
            .unwrap()
            .to_string()
    }

    #[test]
    fn a_winter_crop_shows_its_frost_painting() {
        let mut app = painted_crop_app();
        *app.world_mut().resource_mut::<Season>() = Season::Winter;
        let (plant, _) = spawn_turnip_plot(&mut app, 0, false);
        app.update();
        let sprite = app.world().entity(plant).get::<Sprite>().unwrap().clone();
        assert_eq!(
            sprite_path(&app, &sprite.image),
            "homestead/crops/crop_turnip_seed_frost.png"
        );
    }

    #[test]
    fn bare_soil_keeps_its_plant_layer_hidden() {
        let mut app = painted_crop_app();
        let soil = app
            .world_mut()
            .spawn((
                CropSoilSprite,
                CropPlot {
                    tile_x: 6,
                    tile_y: 10,
                    stage: PlotStage::Tilled { empty_nights: 0 },
                },
            ))
            .id();
        let plant = app
            .world_mut()
            .spawn((CropPlantSprite, Sprite::default(), Visibility::Hidden))
            .id();
        app.world_mut().entity_mut(soil).add_children(&[plant]);
        app.update();
        assert_eq!(
            app.world().entity(plant).get::<Visibility>().copied(),
            Some(Visibility::Hidden)
        );
        assert!(crop_pose(PlotStage::Tilled { empty_nights: 0 }).is_none());
        assert!(crop_pose(PlotStage::Soil).is_none());
    }

    #[test]
    fn crop_sprites_stay_unpainted_without_the_painted_sprites() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(Season::Spring)
            .add_systems(Update, show_crop_sprites);
        let (plant, _) = spawn_watered_turnip_plot(&mut app, 0);
        app.update();
        assert_eq!(
            app.world().entity(plant).get::<Visibility>().copied(),
            Some(Visibility::Hidden)
        );
    }

    #[test]
    fn glimmerbulb_advances_only_after_sleeping_and_drops_growing() {
        assert_eq!(growth_stages_by_day(CropKind::Turnip), ["seed", "sprout"]);
    }

    fn growth_stages_by_day(crop: CropKind) -> Vec<&'static str> {
        let mut stage = plant_plot(PlotStage::Tilled { empty_nights: 0 }, crop).0;
        let mut names = Vec::new();
        while let PlotStage::Growing { days, .. } = stage {
            let before_water = growth_stage_name(days, crop.days_to_mature());
            stage = water_plot(stage).0;
            let PlotStage::Growing {
                days: after_days, ..
            } = stage
            else {
                panic!("watered plot must still be growing");
            };
            assert_eq!(
                growth_stage_name(after_days, crop.days_to_mature()),
                before_water
            );
            names.push(before_water);
            stage = advance_plot_day(stage);
        }
        assert!(matches!(stage, PlotStage::Ready { .. }));
        names
    }

    #[test]
    fn lumen_tuber_advances_through_seed_sprout_and_growing_overnight() {
        assert_eq!(
            growth_stages_by_day(CropKind::Potato),
            ["seed", "sprout", "growing"]
        );
    }

    #[test]
    fn watering_never_changes_the_crop_sprite_on_the_same_day() {
        for crop in [CropKind::Turnip, CropKind::Potato] {
            for season in [Season::Spring, Season::Winter] {
                let painted = painted_stages_during_normal_growth(crop, season);
                let frost = if season == Season::Winter {
                    "_frost"
                } else {
                    ""
                };
                let crop_name = if crop == CropKind::Turnip {
                    "turnip"
                } else {
                    "potato"
                };
                let expected: &[&str] = if crop == CropKind::Turnip {
                    &["seed", "sprout", "ready"]
                } else {
                    &["seed", "sprout", "growing", "ready"]
                };
                let expected_paths: Vec<String> = expected
                    .iter()
                    .map(|stage_name| {
                        format!("homestead/crops/crop_{crop_name}_{stage_name}{frost}.png")
                    })
                    .collect();
                assert_eq!(painted, expected_paths);
            }
        }
    }

    fn painted_stages_during_normal_growth(crop: CropKind, season: Season) -> Vec<String> {
        let mut app = painted_crop_app();
        *app.world_mut().resource_mut::<Season>() = season;
        let (plant, _) = spawn_watered_turnip_plot(&mut app, 0);
        let soil = app
            .world_mut()
            .query_filtered::<Entity, With<CropSoilSprite>>()
            .single(app.world());
        let mut stage = plant_plot(PlotStage::Tilled { empty_nights: 0 }, crop).0;
        let mut painted = Vec::new();
        while matches!(stage, PlotStage::Growing { .. }) {
            let dry_path = paint_stage_and_read_path(&mut app, soil, plant, stage);
            stage = water_plot(stage).0;
            let watered_path = paint_stage_and_read_path(&mut app, soil, plant, stage);
            assert_eq!(watered_path, dry_path);
            painted.push(dry_path);
            stage = advance_plot_day(stage);
        }
        painted.push(paint_stage_and_read_path(&mut app, soil, plant, stage));
        painted
    }

    fn paint_stage_and_read_path(
        app: &mut App,
        soil: Entity,
        plant: Entity,
        stage: PlotStage,
    ) -> String {
        app.world_mut()
            .entity_mut(soil)
            .get_mut::<CropPlot>()
            .unwrap()
            .stage = stage;
        app.update();
        let sprite = app.world().entity(plant).get::<Sprite>().unwrap().clone();
        sprite_path(app, &sprite.image)
    }

    #[test]
    fn a_ready_crop_shows_its_ready_painting() {
        assert_eq!(
            crop_set_for_stage(
                Season::Spring,
                PlotStage::Ready {
                    crop: CropKind::Potato
                }
            ),
            Some("crop_potato_ready".to_string())
        );
    }

    #[test]
    fn winter_crops_use_the_frost_set() {
        let id = crop_set_id(CropKind::Potato, Season::Winter, "ready");
        assert_eq!(id, "crop_potato_ready_frost");
    }

    #[test]
    fn every_crop_stage_has_a_painted_set_in_the_registry() {
        let mut registry_app = App::new();
        register_sprite_registry(&mut registry_app);
        let registry = registry_app.world().resource::<SpriteRegistry>().clone();
        for crop in [CropKind::Turnip, CropKind::Potato] {
            for season in [Season::Spring, Season::Winter] {
                for stage_name in ["seed", "sprout", "growing", "mature", "ready"] {
                    let id = crop_set_id(crop, season, stage_name);
                    assert!(
                        registry.sets.iter().any(|set| set.set_id == id),
                        "{id} is missing from sprites.ron"
                    );
                }
            }
        }
    }

    #[test]
    fn painted_crop_scales_fit_a_tile() {
        let mut registry_app = App::new();
        register_sprite_registry(&mut registry_app);
        let registry = registry_app.world().resource::<SpriteRegistry>().clone();
        let seed = source_scale_of(&registry, "crop_turnip_seed");
        let ready = source_scale_of(&registry, "crop_turnip_ready");
        let potato = source_scale_of(&registry, "crop_potato_ready");
        assert!((56.0 * seed - 16.0).abs() < 0.5);
        assert!((87.0 * ready - 32.0).abs() < 0.5);
        assert!(117.0 * ready <= 48.0);
        assert!((103.0 * potato - 32.0).abs() < 0.5);
        assert!(120.0 * potato <= 48.0);
    }

    fn source_scale_of(registry: &SpriteRegistry, set_id: &str) -> f32 {
        registry
            .sets
            .iter()
            .find(|set| set.set_id == set_id)
            .unwrap()
            .source_scale
    }
}

#[cfg(test)]
mod centering_tests {
    use bevy::sprite::Anchor;

    use super::*;
    use crate::farming::crop_glow::show_crop_glow;
    use crate::farming::plots::{sync_plot_visuals, CropGlow};
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::register_sprite_registry;
    use crate::overworld::layout::tile_center;

    #[test]
    fn every_crop_stage_centers_its_visible_plant_and_glow_on_the_tile_center() {
        for season in [Season::Spring, Season::Winter] {
            for crop in [CropKind::Turnip, CropKind::Potato] {
                for stage in crop_stages(crop) {
                    let mut app = centering_app(season);
                    let (soil, plant, glow) = spawn_centered_plot(&mut app, crop, stage);
                    app.update();
                    load_crop_images_into_assets(&mut app, &[plant, glow]);
                    app.update();
                    let soil_transform = *app.world().get::<Transform>(soil).unwrap();
                    assert_eq!(soil_transform.translation.truncate(), tile_center(6, 10));
                    let plant_center = visible_center_in_parent(&app, plant);
                    assert!(
                        plant_center.distance(Vec2::ZERO) < 0.01,
                        "{season:?} {crop:?} {stage:?} plant {plant_center:?}"
                    );
                    let plant_sprite = app.world().get::<Sprite>(plant).unwrap();
                    let glow_sprite = app.world().get::<Sprite>(glow).unwrap();
                    assert_eq!(
                        glow_sprite.anchor, plant_sprite.anchor,
                        "{season:?} {crop:?} {stage:?} glow anchor"
                    );
                    assert_eq!(glow_sprite.custom_size, plant_sprite.custom_size);
                    assert_eq!(
                        app.world()
                            .get::<Transform>(glow)
                            .unwrap()
                            .translation
                            .truncate(),
                        app.world()
                            .get::<Transform>(plant)
                            .unwrap()
                            .translation
                            .truncate()
                    );
                    let plant_z = app.world().get::<Transform>(plant).unwrap().translation.z;
                    let glow_z = app.world().get::<Transform>(glow).unwrap().translation.z;
                    assert_eq!(plant_z, 0.2);
                    assert_eq!(glow_z, 0.35);
                    assert!(soil_transform.translation.z + glow_z < HERO_DEPTH);
                }
            }
        }
    }

    fn crop_stages(crop: CropKind) -> Vec<PlotStage> {
        let mut stages: Vec<PlotStage> = (0..crop.days_to_mature())
            .map(|days| PlotStage::Growing {
                crop,
                days,
                watered: days % 2 == 0,
            })
            .collect();
        stages.push(PlotStage::Ready { crop });
        stages
    }

    fn visible_center_in_parent(app: &App, entity: Entity) -> Vec2 {
        let sprite = app.world().get::<Sprite>(entity).unwrap();
        let transform = app.world().get::<Transform>(entity).unwrap();
        let size = sprite.custom_size.unwrap();
        let anchor = match sprite.anchor {
            Anchor::Custom(anchor) => anchor,
            Anchor::BottomCenter => Vec2::new(0.0, -0.5),
            Anchor::Center => Vec2::ZERO,
            other => panic!("unexpected anchor {other:?}"),
        };
        let path = app
            .world()
            .resource::<AssetServer>()
            .get_path(sprite.image.id())
            .expect("crop image path")
            .to_string();
        let visible = visible_center_fraction(&path);
        let from_anchor = Vec2::new(visible.x - 0.5 - anchor.x, 0.5 - visible.y - anchor.y);
        transform.translation.truncate() + from_anchor * size
    }

    fn load_crop_images_into_assets(app: &mut App, entities: &[Entity]) {
        for entity in entities {
            let handle = app.world().get::<Sprite>(*entity).unwrap().image.clone();
            let path = app
                .world()
                .resource::<AssetServer>()
                .get_path(handle.id())
                .unwrap()
                .to_string();
            let decoded = image::open(format!("assets/{path}")).unwrap().to_rgba8();
            let image = Image::new(
                bevy::render::render_resource::Extent3d {
                    width: decoded.width(),
                    height: decoded.height(),
                    depth_or_array_layers: 1,
                },
                bevy::render::render_resource::TextureDimension::D2,
                decoded.into_raw(),
                bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                bevy::asset::RenderAssetUsages::default(),
            );
            app.world_mut()
                .resource_mut::<Assets<Image>>()
                .insert(&handle, image);
        }
    }

    fn visible_center_fraction(path: &str) -> Vec2 {
        let image = image::open(format!("assets/{path}")).unwrap().to_rgba8();
        let width = image.width() as usize;
        let height = image.height() as usize;
        let mut left = width;
        let mut right = 0;
        let mut top = height;
        let mut bottom = 0;
        for (index, pixel) in image.as_raw().chunks_exact(4).enumerate() {
            if pixel[3] <= 16 {
                continue;
            }
            left = left.min(index % width);
            right = right.max(index % width + 1);
            top = top.min(index / width);
            bottom = bottom.max(index / width + 1);
        }
        Vec2::new(
            (left + right) as f32 / 2.0 / width as f32,
            (top + bottom) as f32 / 2.0 / height as f32,
        )
    }

    fn centering_app(season: Season) -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .insert_resource(season)
            .add_systems(Startup, load_painted_sprites)
            .add_systems(
                Update,
                (sync_plot_visuals, show_crop_sprites, show_crop_glow).chain(),
            );
        let art = app.world_mut().resource_scope(
            |world, mut layouts: Mut<Assets<TextureAtlasLayout>>| {
                let server = world.resource::<AssetServer>().clone();
                let mut images = world.resource_mut::<Assets<Image>>();
                crate::overworld::sprites::OverworldArt::load(&server, &mut layouts, &mut images)
            },
        );
        app.insert_resource(art);
        app
    }

    fn spawn_centered_plot(
        app: &mut App,
        crop: CropKind,
        stage: PlotStage,
    ) -> (Entity, Entity, Entity) {
        let _ = crop;
        let soil = app
            .world_mut()
            .spawn((
                CropSoilSprite,
                CropPlot {
                    tile_x: 6,
                    tile_y: 10,
                    stage,
                },
                Transform::from_translation(tile_center(6, 10).extend(1.16)),
            ))
            .id();
        let plant = app
            .world_mut()
            .spawn((
                CropPlantSprite,
                crate::farming::plots::CropPulse::default(),
                Sprite::default(),
                Transform::from_xyz(0.0, 0.0, 0.2),
                Visibility::Hidden,
            ))
            .id();
        let glow = app
            .world_mut()
            .spawn((
                CropGlow,
                Sprite::default(),
                Transform::from_xyz(0.0, 0.0, 0.35),
                Visibility::Hidden,
            ))
            .id();
        app.world_mut()
            .entity_mut(soil)
            .add_children(&[plant, glow]);
        (soil, plant, glow)
    }

    const HERO_DEPTH: f32 = 5.0;
}
