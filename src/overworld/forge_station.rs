use bevy::prelude::*;
use bevy::sprite::Anchor;

use crate::forging::ItemForged;
use crate::graphics::painted_sprites::PaintedSprites;

const FURNACE_FRAME_COUNT: usize = 4;
const FURNACE_IDLE_FRAME_SECONDS: f32 = 0.3;
const FURNACE_ACTIVE_FRAME_SECONDS: f32 = 0.1;
const FURNACE_ACTIVE_SECONDS: f32 = 1.2;

#[derive(Component)]
pub(crate) struct ForgeFurnaceSprite;

#[derive(Component)]
pub(crate) struct ForgeFurnaceGlow;

#[derive(Resource, Default)]
pub(crate) struct ForgeFurnaceAnimation {
    loop_seconds: f32,
    active_seconds_left: f32,
}

pub(crate) fn animate_forge_furnace(
    time: Res<Time>,
    painted: Option<Res<PaintedSprites>>,
    mut animation: ResMut<ForgeFurnaceAnimation>,
    mut forged: EventReader<ItemForged>,
    mut furnaces: Query<&mut Sprite, (With<ForgeFurnaceSprite>, Without<ForgeFurnaceGlow>)>,
    mut glows: Query<&mut Sprite, With<ForgeFurnaceGlow>>,
) {
    let Some(painted) = painted else {
        return;
    };
    advance_furnace_animation(&mut animation, forged.read().count(), time.delta_secs());
    let (set_id, frame) = furnace_pose(&animation);
    for mut sprite in &mut furnaces {
        paint_furnace_layer(&painted, &mut sprite, set_id, frame);
    }
    for mut sprite in &mut glows {
        paint_furnace_layer(&painted, &mut sprite, &format!("{set_id}_glow"), frame);
    }
}

fn advance_furnace_animation(
    animation: &mut ForgeFurnaceAnimation,
    forged_count: usize,
    delta_seconds: f32,
) {
    let delta_seconds = if delta_seconds.is_finite() {
        delta_seconds.max(0.0)
    } else {
        0.0
    };
    if forged_count > 0 {
        animation.active_seconds_left = FURNACE_ACTIVE_SECONDS;
        animation.loop_seconds = 0.0;
        return;
    }
    animation.loop_seconds += delta_seconds;
    animation.active_seconds_left = (animation.active_seconds_left - delta_seconds).max(0.0);
}

fn furnace_pose(animation: &ForgeFurnaceAnimation) -> (&'static str, usize) {
    if animation.active_seconds_left > 0.0 {
        (
            "forge_furnace_active",
            furnace_frame(animation.loop_seconds, FURNACE_ACTIVE_FRAME_SECONDS),
        )
    } else {
        (
            "forge_furnace_idle",
            furnace_frame(animation.loop_seconds, FURNACE_IDLE_FRAME_SECONDS),
        )
    }
}

fn furnace_frame(loop_seconds: f32, frame_seconds: f32) -> usize {
    ((loop_seconds / frame_seconds) + 1.0e-3) as usize % FURNACE_FRAME_COUNT
}

fn paint_furnace_layer(painted: &PaintedSprites, sprite: &mut Sprite, set_id: &str, frame: usize) {
    painted.paint_sprite(sprite, set_id, frame);
    sprite.anchor = Anchor::BottomCenter;
}

#[derive(Component)]
pub(crate) struct ForgeAnvilSprite;

#[derive(Component)]
pub(crate) struct ForgeAnvilGlow;

#[derive(Component)]
pub(crate) struct ForgeWorkbenchSprite;

type ForgePropSprites<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Sprite,
        Has<ForgeAnvilSprite>,
        Has<ForgeAnvilGlow>,
        Has<ForgeWorkbenchSprite>,
    ),
    Or<(
        Added<ForgeAnvilSprite>,
        Added<ForgeAnvilGlow>,
        Added<ForgeWorkbenchSprite>,
    )>,
>;

pub(crate) fn paint_forge_props(
    painted: Option<Res<PaintedSprites>>,
    mut props: ForgePropSprites,
) {
    let Some(painted) = painted else {
        return;
    };
    for (mut sprite, anvil, glow, workbench) in &mut props {
        let prop = ForgeProp::from_markers(anvil, glow, workbench);
        if let Some(set_id) = forge_prop_set_id(prop) {
            paint_furnace_layer(&painted, &mut sprite, set_id, 0);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ForgeProp {
    Anvil,
    AnvilGlow,
    Workbench,
    None,
}

impl ForgeProp {
    fn from_markers(anvil: bool, glow: bool, workbench: bool) -> Self {
        if anvil {
            Self::Anvil
        } else if glow {
            Self::AnvilGlow
        } else if workbench {
            Self::Workbench
        } else {
            Self::None
        }
    }
}

fn forge_prop_set_id(prop: ForgeProp) -> Option<&'static str> {
    match prop {
        ForgeProp::Anvil => Some("prop_anvil"),
        ForgeProp::AnvilGlow => Some("prop_anvil_glow"),
        ForgeProp::Workbench => Some("prop_workbench"),
        ForgeProp::None => Option::None,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::graphics::painted_sprites::load_painted_sprites;
    use crate::graphics::sprite_registry::{register_sprite_registry, SpriteRegistry};
    use crate::overworld::layout::spawn_homestead;
    use crate::overworld::sprites::OverworldArt;

    #[test]
    fn the_furnace_loops_idle_frames_until_an_item_is_forged() {
        let mut app = furnace_app(0.3);
        let (furnace, glow) = homestead_furnace(&mut app);
        let mut frames = Vec::new();
        app.update();
        for _ in 0..5 {
            app.update();
            frames.push((sprite_path(&app, furnace), sprite_path(&app, glow)));
        }
        assert_eq!(
            frames,
            vec![
                furnace_paths("idle", 0),
                furnace_paths("idle", 1),
                furnace_paths("idle", 2),
                furnace_paths("idle", 3),
                furnace_paths("idle", 0),
            ]
        );
    }

    fn furnace_app(step_seconds: f32) -> App {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .add_event::<ItemForged>()
            .init_resource::<ForgeFurnaceAnimation>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                step_seconds,
            )))
            .add_systems(Startup, load_painted_sprites)
            .add_systems(Update, animate_forge_furnace);
        app
    }

    fn homestead_furnace(app: &mut App) -> (Entity, Entity) {
        let art = blank_art(app);
        spawn_homestead(&mut app.world_mut().commands(), &art);
        app.world_mut().flush();
        let world = app.world_mut();
        let furnace = world
            .query_filtered::<Entity, With<ForgeFurnaceSprite>>()
            .single(world);
        let glow = world
            .query_filtered::<Entity, With<ForgeFurnaceGlow>>()
            .single(world);
        (furnace, glow)
    }

    fn blank_art(app: &mut App) -> OverworldArt {
        let mut layouts = Assets::<TextureAtlasLayout>::default();
        let mut images = Assets::<Image>::default();
        let asset_server = app.world().resource::<AssetServer>().clone();
        OverworldArt::load(&asset_server, &mut layouts, &mut images)
    }

    fn sprite_path(app: &App, entity: Entity) -> String {
        let image = app
            .world()
            .entity(entity)
            .get::<Sprite>()
            .unwrap()
            .image
            .clone();
        app.world()
            .resource::<AssetServer>()
            .get_path(image.id())
            .unwrap()
            .path()
            .to_string_lossy()
            .into_owned()
    }

    fn furnace_paths(state: &str, frame: usize) -> (String, String) {
        (
            format!("homestead/forge/forge_furnace_{state}_f{frame}.png"),
            format!("homestead/forge/forge_furnace_{state}_f{frame}_glow.png"),
        )
    }

    #[test]
    fn forging_an_item_plays_the_active_furnace_and_its_glow_then_returns_to_idle() {
        let mut app = furnace_app(0.1);
        let (furnace, glow) = homestead_furnace(&mut app);
        app.update();
        app.update();
        app.world_mut().send_event(ItemForged);
        let mut frames = Vec::new();
        for _ in 0..13 {
            app.update();
            frames.push((sprite_path(&app, furnace), sprite_path(&app, glow)));
        }
        let expected: Vec<(String, String)> = (0..12)
            .map(|step| furnace_paths("active", step % 4))
            .chain(std::iter::once(furnace_paths("idle", 0)))
            .collect();
        assert_eq!(frames, expected);
    }

    #[test]
    fn a_failed_or_absent_craft_leaves_the_furnace_idle() {
        let mut animation = ForgeFurnaceAnimation::default();
        advance_furnace_animation(&mut animation, 0, 0.3);
        assert_eq!(furnace_pose(&animation), ("forge_furnace_idle", 1));
    }

    #[test]
    fn a_negative_or_broken_clock_keeps_the_furnace_on_its_frame() {
        let mut animation = ForgeFurnaceAnimation::default();
        advance_furnace_animation(&mut animation, 0, -5.0);
        advance_furnace_animation(&mut animation, 0, f32::NAN);
        assert_eq!(furnace_pose(&animation), ("forge_furnace_idle", 0));
    }

    #[test]
    fn every_furnace_frame_and_glow_is_shipped_in_the_registry() {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        let registry = app.world().resource::<SpriteRegistry>();
        for state in ["idle", "active"] {
            for glow in ["", "_glow"] {
                let set_id = format!("forge_furnace_{state}{glow}");
                let set = registry
                    .sets
                    .iter()
                    .find(|set| set.set_id == set_id)
                    .unwrap_or_else(|| panic!("{set_id} is missing from sprites.ron"));
                assert_eq!(set.frames.len(), 4);
                for frame in &set.frames {
                    assert!(
                        std::path::Path::new("assets").join(frame).is_file(),
                        "{frame} is missing"
                    );
                }
            }
        }
    }

    #[test]
    fn the_homestead_forge_shows_the_painted_anvil_its_glow_and_the_workbench() {
        let mut app = furnace_app(0.3);
        app.add_systems(Update, paint_forge_props);
        homestead_furnace(&mut app);
        app.update();
        let world = app.world_mut();
        let anvil = world
            .query_filtered::<Entity, With<ForgeAnvilSprite>>()
            .single(world);
        let glow = world
            .query_filtered::<Entity, With<ForgeAnvilGlow>>()
            .single(world);
        let workbench = world
            .query_filtered::<Entity, With<ForgeWorkbenchSprite>>()
            .single(world);
        assert_eq!(sprite_path(&app, anvil), "homestead/props/prop_anvil.png");
        assert_eq!(sprite_path(&app, glow), "homestead/props/prop_anvil_glow.png");
        assert_eq!(
            sprite_path(&app, workbench),
            "homestead/props/prop_workbench.png"
        );
        assert_eq!(
            app.world().entity(glow).get::<Parent>().map(|parent| parent.get()),
            Some(anvil)
        );
        let floor_surface = 31.0 * 32.0;
        for prop in [anvil, workbench] {
            let transform = app.world().entity(prop).get::<Transform>().unwrap();
            assert_eq!(transform.translation.y, floor_surface);
            assert_eq!(
                app.world().entity(prop).get::<Sprite>().unwrap().anchor,
                bevy::sprite::Anchor::BottomCenter
            );
        }
        assert_eq!(
            app.world()
                .entity(workbench)
                .get::<Sprite>()
                .unwrap()
                .custom_size,
            Some(Vec2::new(48.0, 32.0))
        );
        for entity in [anvil, glow] {
            assert_eq!(
                app.world().entity(entity).get::<Sprite>().unwrap().custom_size,
                Some(Vec2::splat(32.0))
            );
        }
    }

    #[test]
    fn the_furnace_and_its_glow_are_taller_than_the_hero_inside_the_forge() {
        let mut app = furnace_app(0.3);
        let (furnace, glow) = homestead_furnace(&mut app);
        app.update();
        let bottom = app.world().entity(furnace).get::<Transform>().unwrap().translation;
        assert_eq!(bottom.x, 41.5 * 32.0);
        assert_eq!(bottom.y, 37.0 * 32.0 - 80.0);
        for entity in [furnace, glow] {
            let sprite = app.world().entity(entity).get::<Sprite>().unwrap();
            assert_eq!(sprite.custom_size, Some(Vec2::splat(80.0)));
            assert_eq!(sprite.anchor, Anchor::BottomCenter);
        }
        let furnace_height = app
            .world()
            .entity(furnace)
            .get::<Sprite>()
            .unwrap()
            .custom_size
            .unwrap()
            .y;
        let hero = crate::overworld::sprites::exploration_player_sprite(Handle::default());
        assert!(furnace_height > hero.custom_size.unwrap().y);
        assert_eq!(bottom.y + furnace_height, 37.0 * 32.0);
    }

    #[test]
    fn every_forge_prop_painting_is_shipped_in_the_registry() {
        let mut app = App::new();
        register_sprite_registry(&mut app);
        let registry = app.world().resource::<SpriteRegistry>();
        for set_id in ["prop_anvil", "prop_anvil_glow", "prop_workbench"] {
            let set = registry
                .sets
                .iter()
                .find(|set| set.set_id == set_id)
                .unwrap_or_else(|| panic!("{set_id} is missing from sprites.ron"));
            assert_eq!(set.frames.len(), 1);
            assert!(std::path::Path::new("assets").join(&set.frames[0]).is_file());
        }
    }

    #[test]
    fn a_sprite_that_is_not_a_forge_prop_gets_no_prop_painting() {
        assert_eq!(
            forge_prop_set_id(ForgeProp::from_markers(false, false, false)),
            None
        );
        assert_eq!(
            forge_prop_set_id(ForgeProp::from_markers(true, false, false)),
            Some("prop_anvil")
        );
    }
}
