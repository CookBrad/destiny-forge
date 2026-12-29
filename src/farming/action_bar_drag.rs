use bevy::prelude::*;
use bevy::ui::widget::ImageNode;
use bevy::window::PrimaryWindow;

use crate::input::{Action, ActionState};
use crate::items::{Inventory, MaterialId};
use crate::ui::inventory_window::{inventory_panel_contains, material_visual, InventorySlot};

use super::action_bar::{ActionBar, ActionBarHeldSlotOutOfRange, ACTION_BAR_SLOT_COUNT};
use super::action_bar_position::ActionBarScreenEdge;

const GHOST_SIZE: f32 = 40.0;
const PAINTED_GHOST_SIZE: f32 = 48.0;
const GHOST_LAYER: i32 = 400;
const FRAME_WIDTH: f32 = 538.0;
const FRAME_HEIGHT: f32 = 78.0;
const SLOT_SIZE: f32 = 54.0;
const SLOT_ORIGIN_LEFT: f32 = 32.0;
const SLOT_ORIGIN_TOP: f32 = 12.0;
const SLOT_STRIDE: f32 = 60.0;
const BAR_EDGE_MARGIN: f32 = 14.0;

#[derive(Resource, Default)]
pub(super) struct ActionBarDrag {
    pub from_inventory_slot: Option<usize>,
    pub from_action_bar_slot: Option<usize>,
    pub ghost: Option<Entity>,
}

#[derive(Component)]
pub(super) struct ActionBarDragGhost;

pub(super) fn start_action_bar_drag(
    actions: Res<ActionState>,
    inventory: Res<Inventory>,
    action_bar: Res<ActionBar>,
    mut drag: ResMut<ActionBarDrag>,
    slots: Query<(&InventorySlot, &Interaction), With<Button>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    screen_edge: Res<ActionBarScreenEdge>,
) {
    if drag_is_active(&drag) || !actions.just_pressed(Action::PrimaryButton) {
        return;
    }
    if let Some(inventory_index) = pressed_drag_source(&inventory, &slots) {
        drag.from_inventory_slot = Some(inventory_index);
        return;
    }
    let Some(slot_index) = action_bar_slot_under_cursor(&windows, *screen_edge) else {
        return;
    };
    if !action_bar_slot_holds_an_item(&action_bar, &inventory, slot_index) {
        return;
    }
    drag.from_action_bar_slot = Some(slot_index);
}

fn drag_is_active(drag: &ActionBarDrag) -> bool {
    drag.from_inventory_slot.is_some() || drag.from_action_bar_slot.is_some()
}

fn pressed_drag_source(
    inventory: &Inventory,
    slots: &Query<(&InventorySlot, &Interaction), With<Button>>,
) -> Option<usize> {
    slots
        .iter()
        .find_map(|(slot, interaction)| drag_source_from_slot(inventory, slot.index, interaction))
}

fn drag_source_from_slot(
    inventory: &Inventory,
    inventory_index: usize,
    interaction: &Interaction,
) -> Option<usize> {
    if *interaction != Interaction::Pressed {
        return None;
    }
    let stack = inventory.slots.get(inventory_index)?;
    if stack.material.is_some() && stack.count > 0 {
        Some(inventory_index)
    } else {
        None
    }
}

fn action_bar_slot_holds_an_item(
    action_bar: &ActionBar,
    inventory: &Inventory,
    slot_index: usize,
) -> bool {
    let Ok(Some(inventory_index)) = action_bar.held_inventory_slot(slot_index) else {
        return false;
    };
    let Some(stack) = inventory.slots.get(inventory_index) else {
        return false;
    };
    stack.material.is_some() && stack.count > 0
}

pub(super) fn update_action_bar_drag_ghost(
    mut commands: Commands,
    mut drag: ResMut<ActionBarDrag>,
    inventory: Res<Inventory>,
    action_bar: Res<ActionBar>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut ghosts: Query<&mut Node, With<ActionBarDragGhost>>,
    icons: Option<Res<crate::ui::item_icons::ItemIcons>>,
) {
    let Some(inventory_index) = dragged_inventory_slot(&drag, &action_bar) else {
        return;
    };
    let Some(cursor) = primary_cursor(&windows) else {
        return;
    };
    let Some(material) = dragged_material(&inventory, inventory_index) else {
        return;
    };
    let painted = icons
        .as_deref()
        .and_then(|icons| icons.for_material(material))
        .cloned();
    let previous = drag.ghost;
    place_action_bar_drag_ghost(
        &mut commands,
        &mut drag,
        &mut ghosts,
        material,
        painted,
        cursor,
    );
    if previous != drag.ghost {
        if let Some(ghost) = drag.ghost {
            commands
                .entity(ghost)
                .insert(crate::ui::ItemIconSource::Drag(inventory_index));
        }
    }
}

fn dragged_inventory_slot(drag: &ActionBarDrag, action_bar: &ActionBar) -> Option<usize> {
    if let Some(inventory_index) = drag.from_inventory_slot {
        return Some(inventory_index);
    }
    let slot_index = drag.from_action_bar_slot?;
    action_bar.held_inventory_slot(slot_index).ok()?
}

fn primary_cursor(windows: &Query<&Window, With<PrimaryWindow>>) -> Option<Vec2> {
    windows.iter().next()?.cursor_position()
}

fn dragged_material(inventory: &Inventory, inventory_index: usize) -> Option<MaterialId> {
    let stack = inventory.slots.get(inventory_index)?;
    stack.material.filter(|_| stack.count > 0)
}

fn place_action_bar_drag_ghost(
    commands: &mut Commands,
    drag: &mut ActionBarDrag,
    ghosts: &mut Query<&mut Node, With<ActionBarDragGhost>>,
    material: MaterialId,
    painted: Option<ImageNode>,
    cursor: Vec2,
) {
    let origin = cursor - Vec2::splat(ghost_size(&painted) * 0.5);
    if let Some(ghost) = drag.ghost {
        if let Ok(mut node) = ghosts.get_mut(ghost) {
            node.left = Val::Px(origin.x);
            node.top = Val::Px(origin.y);
            return;
        }
    }
    drag.ghost = Some(spawn_action_bar_drag_ghost(
        commands, material, painted, origin,
    ));
}

fn ghost_size(painted: &Option<ImageNode>) -> f32 {
    if painted.is_some() {
        PAINTED_GHOST_SIZE
    } else {
        GHOST_SIZE
    }
}

fn spawn_action_bar_drag_ghost(
    commands: &mut Commands,
    material: MaterialId,
    painted: Option<ImageNode>,
    origin: Vec2,
) -> Entity {
    let (color, label) = material_visual(material);
    let mut ghost = commands.spawn((
        ActionBarDragGhost,
        ghost_node(origin, ghost_size(&painted)),
        GlobalZIndex(GHOST_LAYER),
    ));
    if let Some(icon) = painted {
        ghost.insert(icon);
        return ghost.id();
    }
    ghost.insert(BackgroundColor(color)).with_children(|ghost| {
        ghost.spawn((
            Text::new(label),
            TextFont {
                font_size: 11.0,
                ..default()
            },
            TextColor(Color::srgb(0.95, 0.95, 0.98)),
        ));
    });
    ghost.id()
}

fn ghost_node(origin: Vec2, size: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(origin.x),
        top: Val::Px(origin.y),
        width: Val::Px(size),
        height: Val::Px(size),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

pub(super) fn release_action_bar_drag(
    actions: Res<ActionState>,
    mut action_bar: ResMut<ActionBar>,
    mut inventory: ResMut<Inventory>,
    mut commands: Commands,
    mut drag: ResMut<ActionBarDrag>,
    windows: Query<&Window, With<PrimaryWindow>>,
    screen_edge: Res<ActionBarScreenEdge>,
) {
    if !actions.just_released(Action::PrimaryButton) {
        return;
    }
    if !drag_is_active(&drag) {
        return;
    }
    if let Some(target_slot) = action_bar_slot_under_cursor(&windows, *screen_edge) {
        apply_drop_on_action_bar_slot(&mut action_bar, &mut inventory, &drag, target_slot);
    } else {
        remove_action_bar_item_dropped_on_inventory(&windows, &drag, &mut action_bar);
    }
    drag.from_inventory_slot = None;
    drag.from_action_bar_slot = None;
    despawn_action_bar_drag_ghost(&mut commands, &mut drag);
}

fn remove_action_bar_item_dropped_on_inventory(
    windows: &Query<&Window, With<PrimaryWindow>>,
    drag: &ActionBarDrag,
    action_bar: &mut ResMut<ActionBar>,
) {
    let Some(source_slot) = drag.from_action_bar_slot else {
        return;
    };
    let Some(window) = windows.iter().next() else {
        return;
    };
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if inventory_panel_contains(window, cursor) {
        let _ = action_bar.clear_held_inventory_slot(source_slot);
    }
}

fn apply_drop_on_action_bar_slot(
    action_bar: &mut ActionBar,
    inventory: &mut Inventory,
    drag: &ActionBarDrag,
    target_slot: usize,
) {
    if let Some(source_slot) = drag.from_action_bar_slot {
        swap_action_bar_slots(action_bar, source_slot, target_slot);
        return;
    }
    let Some(source_inventory_slot) = drag.from_inventory_slot else {
        return;
    };
    drop_inventory_slot_on_action_bar(action_bar, inventory, source_inventory_slot, target_slot);
}

fn swap_action_bar_slots(action_bar: &mut ActionBar, source_slot: usize, target_slot: usize) {
    if source_slot == target_slot {
        return;
    }
    match action_bar.swap_held_inventory_slots(source_slot, target_slot) {
        Ok(()) => {}
        Err(ActionBarHeldSlotOutOfRange) => {}
    }
}

fn drop_inventory_slot_on_action_bar(
    action_bar: &mut ActionBar,
    inventory: &mut Inventory,
    source_inventory_slot: usize,
    target_slot: usize,
) {
    let Ok(target_held) = action_bar.held_inventory_slot(target_slot) else {
        return;
    };
    let Some(target_inventory_slot) = target_held else {
        match action_bar.assign_held_inventory_slot(target_slot, source_inventory_slot) {
            Ok(()) => {}
            Err(ActionBarHeldSlotOutOfRange) => {}
        }
        return;
    };
    if target_inventory_slot == source_inventory_slot {
        return;
    }
    if let Some(source_bar_slot) =
        action_bar.action_bar_slot_holding_inventory_slot(source_inventory_slot)
    {
        swap_action_bar_slots(action_bar, source_bar_slot, target_slot);
        return;
    }
    swap_inventory_stacks(inventory, source_inventory_slot, target_inventory_slot);
}

fn swap_inventory_stacks(inventory: &mut Inventory, first: usize, second: usize) {
    if first >= inventory.slots.len() || second >= inventory.slots.len() || first == second {
        return;
    }
    inventory.slots.swap(first, second);
}

pub(super) fn action_bar_slot_under_cursor(
    windows: &Query<&Window, With<PrimaryWindow>>,
    screen_edge: ActionBarScreenEdge,
) -> Option<usize> {
    let window = windows.iter().next()?;
    let cursor = window.cursor_position()?;
    action_bar_slot_at_cursor(cursor, window.width(), window.height(), screen_edge)
}

fn action_bar_slot_at_cursor(
    cursor: Vec2,
    window_width: f32,
    window_height: f32,
    screen_edge: ActionBarScreenEdge,
) -> Option<usize> {
    if !cursor.x.is_finite()
        || !cursor.y.is_finite()
        || !window_width.is_finite()
        || !window_height.is_finite()
    {
        return None;
    }
    let frame_left = (window_width - FRAME_WIDTH) * 0.5;
    let slot_top = action_bar_slot_top(window_height, screen_edge);
    if cursor.y < slot_top || cursor.y >= slot_top + SLOT_SIZE {
        return None;
    }
    for index in 0..ACTION_BAR_SLOT_COUNT {
        let slot_left = frame_left + SLOT_ORIGIN_LEFT + index as f32 * SLOT_STRIDE;
        if cursor.x >= slot_left && cursor.x < slot_left + SLOT_SIZE {
            return Some(index);
        }
    }
    None
}

fn action_bar_slot_top(window_height: f32, screen_edge: ActionBarScreenEdge) -> f32 {
    match screen_edge {
        ActionBarScreenEdge::Bottom => {
            window_height - BAR_EDGE_MARGIN - FRAME_HEIGHT + SLOT_ORIGIN_TOP
        }
        ActionBarScreenEdge::Top => BAR_EDGE_MARGIN + SLOT_ORIGIN_TOP,
    }
}

fn despawn_action_bar_drag_ghost(commands: &mut Commands, drag: &mut ActionBarDrag) {
    if let Some(entity) = drag.ghost.take() {
        commands.entity(entity).try_despawn_recursive();
    }
}

pub(super) fn clear_action_bar_drag(mut commands: Commands, mut drag: ResMut<ActionBarDrag>) {
    drag.from_inventory_slot = None;
    drag.from_action_bar_slot = None;
    despawn_action_bar_drag_ghost(&mut commands, &mut drag);
}

#[cfg(test)]
mod tests {
    use bevy::input::mouse::MouseButton;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;
    use bevy::window::{PrimaryWindow, WindowResolution};

    use crate::core::GameState;
    use crate::farming::ActionBar;
    use crate::input::{action_state_after_pressing, ActionState, InputMap};
    use crate::items::{Inventory, MaterialId};
    use crate::ui::inventory_window::{inventory_closed, InventorySlot, InventoryWindowOpen};

    use super::{
        action_bar_slot_at_cursor, clear_action_bar_drag, drag_source_from_slot,
        drop_inventory_slot_on_action_bar, release_action_bar_drag, start_action_bar_drag,
        update_action_bar_drag_ghost, ActionBarDrag, ActionBarDragGhost, BAR_EDGE_MARGIN,
        FRAME_HEIGHT, FRAME_WIDTH, GHOST_SIZE, PAINTED_GHOST_SIZE, SLOT_ORIGIN_LEFT,
        SLOT_ORIGIN_TOP, SLOT_SIZE, SLOT_STRIDE,
    };
    use crate::farming::action_bar_position::ActionBarScreenEdge;

    #[test]
    fn pressing_primary_button_on_a_hoe_starts_a_drag_from_that_slot() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(3)
        );
    }

    #[test]
    fn pressing_primary_button_on_turnip_seed_starts_a_drag_from_that_slot() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 0, MaterialId::TurnipSeed, 8);
        spawn_pressed_slot(&mut app, 0);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(0)
        );
    }

    #[test]
    fn the_drag_ghost_is_centered_on_the_cursor() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        assert_eq!(
            ghost_origin(&mut app),
            Some(ghost_origin_for(Vec2::new(100.0, 80.0)))
        );
    }

    #[test]
    fn moving_the_cursor_moves_the_drag_ghost() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        let window = spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        release_primary(&mut app);
        set_cursor(&mut app, window, Some(Vec2::new(300.0, 200.0)));
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(3)
        );
        assert_eq!(
            ghost_origin(&mut app),
            Some(ghost_origin_for(Vec2::new(300.0, 200.0)))
        );
    }

    #[test]
    fn pressing_an_empty_inventory_slot_does_not_start_a_drag() {
        let mut app = app_with_open_inventory();
        spawn_pressed_slot(&mut app, 5);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
    }

    #[test]
    fn pressing_a_slot_with_count_zero_does_not_start_a_drag() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 2, MaterialId::Potato, 0);
        spawn_pressed_slot(&mut app, 2);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
    }

    #[test]
    fn pressing_an_occupied_hovered_slot_does_not_start_a_drag() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_slot(&mut app, 3, Interaction::Hovered);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
    }

    #[test]
    fn pressing_an_occupied_slot_with_no_interaction_does_not_start_a_drag() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_slot(&mut app, 3, Interaction::None);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
    }

    #[test]
    fn a_slot_index_past_the_inventory_returns_none_without_panicking() {
        let inventory = Inventory::default();
        assert_eq!(
            drag_source_from_slot(&inventory, inventory.slots.len(), &Interaction::Pressed),
            None
        );
        assert_eq!(
            drag_source_from_slot(&inventory, usize::MAX, &Interaction::Pressed),
            None
        );
    }

    #[test]
    fn a_second_press_on_another_slot_keeps_the_original_drag() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        put_stack(&mut app, 0, MaterialId::TurnipSeed, 8);
        spawn_pressed_slot(&mut app, 3);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(3)
        );
        release_primary(&mut app);
        spawn_pressed_slot(&mut app, 0);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(3)
        );
    }

    #[test]
    fn emptying_a_stack_mid_drag_leaves_the_ghost_in_place() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        assert_eq!(
            ghost_origin(&mut app),
            Some(ghost_origin_for(Vec2::new(100.0, 80.0)))
        );
        release_primary(&mut app);
        put_stack(&mut app, 3, MaterialId::Hoe, 0);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(3)
        );
        assert_eq!(
            ghost_origin(&mut app),
            Some(ghost_origin_for(Vec2::new(100.0, 80.0)))
        );
        assert_eq!(ghost_count(&mut app), 1);
    }

    #[test]
    fn a_missing_cursor_leaves_the_ghost_at_its_last_position() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        let window = spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        release_primary(&mut app);
        set_cursor(&mut app, window, None);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(3)
        );
        assert_eq!(
            ghost_origin(&mut app),
            Some(ghost_origin_for(Vec2::new(100.0, 80.0)))
        );
    }

    #[test]
    fn closing_the_inventory_clears_an_in_progress_drag_and_despawns_the_ghost() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        assert!(app.world().resource::<ActionBarDrag>().ghost.is_some());
        app.world_mut().resource_mut::<InventoryWindowOpen>().0 = false;
        release_primary(&mut app);
        app.update();
        let drag = app.world().resource::<ActionBarDrag>();
        assert_eq!(drag.from_inventory_slot, None);
        assert_eq!(drag.ghost, None);
        assert_eq!(ghost_count(&mut app), 0);
    }

    #[test]
    fn leaving_the_overworld_clears_an_in_progress_drag_and_despawns_the_ghost() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<GameState>()
            .init_resource::<ActionBarDrag>()
            .init_resource::<ActionBar>()
            .init_resource::<ActionBarScreenEdge>()
            .init_resource::<Inventory>()
            .insert_resource(InventoryWindowOpen(true))
            .insert_resource(action_state_after_pressing(&[], &[]))
            .add_systems(
                Update,
                (
                    start_action_bar_drag,
                    update_action_bar_drag_ghost.after(start_action_bar_drag),
                )
                    .run_if(in_state(GameState::Overworld)),
            )
            .add_systems(OnExit(GameState::Overworld), clear_action_bar_drag);
        enter_state(&mut app, GameState::Overworld);
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        assert!(app.world().resource::<ActionBarDrag>().ghost.is_some());
        release_primary(&mut app);
        enter_state(&mut app, GameState::Title);
        let drag = app.world().resource::<ActionBarDrag>();
        assert_eq!(drag.from_inventory_slot, None);
        assert_eq!(drag.ghost, None);
        assert_eq!(ghost_count(&mut app), 0);
    }

    #[test]
    fn a_missing_primary_window_does_not_panic_during_a_drag() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            Some(3)
        );
        assert_eq!(app.world().resource::<ActionBarDrag>().ghost, None);
        assert_eq!(ghost_count(&mut app), 0);
    }

    #[test]
    fn drag_systems_do_not_panic_when_no_inventory_slot_entities_exist() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
    }

    #[test]
    fn releasing_over_slot_zero_assigns_the_dragged_inventory_index() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::TurnipSeed, 4);
        let window = start_drag(&mut app, 3, slot_center(0));
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(0),
            Ok(Some(3))
        );
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
        assert_eq!(ghost_count(&mut app), 0);
        let _ = window;
    }

    #[test]
    fn a_seed_can_drop_in_slot_zero_and_a_hoe_can_drop_in_slot_seven() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 1, MaterialId::TurnipSeed, 8);
        let window = start_drag(&mut app, 1, slot_center(0));
        just_release_primary(&mut app);
        app.update();
        clear_slot_interactions(&mut app);
        put_stack(&mut app, 10, MaterialId::Hoe, 1);
        set_cursor(&mut app, window, Some(slot_center(7)));
        spawn_pressed_slot(&mut app, 10);
        press_primary(&mut app);
        app.update();
        set_cursor(&mut app, window, Some(slot_center(7)));
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(0),
            Ok(Some(1))
        );
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(7),
            Ok(Some(10))
        );
    }

    #[test]
    fn releasing_an_inventory_drag_over_a_filled_slot_swaps_the_two_stacks() {
        let mut app = app_with_open_inventory();
        app.world_mut()
            .resource_mut::<ActionBar>()
            .assign_held_inventory_slot(0, 5)
            .expect("valid assignment");
        put_stack(&mut app, 5, MaterialId::WateringCan, 1);
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        start_drag(&mut app, 3, slot_center(0));
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(0),
            Ok(Some(5))
        );
        let inventory = app.world().resource::<Inventory>();
        assert_eq!(inventory.slots[5].material, Some(MaterialId::Hoe));
        assert_eq!(inventory.slots[3].material, Some(MaterialId::WateringCan));
    }

    #[test]
    fn dragging_from_one_bar_slot_onto_another_swaps_the_two_bar_slots() {
        let mut app = app_with_open_inventory();
        {
            let mut action_bar = app.world_mut().resource_mut::<ActionBar>();
            action_bar
                .assign_held_inventory_slot(0, 1)
                .expect("valid assignment");
            action_bar
                .assign_held_inventory_slot(2, 4)
                .expect("valid assignment");
        }
        put_stack(&mut app, 1, MaterialId::Hoe, 1);
        put_stack(&mut app, 4, MaterialId::WateringCan, 1);
        let window = spawn_primary_window(&mut app, slot_center(0));
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_action_bar_slot,
            Some(0)
        );
        set_cursor(&mut app, window, Some(slot_center(2)));
        just_release_primary(&mut app);
        app.update();
        let action_bar = app.world().resource::<ActionBar>();
        assert_eq!(action_bar.held_inventory_slot(0), Ok(Some(4)));
        assert_eq!(action_bar.held_inventory_slot(2), Ok(Some(1)));
    }

    #[test]
    fn dragging_a_bar_item_to_an_empty_bar_slot_moves_and_saves_it() {
        let mut app = app_with_two_bar_items();
        drag_first_bar_item_to(&mut app, Some(slot_center(7)));

        assert_eq!(saved_bar_slots(&app), [None, None, Some(1), None, None, None, None, Some(0)]);
        assert!(app.world().resource::<crate::core::ProfileDirty>().0);
        assert_eq!(
            app.world().resource::<Inventory>(),
            &app.world().resource::<crate::core::PlayerProfile>().inventory
        );
    }

    #[test]
    fn dragging_a_bar_item_onto_any_part_of_the_inventory_panel_removes_and_saves_only_that_assignment(
    ) {
        for cursor in [
            Vec2::new(20.0, 105.0),
            Vec2::new(250.0, 360.0),
            Vec2::new(516.0, 614.0),
        ] {
            let mut app = app_with_two_bar_items();
            let inventory_before = app.world().resource::<Inventory>().clone();
            drag_first_bar_item_to(&mut app, Some(cursor));

            assert_eq!(saved_bar_slots(&app), [None, None, Some(1), None, None, None, None, None]);
            assert_eq!(app.world().resource::<Inventory>(), &inventory_before);
            assert!(app.world().resource::<crate::core::ProfileDirty>().0);
            assert_eq!(ghost_count(&mut app), 0);
        }
    }

    #[test]
    fn dragging_a_bar_item_outside_the_bar_and_inventory_keeps_its_origin() {
        for cursor in [
            Some(Vec2::new(19.0, 360.0)),
            Some(Vec2::new(517.0, 360.0)),
            Some(Vec2::new(250.0, 104.0)),
            Some(Vec2::new(250.0, 615.0)),
            Some(Vec2::new(1200.0, 300.0)),
            None,
        ] {
            let mut app = app_with_two_bar_items();
            let inventory_before = app.world().resource::<Inventory>().clone();
            drag_first_bar_item_to(&mut app, cursor);

            assert_eq!(
                saved_bar_slots(&app),
                [Some(0), None, Some(1), None, None, None, None, None]
            );
            assert_eq!(app.world().resource::<Inventory>(), &inventory_before);
            assert!(!app.world().resource::<crate::core::ProfileDirty>().0);
        }
    }

    #[test]
    fn swapping_bar_items_by_dragging_saves_both_assignments() {
        let mut app = app_with_two_bar_items();
        drag_first_bar_item_to(&mut app, Some(slot_center(2)));

        assert_eq!(saved_bar_slots(&app), [Some(1), None, Some(0), None, None, None, None, None]);
        assert!(app.world().resource::<crate::core::ProfileDirty>().0);
    }

    #[test]
    fn releasing_an_inventory_drag_over_the_inventory_keeps_action_bar_items() {
        let mut app = app_with_two_bar_items();
        start_drag(&mut app, 3, Vec2::new(250.0, 360.0));
        just_release_primary(&mut app);
        app.update();

        assert_eq!(saved_bar_slots(&app), [Some(0), None, Some(1), None, None, None, None, None]);
    }

    fn app_with_two_bar_items() -> App {
        let mut app = app_with_open_inventory();
        let mut profile = crate::core::PlayerProfile::default();
        profile.action_bar.held_inventory_slots[0] = Some(0);
        profile.action_bar.held_inventory_slots[2] = Some(1);
        {
            let mut action_bar = app.world_mut().resource_mut::<ActionBar>();
            action_bar.assign_held_inventory_slot(0, 0).unwrap();
            action_bar.assign_held_inventory_slot(2, 1).unwrap();
        }
        app.insert_resource(profile.inventory.clone())
            .insert_resource(profile)
            .init_resource::<crate::core::ProfileDirty>()
            .add_systems(
                PostUpdate,
                crate::farming::action_bar_persist::save_changed_action_bar,
            );
        app
    }

    fn drag_first_bar_item_to(app: &mut App, cursor: Option<Vec2>) {
        let window = spawn_primary_window(app, slot_center(0));
        press_primary(app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_action_bar_slot,
            Some(0)
        );
        set_cursor(app, window, cursor);
        app.world_mut()
            .insert_resource(action_state_after_pressing(&[], &[MouseButton::Left]));
        just_release_primary(app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_action_bar_slot,
            None
        );
    }

    fn saved_bar_slots(app: &App) -> [Option<usize>; 8] {
        app.world()
            .resource::<crate::core::PlayerProfile>()
            .action_bar
            .held_inventory_slots
    }

    #[test]
    fn dropping_an_inventory_slot_already_on_the_bar_swaps_bar_assignments_and_leaves_inventory_unchanged(
    ) {
        let mut action_bar = ActionBar::default();
        action_bar
            .assign_held_inventory_slot(0, 1)
            .expect("valid assignment");
        action_bar
            .assign_held_inventory_slot(2, 4)
            .expect("valid assignment");
        let mut inventory = Inventory::default();
        inventory.slots[1].material = Some(MaterialId::Hoe);
        inventory.slots[1].count = 1;
        inventory.slots[4].material = Some(MaterialId::WateringCan);
        inventory.slots[4].count = 1;
        let inventory_before = inventory.clone();

        drop_inventory_slot_on_action_bar(&mut action_bar, &mut inventory, 1, 2);

        assert_eq!(action_bar.held_inventory_slot(0), Ok(Some(4)));
        assert_eq!(action_bar.held_inventory_slot(2), Ok(Some(1)));
        assert_eq!(inventory, inventory_before);
    }

    #[test]
    fn dropping_an_inventory_slot_onto_the_bar_slot_that_already_holds_it_changes_nothing() {
        let mut action_bar = ActionBar::default();
        action_bar
            .assign_held_inventory_slot(0, 3)
            .expect("valid assignment");
        let mut inventory = Inventory::default();
        inventory.slots[3].material = Some(MaterialId::Hoe);
        inventory.slots[3].count = 1;
        let action_bar_before = action_bar;
        let inventory_before = inventory.clone();

        drop_inventory_slot_on_action_bar(&mut action_bar, &mut inventory, 3, 0);

        assert_eq!(action_bar, action_bar_before);
        assert_eq!(inventory, inventory_before);
    }

    #[test]
    fn pressing_an_empty_bar_slot_starts_no_bar_drag() {
        let mut app = app_with_open_inventory();
        spawn_primary_window(&mut app, slot_center(1));
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_action_bar_slot,
            None
        );
    }

    #[test]
    fn pressing_a_bar_slot_that_points_at_an_empty_stack_starts_no_bar_drag() {
        let mut app = app_with_open_inventory();
        app.world_mut()
            .resource_mut::<ActionBar>()
            .assign_held_inventory_slot(1, 6)
            .expect("valid assignment");
        spawn_primary_window(&mut app, slot_center(1));
        press_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_action_bar_slot,
            None
        );
    }

    #[test]
    fn releasing_off_the_bar_cancels_the_drag_and_leaves_the_bar_unchanged() {
        let mut app = app_with_open_inventory();
        app.world_mut()
            .resource_mut::<ActionBar>()
            .assign_held_inventory_slot(2, 4)
            .expect("valid assignment");
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        start_drag(&mut app, 3, Vec2::new(100.0, 80.0));
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(2),
            Ok(Some(4))
        );
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(0),
            Ok(None)
        );
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
        assert_eq!(ghost_count(&mut app), 0);
    }

    #[test]
    fn a_cursor_in_the_gap_between_slots_does_not_assign_a_slot() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        start_drag(&mut app, 3, gap_between(0, 1));
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(0),
            Ok(None)
        );
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(1),
            Ok(None)
        );
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
    }

    #[test]
    fn slot_hit_tests_are_inclusive_on_the_left_and_top_and_exclusive_on_the_right_and_bottom() {
        let (left, top, right, bottom) = slot_edges(0);
        assert_eq!(
            action_bar_slot_at_cursor(
                Vec2::new(left, top + 1.0),
                1280.0,
                720.0,
                ActionBarScreenEdge::Bottom
            ),
            Some(0)
        );
        assert_eq!(
            action_bar_slot_at_cursor(
                Vec2::new(left + 1.0, top),
                1280.0,
                720.0,
                ActionBarScreenEdge::Bottom
            ),
            Some(0)
        );
        assert_eq!(
            action_bar_slot_at_cursor(
                Vec2::new(right, top + 1.0),
                1280.0,
                720.0,
                ActionBarScreenEdge::Bottom
            ),
            None
        );
        assert_eq!(
            action_bar_slot_at_cursor(
                Vec2::new(left + 1.0, bottom),
                1280.0,
                720.0,
                ActionBarScreenEdge::Bottom
            ),
            None
        );
        assert_eq!(
            action_bar_slot_at_cursor(
                gap_between(0, 1),
                1280.0,
                720.0,
                ActionBarScreenEdge::Bottom
            ),
            None
        );
        assert_eq!(
            action_bar_slot_at_cursor(slot_center(7), 1280.0, 720.0, ActionBarScreenEdge::Bottom),
            Some(7)
        );
    }

    #[test]
    fn a_cursor_over_the_top_bar_hits_that_slot_only_when_the_bar_is_at_the_top() {
        let top_slot = top_slot_center(0);
        assert_eq!(
            action_bar_slot_at_cursor(top_slot, 1280.0, 720.0, ActionBarScreenEdge::Top),
            Some(0)
        );
        assert_eq!(
            action_bar_slot_at_cursor(top_slot, 1280.0, 720.0, ActionBarScreenEdge::Bottom),
            None
        );
        assert_eq!(
            action_bar_slot_at_cursor(slot_center(0), 1280.0, 720.0, ActionBarScreenEdge::Top),
            None
        );
    }

    #[test]
    fn releasing_over_a_top_bar_slot_assigns_the_dragged_inventory_index() {
        let mut app = app_with_open_inventory();
        *app.world_mut().resource_mut::<ActionBarScreenEdge>() = ActionBarScreenEdge::Top;
        put_stack(&mut app, 3, MaterialId::TurnipSeed, 4);
        let window = start_drag(&mut app, 3, top_slot_center(2));
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(2),
            Ok(Some(3))
        );
        let _ = window;
    }

    #[test]
    fn a_non_finite_cursor_or_window_size_does_not_hit_a_slot() {
        let cursor = slot_center(0);
        assert_eq!(
            action_bar_slot_at_cursor(
                Vec2::new(f32::NAN, cursor.y),
                1280.0,
                720.0,
                ActionBarScreenEdge::Bottom
            ),
            None
        );
        assert_eq!(
            action_bar_slot_at_cursor(
                Vec2::new(cursor.x, f32::INFINITY),
                1280.0,
                720.0,
                ActionBarScreenEdge::Bottom
            ),
            None
        );
        assert_eq!(
            action_bar_slot_at_cursor(cursor, f32::NAN, 720.0, ActionBarScreenEdge::Bottom),
            None
        );
        assert_eq!(
            action_bar_slot_at_cursor(
                cursor,
                1280.0,
                f32::NEG_INFINITY,
                ActionBarScreenEdge::Bottom
            ),
            None
        );
    }

    #[test]
    fn releasing_without_a_primary_window_cancels_the_drag_and_does_not_panic() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        spawn_pressed_slot(&mut app, 3);
        press_primary(&mut app);
        app.update();
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(0),
            Ok(None)
        );
    }

    #[test]
    fn releasing_without_a_cursor_cancels_the_drag_and_leaves_the_bar_unchanged() {
        let mut app = app_with_open_inventory();
        put_stack(&mut app, 3, MaterialId::Hoe, 1);
        let window = start_drag(&mut app, 3, slot_center(0));
        set_cursor(&mut app, window, None);
        just_release_primary(&mut app);
        app.update();
        assert_eq!(
            app.world().resource::<ActionBarDrag>().from_inventory_slot,
            None
        );
        assert_eq!(
            app.world().resource::<ActionBar>().held_inventory_slot(0),
            Ok(None)
        );
        assert_eq!(ghost_count(&mut app), 0);
    }

    #[test]
    fn the_drag_ghost_shows_the_painted_icon_for_an_item_that_has_one() {
        let mut app = app_with_painted_icons();
        put_stack(&mut app, 3, MaterialId::PickaxeTier2, 1);
        spawn_pressed_slot(&mut app, 3);
        spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        let (image, children) = ghost_art(&mut app);
        assert_eq!(
            image.and_then(|image| image.rect),
            Some(Rect::new(192.0, 0.0, 256.0, 64.0))
        );
        assert_eq!(children, 0);
        assert_eq!(
            ghost_origin(&mut app),
            Some({
                let origin = Vec2::new(100.0, 80.0) - Vec2::splat(PAINTED_GHOST_SIZE * 0.5);
                (origin.x, origin.y)
            })
        );
    }

    #[test]
    fn the_drag_ghost_keeps_the_swatch_for_an_item_without_a_painted_icon() {
        let mut app = app_with_painted_icons();
        put_stack(&mut app, 3, MaterialId::CopperOre, 1);
        spawn_pressed_slot(&mut app, 3);
        spawn_primary_window(&mut app, Vec2::new(100.0, 80.0));
        press_primary(&mut app);
        app.update();
        let (image, children) = ghost_art(&mut app);
        assert!(image.is_none());
        assert_eq!(children, 1);
    }

    #[test]
    fn every_painted_item_appears_on_its_drag_ghost() {
        let entries: Vec<_> = crate::ui::item_icons::parse_icon_index().icons.into_values().filter(|entry| entry.material.is_some()).collect();
        assert!(!entries.is_empty());
        for entry in entries {
            let mut app = app_with_painted_icons();
            put_stack(&mut app, 3, entry.material.unwrap(), 1);
            app.world_mut().resource_mut::<Inventory>().slots[3].quality = crate::items::quality::ItemQuality::Gold;
            app.add_systems(PostUpdate, crate::ui::item_icons::paint_item_decorations);
            start_drag(&mut app, 3, Vec2::new(100.0, 80.0));
            let (image, _) = ghost_art(&mut app);
            let image = image.expect("painted drag ghost");
            let atlas = image.image.path().unwrap().path().to_str().unwrap().to_string();
            assert_eq!(atlas, format!("ui/icons/{}.png", entry.atlas));
            assert_eq!(image.rect, Some(entry.rect()));
            let world = app.world_mut();
            let mut children = world.query_filtered::<&Children, With<ActionBarDragGhost>>();
            let ids: Vec<Entity> = children.single(world).iter().copied().collect();
            let mut decorated: Vec<String> = ids.iter().filter_map(|id| world.get::<ImageNode>(*id)).map(|image| image.image.path().unwrap().path().to_str().unwrap().to_string()).collect();
            decorated.sort();
            let mut expected = vec!["ui/icons/overlays.png".to_string()];
            if entry.glow.is_some() {
                expected.insert(0, format!("ui/icons/{}_glow.png", entry.atlas));
            }
            expected.sort();
            assert_eq!(decorated, expected);
        }
    }

    fn app_with_painted_icons() -> App {
        let mut app = app_with_open_inventory();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .add_systems(PreStartup, crate::ui::item_icons::load_item_icons);
        app
    }

    fn ghost_art(app: &mut App) -> (Option<ImageNode>, usize) {
        let mut ghosts = app
            .world_mut()
            .query_filtered::<(Option<&ImageNode>, Option<&Children>), With<ActionBarDragGhost>>();
        let (image, children) = ghosts.single(app.world());
        (
            image.cloned(),
            children.map_or(0, |children| children.len()),
        )
    }

    fn app_with_open_inventory() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ActionBarDrag>()
            .init_resource::<ActionBar>()
            .init_resource::<ActionBarScreenEdge>()
            .init_resource::<Inventory>()
            .insert_resource(InventoryWindowOpen(true))
            .insert_resource(action_state_after_pressing(&[], &[]))
            .add_systems(
                Update,
                (
                    start_action_bar_drag,
                    update_action_bar_drag_ghost.after(start_action_bar_drag),
                    release_action_bar_drag.after(update_action_bar_drag_ghost),
                    clear_action_bar_drag.run_if(inventory_closed),
                ),
            );
        app
    }

    fn enter_state(app: &mut App, state: GameState) {
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(state);
        app.update();
    }

    fn put_stack(app: &mut App, inventory_index: usize, material: MaterialId, count: u32) {
        let mut inventory = app.world_mut().resource_mut::<Inventory>();
        inventory.slots[inventory_index].material = Some(material);
        inventory.slots[inventory_index].count = count;
    }

    fn spawn_pressed_slot(app: &mut App, inventory_index: usize) {
        spawn_slot(app, inventory_index, Interaction::Pressed);
    }

    fn spawn_slot(app: &mut App, inventory_index: usize, interaction: Interaction) {
        app.world_mut().spawn((
            Button,
            InventorySlot {
                index: inventory_index,
            },
            interaction,
        ));
    }

    fn spawn_primary_window(app: &mut App, cursor: Vec2) -> Entity {
        let mut window = Window {
            resolution: WindowResolution::new(1280.0, 720.0),
            ..default()
        };
        window.set_cursor_position(Some(cursor));
        app.world_mut().spawn((window, PrimaryWindow)).id()
    }

    fn set_cursor(app: &mut App, window: Entity, cursor: Option<Vec2>) {
        app.world_mut()
            .get_mut::<Window>(window)
            .expect("primary window")
            .set_cursor_position(cursor);
    }

    fn press_primary(app: &mut App) {
        app.world_mut()
            .insert_resource(action_state_after_pressing(&[], &[MouseButton::Left]));
    }

    fn release_primary(app: &mut App) {
        app.world_mut()
            .insert_resource(action_state_after_pressing(&[], &[]));
    }

    fn just_release_primary(app: &mut App) {
        let mut mouse = ButtonInput::<MouseButton>::default();
        mouse.press(MouseButton::Left);
        mouse.clear();
        mouse.release(MouseButton::Left);
        app.world_mut().insert_resource(ActionState::from_devices(
            &InputMap::default(),
            &ButtonInput::<KeyCode>::default(),
            &mouse,
        ));
    }

    fn clear_slot_interactions(app: &mut App) {
        let mut interactions = app.world_mut().query::<&mut Interaction>();
        for mut interaction in interactions.iter_mut(app.world_mut()) {
            *interaction = Interaction::None;
        }
    }

    fn start_drag(app: &mut App, inventory_index: usize, cursor: Vec2) -> Entity {
        spawn_pressed_slot(app, inventory_index);
        let window = spawn_primary_window(app, cursor);
        press_primary(app);
        app.update();
        release_primary(app);
        window
    }

    fn slot_center(slot_index: usize) -> Vec2 {
        let (left, top, right, bottom) = slot_edges(slot_index);
        Vec2::new((left + right) * 0.5, (top + bottom) * 0.5)
    }

    fn top_slot_center(slot_index: usize) -> Vec2 {
        let frame_left = (1280.0 - FRAME_WIDTH) * 0.5;
        let slot_top = BAR_EDGE_MARGIN + SLOT_ORIGIN_TOP;
        let slot_left = frame_left + SLOT_ORIGIN_LEFT + slot_index as f32 * SLOT_STRIDE;
        Vec2::new(slot_left + SLOT_SIZE * 0.5, slot_top + SLOT_SIZE * 0.5)
    }

    fn gap_between(left_slot: usize, right_slot: usize) -> Vec2 {
        let (_, top, right, bottom) = slot_edges(left_slot);
        let (next_left, _, _, _) = slot_edges(right_slot);
        Vec2::new((right + next_left) * 0.5, (top + bottom) * 0.5)
    }

    fn slot_edges(slot_index: usize) -> (f32, f32, f32, f32) {
        let frame_left = (1280.0 - FRAME_WIDTH) * 0.5;
        let slot_top = 720.0 - BAR_EDGE_MARGIN - FRAME_HEIGHT + SLOT_ORIGIN_TOP;
        let slot_left = frame_left + SLOT_ORIGIN_LEFT + slot_index as f32 * SLOT_STRIDE;
        (
            slot_left,
            slot_top,
            slot_left + SLOT_SIZE,
            slot_top + SLOT_SIZE,
        )
    }

    fn ghost_origin_for(cursor: Vec2) -> (f32, f32) {
        let origin = cursor - Vec2::splat(GHOST_SIZE * 0.5);
        (origin.x, origin.y)
    }

    fn ghost_origin(app: &mut App) -> Option<(f32, f32)> {
        let mut query = app
            .world_mut()
            .query_filtered::<&Node, With<ActionBarDragGhost>>();
        let node = query.iter(app.world()).next()?;
        match (node.left, node.top) {
            (Val::Px(left), Val::Px(top)) => Some((left, top)),
            _ => None,
        }
    }

    fn ghost_count(app: &mut App) -> usize {
        app.world_mut()
            .query::<&ActionBarDragGhost>()
            .iter(app.world())
            .count()
    }
}
