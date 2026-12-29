use std::collections::HashMap;

use bevy::asset::AssetId;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::sprite::Anchor;

use super::crops::PlotStage;
use super::plots::{season_tile_name, watered_stage, CropPlot, CropSoilSprite};

use crate::core::Season;
use crate::graphics::painted_sprites::{add_mip_chain, PaintedSprites};
use crate::overworld::layout::tile_center;

pub(super) fn blend_worked_plot_soil(
    painted: Option<Res<PaintedSprites>>,
    season: Option<Res<Season>>,
    images: Option<ResMut<Assets<Image>>>,
    mut plots: Query<(&CropPlot, &mut Sprite, &mut Transform), With<CropSoilSprite>>,
    mut cache: Local<HashMap<SoilBlendKey, Handle<Image>>>,
) {
    let mut field = HashMap::new();
    for (plot, _, mut transform) in &mut plots {
        let worked = plot.stage != PlotStage::Soil;
        field.insert((plot.tile_x as i32, plot.tile_y as i32), worked);
        let depth = if worked {
            WORKED_SOIL_DEPTH
        } else {
            UNTILLED_SOIL_DEPTH
        };
        let aligned = tile_center(plot.tile_x, plot.tile_y).extend(depth);
        if transform.translation != aligned {
            transform.translation = aligned;
        }
    }
    let (Some(painted), Some(season), Some(mut images)) = (painted, season, images) else {
        return;
    };
    for (plot, mut sprite, _) in &mut plots {
        if plot.stage == PlotStage::Soil {
            continue;
        }
        let Some(key) = soil_blend_key(plot, *season, &field, &painted) else {
            continue;
        };
        if !cache.contains_key(&key) {
            let Some(image) = blended_soil_image(&images, key) else {
                continue;
            };
            cache.insert(key, images.add(image));
        }
        let image = &cache[&key];
        if &sprite.image != image {
            sprite.image = image.clone();
            sprite.flip_x = false;
            sprite.flip_y = false;
            sprite.color = Color::WHITE;
            sprite.anchor = Anchor::Center;
        }
    }
}

fn soil_blend_key(
    plot: &CropPlot,
    season: Season,
    field: &HashMap<(i32, i32), bool>,
    painted: &PaintedSprites,
) -> Option<SoilBlendKey> {
    let mut neighbors = 0;
    let mut boundary = false;
    for (index, (offset_x, offset_y)) in NEIGHBOR_OFFSETS.iter().enumerate() {
        match field.get(&(plot.tile_x as i32 + offset_x, plot.tile_y as i32 + offset_y)) {
            Some(true) => neighbors |= 1 << index,
            Some(false) => {}
            None => boundary = true,
        }
    }
    if neighbors == u8::MAX {
        return None;
    }
    let season_name = season_tile_name(season);
    let moisture = if watered_stage(plot.stage) {
        "watered"
    } else {
        "dry"
    };
    let background = if boundary { "grass" } else { "untilled" };
    let foreground = painted.soil_image(&format!("tile_tilled_{moisture}_{season_name}"))?;
    let background = painted.soil_image(&format!("tile_{background}_{season_name}"))?;
    Some((foreground.id(), background.id(), neighbors))
}

fn blended_soil_image(images: &Assets<Image>, key: SoilBlendKey) -> Option<Image> {
    let (foreground_id, background_id, neighbors) = key;
    let foreground = images.get(foreground_id)?;
    let background = images.get(background_id)?;
    let (width, height) = (foreground.width() as usize, foreground.height() as usize);
    let format = foreground.texture_descriptor.format;
    let length = width * height * 4;
    let compatible = width > 0
        && height > 0
        && width == background.width() as usize
        && height == background.height() as usize
        && format == background.texture_descriptor.format
        && matches!(
            format,
            TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
        )
        && foreground.data.len() >= length
        && background.data.len() >= length;
    if !compatible {
        return None;
    }
    let mut image = foreground.clone();
    image.data.truncate(length);
    image.texture_descriptor.mip_level_count = 1;
    image.sampler = bevy::image::ImageSampler::linear();
    let pairs = image
        .data
        .chunks_exact_mut(4)
        .zip(background.data.chunks_exact(4));
    for (index, (front, back)) in pairs.enumerate() {
        let position = Vec2::new(
            ((index % width) as f32 + 0.5) / width as f32,
            ((index / width) as f32 + 0.5) / height as f32,
        );
        let coverage = tilled_coverage(neighbors, position);
        for (front_channel, back_channel) in front.iter_mut().zip(back) {
            let mixed = *front_channel as f32 * coverage + *back_channel as f32 * (1.0 - coverage);
            *front_channel = mixed.round() as u8;
        }
    }
    add_mip_chain(&mut image);
    Some(image)
}

fn tilled_coverage(neighbors: u8, position: Vec2) -> f32 {
    let corner_x = if position.x >= 0.5 { 1 } else { 3 };
    let corner_y = if position.y >= 0.5 { 2 } else { 0 };
    let diagonal = match (corner_x, corner_y) {
        (1, 0) => 4,
        (3, 0) => 5,
        (1, _) => 6,
        _ => 7,
    };
    let has = |bit: u8| neighbors & (1 << bit) != 0;
    let edge = Vec2::new(
        position.x.min(1.0 - position.x),
        position.y.min(1.0 - position.y),
    );
    let corner = (Vec2::splat(SOIL_CORNER_RADIUS) - edge).max(Vec2::ZERO);
    let distance = match (has(corner_x), has(corner_y), has(diagonal)) {
        (false, false, _) if corner != Vec2::ZERO => SOIL_CORNER_RADIUS - corner.length(),
        (false, false, _) => edge.min_element(),
        (false, true, _) => edge.x,
        (true, false, _) => edge.y,
        (true, true, false) => edge.length(),
        (true, true, true) => 1.0,
    };
    let fraction = (distance / SOIL_EDGE_WIDTH).clamp(0.0, 1.0);
    fraction * fraction * (3.0 - 2.0 * fraction)
}

type SoilBlendKey = (AssetId<Image>, AssetId<Image>, u8);

const SOIL_EDGE_WIDTH: f32 = 0.18;
const SOIL_CORNER_RADIUS: f32 = 0.25;
const UNTILLED_SOIL_DEPTH: f32 = 1.15;
const WORKED_SOIL_DEPTH: f32 = 1.16;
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
    use crate::farming::plots::CropPlot;
    use crate::farming::plots::{spawn_crop_plots, PlayerFacing};
    use crate::farming::target_highlight::{
        spawn_plot_target_highlight, sync_plot_target_highlight, PlotTargetHighlight,
    };
    use crate::farming::ActionBar;
    use crate::graphics::TILE;
    use crate::items::{Inventory, MaterialId};
    use crate::overworld::layout::spawn_homestead;
    use crate::overworld::movement::OverworldPlayer;
    use crate::overworld::sprites::OverworldArt;
    use crate::ui::forge_window::ForgeWindowOpen;
    use crate::ui::inventory_window::InventoryWindowOpen;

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

        let ground = app
            .world_mut()
            .query_filtered::<&Transform, With<crate::overworld::layout::OverworldTile>>()
            .iter(app.world())
            .filter(|transform| transform.translation.truncate() == tile_center(7, 9))
            .count();
        assert_eq!(ground, 1);
    }

    #[test]
    fn a_lone_tilled_plot_fills_its_tile_with_soft_edges_on_every_side() {
        let mut app = soil_test_app();
        app.update();

        let (transform, sprite) = plot_at(&mut app, 7, 9);
        let images = app.world().resource::<Assets<Image>>();
        let image = images.get(&sprite.image).unwrap();
        let pixel = |column: usize, row: usize| -> [u8; 4] {
            image.data[(row * 32 + column) * 4..(row * 32 + column) * 4 + 4]
                .try_into()
                .unwrap()
        };
        assert_eq!(pixel(16, 16), [40, 20, 10, 255]);
        for (column, row) in [(7, 7), (24, 7), (7, 24), (24, 24)] {
            assert_eq!(pixel(column, row), [40, 20, 10, 255]);
        }
        for (column, row, inner_column, inner_row) in [
            (0, 16, 2, 16),
            (31, 16, 29, 16),
            (16, 0, 16, 2),
            (16, 31, 16, 29),
        ] {
            assert!(pixel(column, row)[0] > 120);
            let edge = pixel(inner_column, inner_row)[0];
            assert!(edge > 40 && edge < 140);
        }

        let (neighbor, neighbor_sprite) = plot_at(&mut app, 8, 9);
        assert!(transform.translation.z > neighbor.translation.z);
        assert_eq!(
            neighbor_sprite.image,
            app.world()
                .resource::<PaintedSprites>()
                .soil_image("tile_untilled_spring")
                .unwrap()
        );
    }

    #[test]
    fn connected_tilled_plots_have_no_untilled_gap_between_them() {
        let mut app = soil_test_app();
        set_plot_stage(&mut app, 8, 9, PlotStage::Tilled { empty_nights: 0 });
        app.update();

        for (tile_x, column) in [(7, 31), (8, 0)] {
            let (_, sprite) = plot_at(&mut app, tile_x, 9);
            let image = app
                .world()
                .resource::<Assets<Image>>()
                .get(&sprite.image)
                .unwrap();
            let index = (16 * 32 + column) * 4;
            assert_eq!(&image.data[index..index + 4], &[40, 20, 10, 255]);
        }

        set_plot_stage(&mut app, 7, 9, PlotStage::Soil);
        app.update();
        let (transform, sprite) = plot_at(&mut app, 7, 9);
        assert_eq!(transform.translation.z, UNTILLED_SOIL_DEPTH);
        assert_eq!(
            sprite.image,
            app.world()
                .resource::<PaintedSprites>()
                .soil_image("tile_untilled_spring")
                .unwrap()
        );
    }

    #[test]
    fn tilled_soil_blends_after_its_images_finish_loading() {
        let mut app = soil_test_app();
        let image = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            let ids: Vec<AssetId<Image>> = images.ids().collect();
            let mut saved = Vec::new();
            for id in ids {
                if let Some(image) = images.get_mut(id) {
                    saved.push(id);
                    std::mem::take(&mut image.data);
                }
            }
            saved
        };
        assert!(!image.is_empty());
        app.update();

        let painted =
            PaintedSprites::for_soil_tests(&mut app.world_mut().resource_mut::<Assets<Image>>());
        app.insert_resource(painted);
        app.update();

        let (_, sprite) = plot_at(&mut app, 7, 9);
        let image = app
            .world()
            .resource::<Assets<Image>>()
            .get(&sprite.image)
            .unwrap();
        let index = (16 * 32 + 16) * 4;
        assert_eq!(&image.data[index..index + 4], &[40, 20, 10, 255]);
        assert!(image.data[16 * 32 * 4] > 120);
    }

    fn soil_test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .insert_resource(Season::Spring)
            .insert_resource(InventoryWindowOpen(false))
            .insert_resource(ForgeWindowOpen(false));
        let painted = {
            let mut images = app.world_mut().resource_mut::<Assets<Image>>();
            PaintedSprites::for_soil_tests(&mut images)
        };
        app.insert_resource(painted);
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
                blend_worked_plot_soil,
                sync_plot_target_highlight,
            )
                .chain(),
        );
        app.update();
        set_plot_stage(&mut app, 7, 9, PlotStage::Tilled { empty_nights: 0 });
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
}
