use bevy::prelude::*;

use crate::core::Season;
use crate::graphics::painted_sprites::PaintedSprites;

use super::crop_sprites::{crop_set_id, growth_stage_name};
use super::crops::{CropKind, PlotStage};
use super::plots::{CropGlow, CropPlantSprite, CropPlot, CropPulse, CropSoilSprite};

const PULSE_FRAME_SECONDS: f32 = 0.15;
const PULSE_FRAME_COUNT: usize = 4;

type CropGlowLayer<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (With<CropGlow>, Without<CropPlantSprite>),
>;

pub(crate) fn show_crop_glow(
    time: Res<Time>,
    painted: Option<Res<PaintedSprites>>,
    season: Option<Res<Season>>,
    plots: Query<(&CropPlot, &Children), With<CropSoilSprite>>,
    images: Res<Assets<Image>>,
    mut pulses: Query<&mut CropPulse>,
    mut plants: Query<(&mut Sprite, &mut Transform), (With<CropPlantSprite>, Without<CropGlow>)>,
    mut glows: CropGlowLayer,
) {
    let (Some(painted), Some(season)) = (painted.as_deref(), season.as_deref()) else {
        return;
    };
    for (plot, children) in &plots {
        let elapsed = advance_pulse(&mut pulses, children, plot.stage, time.delta_secs());
        let pose = glow_pose(plot.stage);
        for child in children.iter().copied() {
            if let Some((crop, stage_name, ready)) = pose {
                let frame = if ready {
                    pulse_frame(elapsed, PULSE_FRAME_SECONDS, PULSE_FRAME_COUNT)
                } else {
                    0
                };
                let set_id = crop_set_id(crop, *season, stage_name);
                if ready {
                    if let Ok((mut sprite, mut transform)) = plants.get_mut(child) {
                        painted.paint_sprite(&mut sprite, &set_id, frame);
                        super::crop_sprites::center_crop_on_its_tile(
                            &mut sprite,
                            &mut transform,
                            &images,
                        );
                    }
                }
                let plant_anchor = children
                    .iter()
                    .find_map(|sibling| plants.get(*sibling).ok().map(|(plant, _)| plant.anchor));
                if let Ok((mut sprite, mut transform, mut visibility)) = glows.get_mut(child) {
                    painted.paint_sprite(&mut sprite, &format!("{set_id}_glow"), frame);
                    if let Some(anchor) = plant_anchor {
                        sprite.anchor = anchor;
                    }
                    transform.translation.x = 0.0;
                    transform.translation.y = 0.0;
                    *visibility = Visibility::Visible;
                }
            } else if let Ok((_, _, mut visibility)) = glows.get_mut(child) {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

fn advance_pulse(
    pulses: &mut Query<&mut CropPulse>,
    children: &Children,
    stage: PlotStage,
    delta_seconds: f32,
) -> f32 {
    children
        .iter()
        .find_map(|child| {
            pulses.get_mut(*child).ok().map(|mut pulse| {
                pulse.elapsed_seconds = if matches!(stage, PlotStage::Ready { .. }) {
                    (pulse.elapsed_seconds + delta_seconds).max(0.0)
                } else {
                    0.0
                };
                pulse.elapsed_seconds
            })
        })
        .unwrap_or(0.0)
}

fn glow_pose(stage: PlotStage) -> Option<(CropKind, &'static str, bool)> {
    match stage {
        PlotStage::Soil | PlotStage::Tilled { .. } => None,
        PlotStage::Growing { crop, days, .. } => {
            Some((crop, growth_stage_name(days, crop.days_to_mature()), false))
        }
        PlotStage::Ready { crop } => Some((crop, "ready_pulse", true)),
    }
}

fn pulse_frame(elapsed_seconds: f32, frame_seconds: f32, frame_count: usize) -> usize {
    if frame_count == 0
        || frame_seconds <= 0.0
        || !elapsed_seconds.is_finite()
        || elapsed_seconds < 0.0
    {
        return 0;
    }
    ((elapsed_seconds / frame_seconds) + 1.0e-3) as usize % frame_count
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::farming::crops::{advance_plot_day, plant_plot, water_plot};
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::register_sprite_registry;

    #[test]
    fn the_pulse_advances_one_frame_every_sixth_of_a_second() {
        assert_eq!(pulse_frame(0.0, 0.15, 4), 0);
        assert_eq!(pulse_frame(0.45, 0.15, 4), 3);
        assert_eq!(pulse_frame(0.6, 0.15, 4), 0);
    }

    #[test]
    fn a_stopped_or_negative_clock_stays_on_the_first_frame() {
        assert_eq!(pulse_frame(-1.0, 0.15, 4), 0);
        assert_eq!(pulse_frame(0.45, 0.0, 4), 0);
        assert_eq!(pulse_frame(f32::NAN, 0.15, 4), 0);
    }

    #[test]
    fn bare_soil_has_no_glow_pose() {
        assert!(glow_pose(PlotStage::Tilled { empty_nights: 0 }).is_none());
    }

    #[test]
    fn winter_ready_crops_use_the_frost_pulse() {
        assert_eq!(
            crop_set_id(CropKind::Potato, Season::Winter, "ready_pulse"),
            "crop_potato_ready_pulse_frost"
        );
    }

    #[test]
    fn a_growing_crop_glows_from_its_stage_and_a_missing_glow_stays_hidden() {
        let mut app = glow_app(Season::Spring);
        let (soil, _, glow) = spawn_plot(
            &mut app,
            PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 0,
                watered: true,
            },
        );
        app.update();
        let image = app
            .world()
            .entity(glow)
            .get::<Sprite>()
            .unwrap()
            .image
            .clone();
        assert_eq!(
            sprite_path(&app, &image),
            "homestead/crops/crop_turnip_seed_glow.png"
        );
        assert_eq!(
            app.world().entity(glow).get::<Visibility>().copied(),
            Some(Visibility::Visible)
        );
        app.world_mut().get_mut::<CropPlot>(soil).unwrap().stage =
            PlotStage::Tilled { empty_nights: 0 };
        app.update();
        assert_eq!(
            app.world().entity(glow).get::<Visibility>().copied(),
            Some(Visibility::Hidden)
        );
    }

    fn glow_app(season: Season) -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(season)
            .add_systems(Startup, load_painted_sprites)
            .add_systems(Update, show_crop_glow);
        app
    }

    fn spawn_plot(app: &mut App, stage: PlotStage) -> (Entity, Entity, Entity) {
        let soil = app
            .world_mut()
            .spawn((
                CropSoilSprite,
                CropPlot {
                    tile_x: 8,
                    tile_y: 10,
                    stage,
                },
            ))
            .id();
        let plant = app
            .world_mut()
            .spawn((
                CropPlantSprite,
                CropPulse::default(),
                Sprite::default(),
                Transform::default(),
            ))
            .id();
        let glow = app
            .world_mut()
            .spawn((
                CropGlow,
                Sprite::default(),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        app.world_mut()
            .entity_mut(soil)
            .add_children(&[plant, glow]);
        (soil, plant, glow)
    }

    fn sprite_path(app: &App, handle: &Handle<Image>) -> String {
        app.world()
            .resource::<AssetServer>()
            .get_path(handle.id())
            .unwrap()
            .path()
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn the_glow_follows_overnight_growth_and_stays_put_when_watered() {
        for crop in [CropKind::Turnip, CropKind::Potato] {
            let mut app = glow_app(Season::Spring);
            let (soil, _, glow) = spawn_plot(
                &mut app,
                plant_plot(PlotStage::Tilled { empty_nights: 0 }, crop).0,
            );
            let mut stage = plant_plot(PlotStage::Tilled { empty_nights: 0 }, crop).0;
            let mut glowed = Vec::new();
            while let PlotStage::Growing { days, .. } = stage {
                let dry_path = glow_path_for_stage(&mut app, soil, glow, stage);
                stage = water_plot(stage).0;
                let watered_path = glow_path_for_stage(&mut app, soil, glow, stage);
                assert_eq!(watered_path, dry_path);
                let stage_name = growth_stage_name(days, crop.days_to_mature());
                assert!(
                    dry_path.ends_with(&format!("_{stage_name}_glow.png")),
                    "{dry_path}"
                );
                glowed.push(dry_path);
                stage = advance_plot_day(stage);
            }
            let crop_name = if crop == CropKind::Turnip {
                "turnip"
            } else {
                "potato"
            };
            let expected: &[&str] = if crop == CropKind::Turnip {
                &["seed", "sprout"]
            } else {
                &["seed", "sprout", "growing"]
            };
            let expected_paths: Vec<String> = expected
                .iter()
                .map(|stage_name| format!("homestead/crops/crop_{crop_name}_{stage_name}_glow.png"))
                .collect();
            assert_eq!(glowed, expected_paths);
        }
    }

    fn glow_path_for_stage(app: &mut App, soil: Entity, glow: Entity, stage: PlotStage) -> String {
        app.world_mut().get_mut::<CropPlot>(soil).unwrap().stage = stage;
        app.update();
        let image = app
            .world()
            .entity(glow)
            .get::<Sprite>()
            .unwrap()
            .image
            .clone();
        sprite_path(app, &image)
    }

    #[test]
    fn a_ready_crop_plays_the_pulse_and_its_glow() {
        let mut app = glow_app(Season::Winter);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            0.15,
        )));
        let (_, plant, glow) = spawn_plot(
            &mut app,
            PlotStage::Ready {
                crop: CropKind::Turnip,
            },
        );
        for _ in 0..4 {
            app.update();
        }
        let plant_image = app
            .world()
            .entity(plant)
            .get::<Sprite>()
            .unwrap()
            .image
            .clone();
        let glow_image = app
            .world()
            .entity(glow)
            .get::<Sprite>()
            .unwrap()
            .image
            .clone();
        assert_eq!(
            sprite_path(&app, &plant_image),
            "homestead/crops/crop_turnip_ready_pulse_frost_f3.png"
        );
        assert_eq!(
            sprite_path(&app, &glow_image),
            "homestead/crops/crop_turnip_ready_pulse_frost_f3_glow.png"
        );
        assert_eq!(
            app.world().entity(glow).get::<Visibility>().copied(),
            Some(Visibility::Visible)
        );
    }
}
