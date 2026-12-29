use std::collections::HashMap;

use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::prelude::*;
use rand::Rng;
use serde::Deserialize;

use super::settings::AudioSettings;

const REGISTRY: &str = include_str!("../../assets/data/audio_cues.ron");

#[derive(Event, Clone, Copy, Debug, PartialEq)]
pub struct MiningSound {
    pub cue: &'static str,
    pub animation: Option<(&'static str, usize)>,
    pub gain: f32,
}

pub fn queue_mining_sound(
    commands: &mut Commands,
    cue: &'static str,
    animation: Option<(&'static str, usize)>,
    gain: f32,
) {
    commands.queue(move |world: &mut World| {
        if let Some(mut sounds) = world.get_resource_mut::<Events<MiningSound>>() {
            sounds.send(MiningSound {
                cue,
                animation,
                gain,
            });
        }
    });
}

pub fn register_mining_sounds(app: &mut App) {
    app.add_event::<MiningSound>()
        .add_systems(Startup, load_mining_sounds)
        .add_systems(
            PostUpdate,
            play_mining_sounds.run_if(resource_exists::<SoundEffectRegistry>),
        );
}

#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundEffectRegistry {
    cues: HashMap<String, SoundCue>,
    bindings: Vec<(String, usize, String)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SoundCue {
    files: Vec<String>,
    volume: f32,
    pitch_jitter: f32,
    cooldown_seconds: f32,
    bus: AudioBus,
    max_instances: usize,
    #[serde(skip)]
    clips: Vec<Handle<AudioSource>>,
    #[serde(skip)]
    last_played: Option<f64>,
    #[serde(skip)]
    next_variant: usize,
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
enum AudioBus {
    SfxWorld,
}

#[derive(Component)]
pub struct PlayingMiningSound(&'static str);

fn parse_registry() -> SoundEffectRegistry {
    ron::from_str(REGISTRY).expect("audio cue registry is valid")
}

fn load_mining_sounds(mut commands: Commands, server: Res<AssetServer>) {
    let mut registry = parse_registry();
    for cue in registry.cues.values_mut() {
        cue.clips = cue
            .files
            .iter()
            .map(|file| server.load(file.clone()))
            .collect();
    }
    commands.insert_resource(registry);
}

fn play_mining_sounds(
    mut commands: Commands,
    mut sounds: EventReader<MiningSound>,
    mut registry: ResMut<SoundEffectRegistry>,
    settings: Res<AudioSettings>,
    time: Res<Time>,
    playing: Query<&PlayingMiningSound>,
) {
    let mut started: Vec<&'static str> = Vec::new();
    let now = time.elapsed_secs_f64();
    for &MiningSound {
        cue: name,
        animation,
        gain,
    } in sounds.read()
    {
        if let Some((sprite_set, animation_frame)) = animation {
            let bound = registry.bindings.iter().any(|(set, frame, cue)| {
                set == sprite_set && *frame == animation_frame && cue == name
            });
            if !bound {
                continue;
            }
        }
        let active = playing.iter().filter(|sound| sound.0 == name).count()
            + started.iter().filter(|&&sound| sound == name).count();
        let Some(cue) = registry.cues.get_mut(name) else {
            continue;
        };
        let volume = match cue.bus {
            AudioBus::SfxWorld => cue.volume * settings.sfx_gain() * gain,
        };
        let cooling = cue
            .last_played
            .is_some_and(|last| now - last < f64::from(cue.cooldown_seconds));
        if volume <= 0.0 || active >= cue.max_instances || cooling || cue.clips.is_empty() {
            continue;
        }
        let clip = cue.clips[cue.next_variant].clone();
        cue.next_variant = (cue.next_variant + 1) % cue.clips.len();
        cue.last_played = Some(now);
        let speed = 1.0 + rand::thread_rng().gen_range(-1.0..=1.0) * cue.pitch_jitter;
        commands.spawn((
            AudioPlayer::new(clip),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::new(volume))
                .with_speed(speed),
            PlayingMiningSound(name),
        ));
        started.push(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<AudioSource>()
            .init_resource::<AudioSettings>();
        register_mining_sounds(&mut app);
        app.update();
        app
    }

    fn play(
        app: &mut App,
        cue: &'static str,
        frame: Option<usize>,
        gain: f32,
    ) -> Vec<(Handle<AudioSource>, f32, f32)> {
        let animation = frame.map(|frame| ("dwarf_m_pickaxe_swing", frame));
        app.world_mut().send_event(MiningSound {
            cue,
            animation,
            gain,
        });
        app.update();
        app.world_mut()
            .query::<(&AudioPlayer, &PlaybackSettings)>()
            .iter(app.world())
            .map(|(player, settings)| (player.0.clone(), settings.speed, settings.volume.get()))
            .collect()
    }

    fn reset_cooldown(app: &mut App, cue: &str) {
        let mut registry = app.world_mut().resource_mut::<SoundEffectRegistry>();
        registry.cues.get_mut(cue).unwrap().last_played = None;
    }

    #[test]
    fn every_registered_mining_cue_and_binding_has_existing_audio() {
        let registry = parse_registry();
        assert_eq!(registry.cues.len(), 14);
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio/sfx/mining");
        let mut registered = std::collections::BTreeSet::new();
        for (name, cue) in &registry.cues {
            let expected = match name.as_str() {
                name if name.starts_with("pick_hit_") => 3,
                "ladder_climb" => 4,
                _ => 1,
            };
            assert_eq!(cue.files.len(), expected, "{name}");
            assert!(expected != 3 || cue.pitch_jitter == 0.05, "{name}");
            assert!(cue.bus == AudioBus::SfxWorld && cue.volume > 0.0 && cue.max_instances > 0);
            for file in &cue.files {
                let path = folder.join(std::path::Path::new(file).file_name().unwrap());
                assert!(path.is_file() && registered.insert(path), "{file}");
            }
        }
        assert_eq!(
            registered.len(),
            std::fs::read_dir(&folder).unwrap().count()
        );
        for (sprite_set, animation_frame, cue) in &registry.bindings {
            assert_eq!(
                (sprite_set.as_str(), *animation_frame),
                ("dwarf_m_pickaxe_swing", 3)
            );
            assert!(registry.cues.contains_key(cue), "{cue}");
        }
    }

    #[test]
    fn bound_frame_cycles_variants_within_pitch_range_and_other_frames_stay_silent() {
        let mut app = audio_app();
        assert!(play(&mut app, "pick_hit_metal", Some(2), 1.0).is_empty());
        assert!(play(&mut app, "unknown_cue", None, 1.0).is_empty());
        let clips = app.world().resource::<SoundEffectRegistry>().cues["pick_hit_metal"]
            .clips
            .clone();
        for variant in 0..4 {
            reset_cooldown(&mut app, "pick_hit_metal");
            let current = play(&mut app, "pick_hit_metal", Some(3), 1.0);
            assert_eq!(current.len(), variant + 1);
            assert!(current.iter().any(|player| player.0 == clips[variant % 3]));
            assert!(current
                .iter()
                .all(|player| (0.95..=1.05).contains(&player.1)));
        }
    }

    #[test]
    fn gain_scales_volume_while_cooldown_instance_limit_and_muting_block_sounds() {
        let mut app = audio_app();
        play(&mut app, "pick_hit_metal", None, 1.0);
        reset_cooldown(&mut app, "pick_hit_metal");
        let played = play(&mut app, "pick_hit_metal", None, 0.501_187_2);
        assert_eq!(played.len(), 2);
        assert!((played[0].2.max(played[1].2) - 0.42).abs() < 1e-5);
        assert!((played[0].2.min(played[1].2) / 0.42 - 0.501_187_2).abs() < 1e-4);
        assert_eq!(play(&mut app, "pick_hit_metal", None, 1.0).len(), 2);
        for _ in 0..3 {
            reset_cooldown(&mut app, "pick_hit_metal");
            play(&mut app, "pick_hit_metal", None, 1.0);
        }
        assert_eq!(play(&mut app, "pick_hit_metal", None, 0.0).len(), 4);
        app.world_mut().resource_mut::<AudioSettings>().sfx_enabled = false;
        reset_cooldown(&mut app, "ladder_climb");
        assert_eq!(play(&mut app, "ladder_climb", None, 1.0).len(), 4);
    }
}
