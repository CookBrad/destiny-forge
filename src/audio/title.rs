use bevy::audio::{AudioPlayer, AudioSink, PlaybackSettings, Volume};
use bevy::prelude::*;
use super::settings::AudioSettings;
use crate::core::GameState;
use crate::input::{Action, ActionState};
use crate::ui::{ProfileRenameState, TitleProfileCard, TitleProfileRenameButton};
const MENUS: [(&str, f32); 4] = [("menu_move", 0.45), ("menu_confirm", 0.7), ("menu_back", 0.65), ("menu_start_game", 0.8)];
#[derive(Component)]
pub struct TitleMusic { fade: f32, fade_out_from: Option<f32> }
#[derive(Component)]
pub struct MenuMoveSound;
#[derive(Resource)]
pub struct TitleMenuSfx([Handle<AudioSource>; 4]);
impl FromWorld for TitleMenuSfx {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self(MENUS.map(|(name, _)| server.load(format!("audio/sfx/ui/{name}.ogg"))))
    }
}

pub fn build(app: &mut App) {
    app.init_resource::<TitleMenuSfx>()
        .add_systems(OnEnter(GameState::Title), start_title_music)
        .add_systems(OnExit(GameState::Title), fade_out_title_music)
        .add_systems(Update, update_title_music)
        .add_systems(Update, title_menu_sfx.before(crate::ui::handle_profile_rename_input).run_if(in_state(GameState::Title)));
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
    let dt = time.delta_secs();
    for (entity, mut track, sink) in &mut music {
        if let Some(from) = track.fade_out_from {
            track.fade = (track.fade - from * dt / 1.8).max(0.0);
            if track.fade <= 0.0 {
                commands.entity(entity).try_despawn();
                continue;
            }
        } else {
            track.fade = (track.fade + dt / 2.5).min(1.0);
        }
        if let Some(sink) = sink { sink.set_volume(settings.music_gain() * 0.7 * track.fade * track.fade); }
    }
}

type Buttons<'w, 's> = Query<'w, 's, (&'static Interaction, Has<TitleProfileCard>, Has<TitleProfileRenameButton>), (Changed<Interaction>, With<Button>)>;
pub fn title_menu_sfx(
    mut commands: Commands, clips: Res<TitleMenuSfx>, settings: Res<AudioSettings>, actions: Res<ActionState>,
    rename: Res<ProfileRenameState>, buttons: Buttons, moves: Query<Entity, With<MenuMoveSound>>,
) {
    let gain = settings.sfx_gain();
    if gain <= 0.0 { return; }
    let hit = |card: bool| buttons.iter().any(|(i, c, r)| *i == Interaction::Pressed && if card { c } else { r });
    let renaming = rename.active.is_some();
    let shortcut = actions.just_pressed_actions().iter().any(|a| matches!(a, Action::SelectProfile(_)));
    let cancel = renaming && actions.just_pressed(Action::Cancel);
    let cues = [
        buttons.iter().any(|(i, _, _)| *i == Interaction::Hovered),
        (renaming && !cancel && actions.just_pressed(Action::Confirm)) || hit(false),
        cancel,
        !renaming && (hit(true) || shortcut),
    ];
    for (index, _) in cues.iter().enumerate().filter(|(_, on)| **on) {
        if index == 0 {
            for entity in &moves { commands.entity(entity).try_despawn(); }
        }
        let mut sound = commands.spawn((AudioPlayer::new(clips.0[index].clone()), PlaybackSettings::DESPAWN.with_volume(Volume::new(MENUS[index].1 * gain))));
        if index == 0 { sound.insert(MenuMoveSound); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::action_state_after_pressing;
    use std::time::Duration;
    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::state::app::StatesPlugin))
            .init_asset::<AudioSource>()
            .init_state::<GameState>()
            .init_resource::<AudioSettings>()
            .init_resource::<ActionState>()
            .init_resource::<ProfileRenameState>();
        build(&mut app);
        app.update();
        app
    }
    fn sounds(app: &mut App, name: &str) -> Vec<(Entity, f32)> {
        let mut q = app.world_mut().query::<(Entity, &AudioPlayer, &PlaybackSettings)>();
        q.iter(app.world()).filter(|(_, p, _)| p.0.path().is_some_and(|path| path.path().file_stem().is_some_and(|s| s == name)))
            .map(|(e, _, s)| (e, s.volume.get())).collect()
    }
    fn set(app: &mut App, e: Entity, i: Interaction) {
        app.world_mut().entity_mut(e).insert(i);
        app.update();
    }

    #[test]
    fn rehovering_restarts_menu_move_and_keeps_one_instance() {
        let mut app = app();
        let card = app.world_mut().spawn((Button, TitleProfileCard { index: 0 }, Interaction::None)).id();
        app.world_mut().resource_mut::<AudioSettings>().sfx_volume = 0.5;
        set(&mut app, card, Interaction::Hovered);
        let first = sounds(&mut app, "menu_move");
        assert_eq!(first.len(), 1);
        assert!((first[0].1 - 0.225).abs() < 1e-6);
        set(&mut app, card, Interaction::None);
        assert_eq!(sounds(&mut app, "menu_move"), first);
        set(&mut app, card, Interaction::Hovered);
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
            .add_systems(Update, (crate::ui::handle_profile_rename_input, crate::ui::handle_title_profile_rename_clicks).after(title_menu_sfx));
        let card = app.world_mut().spawn((Button, TitleProfileCard { index: 0 }, Interaction::None)).id();
        let rename = app.world_mut().spawn((Button, TitleProfileRenameButton { index: 0 }, Interaction::None)).id();
        set(&mut app, card, Interaction::Hovered);
        set(&mut app, card, Interaction::Pressed);
        assert_eq!(sounds(&mut app, "menu_move").len(), 1);
        assert_eq!(sounds(&mut app, "menu_start_game").len(), 1);
        assert_eq!(*app.world().get::<Interaction>(card).unwrap(), Interaction::Pressed);
        set(&mut app, rename, Interaction::Pressed);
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
        app.world_mut().resource_mut::<NextState<GameState>>().set(GameState::Overworld);
        app.update();
        assert_eq!(sounds(&mut app, "main_theme").len(), 1);
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs(2));
        use bevy::ecs::system::RunSystemOnce;
        app.world_mut().run_system_once(update_title_music).unwrap();
        assert!(sounds(&mut app, "main_theme").is_empty());
    }
}
