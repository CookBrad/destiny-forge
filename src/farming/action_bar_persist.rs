use bevy::prelude::*;

use crate::core::{PlayerProfile, ProfileDirty, SavedActionBar};

use super::action_bar::{ActionBar, ACTION_BAR_SLOT_COUNT};
use super::select_action_bar_slot::homestead_tool_for_held_stack;
use super::tools::{EquippedTool, HomesteadTool};

pub(super) fn load_saved_action_bar(
    profile: Option<Res<PlayerProfile>>,
    mut action_bar: ResMut<ActionBar>,
    mut equipped_tool: ResMut<EquippedTool>,
) {
    if let Some(profile) = profile {
        restore_action_bar(&profile, &mut action_bar, Some(&mut equipped_tool));
    }
}

pub(crate) fn restore_action_bar(
    profile: &PlayerProfile,
    action_bar: &mut ActionBar,
    equipped_tool: Option<&mut EquippedTool>,
) {
    let mut restored = ActionBar::default();
    for slot_index in 0..ACTION_BAR_SLOT_COUNT {
        restore_action_bar_slot(profile, &mut restored, slot_index);
    }
    let _ = restored.select_slot(profile.action_bar.selected_slot);
    if *action_bar != restored {
        *action_bar = restored;
    }
    if let Some(equipped_tool) = equipped_tool {
        restore_equipped_tool(profile, restored, equipped_tool);
    }
}

fn restore_action_bar_slot(profile: &PlayerProfile, action_bar: &mut ActionBar, slot_index: usize) {
    let Some(inventory_index) = profile.action_bar.held_inventory_slots[slot_index] else {
        return;
    };
    let Some(stack) = profile.inventory.slots.get(inventory_index) else {
        return;
    };
    if stack.material.is_none() || stack.count == 0 {
        return;
    }
    let _ = action_bar.assign_held_inventory_slot(slot_index, inventory_index);
}

fn restore_equipped_tool(
    profile: &PlayerProfile,
    action_bar: ActionBar,
    equipped_tool: &mut EquippedTool,
) {
    let tool = if profile.action_bar == SavedActionBar::default() {
        EquippedTool::default().0
    } else {
        homestead_tool_for_held_stack(&action_bar, &profile.inventory, action_bar.selected_slot())
            .unwrap_or(HomesteadTool::Hand)
    };
    if equipped_tool.0 != tool {
        equipped_tool.0 = tool;
    }
}

pub(super) fn save_changed_action_bar(
    action_bar: Res<ActionBar>,
    profile: Option<ResMut<PlayerProfile>>,
    profile_dirty: Option<ResMut<ProfileDirty>>,
) {
    let (Some(mut profile), Some(mut profile_dirty)) = (profile, profile_dirty) else {
        return;
    };
    if capture_action_bar(*action_bar, &mut profile) {
        profile_dirty.mark();
    }
}

pub(crate) fn capture_action_bar(action_bar: ActionBar, profile: &mut PlayerProfile) -> bool {
    let saved = action_bar.to_saved();
    if profile.action_bar == saved {
        return false;
    }
    profile.action_bar = saved;
    true
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    use super::{load_saved_action_bar, save_changed_action_bar};
    use crate::core::{PlayerProfile, ProfileDirty, SavedActionBar};
    use crate::farming::action_bar::clear_emptied_action_bar_slots;
    use crate::farming::tools::{EquippedTool, HomesteadTool};
    use crate::farming::ActionBar;
    use crate::items::Inventory;

    #[test]
    fn loading_a_profile_restores_its_action_bar_and_selected_tool() {
        let mut profile = PlayerProfile::default();
        profile.action_bar = SavedActionBar {
            selected_slot: 7,
            held_inventory_slots: [Some(0), None, Some(3), None, None, None, None, Some(1)],
        };
        let mut app = persistence_app(profile.clone());
        app.update();
        app.update();

        let action_bar = app.world().resource::<ActionBar>();
        assert_eq!(action_bar.to_saved(), profile.action_bar);
        assert_eq!(
            app.world().resource::<EquippedTool>().0,
            HomesteadTool::WateringCan
        );
        assert!(!app.world().resource::<ProfileDirty>().0);
    }

    #[test]
    fn loading_a_new_profile_leaves_the_action_bar_empty() {
        let mut app = persistence_app(PlayerProfile::default());
        app.update();

        assert_eq!(
            app.world().resource::<ActionBar>().to_saved(),
            SavedActionBar::default()
        );
        assert_eq!(app.world().resource::<EquippedTool>().0, HomesteadTool::Hoe);
        assert!(!app.world().resource::<ProfileDirty>().0);
    }

    #[test]
    fn loading_clears_action_bar_slots_whose_inventory_items_are_missing() {
        let mut profile = PlayerProfile::default();
        profile.inventory.slots[4].count = 0;
        profile.action_bar = SavedActionBar {
            selected_slot: 8,
            held_inventory_slots: [Some(0), Some(10), Some(4), Some(32), None, None, None, None],
        };
        let mut app = persistence_app(profile);
        app.update();

        assert_eq!(
            app.world().resource::<ActionBar>().to_saved(),
            SavedActionBar {
                selected_slot: 0,
                held_inventory_slots: [Some(0), None, None, None, None, None, None, None],
            }
        );
        assert_eq!(
            app.world().resource::<PlayerProfile>().action_bar,
            app.world().resource::<ActionBar>().to_saved()
        );
        assert!(app.world().resource::<ProfileDirty>().0);
    }

    #[test]
    fn changing_and_emptying_action_bar_slots_marks_the_profile_for_saving() {
        let mut app = persistence_app(PlayerProfile::default());
        app.update();
        {
            let mut action_bar = app.world_mut().resource_mut::<ActionBar>();
            action_bar.assign_held_inventory_slot(2, 3).unwrap();
            action_bar.select_slot(2).unwrap();
        }
        app.update();

        let expected = SavedActionBar {
            selected_slot: 2,
            held_inventory_slots: [None, None, Some(3), None, None, None, None, None],
        };
        assert_eq!(app.world().resource::<PlayerProfile>().action_bar, expected);
        assert!(app.world().resource::<ProfileDirty>().0);

        app.world_mut().resource_mut::<ProfileDirty>().0 = false;
        app.update();
        assert!(!app.world().resource::<ProfileDirty>().0);

        app.world_mut().resource_mut::<Inventory>().slots[3].count = 0;
        app.update();
        assert_eq!(
            app.world().resource::<PlayerProfile>().action_bar,
            SavedActionBar {
                selected_slot: 2,
                ..Default::default()
            }
        );
        assert!(app.world().resource::<ProfileDirty>().0);
    }

    #[test]
    fn changing_the_action_bar_without_a_profile_keeps_the_runtime_bar() {
        let mut app = App::new();
        app.init_resource::<ActionBar>()
            .init_resource::<EquippedTool>()
            .add_systems(Startup, load_saved_action_bar)
            .add_systems(PostUpdate, save_changed_action_bar);
        app.world_mut()
            .resource_mut::<ActionBar>()
            .assign_held_inventory_slot(1, 0)
            .unwrap();
        app.update();

        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(1),
            Ok(Some(0))
        );
    }

    fn persistence_app(profile: PlayerProfile) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(profile.inventory.clone())
            .insert_resource(profile)
            .init_resource::<ActionBar>()
            .init_resource::<EquippedTool>()
            .init_resource::<ProfileDirty>()
            .add_systems(Startup, load_saved_action_bar)
            .add_systems(Update, clear_emptied_action_bar_slots)
            .add_systems(PostUpdate, save_changed_action_bar);
        app
    }
}
