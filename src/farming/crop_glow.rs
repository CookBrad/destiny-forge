use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::core::Season;
use crate::graphics::sprite_registry::{
    load_sprite_frame, painted_sprite_transform, PaintedMipmapQueue, SpriteRegistry,
};

use super::crop_sprites::growth_stage_name;
use super::crops::{CropKind, PlotStage};
use super::plots::{CropGlow, CropPlantSprite, CropPlot, CropPulse, CropSoilSprite};

#[derive(SystemParam)]
pub(crate) struct CropGlowPaint<'w, 's> {
    registry: Option<Res<'w, SpriteRegistry>>,
    season: Option<Res<'w, Season>>,
    asset_server: Option<Res<'w, AssetServer>>,
    mipmaps: Option<ResMut<'w, PaintedMipmapQueue>>,
    pulses: Query<'w, 's, &'static mut CropPulse>,
    plant_sprites: Query<'w, 's, &'static mut Sprite, (With<CropPlantSprite>, Without<CropGlow>)>,
    plant_transforms:
        Query<'w, 's, &'static mut Transform, (With<CropPlantSprite>, Without<CropGlow>)>,
    glow_sprites: Query<'w, 's, &'static mut Sprite, (With<CropGlow>, Without<CropPlantSprite>)>,
    glow_transforms:
        Query<'w, 's, &'static mut Transform, (With<CropGlow>, Without<CropPlantSprite>)>,
    glow_visibility:
        Query<'w, 's, &'static mut Visibility, (With<CropGlow>, Without<CropPlantSprite>)>,
}

pub(crate) fn show_crop_glow(
    time: Res<Time>,
    mut paint: CropGlowPaint,
    plots: Query<(&CropPlot, &Children), With<CropSoilSprite>>,
) {
    let (Some(registry), Some(season), Some(asset_server)) = (
        paint.registry.as_deref(),
        paint.season.as_deref(),
        paint.asset_server.as_deref(),
    ) else {
        return;
    };
    let Some(mut mipmaps) = paint.mipmaps else {
        return;
    };
    let jobs: Vec<(PlotStage, Vec<Entity>)> = plots
        .iter()
        .map(|(plot, children)| (plot.stage, children.iter().copied().collect()))
        .collect();
    for (stage, children) in jobs {
        let elapsed = children.iter().find_map(|child| {
            paint.pulses.get_mut(*child).ok().map(|mut pulse| {
                pulse.elapsed_seconds = if matches!(stage, PlotStage::Ready { .. }) {
                    (pulse.elapsed_seconds + time.delta_secs()).max(0.0)
                } else {
                    0.0
                };
                pulse.elapsed_seconds
            })
        });
        let frame = glow_frame(
            registry,
            asset_server,
            &mut mipmaps,
            *season,
            stage,
            elapsed.unwrap_or(0.0),
        );
        for child in children {
            if let Some((image, scale)) = frame.as_ref().and_then(|frame| frame.plant.clone()) {
                if let Ok(mut sprite) = paint.plant_sprites.get_mut(child) {
                    sprite.image = image;
                    sprite.color = Color::WHITE;
                    sprite.anchor = Anchor::BottomCenter;
                }
                if let Ok(mut transform) = paint.plant_transforms.get_mut(child) {
                    transform.scale = scale;
                }
            }
            let glow_image = frame.as_ref().and_then(|frame| frame.glow.clone());
            let glow_scale = frame.as_ref().map(|frame| frame.scale);
            if let Some(image) = glow_image {
                if let Ok(mut sprite) = paint.glow_sprites.get_mut(child) {
                    sprite.image = image;
                    sprite.color = Color::WHITE;
                    sprite.anchor = Anchor::BottomCenter;
                }
                if let Ok(mut transform) = paint.glow_transforms.get_mut(child) {
                    transform.scale = glow_scale.unwrap_or(Vec3::ONE);
                }
                if let Ok(mut visibility) = paint.glow_visibility.get_mut(child) {
                    *visibility = Visibility::Visible;
                }
            } else if let Ok(mut visibility) = paint.glow_visibility.get_mut(child) {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

fn glow_frame(
    registry: &SpriteRegistry,
    asset_server: &AssetServer,
    mipmaps: &mut PaintedMipmapQueue,
    season: Season,
    stage: PlotStage,
    elapsed_seconds: f32,
) -> Option<GlowFrame> {
    let (crop, stage_name, ready) = glow_pose(stage)?;
    let set = registry.set(&glow_set_id(crop, season, stage_name))?;
    if set.cell[0] == 0 || set.cell[1] == 0 {
        return None;
    }
    let index = if ready {
        pulse_frame(elapsed_seconds, set.frame_seconds, set.frames.len())
    } else {
        0
    };
    let scale = painted_sprite_transform(Vec2::ZERO, 0.0, set.source_scale).scale;
    let sampler = set.sampler;
    let plant_path = ready.then(|| set.frames.get(index).cloned()).flatten();
    let glow_path = set.glow_frames.get(index).cloned();
    let plant = plant_path.map(|path| {
        (
            load_sprite_frame(asset_server, mipmaps, path, sampler),
            scale,
        )
    });
    let glow = glow_path.map(|path| load_sprite_frame(asset_server, mipmaps, path, sampler));
    Some(GlowFrame { plant, glow, scale })
}

fn glow_pose(stage: PlotStage) -> Option<(CropKind, &'static str, bool)> {
    match stage {
        PlotStage::Soil | PlotStage::Tilled => None,
        PlotStage::Growing { crop, days, .. } => {
            Some((crop, growth_stage_name(days, crop.days_to_mature()), false))
        }
        PlotStage::Ready { crop } => Some((crop, "ready_pulse", true)),
    }
}

fn glow_set_id(crop: CropKind, season: Season, stage_name: &str) -> String {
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

pub(crate) fn pulse_frame(elapsed_seconds: f32, frame_seconds: f32, frame_count: usize) -> usize {
    if frame_count == 0
        || frame_seconds <= 0.0
        || !elapsed_seconds.is_finite()
        || elapsed_seconds < 0.0
    {
        return 0;
    }
    ((elapsed_seconds / frame_seconds) + 1.0e-3) as usize % frame_count
}

struct GlowFrame {
    plant: Option<(Handle<Image>, Vec3)>,
    glow: Option<Handle<Image>>,
    scale: Vec3,
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::core::Season;
    use crate::graphics::sprite_registry::SpriteRegistry;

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
        assert!(glow_pose(PlotStage::Tilled).is_none());
    }

    #[test]
    fn winter_ready_crops_use_the_frost_pulse() {
        let id = glow_set_id(CropKind::Potato, Season::Winter, "ready_pulse");
        assert_eq!(id, "crop_potato_ready_pulse_frost");
        let registry = SpriteRegistry::load();
        let set = registry.set(&id).unwrap();
        assert_eq!(set.frames.len(), 4);
        assert_eq!(set.glow_frames.len(), 4);
        assert!((set.frame_seconds - 0.15).abs() < 0.001);
    }

    fn glow_app(season: Season) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(SpriteRegistry::load())
            .insert_resource(season)
            .init_resource::<PaintedMipmapQueue>()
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

    #[test]
    fn a_growing_crop_glows_from_its_stage_and_a_missing_glow_stays_hidden() {
        let mut app = glow_app(Season::Spring);
        let (soil, _, glow) = spawn_plot(
            &mut app,
            PlotStage::Growing {
                crop: CropKind::Turnip,
                days: 1,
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
            app.world().entity(glow).get::<Visibility>().copied(),
            Some(Visibility::Visible)
        );
        assert_ne!(image, Handle::<Image>::default());
        app.world_mut().get_mut::<CropPlot>(soil).unwrap().stage = PlotStage::Tilled;
        app.update();
        assert_eq!(
            app.world().entity(glow).get::<Visibility>().copied(),
            Some(Visibility::Hidden)
        );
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
        let server = app.world().resource::<AssetServer>().clone();
        assert_eq!(
            app.world()
                .entity(plant)
                .get::<Sprite>()
                .unwrap()
                .image
                .clone(),
            server.load("homestead/crops/crop_turnip_ready_pulse_frost_f3.png")
        );
        assert_eq!(
            app.world()
                .entity(glow)
                .get::<Sprite>()
                .unwrap()
                .image
                .clone(),
            server.load("homestead/crops/crop_turnip_ready_pulse_frost_f3_glow.png")
        );
        assert_eq!(
            app.world().entity(glow).get::<Visibility>().copied(),
            Some(Visibility::Visible)
        );
    }
}
