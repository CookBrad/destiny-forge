use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::core::{PlayerProfile, ProfileDirty, ToolEnergy};
use crate::input::{Action, ActionState};
use crate::items::{Inventory, MaterialId};
use crate::overworld::movement::{OverworldPlayer, OverworldVelocity};
use crate::ui::forge_window::ForgeWindowOpen;
use crate::ui::inventory_window::InventoryWindowOpen;

use super::actions::{apply_tool, log_action};
use super::persist::capture_plots;
use super::plots::{target_plot_for_player, CropPlot, PlayerFacing};
use super::tools::EquippedTool;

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
    action_bar: Option<Res<super::ActionBar>>,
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
    if action_bar.is_some_and(|bar| {
        super::action_bar_eat::selected_action_bar_food(*bar, &inventory).is_some()
    }) {
        return;
    }
    if super::action_bar_drag::action_bar_slot_under_cursor(&windows, *screen_edge).is_some() {
        return;
    }

    let Ok((transform, facing)) = player.get_single() else {
        return;
    };
    let player_pos = transform.translation.truncate();
    let Some((tile_x, tile_y)) = target_plot_for_player(player_pos, facing.dir, plots.iter())
    else {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::TempSaveRoot;
    use crate::farming::crops::PlotStage;
    use crate::farming::tools::HomesteadTool;
    use crate::graphics::TILE;
    use crate::input::action_state_after_pressing;
    use crate::overworld::layout::tile_center;
    use crate::overworld::sprites::PLAYER_SPRITE_HEIGHT;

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
        let center = tile_center(SOIL_TILE_X, SOIL_TILE_Y);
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
            .add_systems(
                Startup,
                crate::graphics::painted_sprites::load_painted_sprites,
            )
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

    #[test]
    fn facing_each_cardinal_direction_targets_the_plot_adjacent_to_the_player_position() {
        let player_position = tile_center(6, 6);
        let cases = [
            (Vec2::X, (7, 6)),
            (Vec2::NEG_X, (5, 6)),
            (Vec2::Y, (6, 7)),
            (Vec2::NEG_Y, (6, 5)),
        ];
        for (facing, expected) in cases {
            let tilled = tilled_plot_after_hoe_at_player_position(
                player_position,
                facing,
                &[(6, 6), (7, 6), (5, 6), (6, 7), (6, 5)],
            );
            assert_eq!(tilled, vec![expected]);
        }
    }

    #[test]
    fn player_position_near_every_tile_edge_targets_the_exact_adjacent_plot() {
        let edges = [
            Vec2::new(6.0 * TILE + 1.0, 6.0 * TILE + 1.0),
            Vec2::new(6.0 * TILE + 31.0, 6.0 * TILE + 1.0),
            Vec2::new(6.0 * TILE + 1.0, 6.0 * TILE + 31.0),
            Vec2::new(6.0 * TILE + 31.0, 6.0 * TILE + 31.0),
        ];
        let plots = [
            (6, 6),
            (7, 6),
            (5, 6),
            (6, 7),
            (6, 5),
            (7, 7),
            (5, 7),
            (6, 8),
        ];
        for player_position in edges {
            assert_eq!(
                tilled_plot_after_hoe_at_player_position(player_position, Vec2::X, &plots),
                vec![(7, 6)]
            );
            assert_eq!(
                tilled_plot_after_hoe_at_player_position(player_position, Vec2::NEG_X, &plots),
                vec![(5, 6)]
            );
            assert_eq!(
                tilled_plot_after_hoe_at_player_position(player_position, Vec2::Y, &plots),
                vec![(6, 7)]
            );
            assert_eq!(
                tilled_plot_after_hoe_at_player_position(player_position, Vec2::NEG_Y, &plots),
                vec![(6, 5)]
            );
        }
    }

    #[test]
    fn standing_outside_the_field_facing_away_does_not_till_a_plot_behind_the_hero() {
        let tilled =
            tilled_plot_after_hoe_at_player_position(tile_center(3, 6), Vec2::NEG_X, &[(4, 6)]);
        assert!(tilled.is_empty());
    }

    #[test]
    fn facing_past_tile_zero_falls_back_to_standing_plot_without_underflow() {
        let tilled_left =
            tilled_plot_after_hoe_at_player_position(tile_center(0, 0), Vec2::NEG_X, &[(0, 0)]);
        let tilled_down =
            tilled_plot_after_hoe_at_player_position(tile_center(0, 0), Vec2::NEG_Y, &[(0, 0)]);
        assert_eq!(tilled_left, vec![(0, 0)]);
        assert_eq!(tilled_down, vec![(0, 0)]);
    }

    #[test]
    fn feet_just_inside_the_lower_row_target_beside_the_body_or_directly_below_the_feet() {
        let plots = [
            (6, 7),
            (6, 6),
            (7, 6),
            (5, 6),
            (6, 5),
            (7, 5),
            (5, 5),
            (6, 4),
        ];
        for feet_offset in [19.0, 26.0, 31.0] {
            let feet = Vec2::new(6.0 * TILE + 16.0, 5.0 * TILE + feet_offset);
            let player_position = feet + Vec2::new(0.0, PLAYER_SPRITE_HEIGHT * 0.5);
            let body_row = super::super::plots::tile_coords_from_world(player_position).1;
            let just_below_feet =
                super::super::plots::tile_coords_from_world(feet - Vec2::new(0.0, 1.0));

            let right = tilled_plot_after_hoe_at_player_position(player_position, Vec2::X, &plots);
            let left =
                tilled_plot_after_hoe_at_player_position(player_position, Vec2::NEG_X, &plots);
            let down =
                tilled_plot_after_hoe_at_player_position(player_position, Vec2::NEG_Y, &plots);

            assert_eq!(body_row, 6);
            assert_eq!(right, vec![(7, body_row)]);
            assert_eq!(left, vec![(5, body_row)]);
            assert_eq!(just_below_feet, (6, 5));
            assert_eq!(down, vec![just_below_feet]);
        }
    }

    fn tilled_plot_after_hoe_at_player_position(
        player_position: Vec2,
        facing: Vec2,
        plot_coords: &[(u32, u32)],
    ) -> Vec<(u32, u32)> {
        let (_save_root, mut app) =
            homestead_tool_app(InventoryWindowOpen(false), ForgeWindowOpen(false));
        let existing: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<CropPlot>>()
            .iter(app.world())
            .collect();
        for entity in existing {
            app.world_mut().despawn(entity);
        }
        let (mut transform, mut player_facing) = app
            .world_mut()
            .query_filtered::<(&mut Transform, &mut PlayerFacing), With<OverworldPlayer>>()
            .single_mut(app.world_mut());
        transform.translation = player_position.extend(0.0);
        player_facing.dir = facing;
        for &(tile_x, tile_y) in plot_coords {
            app.world_mut().spawn(CropPlot {
                tile_x,
                tile_y,
                stage: PlotStage::Soil,
            });
        }

        app.update();

        app.world_mut()
            .query::<&CropPlot>()
            .iter(app.world())
            .filter(|plot| matches!(plot.stage, PlotStage::Tilled { .. }))
            .map(|plot| (plot.tile_x, plot.tile_y))
            .collect()
    }
}
