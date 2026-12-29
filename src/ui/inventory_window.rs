use bevy::ecs::system::SystemParam;
use bevy::hierarchy::ChildBuilder;
use bevy::prelude::*;
use bevy::ui::widget::ImageNode;

use crate::core::{DungeonPlayState, GameState, OverworldPlayState};
use crate::input::{Action, ActionState};
use crate::items::{Inventory, MaterialId, INVENTORY_SLOT_COUNT};
use crate::player::{Loadout, Wallet};

use super::inventory_art::{panel_image, slot_image, stretched_image, InventoryUiArt};

use super::eat_feedback::FoodEaten;
use super::loadout_strip::{spawn_loadout_strip, LoadoutSwapAccess};

const GRID_COLUMNS: usize = 8;
const SLOT_SIZE: f32 = 52.0;
const SLOT_GAP: f32 = 3.0;
const PANEL_PADDING: f32 = 26.0;
const PANEL_WIDTH: f32 = 497.0;
const PANEL_HEIGHT: f32 = 510.0;
const PANEL_TOP_PADDING: f32 = 30.0;
const PANEL_SCREEN_MARGIN: f32 = 20.0;

const ITEM_NAME_TEXT_COLOR: Color = Color::srgb(0.94, 0.9, 0.82);
const ITEM_DESCRIPTION_TEXT_COLOR: Color = Color::srgb(0.72, 0.7, 0.66);
const ITEM_BUFF_TEXT_COLOR: Color = Color::srgb(0.95, 0.72, 0.36);
const ACTION_BUTTON_BG: Color = Color::srgb(0.18, 0.14, 0.1);
const ACTION_BUTTON_BORDER: Color = Color::srgb(0.42, 0.32, 0.18);

#[derive(Resource, Default, Debug)]
pub struct InventoryWindowOpen(pub bool);

#[derive(Resource, Default)]
pub struct InventorySelectedSlot(pub usize);

pub fn inventory_closed(open: Res<InventoryWindowOpen>) -> bool {
    !open.0
}

pub fn inventory_window_open(open: Res<InventoryWindowOpen>) -> bool {
    open.0
}

pub(crate) fn inventory_panel_contains(window: &Window, cursor: Vec2) -> bool {
    let top = (window.height() - PANEL_HEIGHT) * 0.5;
    cursor.x >= PANEL_SCREEN_MARGIN
        && cursor.x < PANEL_SCREEN_MARGIN + PANEL_WIDTH
        && cursor.y >= top
        && cursor.y < top + PANEL_HEIGHT
}

#[derive(Component)]
pub struct InventoryWindow;

#[derive(Component, Clone, Copy)]
pub struct InventorySlot {
    pub index: usize,
}

#[derive(Component)]
pub struct InventorySlotIcon;

#[derive(Component)]
pub struct InventorySlotStack;

#[derive(Component)]
pub struct InventorySlotStackText;

#[derive(Component)]
pub struct InventoryIconLabel;

#[derive(Component)]
pub struct InventoryCloseButton;

#[derive(Component)]
pub struct InventoryItemName;

#[derive(Component)]
pub struct InventoryItemDescription;

#[derive(Component)]
pub struct InventoryItemBuff;

#[derive(Component)]
pub struct InventoryEatButton;

#[derive(Component)]
pub struct InventorySortButton;

#[derive(Component)]
pub(crate) struct InventoryGoldAmount;

#[derive(Component)]
pub(crate) struct InventorySparksAmount;

#[derive(Component)]
struct InventoryCurrencyMark;

pub fn spawn_inventory_window(
    commands: &mut Commands,
    inventory: &Inventory,
    loadout: &Loadout,
    access: LoadoutSwapAccess,
    selected_slot_index: usize,
    wallet: &Wallet,
    art: &InventoryUiArt,
) {
    let grid_width = GRID_COLUMNS as f32 * SLOT_SIZE + (GRID_COLUMNS as f32 - 1.0) * SLOT_GAP;

    commands
        .spawn((
            InventoryWindow,
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::FlexStart,
                align_items: AlignItems::Center,
                padding: UiRect::left(Val::Px(PANEL_SCREEN_MARGIN)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        width: Val::Px(PANEL_WIDTH),
                        height: Val::Px(PANEL_HEIGHT),
                        ..default()
                    },
                    panel_image(art),
                ))
                .with_children(|frame| {
                    frame
                        .spawn(Node {
                            flex_direction: FlexDirection::Column,
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            padding: UiRect::new(
                                Val::Px(PANEL_PADDING),
                                Val::Px(PANEL_PADDING),
                                Val::Px(PANEL_TOP_PADDING),
                                Val::Px(PANEL_PADDING),
                            ),
                            ..default()
                        })
                        .with_children(|panel| {
                            spawn_header(panel, art);
                            spawn_slot_grid(panel, inventory, grid_width, selected_slot_index, art);
                            spawn_selected_item_description(
                                panel,
                                inventory,
                                loadout,
                                access,
                                selected_slot_index,
                            );
                            spawn_loadout_strip(panel, loadout, access);
                            spawn_currency_footer(panel, wallet, art);
                        });
                });
        });
}

fn spawn_header(parent: &mut ChildBuilder<'_>, art: &InventoryUiArt) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(34.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::horizontal(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|header| {
            header
                .spawn((
                    Node {
                        width: Val::Px(22.0),
                        height: Val::Px(22.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.2, 0.13, 0.08)),
                    BorderColor(Color::srgb(0.62, 0.46, 0.18)),
                ))
                .with_children(|emblem| {
                    emblem.spawn((
                        Text::new("\u{25c6}"),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.82, 0.66, 0.28)),
                    ));
                });

            header.spawn((
                Text::new("Inventory"),
                TextFont {
                    font_size: 20.0,
                    ..default()
                },
                TextColor(Color::srgb(0.94, 0.9, 0.82)),
            ));

            header.spawn((
                Button,
                InventoryCloseButton,
                stretched_image(&art.close_button),
                Node {
                    width: Val::Px(24.0),
                    height: Val::Px(24.0),
                    ..default()
                },
            ));
        });
}

fn spawn_slot_grid(
    parent: &mut ChildBuilder<'_>,
    inventory: &Inventory,
    grid_width: f32,
    selected_slot_index: usize,
    art: &InventoryUiArt,
) {
    parent
        .spawn(Node {
            width: Val::Px(grid_width),
            margin: UiRect::all(Val::Px(PANEL_PADDING)),
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(SLOT_GAP),
            row_gap: Val::Px(SLOT_GAP),
            ..default()
        })
        .with_children(|grid| {
            for index in 0..INVENTORY_SLOT_COUNT {
                spawn_slot(grid, inventory, index, selected_slot_index, art);
            }
        });
}

fn spawn_slot(
    parent: &mut ChildBuilder<'_>,
    inventory: &Inventory,
    index: usize,
    selected_slot_index: usize,
    art: &InventoryUiArt,
) {
    let (icon_color, icon_label, stack) = slot_visuals(inventory, index);

    parent
        .spawn((
            Button,
            InventorySlot { index },
            super::ItemIconSource::Inventory(index),
            stretched_image(&slot_image(art, index == selected_slot_index)),
            Node {
                width: Val::Px(SLOT_SIZE),
                height: Val::Px(SLOT_SIZE),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|slot| {
            slot.spawn((
                InventorySlotIcon,
                super::ItemIconLayer::Inventory,
                ImageNode::default(),
                Node {
                    width: Val::Px(38.0),
                    height: Val::Px(38.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(icon_color),
                BorderColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
            ))
            .with_children(|icon| {
                icon.spawn((
                    InventoryIconLabel,
                    Text::new(icon_label),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.95, 0.95, 0.98)),
                ));
            });

            slot.spawn((
                InventorySlotStack,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(3.0),
                    bottom: Val::Px(1.0),
                    ..default()
                },
            ))
            .with_children(|stack_node| {
                stack_node.spawn((
                    InventorySlotStackText,
                    Text::new(stack),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.98, 0.98, 1.0)),
                ));
            });
        });
}

fn spawn_selected_item_description(
    parent: &mut ChildBuilder<'_>,
    inventory: &Inventory,
    loadout: &Loadout,
    access: LoadoutSwapAccess,
    selected_slot_index: usize,
) {
    let item_description =
        selected_item_description(inventory, loadout, access, selected_slot_index);

    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            column_gap: Val::Px(8.0),
            padding: UiRect::new(Val::Px(10.0), Val::Px(10.0), Val::Px(0.0), Val::Px(8.0)),
            ..default()
        })
        .with_children(|row| {
            row.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|text| {
                text.spawn((
                    InventoryItemName,
                    Text::new(item_description.name_line),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(ITEM_NAME_TEXT_COLOR),
                ));
                text.spawn((
                    InventoryItemDescription,
                    Text::new(item_description.description),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    TextColor(ITEM_DESCRIPTION_TEXT_COLOR),
                ));
                text.spawn((
                    InventoryItemBuff,
                    Text::new(item_description.buff_line),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    TextColor(ITEM_BUFF_TEXT_COLOR),
                ));
            });

            row.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|actions| {
                if access == LoadoutSwapAccess::Hub {
                    spawn_action_button(actions, InventoryEatButton, "Eat [E]");
                }
                spawn_action_button(actions, InventorySortButton, "Sort");
            });
        });
}

fn spawn_action_button(parent: &mut ChildBuilder<'_>, marker: impl Component, label: &str) {
    parent
        .spawn((
            Button,
            marker,
            Node {
                min_width: Val::Px(64.0),
                height: Val::Px(22.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(ACTION_BUTTON_BG),
            BorderColor(ACTION_BUTTON_BORDER),
        ))
        .with_children(|button| {
            button.spawn((
                Text::new(label),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(ITEM_NAME_TEXT_COLOR),
            ));
        });
}

struct SelectedItemDescription {
    name_line: String,
    description: String,
    buff_line: String,
}

fn selected_item_description(
    inventory: &Inventory,
    loadout: &Loadout,
    access: LoadoutSwapAccess,
    selected_slot_index: usize,
) -> SelectedItemDescription {
    let active_buff_line = active_buff_line(loadout);
    let slot = inventory
        .slots
        .get(selected_slot_index)
        .copied()
        .unwrap_or_default();
    let Some(material) = slot.material.filter(|_| slot.count > 0) else {
        return SelectedItemDescription {
            name_line: "Empty slot".to_string(),
            description: String::new(),
            buff_line: active_buff_line,
        };
    };

    SelectedItemDescription {
        name_line: item_name_line(material, slot.count),
        description: material.description().to_string(),
        buff_line: item_buff_line(material, access, active_buff_line),
    }
}

fn active_buff_line(loadout: &Loadout) -> String {
    loadout
        .food_buff
        .map(|food| {
            format!(
                "Active: {} ({})",
                food.display_name(),
                loadout.active_food_buff().bonus_summary()
            )
        })
        .unwrap_or_default()
}

fn item_name_line(material: MaterialId, count: u32) -> String {
    format!(
        "{} \u{00d7}{}  \u{00b7}  {}",
        material.display_name(),
        count,
        material.category().label()
    )
}

fn item_buff_line(
    material: MaterialId,
    access: LoadoutSwapAccess,
    active_buff_line: String,
) -> String {
    let bonus = match (material.food_buff(), material.energy_restored_by_eating()) {
        (Some(buff), _) => buff.bonus_summary(),
        (None, Some(energy)) => format!("Restores {energy:.0} energy"),
        (None, None) => return active_buff_line,
    };
    let food_line = format!("{}  \u{00b7}  {}", bonus, eat_hint(access));
    if active_buff_line.is_empty() {
        food_line
    } else {
        format!("{food_line}\n{active_buff_line}")
    }
}

fn eat_hint(access: LoadoutSwapAccess) -> &'static str {
    if access == LoadoutSwapAccess::Hub {
        "E to eat"
    } else {
        "Eat on the homestead"
    }
}

fn spawn_currency_footer(parent: &mut ChildBuilder<'_>, wallet: &Wallet, art: &InventoryUiArt) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(36.0),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(14.0),
                padding: UiRect::new(Val::Px(10.0), Val::Px(10.0), Val::Px(6.0), Val::Px(6.0)),
                border: UiRect::top(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|footer| {
            spawn_coin_display(footer, (stretched_image(&art.gold), Node { width: Val::Px(22.0), height: Val::Px(22.0), ..default() }), &wallet.gold.to_string(), InventoryGoldAmount);
            spawn_coin_display(footer, (InventoryCurrencyMark, Text::new("*"), TextFont { font_size: 18.0, ..default() }, TextColor(Color::srgb(0.72, 0.74, 0.78))), &wallet.sparks.amount().to_string(), InventorySparksAmount);
        });
}

fn spawn_coin_display(parent: &mut ChildBuilder<'_>, mark: impl Bundle, amount: &str, amount_marker: impl Bundle) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|group| {
            group.spawn(mark);
            group.spawn((amount_marker, Text::new(amount), TextFont { font_size: 18.0, ..default() }, TextColor(Color::srgb(0.9, 0.88, 0.84))));
        });
}

pub fn sync_inventory_wallet_footer(wallet: Res<Wallet>, open: Res<InventoryWindowOpen>, mut gold_amounts: Query<&mut Text, (With<InventoryGoldAmount>, Without<InventorySparksAmount>)>, mut spark_amounts: Query<&mut Text, (With<InventorySparksAmount>, Without<InventoryGoldAmount>)>) {
    if open.0 && wallet.is_changed() {
        for mut text in &mut gold_amounts {
            text.0 = wallet.gold.to_string();
        }
        for mut text in &mut spark_amounts {
            text.0 = wallet.sparks.amount().to_string();
        }
    }
}

pub fn cleanup_inventory_window(
    mut commands: Commands,
    mut open: ResMut<InventoryWindowOpen>,
    mut selected: ResMut<InventorySelectedSlot>,
    windows: Query<Entity, With<InventoryWindow>>,
) {
    open.0 = false;
    selected.0 = 0;
    for entity in &windows {
        commands.entity(entity).try_despawn_recursive();
    }
}

#[derive(SystemParam)]
pub(crate) struct InventoryWindowToggle<'w, 's> {
    commands: Commands<'w, 's>,
    inventory: Res<'w, Inventory>,
    loadout: Res<'w, Loadout>,
    wallet: Res<'w, Wallet>,
    selected: Res<'w, InventorySelectedSlot>,
    windows: Query<'w, 's, Entity, With<InventoryWindow>>,
    art: Res<'w, InventoryUiArt>,
    game: Res<'w, State<GameState>>,
    dungeon: Option<Res<'w, State<DungeonPlayState>>>,
    overworld: Option<Res<'w, State<OverworldPlayState>>>,
    time: ResMut<'w, Time<Virtual>>,
}

pub fn toggle_inventory_window(
    actions: Res<ActionState>,
    forge: Res<crate::ui::forge_window::ForgeWindowOpen>,
    mut open: ResMut<InventoryWindowOpen>,
    toggle: InventoryWindowToggle,
) {
    let InventoryWindowToggle {
        mut commands,
        inventory,
        loadout,
        wallet,
        selected,
        windows,
        art,
        game,
        dungeon,
        overworld,
        mut time,
    } = toggle;
    let close = open.0 && actions.just_pressed(Action::Cancel);
    let toggle = actions.just_pressed(Action::ToggleInventory);

    if !close && !toggle {
        return;
    }

    if toggle && forge.0 {
        return;
    }

    if open.0 {
        close_inventory(
            &mut open,
            &mut commands,
            &windows,
            game.get(),
            dungeon.as_deref(),
            overworld.as_deref(),
            &mut time,
        );
    } else {
        open.0 = true;
        spawn_inventory_window(
            &mut commands,
            &inventory,
            &loadout,
            LoadoutSwapAccess::from_game_state(game.get()),
            selected.0,
            &wallet,
            &art,
        );
        time.pause();
    }
}

#[derive(SystemParam)]
pub(crate) struct InventoryRebuildInputs<'w, 's> {
    inventory: Res<'w, Inventory>,
    loadout: Res<'w, Loadout>,
    wallet: Res<'w, Wallet>,
    open: Res<'w, InventoryWindowOpen>,
    selected: Res<'w, InventorySelectedSlot>,
    game: Res<'w, State<GameState>>,
    windows: Query<'w, 's, Entity, With<InventoryWindow>>,
    art: Res<'w, InventoryUiArt>,
}

pub fn rebuild_inventory_on_loadout_change(mut commands: Commands, inputs: InventoryRebuildInputs) {
    if !inputs.open.0 || !inputs.loadout.is_changed() || inputs.windows.is_empty() {
        return;
    }

    for entity in &inputs.windows {
        commands.entity(entity).try_despawn_recursive();
    }
    spawn_inventory_window(&mut commands, &inputs.inventory, &inputs.loadout, LoadoutSwapAccess::from_game_state(inputs.game.get()), inputs.selected.0, &inputs.wallet, &inputs.art);
}

pub fn handle_inventory_close_button(
    interactions: Query<&Interaction, (Changed<Interaction>, With<InventoryCloseButton>)>,
    mut commands: Commands,
    windows: Query<Entity, With<InventoryWindow>>,
    game: Res<State<GameState>>,
    dungeon: Option<Res<State<DungeonPlayState>>>,
    overworld: Option<Res<State<OverworldPlayState>>>,
    mut time: ResMut<Time<Virtual>>,
    mut open: ResMut<InventoryWindowOpen>,
) {
    if !open.0 {
        return;
    }

    for interaction in &interactions {
        if *interaction == Interaction::Pressed {
            close_inventory(
                &mut open,
                &mut commands,
                &windows,
                game.get(),
                dungeon.as_deref(),
                overworld.as_deref(),
                &mut time,
            );
            return;
        }
    }
}

pub(crate) type InventorySlotClicks<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static InventorySlot),
    (Changed<Interaction>, With<Button>),
>;

pub fn handle_inventory_slot_click(
    mut interactions: InventorySlotClicks,
    mut selected: ResMut<InventorySelectedSlot>,
    art: Res<InventoryUiArt>,
    mut slots: Query<(&InventorySlot, &mut ImageNode)>,
) {
    for (interaction, slot) in &mut interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }

        selected.0 = slot.index;
        for (entry, mut image) in &mut slots {
            image.image = slot_image(&art, entry.index == selected.0);
        }
    }
}

pub fn handle_inventory_sort_button(
    sort_buttons: Query<&Interaction, (Changed<Interaction>, With<InventorySortButton>)>,
    mut selected: ResMut<InventorySelectedSlot>,
    mut inventory: ResMut<Inventory>,
) {
    if !sort_buttons.iter().any(is_pressed) {
        return;
    }
    inventory.merge_stacks_and_sort_by_category();
    selected.0 = 0;
}

pub fn handle_inventory_eat_request(
    actions: Res<ActionState>,
    eat_buttons: Query<&Interaction, (Changed<Interaction>, With<InventoryEatButton>)>,
    game: Res<State<GameState>>,
    selected: Res<InventorySelectedSlot>,
    mut inventory: ResMut<Inventory>,
    mut loadout: ResMut<Loadout>,
    mut food_eaten: EventWriter<FoodEaten>,
    mut energy: Option<ResMut<crate::core::ToolEnergy>>,
) {
    let eat_requested =
        actions.just_pressed(Action::Interact) || eat_buttons.iter().any(is_pressed);
    if !eat_requested || LoadoutSwapAccess::from_game_state(game.get()) != LoadoutSwapAccess::Hub {
        return;
    }

    eat_food_from_inventory_slot(
        &mut inventory,
        selected.0,
        &mut loadout,
        energy.as_mut(),
        &mut food_eaten,
    );
}

pub(crate) fn eat_food_from_inventory_slot(
    inventory: &mut Inventory,
    slot_index: usize,
    loadout: &mut Loadout,
    energy: Option<&mut ResMut<crate::core::ToolEnergy>>,
    food_eaten: &mut EventWriter<FoodEaten>,
) {
    let Some(food) = food_in_slot(inventory, slot_index) else {
        return;
    };

    if let (Some(restored), Some(energy)) = (food.energy_restored_by_eating(), energy) {
        if eat_restorative_food(inventory, slot_index, energy, restored) {
            food_eaten.send(FoodEaten { food });
        }
        return;
    }

    if loadout.eat_food_replacing_active_buff(inventory, food) {
        food_eaten.send(FoodEaten { food });
        info!(
            "Ate {} — {} until the next hunt ends or you sleep.",
            food.display_name(),
            loadout.active_food_buff().bonus_summary()
        );
    }
}

fn eat_restorative_food(
    inventory: &mut Inventory,
    slot_index: usize,
    energy: &mut crate::core::ToolEnergy,
    restored: f32,
) -> bool {
    let Some(slot) = inventory.slots.get_mut(slot_index) else {
        return false;
    };
    if slot.material.is_none() || slot.count == 0 {
        return false;
    }
    slot.count -= 1;
    if slot.count == 0 {
        *slot = default();
    }
    energy.current = (energy.current + restored).min(energy.max);
    true
}

fn is_pressed(interaction: &Interaction) -> bool {
    *interaction == Interaction::Pressed
}

fn food_in_slot(inventory: &Inventory, slot_index: usize) -> Option<MaterialId> {
    inventory
        .slots
        .get(slot_index)
        .and_then(|slot| slot.material)
        .filter(|material| material.food_buff().is_some() || material.energy_restored_by_eating().is_some())
}

fn close_inventory(
    open: &mut InventoryWindowOpen,
    commands: &mut Commands,
    windows: &Query<Entity, With<InventoryWindow>>,
    game: &GameState,
    dungeon: Option<&State<DungeonPlayState>>,
    overworld: Option<&State<OverworldPlayState>>,
    time: &mut Time<Virtual>,
) {
    open.0 = false;
    for entity in windows.iter() {
        commands.entity(entity).try_despawn_recursive();
    }
    if should_resume_time(game, dungeon, overworld) {
        time.unpause();
    }
}

fn should_resume_time(
    game: &GameState,
    dungeon: Option<&State<DungeonPlayState>>,
    overworld: Option<&State<OverworldPlayState>>,
) -> bool {
    if overworld.is_some_and(|overworld| *overworld.get() == OverworldPlayState::Paused) {
        return false;
    }

    if !matches!(game, GameState::Dungeon) {
        return true;
    }

    let Some(dungeon) = dungeon else {
        return true;
    };

    !matches!(
        dungeon.get(),
        DungeonPlayState::Paused | DungeonPlayState::Dying | DungeonPlayState::Dead
    )
}

fn slot_visuals(inventory: &Inventory, index: usize) -> (Color, String, String) {
    let slot = &inventory.slots[index];
    match slot.material {
        Some(material) if slot.count > 0 => {
            let (color, label) = material_visual(material);
            let stack = if slot.count > 1 {
                slot.count.to_string()
            } else {
                String::new()
            };
            (color, label.to_string(), stack)
        }
        _ => (
            Color::srgba(0.0, 0.0, 0.0, 0.0),
            String::new(),
            String::new(),
        ),
    }
}

pub(crate) fn material_visual(material: MaterialId) -> (Color, &'static str) {
    match material {
        MaterialId::SlimeGel => (Color::srgb(0.2, 0.45, 0.82), "Gel"),
        MaterialId::SlimeCore => (Color::srgb(0.28, 0.72, 0.34), "Core"),
        MaterialId::LeatherWing => (Color::srgb(0.52, 0.28, 0.62), "Wing"),
        MaterialId::Fang => (Color::srgb(0.86, 0.84, 0.78), "Fang"),
        MaterialId::IronScrap => (Color::srgb(0.48, 0.5, 0.54), "Iron"),
        MaterialId::BoneShard => (Color::srgb(0.78, 0.76, 0.7), "Bone"),
        MaterialId::RotFlesh => (Color::srgb(0.55, 0.32, 0.28), "Rot"),
        MaterialId::RoyalSlimeCore => (Color::srgb(0.95, 0.75, 0.2), "Royal"),
        MaterialId::TurnipSeed => (Color::srgb(0.45, 0.55, 0.28), "T.Sd"),
        MaterialId::PotatoSeed => (Color::srgb(0.55, 0.42, 0.22), "P.Sd"),
        MaterialId::Turnip => (Color::srgb(0.72, 0.55, 0.78), "Trnp"),
        MaterialId::Potato => (Color::srgb(0.78, 0.68, 0.42), "Pota"),
        MaterialId::Hoe => (Color::srgb(0.55, 0.4, 0.22), "Hoe"),
        MaterialId::WateringCan => (Color::srgb(0.28, 0.48, 0.72), "Water"),
        MaterialId::RoastTurnip => (Color::srgb(0.82, 0.46, 0.22), "Roast"),
        MaterialId::PotatoStew => (Color::srgb(0.7, 0.5, 0.26), "Stew"),
        MaterialId::CopperOre => (Color::srgb(0.78, 0.46, 0.26), "Cu"),
        MaterialId::IronOre => (Color::srgb(0.56, 0.42, 0.38), "Fe"),
        MaterialId::PickaxeTier1 => (Color::srgb(0.7, 0.5, 0.3), "Pk1"),
        MaterialId::PickaxeTier2 => (Color::srgb(0.6, 0.62, 0.68), "Pk2"),
        MaterialId::Axe => (Color::srgb(0.62, 0.46, 0.3), "Axe"),
        MaterialId::Bread => (Color::srgb(0.76, 0.55, 0.30), "Bread"),
    }
}

pub(crate) type InventoryItemNameText<'w, 's> =
    Query<'w, 's, &'static mut Text, With<InventoryItemName>>;
pub(crate) type InventoryItemDescriptionText<'w, 's> =
    Query<'w, 's, &'static mut Text, With<InventoryItemDescription>>;
pub(crate) type InventoryItemBuffText<'w, 's> =
    Query<'w, 's, &'static mut Text, With<InventoryItemBuff>>;

pub fn sync_inventory_selected_item_description(
    inventory: Res<Inventory>,
    loadout: Res<Loadout>,
    open: Res<InventoryWindowOpen>,
    selected: Res<InventorySelectedSlot>,
    game: Res<State<GameState>>,
    mut selected_item_description_texts: ParamSet<(
        InventoryItemNameText,
        InventoryItemDescriptionText,
        InventoryItemBuffText,
    )>,
) {
    if !open.0 || !(inventory.is_changed() || selected.is_changed() || loadout.is_changed()) {
        return;
    }

    let item_description = selected_item_description(
        &inventory,
        &loadout,
        LoadoutSwapAccess::from_game_state(game.get()),
        selected.0,
    );
    for mut text in &mut selected_item_description_texts.p0() {
        text.0 = item_description.name_line.clone();
    }
    for mut text in &mut selected_item_description_texts.p1() {
        text.0 = item_description.description.clone();
    }
    for mut text in &mut selected_item_description_texts.p2() {
        text.0 = item_description.buff_line.clone();
    }
}

pub(crate) type InventoryIconLabelText<'w, 's> =
    Query<'w, 's, &'static mut Text, With<InventoryIconLabel>>;
pub(crate) type InventorySlotStackLabel<'w, 's> =
    Query<'w, 's, &'static mut Text, With<InventorySlotStackText>>;

pub fn sync_inventory_display(
    inventory: Res<Inventory>,
    open: Res<InventoryWindowOpen>,
    selected: Res<InventorySelectedSlot>,
    art: Res<InventoryUiArt>,
    mut slots: Query<(&InventorySlot, &Children, &mut ImageNode)>,
    mut icons: Query<(&mut BackgroundColor, &Children), With<InventorySlotIcon>>,
    stacks: Query<&Children, With<InventorySlotStack>>,
    mut texts: ParamSet<(InventoryIconLabelText, InventorySlotStackLabel)>,
) {
    if !open.0 {
        return;
    }

    let inventory_changed = inventory.is_changed();
    let selection_changed = selected.is_changed();

    if !inventory_changed && !selection_changed {
        return;
    }

    for (slot, children, mut image) in &mut slots {
        image.image = slot_image(&art, slot.index == selected.0);

        if !inventory_changed {
            continue;
        }

        let (icon_color, icon_label, stack_label) = slot_visuals(&inventory, slot.index);
        for child in children.iter() {
            if let Ok((mut bg, icon_children)) = icons.get_mut(*child) {
                *bg = BackgroundColor(icon_color);
                for icon_child in icon_children.iter() {
                    if let Ok(mut text) = texts.p0().get_mut(*icon_child) {
                        text.0 = icon_label.clone();
                    }
                }
            }

            if let Ok(stack_children) = stacks.get(*child) {
                for stack_child in stack_children.iter() {
                    if let Ok(mut text) = texts.p1().get_mut(*stack_child) {
                        text.0 = stack_label.clone();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::DestinySpark;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn closing_the_inventory_does_not_resume_time_while_the_overworld_is_paused() {
        let paused = State::new(OverworldPlayState::Paused);

        assert!(!should_resume_time(&GameState::Overworld, None, Some(&paused)));
    }

    #[test]
    fn closing_the_inventory_resumes_time_while_the_overworld_is_running() {
        let running = State::new(OverworldPlayState::Running);

        assert!(should_resume_time(&GameState::Overworld, None, Some(&running)));
    }

    #[test]
    fn closing_the_inventory_does_not_resume_time_while_the_dungeon_is_paused() {
        let paused = State::new(DungeonPlayState::Paused);

        assert!(!should_resume_time(&GameState::Dungeon, Some(&paused), None));
    }

    #[test]
    fn clicking_the_close_button_while_the_overworld_is_paused_closes_the_inventory_and_keeps_time_paused()
    {
        let mut app = inventory_toggle_app(Wallet::default(), crate::ui::forge_window::ForgeWindowOpen(false));
        app.insert_resource(State::new(OverworldPlayState::Paused))
            .add_systems(Update, handle_inventory_close_button);
        press(&mut app, &[KeyCode::KeyI]);
        app.update();
        assert!(app.world().resource::<InventoryWindowOpen>().0);
        press(&mut app, &[]);
        let mut buttons = app
            .world_mut()
            .query_filtered::<&mut Interaction, With<InventoryCloseButton>>();
        *buttons.single_mut(app.world_mut()) = Interaction::Pressed;

        app.update();

        assert!(!app.world().resource::<InventoryWindowOpen>().0);
        let mut windows = app.world_mut().query::<&InventoryWindow>();
        assert_eq!(windows.iter(app.world()).count(), 0);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
    }

    fn app_with_two_stews_and_e_pressed(game: GameState) -> App {
        let mut app = App::new();
        let mut inventory = Inventory::default();
        inventory.try_add(MaterialId::PotatoStew, 2);
        app.insert_resource(crate::input::action_state_after_pressing(
            &[KeyCode::KeyE],
            &[],
        ))
        .insert_resource(State::new(game))
        .insert_resource(inventory)
        .init_resource::<Loadout>()
        .init_resource::<InventorySelectedSlot>()
        .add_event::<FoodEaten>();
        app
    }

    #[test]
    fn eating_bread_restores_energy_up_to_the_maximum_and_keeps_the_active_buff() {
        for (state, initial, expected_energy, expected_bread) in [
            (GameState::Overworld, 50.0, 70.0, 0),
            (GameState::Overworld, 95.0, 100.0, 0),
            (GameState::Dungeon, 50.0, 50.0, 1),
        ] {
            let mut app = app_with_two_stews_and_e_pressed(state);
            let mut inventory = Inventory::default();
            inventory.try_add(MaterialId::Bread, 1);
            app.insert_resource(inventory)
                .insert_resource(crate::core::ToolEnergy { current: initial, max: 100.0 });
            app.world_mut().resource_mut::<Loadout>().food_buff = Some(MaterialId::RoastTurnip);
            app.world_mut().run_system_once(handle_inventory_eat_request).unwrap();
            app.world_mut().run_system_once(handle_inventory_eat_request).unwrap();
            let world = app.world();
            assert_eq!(world.resource::<Inventory>().count(MaterialId::Bread), expected_bread);
            assert_eq!(world.resource::<crate::core::ToolEnergy>().current, expected_energy);
            assert_eq!(world.resource::<Loadout>().food_buff, Some(MaterialId::RoastTurnip));
        }
    }

    #[test]
    fn e_eats_selected_food_on_the_homestead() {
        let mut app = app_with_two_stews_and_e_pressed(GameState::Overworld);
        app.world_mut()
            .run_system_once(handle_inventory_eat_request)
            .unwrap();

        let world = app.world();
        let stew = world.resource::<Inventory>().count(MaterialId::PotatoStew);
        assert_eq!(stew, 1);
        assert_eq!(
            world.resource::<Loadout>().food_buff,
            Some(MaterialId::PotatoStew)
        );
        let food_eaten: Vec<_> = world
            .resource::<Events<FoodEaten>>()
            .iter_current_update_events()
            .copied()
            .collect();
        assert_eq!(
            food_eaten,
            vec![FoodEaten {
                food: MaterialId::PotatoStew
            }]
        );
    }

    #[test]
    fn eating_is_locked_in_the_dungeon() {
        let mut app = app_with_two_stews_and_e_pressed(GameState::Dungeon);
        app.world_mut()
            .run_system_once(handle_inventory_eat_request)
            .unwrap();

        let world = app.world();
        let stew = world.resource::<Inventory>().count(MaterialId::PotatoStew);
        assert_eq!(stew, 2);
        assert_eq!(world.resource::<Loadout>().food_buff, None);
    }

    #[test]
    fn selected_item_description_names_item_and_buff() {
        let mut inventory = Inventory::default();
        inventory.try_add(MaterialId::RoastTurnip, 3);
        let loadout = Loadout::default();

        let hub = selected_item_description(&inventory, &loadout, LoadoutSwapAccess::Hub, 0);
        assert_eq!(hub.name_line, "Roast Turnip \u{00d7}3  \u{00b7}  Food");
        assert_eq!(hub.buff_line, "+8% attack  \u{00b7}  E to eat");

        let locked = selected_item_description(&inventory, &loadout, LoadoutSwapAccess::Locked, 0);
        assert_eq!(
            locked.buff_line,
            "+8% attack  \u{00b7}  Eat on the homestead"
        );

        let empty = selected_item_description(&inventory, &loadout, LoadoutSwapAccess::Hub, 5);
        assert_eq!(empty.name_line, "Empty slot");
    }

    #[test]
    fn inventory_footer_marks_each_currency() {
        let mut app = App::new();
        app.insert_resource(Inventory::default()).init_resource::<Loadout>().insert_resource(Wallet { gold: 250, sparks: DestinySpark(4) });
        app.world_mut().run_system_once(spawn_inventory_with_wallet).unwrap();
        assert_eq!(currency_marks(&mut app), vec!["*"]);
    }

    #[test]
    fn inventory_footer_shows_the_wallet() {
        let mut app = App::new();
        app.insert_resource(Inventory::default())
            .init_resource::<Loadout>()
            .insert_resource(Wallet {
                gold: 120,
                sparks: DestinySpark(7),
            });
        app.world_mut()
            .run_system_once(spawn_inventory_with_wallet)
            .unwrap();

        assert_eq!(footer_amount::<InventoryGoldAmount>(&mut app), "120");
        assert_eq!(footer_amount::<InventorySparksAmount>(&mut app), "7");
    }

    #[test]
    fn open_inventory_footer_tracks_wallet_changes() {
        let mut app = App::new();
        app.insert_resource(Inventory::default())
            .init_resource::<Loadout>()
            .insert_resource(Wallet {
                gold: 1,
                sparks: DestinySpark(2),
            })
            .insert_resource(InventoryWindowOpen(true))
            .add_systems(Update, sync_inventory_wallet_footer);
        app.world_mut()
            .run_system_once(spawn_inventory_with_wallet)
            .unwrap();
        {
            let mut wallet = app.world_mut().resource_mut::<Wallet>();
            wallet.gold = 9;
            wallet.sparks = DestinySpark(3);
        }
        app.update();

        assert_eq!(footer_amount::<InventoryGoldAmount>(&mut app), "9");
        assert_eq!(footer_amount::<InventorySparksAmount>(&mut app), "3");
    }

    #[test]
    fn pressing_i_opens_the_inventory_footer_with_the_wallet() {
        let mut app = toggle_app_with_forge_closed(Wallet {
            gold: 250,
            sparks: DestinySpark(4),
        });
        press(&mut app, &[KeyCode::KeyI]);
        app.update();
        assert!(app.world().resource::<InventoryWindowOpen>().0);
        assert_eq!(footer_amount::<InventoryGoldAmount>(&mut app), "250");
        assert_eq!(footer_amount::<InventorySparksAmount>(&mut app), "4");
    }

    #[test]
    fn pressing_i_again_closes_the_inventory() {
        let mut app = toggle_app_with_forge_closed(Wallet::default());
        press(&mut app, &[KeyCode::KeyI]);
        app.update();
        app.update();
        assert!(!app.world().resource::<InventoryWindowOpen>().0);
        let mut windows = app.world_mut().query::<&InventoryWindow>();
        assert_eq!(windows.iter(app.world()).count(), 0);
    }

    #[test]
    fn pressing_i_while_the_forge_is_open_leaves_the_inventory_closed() {
        let mut app = toggle_app_with_forge_open(Wallet::default());
        press(&mut app, &[KeyCode::KeyI]);
        app.update();
        assert!(!app.world().resource::<InventoryWindowOpen>().0);
    }

    #[test]
    fn a_closed_inventory_keeps_the_footer_text_it_already_showed() {
        let mut app = App::new();
        app.insert_resource(Inventory::default())
            .init_resource::<Loadout>()
            .insert_resource(Wallet {
                gold: 1,
                sparks: DestinySpark(2),
            })
            .insert_resource(InventoryWindowOpen(true))
            .add_systems(Update, sync_inventory_wallet_footer);
        app.world_mut()
            .run_system_once(spawn_inventory_with_wallet)
            .unwrap();
        app.world_mut().resource_mut::<InventoryWindowOpen>().0 = false;
        {
            let mut wallet = app.world_mut().resource_mut::<Wallet>();
            wallet.gold = 9;
            wallet.sparks = DestinySpark(3);
        }
        app.update();
        assert_eq!(footer_amount::<InventoryGoldAmount>(&mut app), "1");
        assert_eq!(footer_amount::<InventorySparksAmount>(&mut app), "2");
    }

    #[test]
    fn loadout_change_rebuilds_the_open_inventory() {
        let mut app = App::new();
        app.insert_resource(Inventory::default())
            .init_resource::<Loadout>()
            .insert_resource(Wallet {
                gold: 250,
                sparks: DestinySpark(4),
            })
            .insert_resource(InventoryWindowOpen(true))
            .insert_resource(InventorySelectedSlot(0))
            .init_resource::<InventoryUiArt>()
            .insert_resource(State::new(GameState::Overworld))
            .add_systems(Update, rebuild_inventory_on_loadout_change);
        app.world_mut()
            .run_system_once(spawn_inventory_with_wallet)
            .unwrap();
        let first = app
            .world_mut()
            .query_filtered::<Entity, With<InventoryWindow>>()
            .single(app.world());
        app.world_mut().resource_mut::<Loadout>().food_buff = Some(MaterialId::PotatoStew);
        app.update();
        let rebuilt = app
            .world_mut()
            .query_filtered::<Entity, With<InventoryWindow>>()
            .single(app.world());
        assert_ne!(rebuilt, first);
        assert_eq!(footer_amount::<InventoryGoldAmount>(&mut app), "250");
        assert_eq!(footer_amount::<InventorySparksAmount>(&mut app), "4");
    }

    fn spawn_inventory_with_wallet(mut commands: Commands, inventory: Res<Inventory>, loadout: Res<Loadout>, wallet: Res<Wallet>) {
        spawn_inventory_window(&mut commands, &inventory, &loadout, LoadoutSwapAccess::Hub, 0, &wallet, &InventoryUiArt::default());
    }
    fn footer_amount<T: Component>(app: &mut App) -> String {
        app.world_mut().query_filtered::<&Text, With<T>>().single(app.world()).0.clone()
    }
    fn currency_marks(app: &mut App) -> Vec<String> {
        let mut labels: Vec<_> = app.world_mut().query_filtered::<&Text, With<InventoryCurrencyMark>>().iter(app.world()).map(|text| text.0.clone()).collect();
        labels.sort();
        labels
    }

    fn toggle_app_with_forge_closed(wallet: Wallet) -> App {
        inventory_toggle_app(wallet, crate::ui::forge_window::ForgeWindowOpen(false))
    }

    fn toggle_app_with_forge_open(wallet: Wallet) -> App {
        inventory_toggle_app(wallet, crate::ui::forge_window::ForgeWindowOpen(true))
    }

    fn inventory_toggle_app(wallet: Wallet, forge: crate::ui::forge_window::ForgeWindowOpen) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(crate::input::action_state_after_pressing(&[], &[]))
            .insert_resource(forge)
            .insert_resource(InventoryWindowOpen(false))
            .insert_resource(Inventory::default())
            .init_resource::<Loadout>()
            .insert_resource(wallet)
            .insert_resource(InventorySelectedSlot(0))
            .init_resource::<InventoryUiArt>()
            .insert_resource(State::new(GameState::Overworld))
            .add_systems(Update, toggle_inventory_window);
        app
    }

    fn press(app: &mut App, keys: &[KeyCode]) {
        app.world_mut()
            .insert_resource(crate::input::action_state_after_pressing(keys, &[]));
    }
}
