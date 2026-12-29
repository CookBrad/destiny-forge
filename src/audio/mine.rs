use bevy::audio::{AudioPlayer, AudioSink, AudioSinkPlayback, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::audio::AudioSettings;

const MINE_MUSIC_PATH: &str = "audio/music/mine_upper.ogg";
const BASE_AMBIENCE_PATH: &str = "audio/ambience/ambience_upper_base.ogg";
const MINE_AUDIO_BASE_VOLUME: f32 = 0.38;

#[derive(Component)]
pub struct MineMusic;

#[derive(Component)]
pub struct MineAmbienceBed;

pub fn start_mine_audio(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<AudioSettings>,
    existing: Query<Entity, Or<(With<MineMusic>, With<MineAmbienceBed>)>>,
) {
    if existing.is_empty() {
        commands.spawn((
            looping_audio(&asset_server, MINE_MUSIC_PATH, settings.music_gain()),
            MineMusic,
        ));
        commands.spawn((
            looping_audio(&asset_server, BASE_AMBIENCE_PATH, settings.sfx_gain()),
            MineAmbienceBed,
        ));
    }
}

fn looping_audio(asset_server: &AssetServer, path: &'static str, gain: f32) -> (AudioPlayer, PlaybackSettings) {
    (
        AudioPlayer::new(asset_server.load(path)),
        PlaybackSettings::LOOP.with_volume(Volume::new(MINE_AUDIO_BASE_VOLUME * gain)),
    )
}

pub fn stop_mine_audio(
    mut commands: Commands,
    audio: Query<Entity, Or<(With<MineMusic>, With<MineAmbienceBed>)>>,
) {
    for entity in &audio {
        commands.entity(entity).try_despawn();
    }
}

pub fn apply_mine_music_volume(
    settings: Res<AudioSettings>,
    mut music: Query<(&mut PlaybackSettings, Option<&AudioSink>), With<MineMusic>>,
) {
    for (mut playback, sink) in &mut music {
        set_playing_volume(&mut playback, sink, MINE_AUDIO_BASE_VOLUME * settings.music_gain());
    }
}

fn set_playing_volume(playback: &mut PlaybackSettings, sink: Option<&AudioSink>, volume: f32) {
    playback.volume = Volume::new(volume);
    if let Some(audio_sink) = sink {
        audio_sink.set_volume(volume);
    }
}

pub fn apply_mine_ambience_volume(
    settings: Res<AudioSettings>,
    mut ambience: Query<(&mut PlaybackSettings, Option<&AudioSink>), With<MineAmbienceBed>>,
) {
    for (mut playback, audio_sink) in &mut ambience {
        set_playing_volume(&mut playback, audio_sink, MINE_AUDIO_BASE_VOLUME * settings.sfx_gain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::GameState;
    use bevy::audio::{Decodable, PlaybackMode};

    #[test]
    fn entering_the_mine_starts_playable_looping_music_and_base_ambience_once() {
        let mut app = mine_audio_app();
        assert!(playing_audio(&mut app).is_empty());
        change_game_state(&mut app, GameState::Mine);
        let music = playing_sound(&mut app, MINE_MUSIC_PATH).0;
        let ambience = playing_sound(&mut app, BASE_AMBIENCE_PATH).0;
        app.update();

        assert_eq!(playing_paths(&mut app), [BASE_AMBIENCE_PATH, MINE_MUSIC_PATH]);
        assert_eq!(playing_sound(&mut app, MINE_MUSIC_PATH).0, music);
        assert_eq!(playing_sound(&mut app, BASE_AMBIENCE_PATH).0, ambience);
        for path in [MINE_MUSIC_PATH, BASE_AMBIENCE_PATH] {
            let bytes = std::fs::read(std::path::Path::new("assets").join(path)).unwrap();
            let source = AudioSource { bytes: bytes.into() };
            assert!(source.decoder().take(4410).any(|sample| sample != 0));
        }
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
        app.update();
        assert_volume(playing_sound(&mut app, MINE_MUSIC_PATH).1, 0.19);
        assert_volume(playing_sound(&mut app, BASE_AMBIENCE_PATH).1, 0.0);
    }

    #[test]
    fn leaving_the_mine_stops_music_and_ambience() {
        for destination in [GameState::Overworld, GameState::Forest, GameState::Dungeon, GameState::Title] {
            let mut app = mine_audio_app();
            change_game_state(&mut app, GameState::Mine);
            assert_eq!(playing_paths(&mut app), [BASE_AMBIENCE_PATH, MINE_MUSIC_PATH]);

            change_game_state(&mut app, destination);
            app.update();
            let remaining = playing_paths(&mut app);
            assert!(!remaining.iter().any(|path| {
                [MINE_MUSIC_PATH, BASE_AMBIENCE_PATH].contains(&path.as_str())
            }));

            change_game_state(&mut app, GameState::Mine);
            assert_eq!(playing_paths(&mut app), [BASE_AMBIENCE_PATH, MINE_MUSIC_PATH]);
        }
    }

    fn mine_audio_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::state::app::StatesPlugin))
            .init_asset::<AudioSource>()
            .init_state::<GameState>()
            .add_plugins(crate::audio::GameAudioPlugin);
        app.update();
        app
    }

    fn change_game_state(app: &mut App, game_state: GameState) {
        app.world_mut().resource_mut::<NextState<GameState>>().set(game_state);
        app.update();
    }

    fn playing_sound(app: &mut App, wanted: &str) -> (Entity, f32) {
        let matches: Vec<_> = playing_audio(app)
            .into_iter()
            .filter(|(_, path, _)| path == wanted)
            .map(|(entity, _, volume)| (entity, volume))
            .collect();
        assert_eq!(matches.len(), 1);
        matches[0]
    }

    fn playing_paths(app: &mut App) -> Vec<String> {
        let mut paths: Vec<_> = playing_audio(app).into_iter().map(|(_, path, _)| path).collect();
        paths.sort();
        paths
    }

    fn playing_audio(app: &mut App) -> Vec<(Entity, String, f32)> {
        let mut query = app.world_mut().query::<(Entity, &AudioPlayer, &PlaybackSettings)>();
        query
            .iter(app.world())
            .map(|(entity, player, playback)| {
                assert!(matches!(playback.mode, PlaybackMode::Loop));
                let path = player.0.path().unwrap().path().to_string_lossy().into_owned();
                (entity, path, playback.volume.get())
            })
            .collect()
    }

    fn assert_volume(actual: f32, expected: f32) {
        assert!((actual - expected).abs() < 0.0001, "{actual} != {expected}");
    }
}
