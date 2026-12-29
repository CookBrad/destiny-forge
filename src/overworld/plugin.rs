use bevy::prelude::*;

use crate::core::{sync_overworld_ambient, DayClock, GameState, OverworldPlayState};
use crate::ui::forge_window::forge_closed;
use crate::ui::inventory_window::{handle_inventory_eat_request, inventory_closed};

use super::animals::move_farm_animals;
use super::camera::{follow_exploration_camera, init_exploration_camera, FollowExplorationCamera};
use super::eating::{play_homestead_eat_cycle, start_homestead_eat_cycle};
use super::forge_station::{animate_forge_furnace, paint_forge_props, ForgeFurnaceAnimation};
use super::ground_tiles::paint_homestead_ground;
use super::interaction::{
    overworld_interaction, try_sleep_at_bed, update_overworld_interaction_prompt,
};
use super::movement::{
    animate_overworld_player, exploration_movement, tick_map_transition_cooldown,
};
use super::setup::{cleanup_overworld, setup_overworld};

fn set_overworld_clear_color(mut clear: ResMut<ClearColor>, clock: Res<DayClock>) {
    clear.0 = clock.phase.ambient_clear_color();
}

pub struct OverworldPlugin;

impl Plugin for OverworldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(GameState::Overworld),
            (
                set_overworld_clear_color,
                setup_overworld,
                init_exploration_camera,
            )
                .chain(),
        )
        .add_systems(OnExit(GameState::Overworld), cleanup_overworld)
        .init_resource::<ForgeFurnaceAnimation>()
        .add_event::<crate::forging::ItemForged>()
        .add_systems(
            Update,
            (
                exploration_movement,
                tick_map_transition_cooldown,
                animate_overworld_player,
                move_farm_animals,
                follow_exploration_camera.in_set(FollowExplorationCamera),
                overworld_interaction,
            )
                .chain()
                .run_if(in_state(GameState::Overworld))
                .run_if(inventory_closed)
                .run_if(forge_closed)
                .run_if(in_state(OverworldPlayState::Running)),
        )
        .add_systems(
            Update,
            (start_homestead_eat_cycle, play_homestead_eat_cycle)
                .chain()
                .after(handle_inventory_eat_request)
                .after(crate::farming::eat_selected_action_bar_food)
                .run_if(in_state(GameState::Overworld)),
        )
        .add_systems(
            Update,
            (
                try_sleep_at_bed.run_if(in_state(OverworldPlayState::Running)),
                update_overworld_interaction_prompt,
                sync_overworld_ambient,
                paint_homestead_ground,
                animate_forge_furnace,
                paint_forge_props,
            )
                .run_if(in_state(GameState::Overworld)),
        );
    }
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    use super::OverworldPlugin;
    use crate::core::{
        CalendarRules, DayClock, GameState, OverworldPlayState, PlayerProfile, ProfileDirty,
        Season, SeasonRollover, ToolEnergy,
    };
    use crate::forging::RecipeBook;
    use crate::input::action_state_after_pressing;
    use crate::items::Inventory;
    use crate::overworld::layout::{
        HomesteadZone, OverworldLayout, SleepBed, WORLD_HEIGHT, WORLD_WIDTH,
    };
    use crate::overworld::movement::{
        ExplorationMap, MapTransitionCooldown, OverworldPlayer, OverworldVelocity,
    };
    use crate::overworld::sprites::OverworldArt;
    use crate::player::Loadout;
    use crate::ui::eat_feedback::FoodEaten;
    use crate::ui::forge_window::{ForgeSelectedRecipe, ForgeWindowOpen};
    use crate::ui::interaction_prompt::InteractionPrompt;
    use crate::ui::inventory_window::{InventorySelectedSlot, InventoryWindowOpen};

    #[test]
    fn e_at_a_bed_sleeps_while_the_overworld_is_running() {
        let mut app = overworld_app(OverworldPlayState::Running, KeyCode::KeyE);
        place_player(&mut app, Vec2::new(400.0, 400.0));
        app.world_mut().spawn((SleepBed, Transform::from_xyz(400.0, 400.0, 0.0)));

        app.update();

        assert_eq!(app.world().resource::<DayClock>().calendar_day, 2);
    }

    #[test]
    fn e_at_a_bed_does_nothing_while_the_overworld_is_paused() {
        let mut app = overworld_app(OverworldPlayState::Paused, KeyCode::KeyE);
        place_player(&mut app, Vec2::new(400.0, 400.0));
        app.world_mut().spawn((SleepBed, Transform::from_xyz(400.0, 400.0, 0.0)));

        app.update();

        assert_eq!(app.world().resource::<DayClock>().calendar_day, 1);
    }

    #[test]
    fn e_at_the_dungeon_gate_enters_the_dungeon_while_the_overworld_is_running() {
        let mut app = overworld_app(OverworldPlayState::Running, KeyCode::KeyE);
        place_player(&mut app, dungeon_gate_center());

        app.update();

        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Pending(GameState::Dungeon)
        ));
    }

    #[test]
    fn e_at_the_dungeon_gate_does_nothing_while_the_overworld_is_paused() {
        let mut app = overworld_app(OverworldPlayState::Paused, KeyCode::KeyE);
        place_player(&mut app, dungeon_gate_center());

        app.update();

        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
    }

    #[test]
    fn escape_does_not_send_the_overworld_to_the_title() {
        let mut app = overworld_app(OverworldPlayState::Running, KeyCode::Escape);
        place_player(&mut app, dungeon_gate_center());

        app.update();

        assert!(matches!(
            app.world().resource::<NextState<GameState>>(),
            NextState::Unchanged
        ));
    }

    fn overworld_app(play_state: OverworldPlayState, key: KeyCode) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<TextureAtlasLayout>()
            .add_plugins(OverworldPlugin)
            .insert_resource(State::new(GameState::Overworld))
            .insert_resource(State::new(play_state))
            .init_resource::<NextState<GameState>>()
            .insert_resource(action_state_after_pressing(&[key], &[]))
            .insert_resource(ExplorationMap {
                solids: Vec::new(),
                world_width: WORLD_WIDTH,
                world_height: WORLD_HEIGHT,
                pixel_zoom: 1.0,
            })
            .insert_resource(OverworldLayout::homestead())
            .init_resource::<MapTransitionCooldown>()
            .init_resource::<InventoryWindowOpen>()
            .init_resource::<InventorySelectedSlot>()
            .init_resource::<ForgeWindowOpen>()
            .init_resource::<ForgeSelectedRecipe>()
            .init_resource::<Inventory>()
            .init_resource::<Loadout>()
            .init_resource::<RecipeBook>()
            .init_resource::<InteractionPrompt>()
            .init_resource::<DayClock>()
            .init_resource::<ToolEnergy>()
            .init_resource::<Season>()
            .init_resource::<crate::graphics::painted_sprites::PaintedSprites>()
            .init_resource::<CalendarRules>()
            .init_resource::<PlayerProfile>()
            .init_resource::<ProfileDirty>()
            .init_resource::<ClearColor>()
            .add_event::<SeasonRollover>()
            .add_event::<FoodEaten>();
        let art = loaded_overworld_art(&mut app);
        app.insert_resource(art);
        app
    }

    fn loaded_overworld_art(app: &mut App) -> OverworldArt {
        app.world_mut()
            .resource_scope(|world, mut images: Mut<Assets<Image>>| {
                world.resource_scope(|world, mut layouts: Mut<Assets<TextureAtlasLayout>>| {
                    OverworldArt::load(world.resource::<AssetServer>(), &mut layouts, &mut images)
                })
            })
    }

    fn place_player(app: &mut App, position: Vec2) {
        app.world_mut().spawn((
            OverworldPlayer,
            OverworldVelocity::default(),
            Sprite::default(),
            Transform::from_translation(position.extend(0.0)),
        ));
    }

    fn dungeon_gate_center() -> Vec2 {
        OverworldLayout::homestead()
            .zones
            .iter()
            .find(|zone| matches!(zone.zone, HomesteadZone::DungeonGate))
            .map(|zone| zone.bounds.center())
            .expect("the homestead has a dungeon gate")
    }
}
