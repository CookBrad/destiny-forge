use bevy::prelude::*;

use crate::core::Season;
use crate::graphics::painted_sprites::PaintedSprites;

use super::crops::{CropKind, PlotStage};
use super::plots::{CropPlantSprite, CropPlot, CropSoilSprite, CropWaterSprite};

type CropPlantLayer<'w, 's> = Query<
    'w,
    's,
    (&'static mut Sprite, &'static mut Visibility),
    (With<CropPlantSprite>, Without<CropWaterSprite>),
>;

pub(crate) fn show_crop_sprites(
    painted: Option<Res<PaintedSprites>>,
    season: Option<Res<Season>>,
    plots: Query<(&CropPlot, &Children), With<CropSoilSprite>>,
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
            if let Ok((mut sprite, mut visibility)) = plants.get_mut(child) {
                painted.paint_sprite(&mut sprite, &set_id, 0);
                sprite.anchor = bevy::sprite::Anchor::BottomCenter;
                *visibility = Visibility::Visible;
            }
            if let Ok(mut visibility) = water.get_mut(child) {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

fn crop_set_for_stage(season: Season, stage: PlotStage) -> Option<String> {
    let (crop, stage_name) = crop_pose(stage)?;
    Some(crop_set_id(crop, season, stage_name))
}

fn crop_pose(stage: PlotStage) -> Option<(CropKind, &'static str)> {
    match stage {
        PlotStage::Soil | PlotStage::Tilled => None,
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
    let last = days_to_mature.saturating_sub(1);
    if days == 0 || last == 0 {
        return 0;
    }
    if days >= last {
        return 3;
    }
    let slot = 1 + (days as usize - 1) * 2 / (last as usize - 1).max(1);
    slot.min(2)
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
    use crate::farming::plots::{CropPlot, CropSoilSprite};
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::{register_sprite_registry, SpriteRegistry};

    #[test]
    fn show_crop_sprites_paints_the_crop_and_hides_water() {
        let mut app = painted_crop_app();
        let (plant, water) = spawn_watered_turnip_plot(&mut app, 0);
        app.update();
        let sprite = app.world().entity(plant).get::<Sprite>().unwrap().clone();
        assert_eq!(
            sprite_path(&app, &sprite.image),
            "homestead/crops/crop_turnip_seed.png"
        );
        assert_eq!(sprite.color, Color::WHITE);
        assert_eq!(sprite.anchor, bevy::sprite::Anchor::BottomCenter);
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
                        watered: true,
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
        let (plant, _) = spawn_watered_turnip_plot(&mut app, 0);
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
                    stage: PlotStage::Tilled,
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
        assert!(crop_pose(PlotStage::Tilled).is_none());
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
    fn growth_starts_as_a_seed_and_finishes_mature() {
        assert_eq!(growth_frame_index(0, 3), 0);
        assert_eq!(growth_frame_index(1, 3), 1);
        assert_eq!(growth_frame_index(2, 3), 3);
        assert_eq!(growth_stage_name(1, 2), "mature");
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
        let registry = registry_app
            .world()
            .resource::<SpriteRegistry>()
            .clone();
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
        let registry = registry_app
            .world()
            .resource::<SpriteRegistry>()
            .clone();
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
