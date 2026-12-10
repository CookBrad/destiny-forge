use bevy::prelude::*;

#[derive(States, Default, Clone, Eq, PartialEq, Hash, Debug)]
pub enum GameState {
    #[default]
    Title,
    Overworld,
    Forest,
    Mine,
    Dungeon,
}

#[derive(SubStates, Default, Clone, Copy, Eq, PartialEq, Hash, Debug)]
#[source(GameState = GameState::Dungeon)]
pub enum DungeonPlayState {
    #[default]
    Running,
    Paused,
    Dying,
    Dead,
}

#[derive(SubStates, Default, Clone, Copy, Eq, PartialEq, Hash, Debug)]
#[source(GameState = GameState::Overworld)]
pub enum OverworldPlayState {
    #[default]
    Running,
    Paused,
}
