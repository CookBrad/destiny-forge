use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::graphics::painted_sprites::PaintedSprites;

use super::sprites::PLAYER_SPRITE_HEIGHT;

const HERO_RUN_FRAME_SECONDS: f32 = 0.09;
const HERO_RUN_FRAME_COUNT: usize = 8;
const HERO_RUN_CELL: Vec2 = Vec2::new(192.0, 224.0);
const HERO_RUN_PIN: Vec2 = Vec2::new(96.0, 214.0);

#[derive(Component, Default)]
pub(crate) struct HeroRunAnimation {
    elapsed_seconds: f32,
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

pub(crate) fn paint_hero_run(
    painted: &PaintedSprites,
    animation: &mut HeroRunAnimation,
    sprite: &mut Sprite,
    delta_seconds: f32,
) {
    let frame = ((animation.elapsed_seconds / HERO_RUN_FRAME_SECONDS) + 1.0e-3) as usize
        % HERO_RUN_FRAME_COUNT;
    paint_hero_run_layer(painted, sprite, "hero_run", frame);
    animation.elapsed_seconds = (animation.elapsed_seconds + delta_seconds.max(0.0))
        % (HERO_RUN_FRAME_SECONDS * HERO_RUN_FRAME_COUNT as f32);
}

fn paint_hero_run_layer(painted: &PaintedSprites, sprite: &mut Sprite, set_id: &str, frame: usize) {
    painted.paint_sprite(sprite, set_id, 0);
    let start = HERO_RUN_CELL.x * frame as f32;
    sprite.rect = Some(Rect::new(
        start,
        0.0,
        start + HERO_RUN_CELL.x,
        HERO_RUN_CELL.y,
    ));
    sprite.anchor = hero_run_anchor(sprite.custom_size.unwrap_or(HERO_RUN_CELL));
}

fn hero_run_anchor(size: Vec2) -> Anchor {
    let pin = Vec2::new(
        HERO_RUN_PIN.x / HERO_RUN_CELL.x - 0.5,
        0.5 - HERO_RUN_PIN.y / HERO_RUN_CELL.y,
    );
    let feet = Vec2::new(0.0, -PLAYER_SPRITE_HEIGHT * 0.5);
    Anchor::Custom(pin - feet / size)
}

pub(crate) fn paint_hero_run_glow(
    painted: &PaintedSprites,
    hero: &Sprite,
    glow: &mut Sprite,
    visibility: &mut Visibility,
) {
    let frame = hero
        .rect
        .map(|rect| (rect.min.x / HERO_RUN_CELL.x) as usize)
        .unwrap_or(0);
    paint_hero_run_layer(painted, glow, "hero_run_glow", frame);
    glow.flip_x = hero.flip_x;
    *visibility = Visibility::Visible;
}

pub(crate) fn restore_existing_hero(sprite: &mut Sprite, animation: &mut HeroRunAnimation) {
    sprite.rect = None;
    super::sprites::restore_exploration_player_size(sprite);
    animation.elapsed_seconds = 0.0;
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
        assert_eq!(
            path(app, body),
            "player/non-combat/dwarf_m_idle_anim_f0.png"
        );
        assert_eq!(body.rect, None);
        assert_double_sized_dwarf(body);
        assert_eq!(
            app.world().get::<Visibility>(glow),
            Some(&Visibility::Hidden)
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
            (KeyCode::KeyW, true),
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
}
