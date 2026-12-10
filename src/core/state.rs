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

#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct GamePaused;

impl ComputedStates for GamePaused {
    type SourceStates = (Option<DungeonPlayState>, Option<OverworldPlayState>);

    fn compute((dungeon, overworld): Self::SourceStates) -> Option<Self> {
        let paused = dungeon == Some(DungeonPlayState::Paused)
            || overworld == Some(OverworldPlayState::Paused);
        paused.then_some(GamePaused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_dungeon_pauses_the_game() {
        assert_eq!(
            GamePaused::compute((Some(DungeonPlayState::Paused), None)),
            Some(GamePaused)
        );
    }

    #[test]
    fn a_paused_overworld_pauses_the_game() {
        assert_eq!(
            GamePaused::compute((None, Some(OverworldPlayState::Paused))),
            Some(GamePaused)
        );
    }

    #[test]
    fn running_play_states_do_not_pause_the_game() {
        assert_eq!(
            GamePaused::compute((Some(DungeonPlayState::Running), None)),
            None
        );
        assert_eq!(
            GamePaused::compute((None, Some(OverworldPlayState::Running))),
            None
        );
    }

    #[test]
    fn a_dying_or_dead_dungeon_does_not_count_as_the_pause_menu() {
        assert_eq!(
            GamePaused::compute((Some(DungeonPlayState::Dying), None)),
            None
        );
        assert_eq!(
            GamePaused::compute((Some(DungeonPlayState::Dead), None)),
            None
        );
    }

    #[test]
    fn with_no_play_state_the_game_is_not_paused() {
        assert_eq!(GamePaused::compute((None, None)), None);
    }
}
