use bevy::prelude::*;

use crate::graphics::{solid_fill, world_transform, TILE};
use crate::items::Inventory;
use crate::overworld::layout::{tile_center, OverworldEntity};
use crate::overworld::movement::OverworldPlayer;
use crate::overworld::sprites::OverworldArt;
use crate::ui::forge_window::ForgeWindowOpen;
use crate::ui::inventory_window::InventoryWindowOpen;

use super::plots::{target_plot_for_player, CropPlot, PlayerFacing};
use super::select_action_bar_slot::homestead_tool_for_held_stack;
use super::tools::HomesteadTool;
use super::ActionBar;

const TARGET_HIGHLIGHT_Z: f32 = 1.6;
const HIGHLIGHT_STROKE: f32 = 2.0;
const TARGET_HIGHLIGHT_COLOR: Color = Color::srgba(1.0, 0.96, 0.72, 0.72);

#[derive(Component)]
pub(crate) struct PlotTargetHighlight;

pub(crate) fn spawn_plot_target_highlight(mut commands: Commands, art: Res<OverworldArt>) {
    let inset = TILE * 0.5 - HIGHLIGHT_STROKE * 0.5;
    let vertical_span = TILE - HIGHLIGHT_STROKE * 2.0;
    let edges = [
        (Vec2::new(TILE, HIGHLIGHT_STROKE), Vec2::new(0.0, inset)),
        (Vec2::new(TILE, HIGHLIGHT_STROKE), Vec2::new(0.0, -inset)),
        (
            Vec2::new(HIGHLIGHT_STROKE, vertical_span),
            Vec2::new(-inset, 0.0),
        ),
        (
            Vec2::new(HIGHLIGHT_STROKE, vertical_span),
            Vec2::new(inset, 0.0),
        ),
    ];
    commands
        .spawn((
            world_transform(Vec2::ZERO, TARGET_HIGHLIGHT_Z),
            Visibility::Hidden,
            PlotTargetHighlight,
            OverworldEntity,
        ))
        .with_children(|parent| {
            for (size, offset) in edges {
                parent.spawn((
                    solid_fill(art.grid_line.clone(), size, TARGET_HIGHLIGHT_COLOR),
                    Transform::from_translation(offset.extend(0.0)),
                    OverworldEntity,
                ));
            }
        });
}

type TargetHighlightTransform<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<PlotTargetHighlight>, Without<OverworldPlayer>),
>;

pub(crate) fn sync_plot_target_highlight(
    action_bar: Res<ActionBar>,
    inventory: Res<Inventory>,
    inventory_open: Res<InventoryWindowOpen>,
    forge_open: Res<ForgeWindowOpen>,
    player: Query<(&Transform, &PlayerFacing), With<OverworldPlayer>>,
    plots: Query<&CropPlot>,
    mut highlight: TargetHighlightTransform,
) {
    let Ok((mut transform, mut visibility)) = highlight.get_single_mut() else {
        return;
    };
    if inventory_open.0
        || forge_open.0
        || !selected_action_bar_item_is_plot_tool(*action_bar, &inventory)
    {
        *visibility = Visibility::Hidden;
        return;
    }
    let Ok((player_transform, facing)) = player.get_single() else {
        *visibility = Visibility::Hidden;
        return;
    };
    let target = target_plot_for_player(
        player_transform.translation.truncate(),
        facing.dir,
        plots.iter(),
    );
    match target {
        Some((tile_x, tile_y)) => {
            transform.translation = tile_center(tile_x, tile_y).extend(TARGET_HIGHLIGHT_Z);
            *visibility = Visibility::Visible;
        }
        None => {
            *visibility = Visibility::Hidden;
        }
    }
}

fn selected_action_bar_item_is_plot_tool(action_bar: ActionBar, inventory: &Inventory) -> bool {
    match homestead_tool_for_held_stack(&action_bar, inventory, action_bar.selected_slot()) {
        Some(
            HomesteadTool::Hoe
            | HomesteadTool::WateringCan
            | HomesteadTool::Seeds
            | HomesteadTool::Pickaxe
            | HomesteadTool::Axe,
        ) => true,
        Some(HomesteadTool::Hand) | None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farming::action_bar::clear_emptied_action_bar_slots;
    use crate::farming::crops::PlotStage;
    use crate::farming::select_action_bar_slot::select_action_bar_slot_from_number_keys;
    use crate::farming::tools::EquippedTool;
    use crate::items::MaterialId;

    #[test]
    fn highlight_marks_the_plot_adjacent_to_the_player_position_in_every_direction() {
        let mut app = highlight_test_app();
        let player_position = Vec2::new(6.0 * TILE + 16.0, 6.0 * TILE + 30.0);
        spawn_player_at(&mut app, player_position, Vec2::X);
        for tile_x in 5..=7 {
            for tile_y in 5..=7 {
                app.world_mut().spawn(CropPlot {
                    tile_x,
                    tile_y,
                    stage: PlotStage::Soil,
                });
            }
        }

        for (facing, expected) in [
            (Vec2::X, (7, 6)),
            (Vec2::NEG_X, (5, 6)),
            (Vec2::Y, (6, 7)),
            (Vec2::NEG_Y, (6, 5)),
        ] {
            app.world_mut()
                .query_filtered::<&mut PlayerFacing, With<OverworldPlayer>>()
                .single_mut(app.world_mut())
                .dir = facing;
            app.update();

            let plots: Vec<CropPlot> = app
                .world_mut()
                .query::<&CropPlot>()
                .iter(app.world())
                .map(|plot| CropPlot {
                    tile_x: plot.tile_x,
                    tile_y: plot.tile_y,
                    stage: plot.stage,
                })
                .collect();
            let target = target_plot_for_player(player_position, facing, plots.iter());
            assert_eq!(target, Some(expected));

            let (transform, visibility) = highlight_state(&mut app);
            assert_eq!(visibility, Visibility::Visible);
            assert_eq!(
                transform.translation.truncate(),
                tile_center(expected.0, expected.1)
            );
        }
    }

    #[test]
    fn highlight_hides_when_no_plot_is_targeted_or_a_window_opens() {
        let mut app = highlight_test_app();
        spawn_player_at(&mut app, tile_center(3, 6), Vec2::NEG_X);
        app.world_mut().spawn(CropPlot {
            tile_x: 4,
            tile_y: 6,
            stage: PlotStage::Soil,
        });

        app.update();

        let (_, visibility) = highlight_state(&mut app);
        assert_eq!(visibility, Visibility::Hidden);

        app.world_mut()
            .query_filtered::<&mut PlayerFacing, With<OverworldPlayer>>()
            .single_mut(app.world_mut())
            .dir = Vec2::X;
        app.update();
        assert_eq!(highlight_state(&mut app).1, Visibility::Visible);

        app.world_mut().resource_mut::<InventoryWindowOpen>().0 = true;
        app.update();
        assert_eq!(highlight_state(&mut app).1, Visibility::Hidden);
    }

    #[test]
    fn highlight_shows_for_every_equipped_plot_tool_and_seed() {
        let mut app = highlight_test_app();
        setup_targeted_plot(&mut app);
        for material in [
            MaterialId::Hoe,
            MaterialId::WateringCan,
            MaterialId::PickaxeTier1,
            MaterialId::PickaxeTier2,
            MaterialId::Axe,
            MaterialId::TurnipSeed,
            MaterialId::PotatoSeed,
        ] {
            assign_item_to_action_bar(&mut app, 0, material, 1);
            app.update();
            let (transform, visibility) = highlight_state(&mut app);
            assert_eq!(visibility, Visibility::Visible, "{material:?}");
            assert_eq!(transform.translation.truncate(), tile_center(4, 6));
        }
    }

    fn setup_targeted_plot(app: &mut App) {
        spawn_player_at(app, tile_center(3, 6), Vec2::X);
        app.world_mut().spawn(CropPlot {
            tile_x: 4,
            tile_y: 6,
            stage: PlotStage::Soil,
        });
    }

    fn assign_item_to_action_bar(
        app: &mut App,
        slot_index: usize,
        material: MaterialId,
        count: u32,
    ) {
        let mut inventory = app.world_mut().resource_mut::<Inventory>();
        inventory.slots[slot_index].material = Some(material);
        inventory.slots[slot_index].count = count;
        let assigned = app
            .world_mut()
            .resource_mut::<ActionBar>()
            .assign_held_inventory_slot(slot_index, slot_index);
        assert_eq!(assigned, Ok(()));
    }

    #[test]
    fn highlight_hides_when_the_hand_is_empty() {
        let mut app = highlight_test_app();
        setup_targeted_plot(&mut app);
        app.world_mut().insert_resource(ActionBar::default());

        app.update();

        assert_eq!(highlight_state(&mut app).1, Visibility::Hidden);
    }

    #[test]
    fn highlight_hides_for_non_tool_items_and_depleted_tools() {
        let mut app = highlight_test_app();
        setup_targeted_plot(&mut app);
        for (material, count) in [
            (MaterialId::Turnip, 2),
            (MaterialId::CopperOre, 1),
            (MaterialId::TurnipSeed, 0),
            (MaterialId::Hoe, 0),
        ] {
            assign_item_to_action_bar(&mut app, 0, MaterialId::Hoe, 1);
            app.update();
            assert_eq!(highlight_state(&mut app).1, Visibility::Visible);

            assign_item_to_action_bar(&mut app, 0, material, count);
            app.update();
            assert_eq!(
                highlight_state(&mut app).1,
                Visibility::Hidden,
                "{}",
                material.display_name()
            );
        }
    }

    #[test]
    fn highlight_follows_switching_between_tools_non_tools_and_empty_slots() {
        let mut app = highlight_test_app();
        setup_targeted_plot(&mut app);
        assign_item_to_action_bar(&mut app, 1, MaterialId::Turnip, 2);
        assign_item_to_action_bar(&mut app, 3, MaterialId::WateringCan, 1);
        app.update();
        assert_eq!(highlight_state(&mut app).1, Visibility::Visible);

        press_action_bar_key(&mut app, KeyCode::Digit2);
        assert_eq!(highlight_state(&mut app).1, Visibility::Hidden);

        press_action_bar_key(&mut app, KeyCode::Digit4);
        assert_eq!(highlight_state(&mut app).1, Visibility::Visible);

        press_action_bar_key(&mut app, KeyCode::Digit3);
        assert_eq!(highlight_state(&mut app).1, Visibility::Hidden);

        press_action_bar_key(&mut app, KeyCode::Digit1);
        assert_eq!(highlight_state(&mut app).1, Visibility::Visible);

        app.world_mut().resource_mut::<InventoryWindowOpen>().0 = true;
        app.update();
        assert_eq!(highlight_state(&mut app).1, Visibility::Hidden);
        app.world_mut().resource_mut::<InventoryWindowOpen>().0 = false;
        app.update();
        assert_eq!(highlight_state(&mut app).1, Visibility::Visible);
    }

    fn press_action_bar_key(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(key);
        keyboard.clear();
    }

    fn highlight_test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(InventoryWindowOpen(false))
            .insert_resource(ForgeWindowOpen(false))
            .init_resource::<Inventory>()
            .init_resource::<ActionBar>()
            .init_resource::<EquippedTool>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(
                Update,
                (
                    select_action_bar_slot_from_number_keys,
                    clear_emptied_action_bar_slots,
                    sync_plot_target_highlight,
                )
                    .chain(),
            );
        app.world_mut().spawn((
            world_transform(Vec2::ZERO, TARGET_HIGHLIGHT_Z),
            Visibility::Hidden,
            PlotTargetHighlight,
        ));
        assign_item_to_action_bar(&mut app, 0, MaterialId::Hoe, 1);
        app
    }

    fn spawn_player_at(app: &mut App, player_position: Vec2, facing: Vec2) {
        app.world_mut().spawn((
            OverworldPlayer,
            Transform::from_translation(player_position.extend(5.0)),
            PlayerFacing { dir: facing },
        ));
    }

    fn highlight_state(app: &mut App) -> (Transform, Visibility) {
        let mut query = app
            .world_mut()
            .query_filtered::<(&Transform, &Visibility), With<PlotTargetHighlight>>();
        let (transform, visibility) = query.single(app.world());
        (*transform, *visibility)
    }
}
