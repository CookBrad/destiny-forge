use bevy::prelude::*;

use super::interaction::forest_interaction;
use super::setup::{cleanup_forest, setup_forest};
use crate::core::GameState;
use crate::overworld::camera::{
    follow_exploration_camera, init_exploration_camera, FollowExplorationCamera,
};
use crate::overworld::movement::{
    animate_overworld_player, exploration_movement, tick_map_transition_cooldown,
};
use crate::ui::inventory_window::inventory_closed;

fn set_forest_clear_color(mut clear: ResMut<ClearColor>) {
    clear.0 = Color::srgb(0.12, 0.2, 0.1);
}

pub struct ForestPlugin;

impl Plugin for ForestPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(GameState::Forest),
            (
                set_forest_clear_color,
                setup_forest,
                init_exploration_camera,
            )
                .chain(),
        )
        .add_systems(OnExit(GameState::Forest), cleanup_forest)
        .add_systems(
            Update,
            (
                exploration_movement,
                tick_map_transition_cooldown,
                animate_overworld_player,
                follow_exploration_camera.in_set(FollowExplorationCamera),
                forest_interaction,
            )
                .chain()
                .run_if(in_state(GameState::Forest))
                .run_if(inventory_closed),
        );
    }
}
