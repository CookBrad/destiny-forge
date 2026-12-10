use bevy::prelude::*;

use super::inventory_window::InventoryWindowOpen;
use super::pause_audio::spawn_pause_audio_controls;
use super::profile_picker::ProfilePicker;
use super::title_profiles::spawn_title_profile_cards;
use crate::audio::AudioSettings;
use crate::core::{save_root_display, DungeonPlayState, GameState};
use crate::graphics::reset_camera_zoom;
use crate::input::{Action, ActionState};

#[derive(Component)]
pub struct TitleMenu;

#[derive(Component)]
pub struct TitleHintLabel;

#[derive(Component)]
pub struct PauseMenu;

#[derive(Component)]
pub struct DeathMenu;

pub fn spawn_title_menu(mut commands: Commands, picker: Res<ProfilePicker>) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(18.0),
                padding: UiRect::all(Val::Px(32.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.04, 0.03, 0.08, 0.94)),
            TitleMenu,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("Destiny Forge"),
                TextFont {
                    font_size: 58.0,
                    ..default()
                },
                TextColor(Color::srgb(0.82, 0.96, 0.68)),
            ));
            parent.spawn((
                Text::new("Forge your fate in the depths below."),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.72, 0.76, 0.8)),
            ));
            parent.spawn((
                TitleHintLabel,
                Text::new("Click a profile to play · Rename to customize · 1-3 quick start"),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.96, 0.88, 0.38)),
            ));

            spawn_title_profile_cards(parent, &picker);

            parent.spawn((
                Text::new(format!("Saves: {}", save_root_display())),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgb(0.45, 0.48, 0.52)),
            ));
            parent.spawn((
                Text::new("Homestead: WASD explore  ·  Dungeon: A/D  ·  Space jump  ·  E interact"),
                TextFont {
                    font_size: 16.0,
                    ..default()
                },
                TextColor(Color::srgb(0.55, 0.58, 0.64)),
            ));
        });
}

pub fn sync_title_hint(
    rename: Res<super::title_profiles::ProfileRenameState>,
    mut hints: Query<&mut Text, With<TitleHintLabel>>,
) {
    if !rename.is_changed() {
        return;
    }

    let message = if rename.active.is_some() {
        "Type a name · Enter to save · Esc to cancel"
    } else {
        "Click a profile to play · Rename to customize · 1-3 quick start"
    };

    for mut text in &mut hints {
        text.0 = message.to_string();
    }
}

pub fn cleanup_title_menu(mut commands: Commands, menus: Query<Entity, With<TitleMenu>>) {
    for entity in &menus {
        commands.entity(entity).try_despawn_recursive();
    }
}

pub fn spawn_pause_menu(
    mut commands: Commands,
    settings: Res<AudioSettings>,
    game_state: Res<State<GameState>>,
) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(22.0),
                padding: UiRect::all(Val::Px(24.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.05, 0.72)),
            PauseMenu,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("Paused"),
                TextFont {
                    font_size: 48.0,
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.92, 0.95)),
            ));
            spawn_pause_audio_controls(parent, &settings);
            parent.spawn((
                Text::new("I — Inventory  ·  Esc — Resume"),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.78, 0.82, 0.88)),
            ));
            parent.spawn((
                Text::new(pause_leave_hint(game_state.get())),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.78, 0.82, 0.88)),
            ));
            parent.spawn((
                Text::new(pause_default_binds(game_state.get())),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.78, 0.82, 0.88)),
            ));
        });
}

fn pause_leave_hint(game_state: &GameState) -> &'static str {
    match game_state {
        GameState::Dungeon => "Q — Return to homestead",
        _ => "Q — Return to title",
    }
}

fn pause_default_binds(game_state: &GameState) -> &'static str {
    match game_state {
        GameState::Dungeon => {
            "WASD — Move  ·  Space — Jump  ·  E (hold) — Carve corpse  ·  E — Exit ladder"
        }
        _ => "WASD — Move  ·  E — Interact  ·  Space — Use tool",
    }
}

pub fn cleanup_pause_menu(mut commands: Commands, menus: Query<Entity, With<PauseMenu>>) {
    for entity in &menus {
        commands.entity(entity).try_despawn_recursive();
    }
}

pub fn open_pause_menu(
    actions: Res<ActionState>,
    inventory: Res<InventoryWindowOpen>,
    mut next_play: ResMut<NextState<DungeonPlayState>>,
) {
    if actions.just_pressed(Action::Cancel) && !inventory.0 {
        next_play.set(DungeonPlayState::Paused);
    }
}

pub fn pause_menu_input(
    actions: Res<ActionState>,
    inventory: Res<InventoryWindowOpen>,
    mut next_play: ResMut<NextState<DungeonPlayState>>,
    mut next_game: ResMut<NextState<GameState>>,
) {
    if actions.just_pressed(Action::Cancel) && !inventory.0 {
        next_play.set(DungeonPlayState::Running);
    }

    if actions.just_pressed(Action::LeaveToPreviousScreen) {
        next_game.set(GameState::Overworld);
    }
}

pub fn pause_game_time(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

pub fn resume_game_time(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

pub fn set_title_clear_color(mut clear: ResMut<ClearColor>) {
    clear.0 = Color::srgb(0.08, 0.07, 0.1);
}

pub fn reset_title_camera(mut camera: Query<&mut OrthographicProjection, With<Camera2d>>) {
    for mut projection in &mut camera {
        reset_camera_zoom(&mut projection);
    }
}

pub fn ensure_time_running(mut time: ResMut<Time<Virtual>>) {
    if time.is_paused() {
        time.unpause();
    }
}

pub fn spawn_death_menu(mut commands: Commands) {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(20.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.06, 0.02, 0.04, 0.82)),
            DeathMenu,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("You Died"),
                TextFont {
                    font_size: 52.0,
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.35, 0.38)),
            ));
            parent.spawn((
                Text::new("Enter or Space — Try again"),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.78, 0.82, 0.88)),
            ));
            parent.spawn((
                Text::new("Q — Return to homestead"),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.78, 0.82, 0.88)),
            ));
        });
}

pub fn cleanup_death_menu(mut commands: Commands, menus: Query<Entity, With<DeathMenu>>) {
    for entity in &menus {
        commands.entity(entity).try_despawn_recursive();
    }
}

pub fn death_menu_input(actions: Res<ActionState>, mut next_game: ResMut<NextState<GameState>>) {
    if actions.just_pressed(Action::LeaveToPreviousScreen) {
        next_game.set(GameState::Overworld);
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;

    use super::{pause_default_binds, pause_leave_hint, spawn_pause_menu, PauseMenu};
    use crate::audio::AudioSettings;
    use crate::core::{DungeonPlayState, GamePaused, GameState, OverworldPlayState};
    use crate::ui::plugin::add_pause_systems;

    #[test]
    fn the_dungeon_pause_menu_says_q_returns_to_the_homestead() {
        assert_eq!(
            pause_leave_hint(&GameState::Dungeon),
            "Q — Return to homestead"
        );
    }

    #[test]
    fn the_overworld_pause_menu_says_q_returns_to_the_title() {
        assert_eq!(pause_leave_hint(&GameState::Overworld), "Q — Return to title");
    }

    #[test]
    fn the_dungeon_binds_line_lists_jump_carve_and_exit_ladder() {
        assert_eq!(
            pause_default_binds(&GameState::Dungeon),
            "WASD — Move  ·  Space — Jump  ·  E (hold) — Carve corpse  ·  E — Exit ladder"
        );
    }

    #[test]
    fn the_overworld_binds_line_lists_move_interact_and_use_tool() {
        assert_eq!(
            pause_default_binds(&GameState::Overworld),
            "WASD — Move  ·  E — Interact  ·  Space — Use tool"
        );
    }

    #[test]
    fn spawning_the_pause_menu_in_the_dungeon_shows_the_homestead_hint_and_the_dungeon_binds() {
        let texts = spawned_pause_texts(GameState::Dungeon);

        assert!(texts.iter().any(|text| text == "Paused"));
        assert!(texts.iter().any(|text| text == "Q — Return to homestead"));
        assert!(texts.iter().any(|text| text == pause_default_binds(&GameState::Dungeon)));
        assert!(!texts.iter().any(|text| text == pause_default_binds(&GameState::Overworld)));
    }

    #[test]
    fn spawning_the_pause_menu_in_the_overworld_shows_the_title_hint_and_the_overworld_binds() {
        let texts = spawned_pause_texts(GameState::Overworld);

        assert!(texts.iter().any(|text| text == "Q — Return to title"));
        assert!(texts.iter().any(|text| text == pause_default_binds(&GameState::Overworld)));
        assert!(!texts.iter().any(|text| text == pause_default_binds(&GameState::Dungeon)));
    }

    fn spawned_pause_texts(game_state: GameState) -> Vec<String> {
        let mut app = App::new();
        app.init_resource::<AudioSettings>()
            .insert_resource(State::new(game_state));
        app.world_mut().run_system_once(spawn_pause_menu).unwrap();
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }

    #[test]
    fn pausing_the_dungeon_shows_the_pause_menu_and_resuming_removes_it() {
        let mut app = dungeon_app();
        app.world_mut()
            .resource_mut::<NextState<DungeonPlayState>>()
            .set(DungeonPlayState::Paused);
        app.update();

        assert_eq!(pause_menu_count(&mut app), 1);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());

        app.world_mut()
            .resource_mut::<NextState<DungeonPlayState>>()
            .set(DungeonPlayState::Running);
        app.update();

        assert_eq!(pause_menu_count(&mut app), 0);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
    }

    fn dungeon_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin))
            .init_state::<GameState>()
            .add_sub_state::<DungeonPlayState>()
            .add_sub_state::<OverworldPlayState>()
            .add_computed_state::<GamePaused>()
            .init_resource::<AudioSettings>()
            .init_resource::<crate::core::ProfileDirty>()
            .init_resource::<crate::input::ActionState>()
            .init_resource::<crate::ui::inventory_window::InventoryWindowOpen>()
            .init_resource::<crate::ui::forge_window::ForgeWindowOpen>();
        add_pause_systems(&mut app);
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Dungeon);
        app.update();
        app
    }

    fn pause_menu_count(app: &mut App) -> usize {
        let mut menus = app.world_mut().query::<&PauseMenu>();
        menus.iter(app.world()).count()
    }

}
