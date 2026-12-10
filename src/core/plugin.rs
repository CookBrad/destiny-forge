use bevy::prelude::*;

use super::day_cycle::{tick_day_clock, DayClock, ToolEnergy};
use super::hunt_day_cost::apply_hunt_day_cost_on_dungeon_enter;
use super::memory::MemoryPlugin;
use super::season::register_season;
use super::{DungeonPlayState, GamePaused, GameState, OverworldPlayState};

pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MemoryPlugin)
            .init_resource::<DayClock>()
            .init_resource::<ToolEnergy>()
            .init_state::<GameState>()
            .add_sub_state::<DungeonPlayState>()
            .add_sub_state::<OverworldPlayState>()
            .add_computed_state::<GamePaused>();
        register_season(app);
        app.add_systems(
            Update,
            tick_day_clock.run_if(
                in_state(GameState::Overworld)
                    .or(in_state(GameState::Forest))
                    .or(in_state(GameState::Mine)),
            ),
        )
        .add_systems(
            OnEnter(GameState::Dungeon),
            apply_hunt_day_cost_on_dungeon_enter,
        );
    }
}
