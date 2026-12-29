use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::core::{GameState, OverworldPlayState, ToolEnergy};
use crate::input::{Action, ActionState};
use crate::items::{Inventory, MaterialId};
use crate::player::Loadout;
use crate::ui::eat_feedback::FoodEaten;
use crate::ui::forge_window::ForgeWindowOpen;
use crate::ui::inventory_window::{eat_food_from_inventory_slot, InventoryWindowOpen};

use super::ActionBar;

#[derive(SystemParam)]
pub(crate) struct ActionBarMeal<'w> {
    inventory: ResMut<'w, Inventory>,
    loadout: ResMut<'w, Loadout>,
    energy: ResMut<'w, ToolEnergy>,
    food_eaten: EventWriter<'w, FoodEaten>,
}

pub(crate) fn eat_selected_action_bar_food(
    keyboard: Res<ButtonInput<KeyCode>>,
    actions: Res<ActionState>,
    action_bar: Res<ActionBar>,
    menus: ActionBarMealMenus,
    mut meal: ActionBarMeal,
) {
    if !keyboard.just_pressed(KeyCode::Space)
        || !actions.just_pressed(Action::UseTool)
        || actions.just_pressed(Action::Cancel)
        || !menus.allow_eating()
    {
        return;
    }
    let Some((inventory_index, _)) = selected_action_bar_food(*action_bar, &meal.inventory) else {
        return;
    };
    eat_food_from_inventory_slot(
        &mut meal.inventory,
        inventory_index,
        &mut meal.loadout,
        Some(&mut meal.energy),
        &mut meal.food_eaten,
    );
}

#[derive(SystemParam)]
pub(crate) struct ActionBarMealMenus<'w> {
    game: Res<'w, State<GameState>>,
    play: Option<Res<'w, State<OverworldPlayState>>>,
    inventory: Res<'w, InventoryWindowOpen>,
    forge: Res<'w, ForgeWindowOpen>,
}

impl ActionBarMealMenus<'_> {
    fn allow_eating(&self) -> bool {
        *self.game.get() == GameState::Overworld
            && self
                .play
                .as_ref()
                .is_some_and(|play| *play.get() == OverworldPlayState::Running)
            && !self.inventory.0
            && !self.forge.0
    }
}

pub(super) fn selected_action_bar_food(
    action_bar: ActionBar,
    inventory: &Inventory,
) -> Option<(usize, MaterialId)> {
    let inventory_index = action_bar
        .held_inventory_slot(action_bar.selected_slot())
        .ok()??;
    let stack = inventory.slots.get(inventory_index)?;
    let material = stack.material?;
    if stack.count == 0 {
        return None;
    }
    (material.energy_restored_by_eating().is_some() || material.food_buff().is_some())
        .then_some((inventory_index, material))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{PlayerProfile, ProfileDirty};
    use crate::farming::action_bar::clear_emptied_action_bar_slots;
    use crate::farming::action_bar_persist::{restore_action_bar, save_changed_action_bar};
    use crate::farming::action_bar_position::ActionBarScreenEdge;
    use crate::farming::crops::{CropKind, PlotStage};
    use crate::farming::plots::{CropPlot, PlayerFacing};
    use crate::farming::tools::{EquippedTool, HomesteadTool};
    use crate::farming::use_tool::use_homestead_tool;
    use crate::input::action_state_after_pressing;
    use crate::overworld::layout::tile_center;
    use crate::overworld::movement::OverworldPlayer;

    #[test]
    fn space_with_bread_selected_eats_one_restores_energy_and_sends_food_eaten() {
        let mut app = meal_app(MaterialId::Bread, 2);
        let ready = PlotStage::Ready {
            crop: CropKind::Turnip,
        };
        set_plots(&mut app, ready);

        press_space(&mut app);

        assert_eq!(
            app.world().resource::<Inventory>().count(MaterialId::Bread),
            1
        );
        assert_eq!(app.world().resource::<ToolEnergy>().current, 70.0);
        assert_eq!(
            meals(&mut app),
            vec![FoodEaten {
                food: MaterialId::Bread
            }]
        );
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(1),
            Ok(Some(3))
        );
        assert_eq!(plot_stages(&mut app), vec![ready; 2]);
    }

    fn meal_app(material: MaterialId, count: u32) -> App {
        let mut inventory = Inventory::default();
        inventory.slots[3].material = Some(material);
        inventory.slots[3].count = count;
        if material != MaterialId::Bread {
            inventory.slots[5].material = Some(MaterialId::Bread);
            inventory.slots[5].count = 4;
        }
        let mut action_bar = ActionBar::default();
        action_bar.assign_held_inventory_slot(1, 3).unwrap();
        action_bar.select_slot(1).unwrap();
        let tool = match material {
            MaterialId::Hoe => HomesteadTool::Hoe,
            _ => HomesteadTool::Hand,
        };
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(inventory)
            .insert_resource(action_bar)
            .insert_resource(EquippedTool(tool))
            .insert_resource(State::new(GameState::Overworld))
            .insert_resource(State::new(OverworldPlayState::Running))
            .insert_resource(ToolEnergy {
                current: 50.0,
                max: 100.0,
            })
            .init_resource::<Loadout>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ActionState>()
            .init_resource::<InventoryWindowOpen>()
            .init_resource::<ForgeWindowOpen>()
            .init_resource::<ActionBarScreenEdge>()
            .init_resource::<PlayerProfile>()
            .init_resource::<ProfileDirty>()
            .add_event::<FoodEaten>()
            .add_systems(
                Update,
                (
                    use_homestead_tool,
                    eat_selected_action_bar_food,
                    clear_emptied_action_bar_slots,
                )
                    .chain(),
            )
            .add_systems(PostUpdate, save_changed_action_bar);
        app.world_mut().spawn((
            OverworldPlayer,
            Transform::from_translation(tile_center(6, 6).extend(0.0)),
            PlayerFacing::default(),
        ));
        for y in [5, 6] {
            app.world_mut().spawn(CropPlot {
                tile_x: 6,
                tile_y: y,
                stage: PlotStage::Soil,
            });
        }
        app.update();
        app
    }

    fn press_space(app: &mut App) {
        press(app, &[KeyCode::Space], &[]);
    }

    fn press(app: &mut App, keys: &[KeyCode], buttons: &[MouseButton]) {
        let mut keyboard = ButtonInput::<KeyCode>::default();
        for key in keys {
            keyboard.press(*key);
        }
        app.insert_resource(keyboard);
        app.insert_resource(action_state_after_pressing(keys, buttons));
        app.update();
    }

    fn meals(app: &mut App) -> Vec<FoodEaten> {
        app.world_mut()
            .resource_mut::<Events<FoodEaten>>()
            .drain()
            .collect()
    }

    fn set_plots(app: &mut App, stage: PlotStage) {
        let mut plots = app.world_mut().query::<&mut CropPlot>();
        for mut plot in plots.iter_mut(app.world_mut()) {
            plot.stage = stage;
        }
    }

    fn plot_stages(app: &mut App) -> Vec<PlotStage> {
        let mut plots = app.world_mut().query::<&CropPlot>();
        plots.iter(app.world()).map(|plot| plot.stage).collect()
    }

    #[test]
    fn space_with_a_tool_selected_uses_the_tool_without_eating() {
        let mut app = meal_app(MaterialId::Hoe, 1);

        press_space(&mut app);

        let inventory = app.world().resource::<Inventory>();
        assert_eq!(inventory.count(MaterialId::Bread), 4);
        assert_eq!(inventory.count(MaterialId::Hoe), 1);
        assert_eq!(
            app.world().resource::<ToolEnergy>().current,
            50.0 - HomesteadTool::Hoe.energy_cost()
        );
        assert!(meals(&mut app).is_empty());
        assert!(plot_stages(&mut app).contains(&PlotStage::Tilled { empty_nights: 0 }));
    }

    #[test]
    fn eating_the_last_food_clears_the_action_bar_slot_and_saves_it() {
        for food in [
            MaterialId::Bread,
            MaterialId::RoastTurnip,
            MaterialId::PotatoStew,
        ] {
            let mut app = meal_app(food, 1);
            let ready = PlotStage::Ready {
                crop: CropKind::Turnip,
            };
            set_plots(&mut app, ready);
            app.world_mut().resource_mut::<ProfileDirty>().0 = false;

            press_space(&mut app);

            let world = app.world();
            assert_eq!(world.resource::<Inventory>().slots[3].count, 0);
            assert_eq!(
                world.resource::<ActionBar>().held_inventory_slot(1),
                Ok(None)
            );
            let mut profile = world.resource::<PlayerProfile>().clone();
            profile.inventory = world.resource::<Inventory>().clone();
            assert_eq!(profile.action_bar.held_inventory_slots, [None; 8]);
            assert!(world.resource::<ProfileDirty>().0);
            assert_eq!(
                world.resource::<Loadout>().food_buff,
                food.food_buff().map(|_| food)
            );
            assert_eq!(plot_stages(&mut app), vec![ready; 2]);
            assert_eq!(meals(&mut app), vec![FoodEaten { food }]);

            let mut restored = ActionBar::default();
            restored.assign_held_inventory_slot(1, 3).unwrap();
            restore_action_bar(&profile, &mut restored, None);
            assert_eq!(restored.held_inventory_slot(1), Ok(None));

            press_space(&mut app);
            assert!(meals(&mut app).is_empty());
        }
    }

    #[test]
    fn space_does_not_eat_while_a_menu_blocks_the_homestead() {
        for block in [
            MealBlock::Inventory,
            MealBlock::Pause,
            MealBlock::Forge,
            MealBlock::Dungeon,
            MealBlock::EmptySlot,
            MealBlock::LeftClick,
        ] {
            let mut app = meal_app(MaterialId::Bread, 2);
            match block {
                MealBlock::Inventory => {
                    app.world_mut().resource_mut::<InventoryWindowOpen>().0 = true
                }
                MealBlock::Pause => {
                    app.insert_resource(State::new(OverworldPlayState::Paused));
                }
                MealBlock::Forge => app.world_mut().resource_mut::<ForgeWindowOpen>().0 = true,
                MealBlock::Dungeon => {
                    app.insert_resource(State::new(GameState::Dungeon));
                }
                MealBlock::EmptySlot => {
                    app.world_mut()
                        .resource_mut::<ActionBar>()
                        .clear_held_inventory_slot(1)
                        .unwrap();
                }
                MealBlock::LeftClick => {}
            }
            if matches!(block, MealBlock::LeftClick) {
                press(&mut app, &[], &[MouseButton::Left]);
            } else {
                press_space(&mut app);
            }

            assert_eq!(
                app.world().resource::<Inventory>().count(MaterialId::Bread),
                2
            );
            assert_eq!(app.world().resource::<ToolEnergy>().current, 50.0);
            assert!(meals(&mut app).is_empty());
        }
    }

    enum MealBlock {
        Inventory,
        Pause,
        Forge,
        Dungeon,
        EmptySlot,
        LeftClick,
    }
}
