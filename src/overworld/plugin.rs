use bevy::prelude::*;

use crate::core::{sync_overworld_ambient, DayClock, GameState};
use crate::ui::forge_window::forge_closed;
use crate::ui::inventory_window::{handle_inventory_eat_request, inventory_closed};

use super::animals::move_farm_animals;
use super::camera::{follow_exploration_camera, init_exploration_camera, FollowExplorationCamera};
use super::eating::{play_homestead_eat_cycle, start_homestead_eat_cycle};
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
                .run_if(forge_closed),
        )
        .add_systems(
            Update,
            (start_homestead_eat_cycle, play_homestead_eat_cycle)
                .chain()
                .after(handle_inventory_eat_request)
                .run_if(in_state(GameState::Overworld)),
        )
        .add_systems(
            Update,
            (
                try_sleep_at_bed,
                update_overworld_interaction_prompt,
                sync_overworld_ambient,
                paint_homestead_ground,
            )
                .run_if(in_state(GameState::Overworld)),
        );
    }
}
