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

#[derive(Resource, Default, Debug, PartialEq, Eq)]
pub struct PauseMenuOpen(pub bool);

pub fn pause_closed(open: Res<PauseMenuOpen>) -> bool {
    !open.0
}

pub fn pause_menu_open(open: Res<PauseMenuOpen>) -> bool {
    open.0
}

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
    spawn_pause_menu_ui(&mut commands, &settings, game_state.get());
}

fn spawn_pause_menu_ui(commands: &mut Commands, settings: &AudioSettings, game_state: &GameState) {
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
                Text::new(pause_leave_hint(game_state)),
                TextFont {
                    font_size: 22.0,
                    ..default()
                },
                TextColor(Color::srgb(0.78, 0.82, 0.88)),
            ));
            parent.spawn((
                Text::new(pause_default_binds()),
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

fn pause_default_binds() -> &'static str {
    "WASD — Move  ·  E — Interact  ·  Space — Use tool"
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

    if actions.just_pressed(Action::ReturnToHomestead) {
        next_game.set(GameState::Overworld);
    }
}

pub fn toggle_overworld_pause_menu(
    actions: Res<ActionState>,
    inventory: Res<InventoryWindowOpen>,
    forge: Res<super::forge_window::ForgeWindowOpen>,
    mut pause: ResMut<PauseMenuOpen>,
    mut commands: Commands,
    settings: Res<AudioSettings>,
    game_state: Res<State<GameState>>,
    menus: Query<Entity, With<PauseMenu>>,
    mut next_game: ResMut<NextState<GameState>>,
    mut time: ResMut<Time<Virtual>>,
) {
    if pause.0 {
        if actions.just_pressed(Action::Cancel) && !inventory.0 {
            close_overworld_pause_menu(&mut pause, &mut commands, &menus, &mut time);
            return;
        }
        if actions.just_pressed(Action::ReturnToHomestead) {
            close_overworld_pause_menu(&mut pause, &mut commands, &menus, &mut time);
            next_game.set(GameState::Title);
        }
        return;
    }
    if inventory.0 || forge.0 || !actions.just_pressed(Action::Cancel) {
        return;
    }
    pause.0 = true;
    time.pause();
    spawn_pause_menu_ui(&mut commands, &settings, game_state.get());
}

fn close_overworld_pause_menu(
    pause: &mut PauseMenuOpen,
    commands: &mut Commands,
    menus: &Query<Entity, With<PauseMenu>>,
    time: &mut Time<Virtual>,
) {
    pause.0 = false;
    for entity in menus.iter() {
        commands.entity(entity).try_despawn_recursive();
    }
    time.unpause();
}

pub fn cleanup_overworld_pause_menu(
    mut pause: ResMut<PauseMenuOpen>,
    mut commands: Commands,
    menus: Query<Entity, With<PauseMenu>>,
    mut time: ResMut<Time<Virtual>>,
) {
    if !pause.0 {
        return;
    }
    close_overworld_pause_menu(&mut pause, &mut commands, &menus, &mut time);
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
    if actions.just_pressed(Action::ReturnToHomestead) {
        next_game.set(GameState::Overworld);
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::ButtonInput;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;

    use super::{spawn_pause_menu, toggle_overworld_pause_menu, PauseMenu, PauseMenuOpen};
    use crate::audio::AudioSettings;
    use crate::core::GameState;
    use crate::input::InputPlugin;
    use crate::ui::forge_window::ForgeWindowOpen;
    use crate::ui::inventory_window::InventoryWindowOpen;

    #[test]
    fn escape_in_the_overworld_opens_the_pause_menu_and_pauses_time() {
        let mut app = overworld_pause_app();
        press_escape(&mut app);
        app.update();

        assert!(app.world().resource::<PauseMenuOpen>().0);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(pause_menu_count(&mut app), 1);
        assert_eq!(
            app.world().resource::<State<GameState>>().get(),
            &GameState::Overworld
        );
        let texts = pause_texts(&mut app);
        assert!(texts.iter().any(|text| text == "Paused"));
        assert!(texts
            .iter()
            .any(|text| text == "WASD — Move  ·  E — Interact  ·  Space — Use tool"));
        assert!(texts.iter().any(|text| text == "Q — Return to title"));
    }

    #[test]
    fn escape_while_the_overworld_is_paused_resumes_and_removes_the_menu() {
        let mut app = overworld_pause_app();
        press_escape(&mut app);
        app.update();
        release_escape(&mut app);
        app.update();
        press_escape(&mut app);
        app.update();

        assert!(!app.world().resource::<PauseMenuOpen>().0);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(pause_menu_count(&mut app), 0);
        assert_eq!(
            app.world().resource::<State<GameState>>().get(),
            &GameState::Overworld
        );
    }

    #[test]
    fn q_while_the_overworld_is_paused_returns_to_the_title() {
        let mut app = overworld_pause_app();
        press_escape(&mut app);
        app.update();
        release_escape(&mut app);
        app.update();
        press_key(&mut app, KeyCode::KeyQ);
        app.update();

        assert!(!app.world().resource::<PauseMenuOpen>().0);
        assert_eq!(pause_menu_count(&mut app), 0);
        app.update();
        assert_eq!(
            app.world().resource::<State<GameState>>().get(),
            &GameState::Title
        );
    }

    #[test]
    fn escape_while_the_inventory_is_open_does_not_open_the_overworld_pause_menu() {
        let mut app = overworld_pause_app();
        app.world_mut().resource_mut::<InventoryWindowOpen>().0 = true;
        press_escape(&mut app);
        app.update();

        assert!(!app.world().resource::<PauseMenuOpen>().0);
        assert_eq!(pause_menu_count(&mut app), 0);
    }

    #[test]
    fn the_dungeon_pause_menu_still_says_q_returns_to_the_homestead() {
        let mut app = overworld_pause_app();
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Dungeon);
        app.update();
        app.world_mut()
            .commands()
            .run_system_cached(spawn_pause_menu);
        app.update();

        let texts = pause_texts(&mut app);
        assert!(texts.iter().any(|text| text == "Q — Return to homestead"));
    }

    fn overworld_pause_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, InputPlugin))
            .init_state::<GameState>()
            .init_resource::<PauseMenuOpen>()
            .init_resource::<InventoryWindowOpen>()
            .init_resource::<ForgeWindowOpen>()
            .init_resource::<AudioSettings>()
            .add_systems(
                Update,
                (toggle_overworld_pause_menu,).run_if(in_state(GameState::Overworld)),
            );
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Overworld);
        app.update();
        app
    }

    fn press_escape(app: &mut App) {
        press_key(app, KeyCode::Escape);
    }

    fn press_key(app: &mut App, key: KeyCode) {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(key);
    }

    fn release_escape(app: &mut App) {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(KeyCode::Escape);
        keyboard.clear();
    }

    fn pause_menu_count(app: &mut App) -> usize {
        let mut menus = app.world_mut().query::<&PauseMenu>();
        menus.iter(app.world()).count()
    }

    fn pause_texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world_mut().query::<&Text>();
        texts.iter(app.world()).map(|text| text.0.clone()).collect()
    }
}
