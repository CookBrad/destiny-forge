use bevy::prelude::*;

use crate::core::Season;
use crate::graphics::sprite_registry::{
    load_sprite_frame, world_scale_from_source, PaintedMipmapQueue, SpriteRegistry,
};

use super::crops::{CropKind, PlotStage};
use super::plots::{CropPlantSprite, CropPlot, CropSoilSprite, CropWaterSprite};

#[derive(Component)]
pub struct CropGlow;

#[derive(Component, Default)]
pub struct CropPulse {
    pub elapsed_seconds: f32,
}

#[derive(Clone, Debug)]
pub struct PaintedCropFrame {
    pub image: Handle<Image>,
    pub glow: Option<Handle<Image>>,
    pub scale: f32,
}

pub fn painted_crop_frame(
    registry: &SpriteRegistry,
    asset_server: &AssetServer,
    mipmaps: &mut PaintedMipmapQueue,
    season: Season,
    stage: PlotStage,
    elapsed_seconds: f32,
) -> Option<PaintedCropFrame> {
    let (crop, ready, growth_index) = crop_pose(stage)?;
    let set = registry.set(crop_set_id(crop, season, ready))?;
    let index = if ready {
        pulse_frame(elapsed_seconds, set.frame_seconds, set.frames.len())
    } else {
        growth_index.min(set.frames.len().saturating_sub(1))
    };
    let path = set.frames.get(index)?.clone();
    let sampler = set.sampler;
    let scale = world_scale_from_source(set.source_scale);
    let glow_path = set.glow_frames.get(index).cloned();
    let image = load_sprite_frame(asset_server, mipmaps, path, sampler);
    let glow = glow_path.map(|path| load_sprite_frame(asset_server, mipmaps, path, sampler));
    Some(PaintedCropFrame { image, glow, scale })
}

fn crop_pose(stage: PlotStage) -> Option<(CropKind, bool, usize)> {
    match stage {
        PlotStage::Soil | PlotStage::Tilled => None,
        PlotStage::Growing { crop, days, .. } => {
            Some((crop, false, growth_frame_index(days, crop.days_to_mature())))
        }
        PlotStage::Ready { crop } => Some((crop, true, 0)),
    }
}

pub fn crop_set_id(crop: CropKind, season: Season, ready: bool) -> &'static str {
    match (crop, season == Season::Winter, ready) {
        (CropKind::Turnip, false, false) => "crop_turnip",
        (CropKind::Turnip, true, false) => "crop_turnip_frost",
        (CropKind::Turnip, false, true) => "crop_turnip_ready_pulse",
        (CropKind::Turnip, true, true) => "crop_turnip_ready_pulse_frost",
        (CropKind::Potato, false, false) => "crop_potato",
        (CropKind::Potato, true, false) => "crop_potato_frost",
        (CropKind::Potato, false, true) => "crop_potato_ready_pulse",
        (CropKind::Potato, true, true) => "crop_potato_ready_pulse_frost",
    }
}

pub fn growth_frame_index(days: u8, days_to_mature: u8) -> usize {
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

pub(crate) fn show_painted_crops(
    time: Res<Time>,
    registry: Option<Res<SpriteRegistry>>,
    season: Option<Res<Season>>,
    asset_server: Option<Res<AssetServer>>,
    mipmaps: Option<ResMut<PaintedMipmapQueue>>,
    soils: Query<(&CropPlot, &Children), With<CropSoilSprite>>,
    mut plants: Query<
        (&mut CropPulse, &mut Sprite, &mut Transform, &mut Visibility),
        (With<CropPlantSprite>, Without<CropGlow>),
    >,
    mut glows: Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (With<CropGlow>, Without<CropPlantSprite>, Without<CropWaterSprite>),
    >,
    mut waters: Query<&mut Visibility, (With<CropWaterSprite>, Without<CropPlantSprite>, Without<CropGlow>)>,
) {
    let (Some(registry), Some(season), Some(asset_server), Some(mut mipmaps)) =
        (registry, season, asset_server, mipmaps)
    else {
        return;
    };
    let jobs: Vec<(PlotStage, Vec<Entity>)> = soils
        .iter()
        .map(|(plot, children)| (plot.stage, children.iter().copied().collect()))
        .collect();
    for (stage, children) in jobs {
        let elapsed = tick_pulse(&mut plants, &children, time.delta_secs(), stage);
        let painted = painted_crop_frame(
            &registry,
            &asset_server,
            mipmaps.as_mut(),
            *season,
            stage,
            elapsed,
        );
        for child in children {
            paint_plant(&mut plants, child, painted.as_ref());
            paint_glow(&mut glows, child, painted.as_ref());
            if painted.is_some() {
                if let Ok(mut visibility) = waters.get_mut(child) {
                    *visibility = Visibility::Hidden;
                }
            }
        }
    }
}

fn tick_pulse(
    plants: &mut Query<
        (&mut CropPulse, &mut Sprite, &mut Transform, &mut Visibility),
        (With<CropPlantSprite>, Without<CropGlow>),
    >,
    children: &[Entity],
    delta: f32,
    stage: PlotStage,
) -> f32 {
    for child in children {
        let Ok((mut pulse, _, _, _)) = plants.get_mut(*child) else {
            continue;
        };
        pulse.elapsed_seconds = if matches!(stage, PlotStage::Ready { .. }) {
            (pulse.elapsed_seconds + delta).max(0.0)
        } else {
            0.0
        };
        return pulse.elapsed_seconds;
    }
    0.0
}

fn paint_plant(
    plants: &mut Query<
        (&mut CropPulse, &mut Sprite, &mut Transform, &mut Visibility),
        (With<CropPlantSprite>, Without<CropGlow>),
    >,
    child: Entity,
    painted: Option<&PaintedCropFrame>,
) {
    let Ok((_, mut sprite, mut transform, mut visibility)) = plants.get_mut(child) else {
        return;
    };
    apply_sprite(
        &mut sprite,
        &mut transform,
        &mut visibility,
        painted.map(|frame| frame.image.clone()),
        painted,
    );
}

fn paint_glow(
    glows: &mut Query<
        (&mut Sprite, &mut Transform, &mut Visibility),
        (With<CropGlow>, Without<CropPlantSprite>, Without<CropWaterSprite>),
    >,
    child: Entity,
    painted: Option<&PaintedCropFrame>,
) {
    let Ok((mut sprite, mut transform, mut visibility)) = glows.get_mut(child) else {
        return;
    };
    apply_sprite(
        &mut sprite,
        &mut transform,
        &mut visibility,
        painted.and_then(|frame| frame.glow.clone()),
        painted,
    );
}

fn apply_sprite(
    sprite: &mut Sprite,
    transform: &mut Transform,
    visibility: &mut Visibility,
    image: Option<Handle<Image>>,
    painted: Option<&PaintedCropFrame>,
) {
    let (Some(image), Some(painted)) = (image, painted) else {
        *visibility = Visibility::Hidden;
        return;
    };
    sprite.image = image;
    sprite.color = Color::WHITE;
    transform.scale = Vec3::splat(painted.scale);
    *visibility = Visibility::Visible;
}

pub fn pulse_frame(elapsed_seconds: f32, frame_seconds: f32, frame_count: usize) -> usize {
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
    use super::*;

    #[test]
    fn a_new_planting_uses_the_seed_painting() {
        assert_eq!(growth_frame_index(0, 2), 0);
        assert_eq!(growth_frame_index(0, 3), 0);
    }

    #[test]
    fn the_last_growing_day_uses_the_mature_painting() {
        assert_eq!(growth_frame_index(1, 2), 3);
        assert_eq!(growth_frame_index(2, 3), 3);
    }

    #[test]
    fn a_longer_crop_walks_sprout_then_growing() {
        assert_eq!(growth_frame_index(1, 4), 1);
        assert_eq!(growth_frame_index(2, 4), 2);
        assert_eq!(growth_frame_index(3, 4), 3);
    }

    #[test]
    fn a_zero_day_crop_stays_on_the_seed() {
        assert_eq!(growth_frame_index(5, 0), 0);
    }

    #[test]
    fn winter_selects_the_frost_paintings() {
        assert_eq!(
            crop_set_id(CropKind::Turnip, Season::Winter, false),
            "crop_turnip_frost"
        );
        assert_eq!(
            crop_set_id(CropKind::Potato, Season::Summer, true),
            "crop_potato_ready_pulse"
        );
        assert_eq!(
            crop_set_id(CropKind::Potato, Season::Winter, true),
            "crop_potato_ready_pulse_frost"
        );
    }

    #[test]
    fn the_ready_pulse_loops_every_six_tenths_of_a_second() {
        assert_eq!(pulse_frame(0.0, 0.15, 4), 0);
        assert_eq!(pulse_frame(0.15, 0.15, 4), 1);
        assert_eq!(pulse_frame(0.45, 0.15, 4), 3);
        assert_eq!(pulse_frame(0.6, 0.15, 4), 0);
        assert_eq!(pulse_frame(-1.0, 0.15, 4), 0);
        assert_eq!(pulse_frame(1.0, 0.0, 4), 0);
        assert_eq!(pulse_frame(1.0, 0.15, 0), 0);
        assert_eq!(pulse_frame(f32::NAN, 0.15, 4), 0);
    }

    #[test]
    fn summer_turnip_seed_loads_the_painted_frame_and_its_glow() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<PaintedMipmapQueue>()
            .insert_resource(SpriteRegistry::load());
        let frame = app
            .world_mut()
            .resource_scope(|world, server: Mut<AssetServer>| {
                let registry = world.resource::<SpriteRegistry>().clone();
                let mut mipmaps = world.resource_mut::<PaintedMipmapQueue>();
                painted_crop_frame(
                    &registry,
                    &server,
                    &mut mipmaps,
                    Season::Summer,
                    PlotStage::Growing {
                        crop: CropKind::Turnip,
                        days: 0,
                        watered: true,
                    },
                    0.0,
                )
            });
        let frame = frame.expect("seed frame");
        assert!(frame.glow.is_some());
        assert_eq!(frame.scale, 1.0);
    }

    #[test]
    fn bare_soil_has_no_crop_painting() {
        let registry = SpriteRegistry::load();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<PaintedMipmapQueue>();
        let frame = app
            .world_mut()
            .resource_scope(|world, server: Mut<AssetServer>| {
                let mut mipmaps = world.resource_mut::<PaintedMipmapQueue>();
                painted_crop_frame(
                    &registry,
                    &server,
                    &mut mipmaps,
                    Season::Spring,
                    PlotStage::Soil,
                    0.0,
                )
            });
        assert!(frame.is_none());
    }

    #[test]
    fn a_missing_set_fails_quietly() {
        let registry = SpriteRegistry::empty();
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<PaintedMipmapQueue>();
        let frame = app
            .world_mut()
            .resource_scope(|world, server: Mut<AssetServer>| {
                let mut mipmaps = world.resource_mut::<PaintedMipmapQueue>();
                painted_crop_frame(
                    &registry,
                    &server,
                    &mut mipmaps,
                    Season::Fall,
                    PlotStage::Ready {
                        crop: CropKind::Potato,
                    },
                    0.2,
                )
            });
        assert!(frame.is_none());
    }
}
