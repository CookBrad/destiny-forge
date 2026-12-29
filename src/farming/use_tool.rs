use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::core::{PlayerProfile, ProfileDirty, ToolEnergy};
use crate::graphics::TILE;
use crate::input::{Action, ActionState};
use crate::items::{Inventory, MaterialId};
use crate::overworld::movement::{OverworldPlayer, OverworldVelocity};
use crate::ui::forge_window::ForgeWindowOpen;
use crate::ui::inventory_window::InventoryWindowOpen;

use super::actions::{apply_tool, log_action};
use super::persist::capture_plots;
use super::plots::{facing_tile, tile_coords_from_world, CropPlot, PlayerFacing};
use super::tools::EquippedTool;

const PLOT_TARGET_RANGE: f32 = TILE * 1.35;

pub fn update_player_facing(
    mut player: Query<(&OverworldVelocity, &mut PlayerFacing), With<OverworldPlayer>>,
) {
    let Ok((velocity, mut facing)) = player.get_single_mut() else {
        return;
    };
    let v = Vec2::new(velocity.x, velocity.y);
    if v.length_squared() > 1.0 {
        facing.dir = v.normalize();
    }
}

pub fn ensure_starter_kit(mut inventory: ResMut<Inventory>, mut dirty: ResMut<ProfileDirty>) {
    let mut changed = false;
    changed |= grant_if_missing(&mut inventory, MaterialId::Hoe, 1);
    changed |= grant_if_missing(&mut inventory, MaterialId::WateringCan, 1);
    if inventory.count(MaterialId::PickaxeTier2) == 0 {
        changed |= grant_if_missing(&mut inventory, MaterialId::PickaxeTier1, 1);
    }
    let has_seed =
        inventory.count(MaterialId::TurnipSeed) > 0 || inventory.count(MaterialId::PotatoSeed) > 0;
    if !has_seed {
        inventory.try_add(MaterialId::TurnipSeed, 8);
        inventory.try_add(MaterialId::PotatoSeed, 4);
        changed = true;
    }
    if changed {
        dirty.mark();
        info!("Restocked homestead hoe, watering can, pickaxe, and starter seeds.");
    }
}

fn grant_if_missing(inventory: &mut Inventory, material: MaterialId, amount: u32) -> bool {
    if inventory.count(material) == 0 {
        inventory.try_add(material, amount);
        true
    } else {
        false
    }
}

#[derive(SystemParam)]
pub(crate) struct HomesteadToolUse<'w, 's> {
    energy: ResMut<'w, ToolEnergy>,
    inventory: ResMut<'w, Inventory>,
    dirty: ResMut<'w, ProfileDirty>,
    profile: ResMut<'w, PlayerProfile>,
    plots: Query<'w, 's, &'static mut CropPlot>,
}

pub fn use_homestead_tool(
    actions: Res<ActionState>,
    inventory_open: Res<InventoryWindowOpen>,
    forge_open: Res<ForgeWindowOpen>,
    equipped: Res<EquippedTool>,
    player: Query<(&Transform, &PlayerFacing), With<OverworldPlayer>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    screen_edge: Res<crate::farming::action_bar_position::ActionBarScreenEdge>,
    tool_use: HomesteadToolUse,
) {
    let HomesteadToolUse {
        mut energy,
        mut inventory,
        mut dirty,
        mut profile,
        mut plots,
    } = tool_use;
    if inventory_open.0 || forge_open.0 {
        return;
    }
    if !actions.just_pressed(Action::UseTool) {
        return;
    }
    if super::action_bar_drag::action_bar_slot_under_cursor(&windows, *screen_edge).is_some() {
        return;
    }

    let Ok((transform, facing)) = player.get_single() else {
        return;
    };
    let player_pos = transform.translation.truncate();
    let Some((tile_x, tile_y)) = find_target_tiles(player_pos, facing.dir, &plots) else {
        info!("No crop plot in range. Equipped: {}.", equipped.0.label());
        return;
    };

    let tool = equipped.0;
    let cost = tool.energy_cost();
    if cost > 0.0 && !energy.try_spend(cost) {
        info!("Not enough energy for {}.", tool.label());
        return;
    }

    let outcome = apply_to_target(&mut plots, tile_x, tile_y, tool, &mut inventory);
    match outcome {
        Ok(()) => {
            persist_plots(&plots, &mut profile, &mut dirty);
        }
        Err(message) => {
            if cost > 0.0 {
                energy.current = (energy.current + cost).min(energy.max);
            }
            info!("{message}");
        }
    }
}

fn apply_to_target(
    plots: &mut Query<&mut CropPlot>,
    tile_x: u32,
    tile_y: u32,
    tool: super::tools::HomesteadTool,
    inventory: &mut Inventory,
) -> Result<(), &'static str> {
    let Some(mut plot) = plots
        .iter_mut()
        .find(|plot| plot.tile_x == tile_x && plot.tile_y == tile_y)
    else {
        return Err("plot gone");
    };

    let (stage, action) = apply_tool(tool, plot.stage, inventory)?;
    plot.stage = stage;
    log_action(&action);
    Ok(())
}

pub fn persist_plots(
    plots: &Query<&mut CropPlot>,
    profile: &mut PlayerProfile,
    dirty: &mut ProfileDirty,
) {
    profile.homestead.crop_plots = capture_plots(plots.iter());
    dirty.mark();
}

pub fn capture_crop_plots_on_exit(
    plots: Query<&CropPlot>,
    mut profile: ResMut<PlayerProfile>,
    mut dirty: ResMut<ProfileDirty>,
) {
    profile.homestead.crop_plots = capture_plots(plots.iter());
    dirty.mark();
}

fn find_target_tiles(
    player_pos: Vec2,
    facing: Vec2,
    plots: &Query<&mut CropPlot>,
) -> Option<(u32, u32)> {
    let (face_tx, face_ty) = facing_tile(player_pos, facing);
    let (stand_tx, stand_ty) = tile_coords_from_world(player_pos);

    let mut best_facing = None;
    let mut best_standing = None;
    let mut best_near: Option<(u32, u32, f32)> = None;

    for plot in plots.iter() {
        if plot.tile_x == face_tx && plot.tile_y == face_ty {
            best_facing = Some((plot.tile_x, plot.tile_y));
        }
        if plot.tile_x == stand_tx && plot.tile_y == stand_ty {
            best_standing = Some((plot.tile_x, plot.tile_y));
        }
        let center = plot_center(plot.tile_x, plot.tile_y);
        let distance = player_pos.distance(center);
        if distance <= PLOT_TARGET_RANGE {
            let better = best_near
                .map(|(_, _, best_distance)| distance < best_distance)
                .unwrap_or(true);
            if better {
                best_near = Some((plot.tile_x, plot.tile_y, distance));
            }
        }
    }

    best_facing
        .or(best_standing)
        .or(best_near.map(|(x, y, _)| (x, y)))
}

fn plot_center(tile_x: u32, tile_y: u32) -> Vec2 {
    Vec2::new(
        tile_x as f32 * TILE + TILE * 0.5,
        tile_y as f32 * TILE + TILE * 0.5,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::TempSaveRoot;
    use crate::farming::crops::PlotStage;
    use crate::farming::tools::HomesteadTool;
    use crate::input::action_state_after_pressing;

    const SOIL_TILE_X: u32 = 4;
    const SOIL_TILE_Y: u32 = 2;

    #[test]
    fn hoe_tills_the_soil_under_the_player_and_spends_five_energy() {
        let (_save_root, mut app) =
            homestead_tool_app(InventoryWindowOpen(false), ForgeWindowOpen(false));
        let energy_before = app.world().resource::<ToolEnergy>().current;

        app.update();

        assert_eq!(plot_stage(&mut app), PlotStage::Tilled { empty_nights: 0 });
        assert_eq!(HomesteadTool::Hoe.energy_cost(), 5.0);
        assert_eq!(
            app.world().resource::<ToolEnergy>().current,
            energy_before - HomesteadTool::Hoe.energy_cost()
        );
        assert!(app.world().resource::<ProfileDirty>().0);
        assert_eq!(
            app.world().resource::<Inventory>(),
            &Inventory::with_starter_kit()
        );
    }

    #[test]
    fn an_open_inventory_window_stops_the_hoe_from_tilling() {
        assert_open_window_stops_the_hoe(InventoryWindowOpen(true), ForgeWindowOpen(false));
    }

    #[test]
    fn an_open_forge_window_stops_the_hoe_from_tilling() {
        assert_open_window_stops_the_hoe(InventoryWindowOpen(false), ForgeWindowOpen(true));
    }

    fn assert_open_window_stops_the_hoe(
        inventory_window: InventoryWindowOpen,
        forge_window: ForgeWindowOpen,
    ) {
        let (_save_root, mut app) = homestead_tool_app(inventory_window, forge_window);
        let energy_before = app.world().resource::<ToolEnergy>().current;

        app.update();

        assert_eq!(plot_stage(&mut app), PlotStage::Soil);
        assert_eq!(app.world().resource::<ToolEnergy>().current, energy_before);
        assert!(!app.world().resource::<ProfileDirty>().0);
        assert_eq!(
            app.world().resource::<Inventory>(),
            &Inventory::with_starter_kit()
        );
    }

    #[test]
    fn a_cursor_over_an_action_bar_slot_stops_the_hoe_and_a_cursor_off_the_bar_tills() {
        let (_save_root, mut app) =
            homestead_tool_app(InventoryWindowOpen(false), ForgeWindowOpen(false));
        let window = spawn_primary_window(&mut app, bottom_slot_center(0));
        let energy_before = app.world().resource::<ToolEnergy>().current;

        app.update();

        assert_eq!(plot_stage(&mut app), PlotStage::Soil);
        assert_eq!(app.world().resource::<ToolEnergy>().current, energy_before);

        set_cursor(&mut app, window, Vec2::new(40.0, 40.0));
        app.update();

        assert_eq!(plot_stage(&mut app), PlotStage::Tilled { empty_nights: 0 });
        assert_eq!(
            app.world().resource::<ToolEnergy>().current,
            energy_before - HomesteadTool::Hoe.energy_cost()
        );
    }

    fn spawn_primary_window(app: &mut App, cursor: Vec2) -> Entity {
        let mut window = Window {
            resolution: bevy::window::WindowResolution::new(1280.0, 720.0),
            ..default()
        };
        window.set_cursor_position(Some(cursor));
        app.world_mut().spawn((window, PrimaryWindow)).id()
    }

    fn set_cursor(app: &mut App, window: Entity, cursor: Vec2) {
        app.world_mut()
            .get_mut::<Window>(window)
            .expect("primary window")
            .set_cursor_position(Some(cursor));
    }

    fn bottom_slot_center(slot_index: usize) -> Vec2 {
        let frame_width = 538.0;
        let frame_height = 78.0;
        let slot_size = 54.0;
        let slot_origin_left = 32.0;
        let slot_origin_top = 12.0;
        let slot_stride = 60.0;
        let edge_margin = 14.0;
        let frame_left = (1280.0 - frame_width) * 0.5;
        let slot_top = 720.0 - edge_margin - frame_height + slot_origin_top;
        let slot_left = frame_left + slot_origin_left + slot_index as f32 * slot_stride;
        Vec2::new(slot_left + slot_size * 0.5, slot_top + slot_size * 0.5)
    }

    fn homestead_tool_app(
        inventory_window: InventoryWindowOpen,
        forge_window: ForgeWindowOpen,
    ) -> (TempSaveRoot, App) {
        let save_root = TempSaveRoot::acquire();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(action_state_after_pressing(&[KeyCode::Space], &[]))
            .insert_resource(inventory_window)
            .insert_resource(forge_window)
            .insert_resource(EquippedTool(HomesteadTool::Hoe))
            .init_resource::<crate::farming::action_bar_position::ActionBarScreenEdge>()
            .insert_resource(ToolEnergy::default())
            .insert_resource(Inventory::with_starter_kit())
            .insert_resource(ProfileDirty(false))
            .insert_resource(PlayerProfile::default())
            .add_systems(Update, use_homestead_tool);
        let center = plot_center(SOIL_TILE_X, SOIL_TILE_Y);
        app.world_mut().spawn((
            OverworldPlayer,
            Transform::from_translation(center.extend(0.0)),
            PlayerFacing::default(),
        ));
        app.world_mut().spawn(CropPlot {
            tile_x: SOIL_TILE_X,
            tile_y: SOIL_TILE_Y,
            stage: PlotStage::Soil,
        });
        (save_root, app)
    }

    #[test]
    fn watering_targets_the_faced_plot_and_its_drawn_sprite_matches_its_grid_cell() {
        let (_save_root, mut app) =
            homestead_tool_app(InventoryWindowOpen(false), ForgeWindowOpen(false));
        crate::graphics::sprite_registry::register_sprite_registry(&mut app);
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .insert_resource(crate::core::Season::Spring)
            .insert_resource(EquippedTool(HomesteadTool::WateringCan))
            .add_systems(Startup, crate::graphics::painted_sprites::load_painted_sprites)
            .add_systems(
                Update,
                super::super::plots::paint_plot_soil.after(use_homestead_tool),
            );
        let existing: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<CropPlot>>()
            .iter(app.world())
            .collect();
        for entity in existing {
            app.world_mut().despawn(entity);
        }

        let target_x = SOIL_TILE_X;
        let target_y = SOIL_TILE_Y - 1;
        let dry_turnip = PlotStage::Growing {
            crop: super::super::crops::CropKind::Turnip,
            days: 0,
            watered: false,
        };
        let standing = spawn_drawable_plot(&mut app, SOIL_TILE_X, SOIL_TILE_Y, dry_turnip);
        let faced = spawn_drawable_plot(&mut app, target_x, target_y, dry_turnip);

        app.update();

        assert_eq!(
            app.world().get::<CropPlot>(standing).unwrap().stage,
            dry_turnip
        );
        assert_eq!(
            app.world().get::<CropPlot>(faced).unwrap().stage,
            PlotStage::Growing {
                crop: super::super::crops::CropKind::Turnip,
                days: 0,
                watered: true,
            }
        );
        let transform = app.world().get::<Transform>(faced).unwrap();
        let sprite = app.world().get::<Sprite>(faced).unwrap();
        assert_eq!(
            transform.translation.truncate(),
            crate::overworld::layout::tile_center(target_x, target_y)
        );
        assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE)));
        assert_ne!(
            sprite.color,
            app.world().get::<Sprite>(standing).unwrap().color
        );
    }

    fn spawn_drawable_plot(app: &mut App, tile_x: u32, tile_y: u32, stage: PlotStage) -> Entity {
        let center = crate::overworld::layout::tile_center(tile_x, tile_y);
        app.world_mut()
            .spawn((
                Sprite::default(),
                crate::graphics::world_transform(center, 1.15),
                CropPlot {
                    tile_x,
                    tile_y,
                    stage,
                },
                super::super::plots::CropSoilSprite,
            ))
            .id()
    }

    fn plot_stage(app: &mut App) -> PlotStage {
        let mut plots = app.world_mut().query::<&CropPlot>();
        plots.single(app.world()).stage
    }
}
