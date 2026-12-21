use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::core::Season;
use crate::graphics::sprite_registry::{
    painted_sprite_transform, PaintedMipmapQueue, SpriteRegistry,
};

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

#[derive(SystemParam)]
pub(crate) struct CropSpritePaint<'w> {
    registry: Option<Res<'w, SpriteRegistry>>,
    season: Option<Res<'w, Season>>,
    asset_server: Option<Res<'w, AssetServer>>,
    mipmaps: Option<ResMut<'w, PaintedMipmapQueue>>,
}

pub(crate) fn show_crop_sprites(
    paint: CropSpritePaint,
    plots: Query<(&CropPlot, &Children), With<CropSoilSprite>>,
    mut plants: CropPlantLayer,
    mut water: Query<&mut Visibility, With<CropWaterSprite>>,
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
    for (plot, children) in &plots {
        let Some(painted) = painted_crop(registry, asset_server, &mut mipmaps, *season, plot.stage)
        else {
            continue;
        };
        for child in children.iter().copied() {
            if let Ok((mut sprite, mut transform, mut visibility)) = plants.get_mut(child) {
                sprite.image = painted.image.clone();
                sprite.color = Color::WHITE;
                sprite.anchor = bevy::sprite::Anchor::BottomCenter;
                transform.scale = painted.scale;
                *visibility = Visibility::Visible;
            }
            if let Ok(mut visibility) = water.get_mut(child) {
                *visibility = Visibility::Hidden;
            }
        }
    }
}

fn painted_crop(
    registry: &SpriteRegistry,
    asset_server: &AssetServer,
    mipmaps: &mut PaintedMipmapQueue,
    season: Season,
    stage: PlotStage,
) -> Option<PaintedCrop> {
    let (crop, stage_name) = crop_pose(stage)?;
    let set = registry.set(&crop_set_id(crop, season, stage_name))?;
    let path = set.frames.first()?.clone();
    Some(PaintedCrop {
        image: crate::graphics::sprite_registry::load_sprite_frame(
            asset_server,
            mipmaps,
            path,
            set.sampler,
        ),
        scale: painted_sprite_transform(Vec2::ZERO, 0.0, set.source_scale).scale,
    })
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

fn crop_set_id(crop: CropKind, season: Season, stage_name: &str) -> String {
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

struct PaintedCrop {
    image: Handle<Image>,
    scale: Vec3,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Season;
    use crate::farming::plots::{CropPlot, CropSoilSprite};
    use crate::graphics::sprite_registry::SpriteRegistry;

    #[test]
    fn growth_starts_as_a_seed_and_finishes_mature() {
        assert_eq!(growth_frame_index(0, 3), 0);
        assert_eq!(growth_frame_index(1, 3), 1);
        assert_eq!(growth_frame_index(2, 3), 3);
        assert_eq!(growth_stage_name(1, 2), "mature");
    }

    #[test]
    fn bare_soil_has_no_painted_crop() {
        assert!(crop_pose(PlotStage::Tilled).is_none());
    }

    #[test]
    fn winter_crops_use_the_frost_set() {
        let id = crop_set_id(CropKind::Potato, Season::Winter, "ready");
        assert_eq!(id, "crop_potato_ready_frost");
    }

    #[test]
    fn painted_crop_scales_fit_a_tile() {
        let registry = SpriteRegistry::load();
        let seed = registry.set("crop_turnip_seed").unwrap().source_scale;
        let ready = registry.set("crop_turnip_ready").unwrap().source_scale;
        let potato = registry.set("crop_potato_ready").unwrap().source_scale;
        assert!((56.0 * seed - 16.0).abs() < 0.5);
        assert!((87.0 * ready - 32.0).abs() < 0.5);
        assert!(117.0 * ready <= 48.0);
        assert!((103.0 * potato - 32.0).abs() < 0.5);
        assert!(120.0 * potato <= 48.0);
    }

    #[test]
    fn show_crop_sprites_replaces_the_tint_and_hides_water() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(SpriteRegistry::load())
            .insert_resource(Season::Spring)
            .init_resource::<PaintedMipmapQueue>()
            .add_systems(Update, show_crop_sprites);
        let soil = app
            .world_mut()
            .spawn((
                CropSoilSprite,
                CropPlot {
                    tile_x: 6,
                    tile_y: 10,
                    stage: PlotStage::Growing {
                        crop: CropKind::Turnip,
                        days: 0,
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
                Transform::default(),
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
        app.update();
        let sprite = app.world().entity(plant).get::<Sprite>().unwrap().clone();
        let scale = app.world().entity(plant).get::<Transform>().unwrap().scale;
        assert_ne!(sprite.image, Handle::<Image>::default());
        assert_eq!(sprite.color, Color::WHITE);
        assert_eq!(sprite.anchor, bevy::sprite::Anchor::BottomCenter);
        assert!((scale.x - 0.286).abs() < 0.001);
        assert_eq!(
            app.world().entity(plant).get::<Visibility>().copied(),
            Some(Visibility::Visible)
        );
        assert_eq!(
            app.world().entity(water).get::<Visibility>().copied(),
            Some(Visibility::Hidden)
        );
    }
}
