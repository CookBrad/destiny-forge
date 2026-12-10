use bevy::prelude::*;

use super::forge_window::{handle_forge_close_input, ForgeWindowOpen};
use super::inventory_window::{toggle_inventory_window, InventoryWindowOpen};
use super::menu::{cleanup_pause_menu, pause_game_time, resume_game_time, spawn_pause_menu};
use super::pause_audio::{handle_pause_audio_input, sync_pause_audio_display};
use crate::core::{GameState, OverworldPlayState};
use crate::input::{Action, ActionState};

pub struct OverworldPausePlugin;

impl Plugin for OverworldPausePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(OverworldPlayState::Paused),
            (pause_game_time, spawn_pause_menu),
        )
        .add_systems(
            OnExit(OverworldPlayState::Paused),
            (resume_game_time, cleanup_pause_menu),
        )
        .add_systems(
            Update,
            (
                open_overworld_pause_menu.run_if(in_state(OverworldPlayState::Running)),
                (resume_overworld, leave_overworld_to_title)
                    .run_if(in_state(OverworldPlayState::Paused)),
            )
                .before(toggle_inventory_window)
                .before(handle_forge_close_input),
        )
        .add_systems(
            Update,
            (handle_pause_audio_input, sync_pause_audio_display)
                .chain()
                .run_if(in_state(OverworldPlayState::Paused)),
        );
    }
}

fn open_overworld_pause_menu(
    actions: Res<ActionState>,
    inventory: Res<InventoryWindowOpen>,
    forge: Res<ForgeWindowOpen>,
    mut next_play: ResMut<NextState<OverworldPlayState>>,
) {
    if actions.just_pressed(Action::Cancel) && !inventory.0 && !forge.0 {
        next_play.set(OverworldPlayState::Paused);
    }
}

fn resume_overworld(
    actions: Res<ActionState>,
    inventory: Res<InventoryWindowOpen>,
    mut next_play: ResMut<NextState<OverworldPlayState>>,
) {
    if actions.just_pressed(Action::Cancel) && !inventory.0 {
        next_play.set(OverworldPlayState::Running);
    }
}

fn leave_overworld_to_title(
    actions: Res<ActionState>,
    mut next_game: ResMut<NextState<GameState>>,
) {
    if actions.just_pressed(Action::LeaveToPreviousScreen) {
        next_game.set(GameState::Title);
    }
}

#[cfg(test)]
mod tests {
    use bevy::input::ButtonInput;
    use bevy::prelude::*;
    use bevy::state::app::StatesPlugin;

    use super::OverworldPausePlugin;
    use crate::audio::AudioSettings;
    use crate::core::{GameState, OverworldPlayState, ProfileDirty};
    use crate::input::InputPlugin;
    use crate::items::Inventory;
    use crate::player::{Loadout, Wallet};
    use crate::ui::forge_window::{
        handle_forge_close_input, ForgeSelectedRecipe, ForgeWindowOpen,
    };
    use crate::ui::inventory_window::{
        toggle_inventory_window, InventorySelectedSlot, InventoryWindowOpen,
    };
    use crate::ui::menu::PauseMenu;

    #[test]
    fn escape_in_the_overworld_opens_the_pause_menu_and_pauses_time() {
        let mut app = overworld_pause_app();
        tap(&mut app, KeyCode::Escape);

        assert_eq!(play_state(&app), OverworldPlayState::Paused);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(pause_menu_count(&mut app), 1);
        assert_eq!(game_state(&app), GameState::Overworld);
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
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::Escape);

        assert_eq!(play_state(&app), OverworldPlayState::Running);
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(pause_menu_count(&mut app), 0);
        assert_eq!(game_state(&app), GameState::Overworld);
    }

    #[test]
    fn q_while_the_overworld_is_paused_returns_to_the_title_and_cleans_up_the_pause() {
        let mut app = overworld_pause_app();
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::KeyQ);

        assert_eq!(game_state(&app), GameState::Title);
        assert!(app.world().get_resource::<State<OverworldPlayState>>().is_none());
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(pause_menu_count(&mut app), 0);
    }

    #[test]
    fn q_while_the_overworld_is_running_does_not_leave_it() {
        let mut app = overworld_pause_app();
        tap(&mut app, KeyCode::KeyQ);

        assert_eq!(game_state(&app), GameState::Overworld);
        assert_eq!(play_state(&app), OverworldPlayState::Running);
    }

    #[test]
    fn escape_with_the_inventory_open_closes_it_and_does_not_open_the_pause_menu() {
        let mut app = overworld_pause_app();
        tap(&mut app, KeyCode::KeyI);
        assert!(app.world().resource::<InventoryWindowOpen>().0);

        tap(&mut app, KeyCode::Escape);

        assert!(!app.world().resource::<InventoryWindowOpen>().0);
        assert_eq!(play_state(&app), OverworldPlayState::Running);
        assert_eq!(pause_menu_count(&mut app), 0);
    }

    #[test]
    fn escape_with_the_forge_open_closes_it_and_does_not_open_the_pause_menu() {
        let mut app = overworld_pause_app();
        app.world_mut().resource_mut::<ForgeWindowOpen>().0 = true;

        tap(&mut app, KeyCode::Escape);

        assert!(!app.world().resource::<ForgeWindowOpen>().0);
        assert_eq!(play_state(&app), OverworldPlayState::Running);
        assert_eq!(pause_menu_count(&mut app), 0);
    }

    #[test]
    fn escape_with_the_inventory_open_while_paused_closes_it_and_keeps_the_game_paused() {
        let mut app = overworld_pause_app();
        tap(&mut app, KeyCode::Escape);
        tap(&mut app, KeyCode::KeyI);
        assert!(app.world().resource::<InventoryWindowOpen>().0);

        tap(&mut app, KeyCode::Escape);

        assert!(!app.world().resource::<InventoryWindowOpen>().0);
        assert_eq!(play_state(&app), OverworldPlayState::Paused);
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        assert_eq!(pause_menu_count(&mut app), 1);
    }

    fn overworld_pause_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, StatesPlugin, InputPlugin))
            .init_state::<GameState>()
            .add_sub_state::<OverworldPlayState>()
            .init_resource::<InventoryWindowOpen>()
            .init_resource::<InventorySelectedSlot>()
            .init_resource::<ForgeWindowOpen>()
            .init_resource::<ForgeSelectedRecipe>()
            .init_resource::<Inventory>()
            .init_resource::<Loadout>()
            .init_resource::<Wallet>()
            .init_resource::<AudioSettings>()
            .init_resource::<ProfileDirty>()
            .add_plugins(OverworldPausePlugin)
            .add_systems(
                Update,
                (toggle_inventory_window, handle_forge_close_input)
                    .run_if(in_state(GameState::Overworld)),
            );
        app.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(GameState::Overworld);
        app.update();
        app
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.release(key);
        keyboard.clear();
        app.update();
    }

    fn game_state(app: &App) -> GameState {
        app.world().resource::<State<GameState>>().get().clone()
    }

    fn play_state(app: &App) -> OverworldPlayState {
        *app.world().resource::<State<OverworldPlayState>>().get()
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
