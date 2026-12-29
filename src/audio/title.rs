use bevy::audio::{AudioPlayer, AudioSink, PlaybackSettings, Volume};
use bevy::prelude::*;
use super::settings::AudioSettings;
use crate::input::{Action, ActionState};
use crate::ui::{ProfileRenameState, TitleProfileCard, TitleProfileRenameButton};
const TITLE_MENU_CUE_NAMES_AND_VOLUMES: [(&str, f32); 4] = [("menu_move", 0.45), ("menu_confirm", 0.7), ("menu_back", 0.65), ("menu_start_game", 0.8)];
#[derive(Component)]
pub struct TitleMusic { fade: f32, fade_out_from: Option<f32> }
#[derive(Component)]
pub struct MenuMoveSound;
#[derive(Resource)]
pub struct TitleMenuSoundEffects([Handle<AudioSource>; 4]);
impl FromWorld for TitleMenuSoundEffects {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self(TITLE_MENU_CUE_NAMES_AND_VOLUMES.map(|(name, _)| server.load(format!("audio/sfx/ui/{name}.ogg"))))
    }
}

pub fn start_title_music(mut commands: Commands, server: Res<AssetServer>, mut music: Query<&mut TitleMusic>) {
    let mut resumed = false;
    for mut track in &mut music {
        track.fade_out_from = None;
        resumed = true;
    }
    if !resumed {
        commands.spawn((AudioPlayer::new(server.load("audio/music/main_theme.ogg")), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)), TitleMusic { fade: 0.0, fade_out_from: None }));
    }
}
pub fn fade_out_title_music(mut music: Query<&mut TitleMusic>) {
    for mut track in &mut music {
        if track.fade_out_from.is_none() { track.fade_out_from = Some(track.fade); }
    }
}

pub fn update_title_music(mut commands: Commands, time: Res<Time>, settings: Res<AudioSettings>, mut music: Query<(Entity, &mut TitleMusic, Option<&AudioSink>)>) {
    let elapsed_seconds = time.delta_secs();
    for (entity, mut track, sink) in &mut music {
        if let Some(starting_fade) = track.fade_out_from {
            track.fade = (track.fade - starting_fade * elapsed_seconds / 1.8).max(0.0);
            if track.fade <= 0.0 {
                commands.entity(entity).try_despawn();
                continue;
            }
        } else {
            track.fade = (track.fade + elapsed_seconds / 2.5).min(1.0);
        }
        if let Some(sink) = sink { sink.set_volume(settings.music_gain() * 0.7 * track.fade * track.fade); }
    }
}

type Buttons<'w, 's> = Query<'w, 's, (&'static Interaction, Has<TitleProfileCard>, Has<TitleProfileRenameButton>), (Changed<Interaction>, With<Button>)>;
pub fn play_title_menu_sound_effects(
    mut commands: Commands, clips: Res<TitleMenuSoundEffects>, settings: Res<AudioSettings>, actions: Res<ActionState>,
    rename: Res<ProfileRenameState>, buttons: Buttons, moves: Query<Entity, With<MenuMoveSound>>,
) {
    let gain = settings.sfx_gain();
    if gain <= 0.0 { return; }
    let profile_card_pressed = any_profile_card_pressed(&buttons);
    let is_renaming = rename.active.is_some();
    let quick_start_pressed = actions.just_pressed_actions().iter().any(|action| matches!(action, Action::SelectProfile(_)));
    let rename_cancelled = is_renaming && actions.just_pressed(Action::Cancel);
    let cues = [
        buttons.iter().any(|(interaction, _, _)| *interaction == Interaction::Hovered),
        (is_renaming && !rename_cancelled && actions.just_pressed(Action::Confirm)) || any_rename_button_pressed(&buttons),
        rename_cancelled,
        !is_renaming && (profile_card_pressed || quick_start_pressed),
    ];
    for (index, _) in cues.iter().enumerate().filter(|(_, on)| **on) {
        if index == 0 {
            for entity in &moves { commands.entity(entity).try_despawn(); }
        }
        let mut sound = commands.spawn((AudioPlayer::new(clips.0[index].clone()), PlaybackSettings::DESPAWN.with_volume(Volume::new(TITLE_MENU_CUE_NAMES_AND_VOLUMES[index].1 * gain))));
        if index == 0 { sound.insert(MenuMoveSound); }
    }
}

fn any_profile_card_pressed(buttons: &Buttons) -> bool {
    buttons.iter().any(|(interaction, is_profile_card, _)| is_profile_card && *interaction == Interaction::Pressed)
}

fn any_rename_button_pressed(buttons: &Buttons) -> bool {
    buttons.iter().any(|(interaction, _, is_rename_button)| is_rename_button && *interaction == Interaction::Pressed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::action_state_after_pressing;
    use crate::core::GameState;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::state::app::StatesPlugin))
            .init_asset::<AudioSource>()
            .init_state::<GameState>()
            .init_resource::<AudioSettings>()
            .init_resource::<ActionState>()
            .init_resource::<ProfileRenameState>();
        app.add_sub_state::<crate::core::DungeonPlayState>()
            .add_plugins(crate::audio::GameAudioPlugin);
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
        app.update();
        app
    }
    fn sounds(app: &mut App, name: &str) -> Vec<(Entity, f32)> {
        let mut query = app.world_mut().query::<(Entity, &AudioPlayer, &PlaybackSettings)>();
        query.iter(app.world()).filter(|(_, player, _)| player.0.path().is_some_and(|path| path.path().file_stem().is_some_and(|stem| stem == name)))
            .map(|(entity, _, playback)| (entity, playback.volume.get())).collect()
    }
    fn set_interaction(app: &mut App, entity: Entity, interaction: Interaction) {
        app.world_mut().entity_mut(entity).insert(interaction);
        app.update();
    }

    fn advance_time(app: &mut App, milliseconds: u64) {
        let mut remaining = milliseconds;
        while remaining > 0 {
            let step = remaining.min(250);
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(step)));
            app.update();
            remaining -= step;
        }
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    }

    fn change_game_state(app: &mut App, game_state: GameState) {
        app.world_mut().resource_mut::<NextState<GameState>>().set(game_state);
        app.update();
    }

    fn music_fade(app: &mut App) -> f32 {
        app.world_mut().query::<&TitleMusic>().single(app.world()).fade
    }

    fn press_key(app: &mut App, key: KeyCode) {
        app.insert_resource(action_state_after_pressing(&[key], &[]));
        app.update();
        app.insert_resource(ActionState::default());
    }

    fn add_rename_controls(app: &mut App) -> Entity {
        app.init_resource::<crate::ui::ProfilePicker>()
            .init_resource::<crate::core::ActiveProfile>()
            .init_resource::<crate::core::PlayerProfile>()
            .init_resource::<crate::core::ProfileAutosaveBlock>()
            .add_systems(Update, (crate::ui::handle_profile_rename_input, crate::ui::handle_title_profile_rename_clicks).after(play_title_menu_sound_effects));
        app.world_mut().spawn((Button, TitleProfileRenameButton { index: 0 }, Interaction::None)).id()
    }

    #[test]
    fn rehovering_restarts_menu_move_and_keeps_one_instance() {
        let mut app = app();
        let card = app.world_mut().spawn((Button, TitleProfileCard { index: 0 }, Interaction::None)).id();
        app.world_mut().resource_mut::<AudioSettings>().sfx_volume = 0.5;
        set_interaction(&mut app, card, Interaction::Hovered);
        let first = sounds(&mut app, "menu_move");
        assert_eq!(first.len(), 1);
        assert!((first[0].1 - 0.225).abs() < 1e-6);
        set_interaction(&mut app, card, Interaction::None);
        assert_eq!(sounds(&mut app, "menu_move"), first);
        set_interaction(&mut app, card, Interaction::Hovered);
        let second = sounds(&mut app, "menu_move");
        assert_eq!(second.len(), 1);
        assert_ne!(second[0].0, first[0].0);
        assert!(app.world().get_entity(first[0].0).is_err());
    }

    #[test]
    fn playing_menu_sounds_do_not_block_or_consume_input() {
        let mut app = app();
        app.init_resource::<crate::ui::ProfilePicker>()
            .init_resource::<crate::core::ActiveProfile>()
            .init_resource::<crate::core::PlayerProfile>()
            .init_resource::<crate::core::ProfileAutosaveBlock>()
            .add_systems(Update, (crate::ui::handle_profile_rename_input, crate::ui::handle_title_profile_rename_clicks).after(play_title_menu_sound_effects));
        let card = app.world_mut().spawn((Button, TitleProfileCard { index: 0 }, Interaction::None)).id();
        let rename = app.world_mut().spawn((Button, TitleProfileRenameButton { index: 0 }, Interaction::None)).id();
        set_interaction(&mut app, card, Interaction::Hovered);
        set_interaction(&mut app, card, Interaction::Pressed);
        assert_eq!(sounds(&mut app, "menu_move").len(), 1);
        assert_eq!(sounds(&mut app, "menu_start_game").len(), 1);
        assert_eq!(*app.world().get::<Interaction>(card).unwrap(), Interaction::Pressed);
        set_interaction(&mut app, rename, Interaction::Pressed);
        assert_eq!(sounds(&mut app, "menu_confirm").len(), 1);
        assert!(app.world().resource::<ProfileRenameState>().active.is_some());
        let escape = action_state_after_pressing(&[KeyCode::Escape], &[]);
        app.insert_resource(escape.clone());
        app.update();
        assert_eq!(sounds(&mut app, "menu_back").len(), 1);
        assert!(app.world().resource::<ProfileRenameState>().active.is_none());
        assert_eq!(*app.world().resource::<ActionState>(), escape);
        app.world_mut().resource_mut::<AudioSettings>().sfx_enabled = false;
        app.world_mut().despawn(card);
        let before = app.world_mut().query::<&AudioPlayer>().iter(app.world()).count();
        app.world_mut().spawn((Button, TitleProfileCard { index: 1 }, Interaction::Hovered));
        app.update();
        assert_eq!(app.world_mut().query::<&AudioPlayer>().iter(app.world()).count(), before);
    }

    #[test]
    fn title_music_starts_once_and_is_removed_after_fading_out() {
        let mut app = app();
        let music = sounds(&mut app, "main_theme");
        assert_eq!(music.len(), 1);
        assert_eq!(music[0].1, 0.0);
        app.update();
        assert_eq!(sounds(&mut app, "main_theme"), music);
        advance_time(&mut app, 2500);
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Overworld);
        app.update();
        assert_eq!(sounds(&mut app, "main_theme").len(), 1);
        advance_time(&mut app, 2000);
        assert!(sounds(&mut app, "main_theme").is_empty());
    }

    #[test]
    fn quick_start_keys_one_to_three_play_start_game_sound() {
        for key in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3] {
            let mut app = app();
            press_key(&mut app, KeyCode::Digit4);
            assert!(sounds(&mut app, "menu_start_game").is_empty());
            press_key(&mut app, key);
            let started = sounds(&mut app, "menu_start_game");
            assert_eq!(started.len(), 1);
            assert_eq!(started[0].1, 0.8);
        }
    }

    #[test]
    fn pressing_enter_saves_renamed_profile_and_plays_confirmation() {
        let _save_root = crate::core::TempSaveRoot::acquire();
        let mut app = app();
        let rename = add_rename_controls(&mut app);
        press_key(&mut app, KeyCode::Enter);
        assert!(sounds(&mut app, "menu_confirm").is_empty());
        set_interaction(&mut app, rename, Interaction::Pressed);
        app.world_mut().resource_mut::<ProfileRenameState>().active.as_mut().unwrap().buffer = "Edda".to_string();
        press_key(&mut app, KeyCode::Enter);
        assert!(app.world().resource::<ProfileRenameState>().active.is_none());
        assert_eq!(app.world().resource::<crate::core::PlayerProfile>().header.name, "Edda");
        assert_eq!(crate::core::load_profile(0).unwrap().header.name, "Edda");
        let confirmations = sounds(&mut app, "menu_confirm");
        assert_eq!(confirmations.len(), 2);
        assert_eq!(confirmations[1].1, 0.7);
    }

    #[test]
    fn title_music_fades_in_gradually_and_stops_increasing_at_full_level() {
        let mut app = app();
        assert_eq!(music_fade(&mut app), 0.0);
        advance_time(&mut app, 1250);
        assert!((music_fade(&mut app) - 0.5).abs() < 0.001);
        advance_time(&mut app, 1250);
        assert!((music_fade(&mut app) - 1.0).abs() < 0.001);
        advance_time(&mut app, 500);
        assert_eq!(music_fade(&mut app), 1.0);
    }

    #[test]
    fn returning_to_title_during_fade_out_fades_the_same_music_back_in() {
        let mut app = app();
        let music = sounds(&mut app, "main_theme")[0].0;
        advance_time(&mut app, 2500);
        change_game_state(&mut app, GameState::Overworld);
        advance_time(&mut app, 900);
        assert!((music_fade(&mut app) - 0.5).abs() < 0.001);
        change_game_state(&mut app, GameState::Title);
        advance_time(&mut app, 500);
        assert!((music_fade(&mut app) - 0.7).abs() < 0.001);
        advance_time(&mut app, 1500);
        assert_eq!(music_fade(&mut app), 1.0);
        assert_eq!(sounds(&mut app, "main_theme"), vec![(music, 0.0)]);
    }
}
