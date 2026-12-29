use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::farming::cardinal_facing_step;
use crate::graphics::painted_sprites::PaintedSprites;

use super::sprites::PLAYER_SPRITE_HEIGHT;

const HERO_RUN_FRAME_SECONDS: f32 = 0.09;
const HERO_RUN_FRAME_COUNT: usize = 8;
const HERO_RUN_CELL: Vec2 = Vec2::new(192.0, 224.0);
const HERO_RUN_PIN: Vec2 = Vec2::new(96.0, 214.0);
const HERO_IDLE_FRAME_SECONDS: f32 = 0.18;
const HERO_IDLE_FRAME_COUNT: usize = 6;
const HERO_IDLE_PIN: Vec2 = Vec2::new(96.0, 220.0);

#[derive(Component, Default)]
pub(crate) struct HeroRunAnimation {
    elapsed_seconds: f32,
    idling: bool,
    facing: HeroFacing,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum HeroFacing {
    #[default]
    Down,
    Up,
    Left,
    Right,
}

#[derive(Component)]
pub(crate) struct HeroRunGlow;

pub(crate) fn hero_run_glow_bundle() -> impl Bundle {
    (
        Sprite::default(),
        Transform::from_translation(Vec3::new(0.0, 0.0, 0.05)),
        Visibility::Hidden,
        HeroRunGlow,
    )
}

pub(crate) fn turn_hero_toward(animation: &mut HeroRunAnimation, movement: Vec2) {
    animation.facing = match cardinal_facing_step(movement) {
        (1, 0) => HeroFacing::Right,
        (-1, 0) => HeroFacing::Left,
        (0, 1) => HeroFacing::Up,
        _ => HeroFacing::Down,
    };
}

pub(crate) fn paint_hero_run(
    painted: &PaintedSprites,
    animation: &mut HeroRunAnimation,
    sprite: &mut Sprite,
    delta_seconds: f32,
) {
    if animation.idling {
        animation.elapsed_seconds = 0.0;
        animation.idling = false;
    }
    let frame = next_hero_frame(
        animation,
        HERO_RUN_FRAME_SECONDS,
        HERO_RUN_FRAME_COUNT,
        delta_seconds,
    );
    let (set_id, _, pin) = hero_clip(animation);
    paint_hero_run_layer(painted, sprite, set_id, frame, pin);
    sprite.flip_x = animation.facing == HeroFacing::Left;
}

fn next_hero_frame(
    animation: &mut HeroRunAnimation,
    frame_seconds: f32,
    frame_count: usize,
    delta_seconds: f32,
) -> usize {
    let frame = ((animation.elapsed_seconds / frame_seconds) + 1.0e-3) as usize % frame_count;
    animation.elapsed_seconds =
        (animation.elapsed_seconds + delta_seconds.max(0.0)) % (frame_seconds * frame_count as f32);
    frame
}

fn hero_clip(animation: &HeroRunAnimation) -> (&'static str, &'static str, Vec2) {
    match (animation.idling, animation.facing) {
        (false, HeroFacing::Down) => ("hero_walk_down", "hero_walk_down_glow", HERO_IDLE_PIN),
        (false, HeroFacing::Up) => ("hero_walk_up", "hero_walk_up_glow", HERO_IDLE_PIN),
        (false, HeroFacing::Left | HeroFacing::Right) => {
            ("hero_run", "hero_run_glow", HERO_RUN_PIN)
        }
        (true, HeroFacing::Down) => ("hero_idle_front", "hero_idle_front_glow", HERO_IDLE_PIN),
        (true, HeroFacing::Up) => ("hero_idle_back", "hero_idle_back_glow", HERO_IDLE_PIN),
        (true, HeroFacing::Left | HeroFacing::Right) => {
            ("hero_idle", "hero_idle_glow", HERO_IDLE_PIN)
        }
    }
}

fn paint_hero_run_layer(
    painted: &PaintedSprites,
    sprite: &mut Sprite,
    set_id: &str,
    frame: usize,
    pin: Vec2,
) {
    painted.paint_sprite(sprite, set_id, 0);
    let start = HERO_RUN_CELL.x * frame as f32;
    sprite.rect = Some(Rect::new(
        start,
        0.0,
        start + HERO_RUN_CELL.x,
        HERO_RUN_CELL.y,
    ));
    sprite.anchor = hero_run_anchor(sprite.custom_size.unwrap_or(HERO_RUN_CELL), pin);
}

fn hero_run_anchor(size: Vec2, pin: Vec2) -> Anchor {
    let pin = Vec2::new(pin.x / HERO_RUN_CELL.x - 0.5, 0.5 - pin.y / HERO_RUN_CELL.y);
    let feet = Vec2::new(0.0, -PLAYER_SPRITE_HEIGHT * 0.5);
    Anchor::Custom(pin - feet / size)
}

pub(crate) fn paint_hero_idle(
    painted: &PaintedSprites,
    animation: &mut HeroRunAnimation,
    sprite: &mut Sprite,
    delta_seconds: f32,
) {
    if !animation.idling {
        animation.elapsed_seconds = 0.0;
        animation.idling = true;
    }
    let frame = next_hero_frame(
        animation,
        HERO_IDLE_FRAME_SECONDS,
        HERO_IDLE_FRAME_COUNT,
        delta_seconds,
    );
    let (set_id, _, pin) = hero_clip(animation);
    paint_hero_run_layer(painted, sprite, set_id, frame, pin);
    sprite.flip_x = animation.facing == HeroFacing::Left;
}

pub(crate) fn paint_hero_run_glow(
    painted: &PaintedSprites,
    hero: &Sprite,
    animation: &HeroRunAnimation,
    glow: &mut Sprite,
    visibility: &mut Visibility,
) {
    let frame = hero
        .rect
        .map(|rect| (rect.min.x / HERO_RUN_CELL.x) as usize)
        .unwrap_or(0);
    let (_, set_id, pin) = hero_clip(animation);
    paint_hero_run_layer(painted, glow, set_id, frame, pin);
    glow.flip_x = hero.flip_x;
    *visibility = Visibility::Visible;
}

pub(crate) fn restore_existing_hero(sprite: &mut Sprite, animation: &mut HeroRunAnimation) {
    sprite.rect = None;
    super::sprites::restore_exploration_player_size(sprite);
    animation.elapsed_seconds = 0.0;
    animation.idling = false;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::register_sprite_registry;
    use crate::input::action_state_after_pressing;
    use crate::overworld::eating::{play_homestead_eat_cycle, HomesteadEatCycle};
    use crate::overworld::movement::{
        animate_overworld_player, exploration_movement, ExplorationMap, OverworldPlayer,
        OverworldVelocity,
    };
    use crate::overworld::sprites::OverworldArt;

    #[test]
    fn the_hero_runs_with_a_matching_glow_and_returns_to_idle_when_stopped() {
        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        let mut frames = Vec::new();
        press(&mut app, KeyCode::KeyD);
        for _ in 0..9 {
            app.update();
            let body = app.world().get::<Sprite>(player).unwrap().clone();
            let layer = app.world().get::<Sprite>(glow).unwrap().clone();
            assert_eq!(path(&app, &body), "player/hero/hero_run.png");
            assert_eq!(path(&app, &layer), "player/hero/hero_run_glow.png");
            assert_eq!(body.rect, layer.rect);
            assert_eq!(body.anchor, layer.anchor);
            assert_eq!(body.custom_size, Some(Vec2::new(48.0, 56.0)));
            assert_eq!(layer.custom_size, Some(Vec2::new(48.0, 56.0)));
            assert_eq!(
                app.world().get::<Visibility>(glow),
                Some(&Visibility::Visible)
            );
            frames.push((body.rect.unwrap().min.x / 192.0) as usize);
        }
        assert_eq!(frames, vec![0, 1, 2, 3, 4, 5, 6, 7, 0]);
        let body = app.world().get::<Sprite>(player).unwrap().clone();
        let size = body.custom_size.unwrap();
        let pin = Vec2::new(0.0, 0.5 - 214.0 / 224.0);
        let feet = (pin - body.anchor.as_vec()) * size;
        assert!((feet - Vec2::new(0.0, -14.0)).length() < 0.001);
        let layer = app.world().get::<Sprite>(glow).unwrap();
        let glow_feet = (pin - layer.anchor.as_vec()) * layer.custom_size.unwrap();
        assert!((glow_feet - Vec2::new(0.0, -14.0)).length() < 0.001);

        press(&mut app, KeyCode::KeyE);
        app.update();
        assert_idle(&app, player, glow);
    }

    fn hero_app() -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .insert_resource(action_state_after_pressing(&[], &[]))
            .insert_resource(ExplorationMap {
                solids: Vec::new(),
                world_width: 2_000.0,
                world_height: 2_000.0,
                pixel_zoom: 1.0,
            })
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                0.09,
            )))
            .add_systems(Startup, load_painted_sprites)
            .add_systems(
                Update,
                (exploration_movement, animate_overworld_player).chain(),
            );
        let art = app.world_mut().resource_scope(
            |world, mut layouts: Mut<Assets<TextureAtlasLayout>>| {
                world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
                    OverworldArt::load(world.resource::<AssetServer>(), &mut layouts, &mut images)
                })
            },
        );
        app.insert_resource(art);
        app
    }

    fn spawn_hero(app: &mut App) -> (Entity, Entity) {
        let idle = app.world().resource::<OverworldArt>().player.idle[0].clone();
        let player = app
            .world_mut()
            .spawn((
                crate::overworld::sprites::exploration_player_sprite(idle),
                Transform::from_xyz(400.0, 400.0, 5.0),
                OverworldPlayer,
                OverworldVelocity::default(),
                HeroRunAnimation::default(),
            ))
            .id();
        let glow = app.world_mut().spawn(hero_run_glow_bundle()).id();
        app.world_mut().entity_mut(player).add_child(glow);
        (player, glow)
    }

    fn press(app: &mut App, key: KeyCode) {
        app.insert_resource(action_state_after_pressing(&[key], &[]));
    }

    fn path(app: &App, sprite: &Sprite) -> String {
        app.world()
            .resource::<AssetServer>()
            .get_path(sprite.image.id())
            .unwrap()
            .path()
            .to_string_lossy()
            .into_owned()
    }

    fn assert_idle(app: &App, player: Entity, glow: Entity) {
        let body = app.world().get::<Sprite>(player).unwrap();
        let layer = app.world().get::<Sprite>(glow).unwrap();
        assert_eq!(path(app, body), "player/hero/hero_idle.png");
        assert_eq!(path(app, layer), "player/hero/hero_idle_glow.png");
        assert_eq!(body.rect, layer.rect);
        assert!(body.rect.is_some());
        assert_eq!(layer.flip_x, body.flip_x);
        let pin = Vec2::new(0.0, 0.5 - 220.0 / 224.0);
        for sprite in [body, layer] {
            let size = sprite.custom_size.unwrap();
            assert_eq!(size, Vec2::new(48.0, 56.0));
            let feet = (pin - sprite.anchor.as_vec()) * size;
            assert!((feet - Vec2::new(0.0, -14.0)).length() < 0.001);
        }
        assert_eq!(
            app.world().get::<Visibility>(glow),
            Some(&Visibility::Visible)
        );
    }

    fn assert_double_sized_dwarf(body: &Sprite) {
        let size = body.custom_size.unwrap();
        assert_eq!(size, Vec2::new(32.0, 56.0));
        let feet = (Vec2::new(0.0, -0.5) - body.anchor.as_vec()) * size;
        assert!((feet - Vec2::new(0.0, -14.0)).length() < 0.001);
    }

    #[test]
    fn the_running_hero_and_its_glow_flip_only_when_facing_left() {
        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        for (key, flipped) in [
            (KeyCode::KeyA, true),
            (KeyCode::KeyW, false),
            (KeyCode::KeyD, false),
            (KeyCode::KeyA, true),
        ] {
            press(&mut app, key);
            app.update();
            assert_eq!(app.world().get::<Sprite>(player).unwrap().flip_x, flipped);
            assert_eq!(app.world().get::<Sprite>(glow).unwrap().flip_x, flipped);
        }
        press(&mut app, KeyCode::KeyE);
        app.update();
        assert_idle(&app, player, glow);
        assert!(app.world().get::<Sprite>(player).unwrap().flip_x);
    }

    #[test]
    fn the_forest_and_mine_hero_is_double_sized_when_idle_and_walking() {
        let mut app = hero_app();
        let (player, _) = spawn_hero(&mut app);
        app.world_mut()
            .entity_mut(player)
            .remove::<HeroRunAnimation>();
        app.update();
        assert_double_sized_dwarf(app.world().get::<Sprite>(player).unwrap());

        crate::overworld::sprites::double_exploration_player_size(
            &mut app.world_mut().get_mut::<Sprite>(player).unwrap(),
            Vec2::new(48.0, 60.0),
        );
        press(&mut app, KeyCode::KeyD);
        app.update();
        app.update();
        let body = app.world().get::<Sprite>(player).unwrap();
        assert!(path(&app, body).starts_with("player/non-combat/dwarf_m_run_anim_f"));
        assert_double_sized_dwarf(body);

        press(&mut app, KeyCode::KeyE);
        app.update();
        let body = app.world().get::<Sprite>(player).unwrap();
        assert_eq!(
            path(&app, body),
            "player/non-combat/dwarf_m_idle_anim_f0.png"
        );
        assert_double_sized_dwarf(body);
    }

    #[test]
    fn eating_while_running_restores_the_existing_hero_and_hides_the_glow() {
        use bevy::ecs::system::RunSystemOnce;

        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        press(&mut app, KeyCode::KeyD);
        app.update();
        app.world_mut()
            .entity_mut(player)
            .insert(HomesteadEatCycle::default());
        app.world_mut()
            .run_system_once(play_homestead_eat_cycle)
            .unwrap();
        let body = app.world().get::<Sprite>(player).unwrap();
        assert_eq!(
            path(&app, body),
            "player/non-combat/dwarf_m_eat_anim_f0.png"
        );
        assert_eq!(body.rect, None);
        assert_double_sized_dwarf(body);
        assert_eq!(
            app.world().get::<Visibility>(glow),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn the_standing_hero_loops_six_idle_frames_and_restarts_running_from_the_first_frame() {
        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        press(&mut app, KeyCode::KeyD);
        app.update();
        press(&mut app, KeyCode::KeyE);
        let mut frames = Vec::new();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            0.18,
        )));
        for _ in 0..7 {
            app.update();
            assert_idle(&app, player, glow);
            frames.push(
                (app.world()
                    .get::<Sprite>(player)
                    .unwrap()
                    .rect
                    .unwrap()
                    .min
                    .x
                    / 192.0) as usize,
            );
        }
        assert_eq!(frames, vec![0, 1, 2, 3, 4, 5, 0]);

        press(&mut app, KeyCode::KeyA);
        app.update();
        let body = app.world().get::<Sprite>(player).unwrap();
        assert_eq!(path(&app, body), "player/hero/hero_run.png");
        assert_eq!(body.rect.unwrap().min.x, 0.0);

        press(&mut app, KeyCode::KeyE);
        app.update();
        assert_idle(&app, player, glow);
        let body = app.world().get::<Sprite>(player).unwrap();
        assert_eq!(body.rect.unwrap().min.x, 0.0);
        assert!(body.flip_x);
    }

    #[test]
    fn finishing_a_meal_returns_the_hero_to_the_first_painted_idle_frame() {
        use bevy::ecs::system::RunSystemOnce;

        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        press(&mut app, KeyCode::KeyA);
        app.update();
        app.world_mut()
            .entity_mut(player)
            .insert(HomesteadEatCycle {
                elapsed_secs: HomesteadEatCycle::duration_secs(),
            });
        app.world_mut()
            .run_system_once(play_homestead_eat_cycle)
            .unwrap();
        app.world_mut().flush();
        assert!(app.world().get::<HomesteadEatCycle>(player).is_none());
        assert_idle(&app, player, glow);
        let body = app.world().get::<Sprite>(player).unwrap();
        assert_eq!(body.rect.unwrap().min.x, 0.0);
        assert!(body.flip_x);

        press(&mut app, KeyCode::KeyE);
        app.update();
        assert_idle(&app, player, glow);
    }

    #[test]
    fn the_walking_hero_shows_its_front_or_back_with_matching_glow() {
        for (key, clip) in [
            (KeyCode::KeyS, "hero_walk_down"),
            (KeyCode::KeyW, "hero_walk_up"),
        ] {
            let mut app = hero_app();
            let (player, glow) = spawn_hero(&mut app);
            app.update();
            press(&mut app, key);
            let mut frames = Vec::new();
            for _ in 0..9 {
                app.update();
                frames.push(assert_facing_clip(&app, (player, glow), clip, false));
            }
            assert_eq!(frames, vec![0, 1, 2, 3, 4, 5, 6, 7, 0]);
        }
    }

    fn assert_facing_clip(
        app: &App,
        (player, glow): (Entity, Entity),
        clip: &str,
        flipped: bool,
    ) -> usize {
        let body = app.world().get::<Sprite>(player).unwrap();
        let layer = app.world().get::<Sprite>(glow).unwrap();
        assert_eq!(path(app, body), format!("player/hero/{clip}.png"));
        assert_eq!(path(app, layer), format!("player/hero/{clip}_glow.png"));
        assert_eq!(body.rect, layer.rect);
        let pin_y = if clip == "hero_run" { 214.0 } else { 220.0 };
        let pin = Vec2::new(0.0, 0.5 - pin_y / 224.0);
        for sprite in [body, layer] {
            assert_eq!(sprite.flip_x, flipped);
            assert!(!sprite.flip_y);
            let size = sprite.custom_size.unwrap();
            assert_eq!(size, Vec2::new(48.0, 56.0));
            let feet = (pin - sprite.anchor.as_vec()) * size;
            assert!((feet - Vec2::new(0.0, -14.0)).length() < 0.001);
        }
        assert_eq!(
            app.world().get::<Visibility>(glow),
            Some(&Visibility::Visible)
        );
        (body.rect.unwrap().min.x / 192.0) as usize
    }

    #[test]
    fn the_hero_runs_sideways_when_moving_left_or_right() {
        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        for (key, flipped) in [(KeyCode::KeyA, true), (KeyCode::KeyD, false)] {
            press(&mut app, key);
            app.update();
            assert_facing_clip(&app, (player, glow), "hero_run", flipped);
        }
    }

    #[test]
    fn the_hero_never_flips_vertically_after_facing_left() {
        for (vertical, walking, idle) in [
            (KeyCode::KeyS, "hero_walk_down", "hero_idle_front"),
            (KeyCode::KeyW, "hero_walk_up", "hero_idle_back"),
        ] {
            let mut app = hero_app();
            let (player, glow) = spawn_hero(&mut app);
            app.update();
            press(&mut app, KeyCode::KeyA);
            app.update();
            assert_facing_clip(&app, (player, glow), "hero_run", true);

            for (key, clip) in [
                (vertical, walking),
                (vertical, walking),
                (KeyCode::KeyE, idle),
            ] {
                press(&mut app, key);
                app.world_mut().get_mut::<Sprite>(player).unwrap().flip_x = true;
                app.update();
                assert_facing_clip(&app, (player, glow), clip, false);
            }

            press(&mut app, KeyCode::KeyA);
            app.update();
            assert_facing_clip(&app, (player, glow), "hero_run", true);
        }
    }

    #[test]
    fn the_stopped_hero_loops_the_idle_for_its_last_facing() {
        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        assert_facing_clip(&app, (player, glow), "hero_idle_front", false);

        for (key, idle, flipped) in [
            (KeyCode::KeyW, "hero_idle_back", false),
            (KeyCode::KeyS, "hero_idle_front", false),
            (KeyCode::KeyA, "hero_idle", true),
            (KeyCode::KeyD, "hero_idle", false),
        ] {
            press(&mut app, key);
            app.update();
            press_together(&mut app, &[]);
            let mut frames = Vec::new();
            for _ in 0..7 {
                app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                    0.18,
                )));
                app.update();
                frames.push(assert_facing_clip(&app, (player, glow), idle, flipped));
            }
            assert_eq!(frames, vec![0, 1, 2, 3, 4, 5, 0]);
        }
    }

    fn press_together(app: &mut App, keys: &[KeyCode]) {
        app.insert_resource(action_state_after_pressing(keys, &[]));
    }

    #[test]
    fn diagonal_movement_prefers_horizontal_facing_like_tile_targeting() {
        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        app.update();
        for (keys, flipped) in [
            (vec![KeyCode::KeyS, KeyCode::KeyA], true),
            (vec![KeyCode::KeyW, KeyCode::KeyD], false),
            (vec![KeyCode::KeyW, KeyCode::KeyA], true),
            (vec![KeyCode::KeyS, KeyCode::KeyD], false),
        ] {
            press_together(&mut app, &keys);
            app.update();
            assert_facing_clip(&app, (player, glow), "hero_run", flipped);
            press_together(&mut app, &[]);
            app.update();
            assert_facing_clip(&app, (player, glow), "hero_idle", flipped);
        }

        for (velocity, walking, flipped) in [
            (Vec2::new(10.0, 50.0), "hero_walk_up", false),
            (Vec2::new(-10.0, -50.0), "hero_walk_down", false),
            (Vec2::new(-50.0, 10.0), "hero_run", true),
        ] {
            animate_with_velocity(&mut app, player, velocity);
            assert_facing_clip(&app, (player, glow), walking, flipped);
        }
    }

    fn animate_with_velocity(app: &mut App, player: Entity, velocity: Vec2) {
        use bevy::ecs::system::RunSystemOnce;

        let mut stored = app
            .world_mut()
            .get_mut::<OverworldVelocity>(player)
            .unwrap();
        stored.x = velocity.x;
        stored.y = velocity.y;
        app.world_mut()
            .run_system_once(animate_overworld_player)
            .unwrap();
    }

    #[test]
    fn opposing_vertical_keys_leave_the_new_hero_facing_down() {
        let mut app = hero_app();
        let (player, glow) = spawn_hero(&mut app);
        press_together(&mut app, &[KeyCode::KeyW, KeyCode::KeyS]);
        app.update();
        app.update();
        assert_facing_clip(&app, (player, glow), "hero_idle_front", false);
    }

    #[test]
    fn finishing_a_meal_restores_the_idle_for_each_facing() {
        use bevy::ecs::system::RunSystemOnce;

        for (key, idle, flipped) in [
            (KeyCode::KeyS, "hero_idle_front", false),
            (KeyCode::KeyW, "hero_idle_back", false),
            (KeyCode::KeyA, "hero_idle", true),
            (KeyCode::KeyD, "hero_idle", false),
        ] {
            let mut app = hero_app();
            let (player, glow) = spawn_hero(&mut app);
            app.update();
            press(&mut app, key);
            app.update();
            app.world_mut()
                .entity_mut(player)
                .insert(HomesteadEatCycle {
                    elapsed_secs: HomesteadEatCycle::duration_secs(),
                });
            app.world_mut()
                .run_system_once(play_homestead_eat_cycle)
                .unwrap();
            app.world_mut().flush();
            assert_eq!(assert_facing_clip(&app, (player, glow), idle, flipped), 0);

            press_together(&mut app, &[]);
            app.update();
            assert_facing_clip(&app, (player, glow), idle, flipped);
        }
    }
}
