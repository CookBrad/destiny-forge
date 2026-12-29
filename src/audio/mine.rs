use bevy::audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::audio::AudioSettings;

const MINE_MUSIC_PATH: &str = "audio/music/mine_upper.ogg";
const BASE_AMBIENCE_PATH: &str = "audio/ambience/amb_upper_base.ogg";
const DEEP_AMBIENCE_PATH: &str = "audio/ambience/amb_upper_deep.ogg";
const MINE_AUDIO_BASE_VOLUME: f32 = 0.38;
const AMBIENCE_FADE_SECONDS: f32 = 0.5;
const FIRST_DEEP_MINE_FLOOR: u16 = 6;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MineFloor {
    pub number: u16,
}

impl Default for MineFloor {
    fn default() -> Self {
        Self { number: 1 }
    }
}

#[derive(Component)]
pub struct MineMusic;

#[derive(Component)]
pub struct MineAmbience {
    path: &'static str,
    fade: f32,
}

pub fn start_mine_audio(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mine_floor: Res<MineFloor>,
    settings: Res<AudioSettings>,
    existing: Query<Entity, Or<(With<MineMusic>, With<MineAmbience>)>>,
) {
    if existing.is_empty() {
        commands.spawn((
            AudioPlayer::new(asset_server.load(MINE_MUSIC_PATH)),
            PlaybackSettings::LOOP.with_volume(Volume::new(MINE_AUDIO_BASE_VOLUME * settings.music_gain())),
            MineMusic,
        ));
        spawn_ambience(&mut commands, &asset_server, &settings, ambience_for_mine_floor(*mine_floor), 1.0);
    }
}

pub fn stop_mine_audio(
    mut commands: Commands,
    audio: Query<Entity, Or<(With<MineMusic>, With<MineAmbience>)>>,
) {
    for entity in &audio {
        commands.entity(entity).try_despawn();
    }
}

pub fn switch_mine_ambience(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mine_floor: Res<MineFloor>,
    settings: Res<AudioSettings>,
    ambience: Query<&MineAmbience>,
) {
    let desired = ambience_for_mine_floor(*mine_floor);
    if !ambience.iter().any(|bed| bed.path == desired) {
        spawn_ambience(&mut commands, &asset_server, &settings, desired, 0.0);
    }
}

fn spawn_ambience(commands: &mut Commands, asset_server: &AssetServer, settings: &AudioSettings, path: &'static str, fade: f32) {
    commands.spawn((
        AudioPlayer::new(asset_server.load(path)),
        PlaybackSettings::LOOP.with_volume(Volume::new(MINE_AUDIO_BASE_VOLUME * settings.sfx_gain() * fade)),
        MineAmbience { path, fade },
    ));
}

pub fn apply_mine_music_volume(
    settings: Res<AudioSettings>,
    mut music: Query<(&mut PlaybackSettings, Option<&AudioSink>), With<MineMusic>>,
) {
    for (mut playback, sink) in &mut music {
        set_playing_volume(&mut playback, sink, MINE_AUDIO_BASE_VOLUME * settings.music_gain());
    }
}

pub fn fade_mine_ambience(
    mut commands: Commands,
    time: Res<Time>,
    mine_floor: Res<MineFloor>,
    settings: Res<AudioSettings>,
    mut ambience: Query<(Entity, &mut MineAmbience, &mut PlaybackSettings, Option<&AudioSink>)>,
) {
    let desired = ambience_for_mine_floor(*mine_floor);
    for (entity, mut bed, mut playback, sink) in &mut ambience {
        advance_ambience_fade(&mut bed, desired, time.delta_secs());
        if bed.path != desired && bed.fade <= 0.0 {
            commands.entity(entity).try_despawn();
        } else {
            let volume = MINE_AUDIO_BASE_VOLUME * settings.sfx_gain() * bed.fade;
            set_playing_volume(&mut playback, sink, volume);
        }
    }
}

fn advance_ambience_fade(bed: &mut MineAmbience, desired: &str, seconds: f32) {
    let direction = if bed.path == desired { 1.0 } else { -1.0 };
    bed.fade = (bed.fade + direction * seconds / AMBIENCE_FADE_SECONDS).clamp(0.0, 1.0);
}

fn ambience_for_mine_floor(mine_floor: MineFloor) -> &'static str {
    if mine_floor.number >= FIRST_DEEP_MINE_FLOOR {
        DEEP_AMBIENCE_PATH
    } else {
        BASE_AMBIENCE_PATH
    }
}

fn set_playing_volume(playback: &mut PlaybackSettings, sink: Option<&AudioSink>, volume: f32) {
    playback.volume = Volume::new(volume);
    if let Some(audio_sink) = sink {
        audio_sink.set_volume(volume);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::GameState;
    use bevy::audio::{Decodable, PlaybackMode};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn mine_audio_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::state::app::StatesPlugin))
            .init_asset::<AudioSource>()
            .init_state::<GameState>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(250)))
            .add_plugins(crate::audio::GameAudioPlugin);
        app.update();
        app
    }

    fn change_game_state(app: &mut App, game_state: GameState) {
        app.world_mut().resource_mut::<NextState<GameState>>().set(game_state);
        app.update();
    }

    fn change_mine_floor(app: &mut App, number: u16) {
        app.world_mut().resource_mut::<MineFloor>().number = number;
        app.update();
    }

    fn playing_audio(app: &mut App) -> Vec<(Entity, String, f32)> {
        let mut query = app.world_mut().query::<(Entity, &AudioPlayer, &PlaybackSettings)>();
        query.iter(app.world()).map(|(entity, player, playback)| {
            assert!(matches!(playback.mode, PlaybackMode::Loop));
            let path = player.0.path().unwrap().path().to_string_lossy().into_owned();
            (entity, path, playback.volume.get())
        }).collect()
    }

    fn playing_paths(app: &mut App) -> Vec<String> {
        let mut paths: Vec<_> = playing_audio(app).into_iter().map(|(_, path, _)| path).collect();
        paths.sort();
        paths
    }

    fn playing_sound(app: &mut App, wanted: &str) -> (Entity, f32) {
        let matches: Vec<_> = playing_audio(app).into_iter()
            .filter(|(_, path, _)| path == wanted)
            .map(|(entity, _, volume)| (entity, volume))
            .collect();
        assert_eq!(matches.len(), 1);
        matches[0]
    }

    fn assert_volume(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }

    #[test]
    fn entering_the_mine_starts_playable_looping_music_and_base_ambience_once() {
        let mut app = mine_audio_app();
        assert!(playing_audio(&mut app).is_empty());
        change_game_state(&mut app, GameState::Mine);
        app.update();
        assert_eq!(playing_paths(&mut app), [BASE_AMBIENCE_PATH, MINE_MUSIC_PATH]);
        for path in [MINE_MUSIC_PATH, BASE_AMBIENCE_PATH, DEEP_AMBIENCE_PATH] {
            let bytes = std::fs::read(std::path::Path::new("assets").join(path)).unwrap();
            let source = AudioSource { bytes: bytes.into() };
            assert!(source.decoder().take(4410).any(|sample| sample != 0));
        }
    }

    #[test]
    fn each_mine_floor_starts_with_its_matching_ambience() {
        for (number, expected) in [
            (0, BASE_AMBIENCE_PATH),
            (1, BASE_AMBIENCE_PATH),
            (2, BASE_AMBIENCE_PATH),
            (3, BASE_AMBIENCE_PATH),
            (4, BASE_AMBIENCE_PATH),
            (5, BASE_AMBIENCE_PATH),
            (6, DEEP_AMBIENCE_PATH),
            (7, DEEP_AMBIENCE_PATH),
            (8, DEEP_AMBIENCE_PATH),
            (9, DEEP_AMBIENCE_PATH),
            (10, DEEP_AMBIENCE_PATH),
        ] {
            let mut app = mine_audio_app();
            change_mine_floor(&mut app, number);
            change_game_state(&mut app, GameState::Mine);
            assert_eq!(playing_paths(&mut app), [expected, MINE_MUSIC_PATH]);
        }
    }

    #[test]
    fn crossing_between_mine_floors_crossfades_ambience_without_restarting_music() {
        let mut app = mine_audio_app();
        change_game_state(&mut app, GameState::Mine);
        let music = playing_sound(&mut app, MINE_MUSIC_PATH).0;
        let base = playing_sound(&mut app, BASE_AMBIENCE_PATH).0;

        change_mine_floor(&mut app, 5);
        assert_eq!(playing_sound(&mut app, BASE_AMBIENCE_PATH).0, base);

        change_mine_floor(&mut app, 6);
        assert_volume(playing_sound(&mut app, BASE_AMBIENCE_PATH).1, 0.19);
        assert_volume(playing_sound(&mut app, DEEP_AMBIENCE_PATH).1, 0.19);
        app.update();
        app.update();
        assert_eq!(playing_paths(&mut app), [DEEP_AMBIENCE_PATH, MINE_MUSIC_PATH]);
        assert_volume(playing_sound(&mut app, DEEP_AMBIENCE_PATH).1, 0.38);

        change_mine_floor(&mut app, 5);
        assert_volume(playing_sound(&mut app, DEEP_AMBIENCE_PATH).1, 0.19);
        assert_volume(playing_sound(&mut app, BASE_AMBIENCE_PATH).1, 0.19);
        app.update();
        app.update();
        assert_eq!(playing_paths(&mut app), [BASE_AMBIENCE_PATH, MINE_MUSIC_PATH]);
        assert_volume(playing_sound(&mut app, BASE_AMBIENCE_PATH).1, 0.38);
        assert_eq!(playing_sound(&mut app, MINE_MUSIC_PATH).0, music);
    }

    #[test]
    fn music_and_ambience_follow_their_own_volume_and_mute_settings() {
        let mut app = mine_audio_app();
        app.insert_resource(AudioSettings {
            music_enabled: true,
            music_volume: 0.5,
            sfx_enabled: true,
            sfx_volume: 0.25,
        });
        change_game_state(&mut app, GameState::Mine);
        assert_volume(playing_sound(&mut app, MINE_MUSIC_PATH).1, 0.19);
        assert_volume(playing_sound(&mut app, BASE_AMBIENCE_PATH).1, 0.095);

        app.world_mut().resource_mut::<AudioSettings>().music_enabled = false;
        app.update();
        assert_volume(playing_sound(&mut app, MINE_MUSIC_PATH).1, 0.0);
        assert_volume(playing_sound(&mut app, BASE_AMBIENCE_PATH).1, 0.095);

        app.world_mut().resource_mut::<AudioSettings>().music_enabled = true;
        app.world_mut().resource_mut::<AudioSettings>().sfx_enabled = false;
        change_mine_floor(&mut app, 6);
        assert_volume(playing_sound(&mut app, MINE_MUSIC_PATH).1, 0.19);
        assert_volume(playing_sound(&mut app, BASE_AMBIENCE_PATH).1, 0.0);
        assert_volume(playing_sound(&mut app, DEEP_AMBIENCE_PATH).1, 0.0);
    }

    #[test]
    fn leaving_the_mine_stops_music_and_both_ambience_beds_during_a_fade() {
        for destination in [GameState::Overworld, GameState::Forest, GameState::Dungeon, GameState::Title] {
            let mut app = mine_audio_app();
            change_game_state(&mut app, GameState::Mine);
            change_mine_floor(&mut app, 6);
            assert_eq!(playing_audio(&mut app).len(), 3);

            change_game_state(&mut app, destination);
            app.update();
            let remaining = playing_audio(&mut app).into_iter().map(|(_, path, _)| path).collect::<Vec<_>>();
            assert!(!remaining.iter().any(|path| {
                [MINE_MUSIC_PATH, BASE_AMBIENCE_PATH, DEEP_AMBIENCE_PATH].contains(&path.as_str())
            }));

            change_mine_floor(&mut app, 1);
            change_game_state(&mut app, GameState::Mine);
            assert_eq!(playing_paths(&mut app), [BASE_AMBIENCE_PATH, MINE_MUSIC_PATH]);
        }
    }
}
