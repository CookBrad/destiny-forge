use bevy::audio::{AudioPlayer, AudioSink, PlaybackSettings, Volume};
use bevy::prelude::*;

#[derive(Component)]
pub struct DungeonMusic;

pub const DUNGEON_MUSIC_BASE_VOLUME: f32 = 0.38;

const DUNGEON_MUSIC_PATH: &str = "audio/dungeon_music.mp3";

pub fn start_dungeon_music(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    settings: Res<crate::audio::AudioSettings>,
    existing: Query<Entity, With<DungeonMusic>>,
) {
    if !existing.is_empty() {
        return;
    }

    let volume = settings.music_gain() * DUNGEON_MUSIC_BASE_VOLUME;
    commands.spawn((
        AudioPlayer::new(asset_server.load(DUNGEON_MUSIC_PATH)),
        PlaybackSettings::LOOP.with_volume(Volume::new(volume)),
        DungeonMusic,
    ));
}

pub fn stop_dungeon_music(mut commands: Commands, music: Query<Entity, With<DungeonMusic>>) {
    for entity in &music {
        commands.entity(entity).try_despawn();
    }
}

pub fn pause_dungeon_music(music: Query<&AudioSink, With<DungeonMusic>>) {
    for sink in &music {
        sink.pause();
    }
}

pub fn resume_dungeon_music(music: Query<&AudioSink, With<DungeonMusic>>) {
    for sink in &music {
        if sink.is_paused() {
            sink.play();
        }
    }
}

const HOMESTEAD_DAY_MUSIC_PATH: &str = "audio/music/homestead_spring_day.ogg";
const HOMESTEAD_EVENING_MUSIC_PATH: &str = "audio/music/homestead_evening.ogg";
const HOMESTEAD_MUSIC_BASE_VOLUME: f32 = 0.38;
const HOMESTEAD_MUSIC_FADE_SECONDS: f32 = 0.5;

#[derive(Component)]
pub struct HomesteadMusic {
    path: &'static str,
    fade: f32,
}

pub fn play_homestead_music(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    time: Res<Time>,
    clock: Res<crate::core::DayClock>,
    settings: Res<crate::audio::AudioSettings>,
    mut music: Query<(Entity, &mut HomesteadMusic, &mut PlaybackSettings, Option<&AudioSink>)>,
) {
    use crate::core::day_cycle::DayPhase;
    let desired = match clock.phase {
        DayPhase::Morning | DayPhase::Afternoon => HOMESTEAD_DAY_MUSIC_PATH,
        DayPhase::Evening => HOMESTEAD_EVENING_MUSIC_PATH,
    };
    let volume = settings.music_gain() * HOMESTEAD_MUSIC_BASE_VOLUME;
    let mut start = music.is_empty();
    for (entity, mut current, mut playback, sink) in &mut music {
        current.advance_fade(desired, time.delta_secs());
        if current.path != desired && current.fade <= 0.0 {
            commands.entity(entity).try_despawn();
            start = true;
        } else {
            current.apply_volume(&mut playback, sink, volume);
        }
    }
    if start {
        commands.spawn((
            AudioPlayer::new(asset_server.load(desired)),
            PlaybackSettings::LOOP.with_volume(Volume::ZERO),
            HomesteadMusic { path: desired, fade: 0.0 },
        ));
    }
}

impl HomesteadMusic {
    fn advance_fade(&mut self, desired: &str, elapsed_seconds: f32) {
        let step = elapsed_seconds / HOMESTEAD_MUSIC_FADE_SECONDS;
        if self.path == desired {
            self.fade = (self.fade + step).min(1.0);
        } else {
            self.fade = (self.fade - step).max(0.0);
        }
    }

    fn apply_volume(&self, playback: &mut PlaybackSettings, sink: Option<&AudioSink>, volume: f32) {
        playback.volume = Volume::new(volume * self.fade);
        if let Some(sink) = sink {
            bevy::audio::AudioSinkPlayback::set_volume(sink, playback.volume.get());
        }
    }
}

pub fn stop_homestead_music(mut commands: Commands, music: Query<Entity, With<HomesteadMusic>>) {
    for entity in &music {
        commands.entity(entity).try_despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioSettings;
    use crate::core::day_cycle::{DayClock, DayPhase};
    use crate::core::GameState;
    use bevy::audio::{Decodable, PlaybackMode};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn morning_and_afternoon_keep_the_same_looping_day_music() {
        let mut application = homestead_audio_application();
        assert!(playing_music(&mut application).is_empty());
        change_game_state(&mut application, GameState::Overworld);
        wait_for_music_fade(&mut application);
        let morning = assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME);
        application.world_mut().resource_mut::<DayClock>().tick(90.0);
        assert_eq!(application.world().resource::<DayClock>().phase, DayPhase::Afternoon);
        wait_for_music_fade(&mut application);
        assert_eq!(assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME), morning);
    }

    #[test]
    fn entering_the_homestead_in_the_afternoon_plays_day_music() {
        let mut application = homestead_audio_application();
        application.world_mut().resource_mut::<DayClock>().phase = DayPhase::Afternoon;
        change_game_state(&mut application, GameState::Overworld);
        wait_for_music_fade(&mut application);
        assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME);
    }

    #[test]
    fn evening_music_continues_until_sleep_returns_the_day_music() {
        let mut application = homestead_audio_application();
        application.insert_resource(DayClock::from_saved(3, DayPhase::Evening));
        change_game_state(&mut application, GameState::Overworld);
        wait_for_music_fade(&mut application);
        let evening = assert_playing(&mut application, "audio/music/homestead_evening.ogg", FULL_VOLUME);
        application.world_mut().resource_mut::<DayClock>().tick(300.0);
        assert_eq!(application.world().resource::<DayClock>().phase, DayPhase::Evening);
        wait_for_music_fade(&mut application);
        assert_eq!(assert_playing(&mut application, "audio/music/homestead_evening.ogg", FULL_VOLUME), evening);
        application.world_mut().resource_mut::<DayClock>().sleep();
        wait_for_music_fade(&mut application);
        application.update();
        wait_for_music_fade(&mut application);
        assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME);
    }

    #[test]
    fn switching_to_evening_fades_out_day_music_before_fading_in_evening_music() {
        let mut application = homestead_audio_application();
        application.world_mut().resource_mut::<DayClock>().phase = DayPhase::Afternoon;
        change_game_state(&mut application, GameState::Overworld);
        assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", 0.0);
        application.update();
        assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME / 2.0);
        application.update();
        assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME);

        application.world_mut().resource_mut::<DayClock>().tick(90.0);
        application.update();
        assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME / 2.0);
        application.update();
        assert_playing(&mut application, "audio/music/homestead_evening.ogg", 0.0);
        application.update();
        assert_playing(&mut application, "audio/music/homestead_evening.ogg", FULL_VOLUME / 2.0);
        application.update();
        assert_playing(&mut application, "audio/music/homestead_evening.ogg", FULL_VOLUME);
    }

    #[test]
    fn leaving_the_homestead_stops_day_and_evening_music() {
        for destination in [GameState::Title, GameState::Forest, GameState::Mine, GameState::Dungeon] {
            let mut application = homestead_audio_application();
            change_game_state(&mut application, GameState::Overworld);
            wait_for_music_fade(&mut application);
            assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME);
            change_game_state(&mut application, destination.clone());
            wait_for_music_fade(&mut application);
            assert!(playing_music(&mut application).is_empty());

            application.world_mut().resource_mut::<DayClock>().phase = DayPhase::Afternoon;
            change_game_state(&mut application, GameState::Title);
            change_game_state(&mut application, GameState::Overworld);
            wait_for_music_fade(&mut application);
            application.world_mut().resource_mut::<DayClock>().phase = DayPhase::Evening;
            application.update();
            assert_playing(&mut application, "audio/music/homestead_spring_day.ogg", FULL_VOLUME / 2.0);
            application.update();
            assert_playing(&mut application, "audio/music/homestead_evening.ogg", 0.0);
            change_game_state(&mut application, destination.clone());
            wait_for_music_fade(&mut application);
            assert!(playing_music(&mut application).is_empty());
        }
    }

    #[test]
    fn homestead_music_follows_music_volume_and_mute_settings() {
        for (phase, path) in [
            (DayPhase::Morning, "audio/music/homestead_spring_day.ogg"),
            (DayPhase::Evening, "audio/music/homestead_evening.ogg"),
        ] {
            let mut application = homestead_audio_application();
            application.world_mut().resource_mut::<DayClock>().phase = phase;
            application.world_mut().resource_mut::<AudioSettings>().music_volume = 0.5;
            change_game_state(&mut application, GameState::Overworld);
            wait_for_music_fade(&mut application);
            assert_playing(&mut application, path, FULL_VOLUME / 2.0);
            application.world_mut().resource_mut::<AudioSettings>().music_enabled = false;
            application.update();
            assert_playing(&mut application, path, 0.0);
            application.world_mut().resource_mut::<AudioSettings>().music_enabled = true;
            application.world_mut().resource_mut::<AudioSettings>().music_volume = 1.0;
            application.update();
            assert_playing(&mut application, path, FULL_VOLUME);
        }
    }

    #[test]
    fn both_homestead_music_files_are_decodable() {
        for path in [HOMESTEAD_DAY_MUSIC_PATH, HOMESTEAD_EVENING_MUSIC_PATH] {
            let bytes = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(path)).unwrap();
            let source = AudioSource { bytes: bytes.into() };
            assert!(source.decoder().next().is_some(), "{path}");
        }
    }

    const FULL_VOLUME: f32 = 0.38;

    fn homestead_audio_application() -> App {
        let mut application = App::new();
        application.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::state::app::StatesPlugin))
            .init_asset::<AudioSource>()
            .init_state::<GameState>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(250)))
            .add_plugins(crate::audio::GameAudioPlugin);
        application.update();
        application
    }

    fn change_game_state(application: &mut App, game_state: GameState) {
        application.world_mut().resource_mut::<NextState<GameState>>().set(game_state);
        application.update();
    }

    fn wait_for_music_fade(application: &mut App) {
        application.update();
        application.update();
        application.update();
    }

    fn assert_playing(application: &mut App, expected_path: &str, expected_volume: f32) -> Entity {
        let music = playing_music(application);
        assert_eq!(music.len(), 1);
        assert_eq!(music[0].1, expected_path);
        assert!((music[0].2 - expected_volume).abs() < 0.0001, "{} != {}", music[0].2, expected_volume);
        music[0].0
    }
    fn playing_music(application: &mut App) -> Vec<(Entity, String, f32)> {
        let mut query = application.world_mut().query::<(Entity, &AudioPlayer, &PlaybackSettings, &HomesteadMusic)>();
        query.iter(application.world()).map(|(entity, player, playback, _)| {
            assert!(matches!(playback.mode, PlaybackMode::Loop));
            (entity, player.0.path().unwrap().path().to_string_lossy().into_owned(), playback.volume.get())
        }).collect()
    }

}
