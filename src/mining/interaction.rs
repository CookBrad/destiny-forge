use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::audio::queue_mining_sound;
use crate::core::{GameState, PlayerProfile, ProfileDirty, ToolEnergy};
use crate::input::{Action, ActionState};
use crate::graphics::INTERACT_DISTANCE;
use crate::items::Inventory;
use crate::overworld::movement::{MapTransitionCooldown, OverworldPlayer};
use crate::overworld::setup::OverworldEntry;
use crate::ui::interaction_prompt::{best_prompt, InteractionPrompt, PromptKind};
use crate::ui::inventory_window::InventoryWindowOpen;

use super::layout::{ore_tint, MineLadder, OreNode};
use super::ore::{
    mark_node_depleted, reason_swing_cannot_land, swing_pickaxe, OreKind, PickaxeTier, SwingOutcome,
};
use super::swing::{spawn_pickaxe_swing, PickaxeSwing, PickaxeSwingLanded};

const ORE_NODE_REACH: f32 = INTERACT_DISTANCE * 1.2;
const LADDER_REACH: f32 = INTERACT_DISTANCE * 1.5;
const MAX_CRACK_DARKNESS: f32 = 0.6;
const CRACKED_ROCK_COLOR: Color = Color::srgb(0.2, 0.18, 0.2);

pub fn mine_interaction(
    actions: Res<ActionState>,
    inventory: Res<InventoryWindowOpen>,
    cooldown: Res<MapTransitionCooldown>,
    player: Query<&Transform, With<OverworldPlayer>>,
    ladders: Query<&Transform, With<MineLadder>>,
    mut next_state: ResMut<NextState<GameState>>,
    mut commands: Commands,
) {
    let Ok(transform) = player.get_single() else {
        return;
    };
    if inventory.0 {
        return;
    }
    let position = transform.translation.truncate();

    if cooldown.0.finished()
        && actions.just_pressed(Action::Interact)
        && near_ladder(position, &ladders)
    {
        commands.insert_resource(OverworldEntry::MineReturn);
        next_state.set(GameState::Overworld);
        queue_mining_sound(&mut commands, "ladder_climb", None, 1.0);
    }

    if actions.just_pressed(Action::Cancel) {
        next_state.set(GameState::Title);
    }
}

#[derive(SystemParam)]
pub(crate) struct PickaxeSwingTargets<'w, 's> {
    player_sprites: Query<'w, 's, &'static mut Sprite, With<OverworldPlayer>>,
    nodes: Query<'w, 's, (Entity, &'static Transform, &'static OreNode)>,
    swings_in_progress: Query<'w, 's, (), With<PickaxeSwing>>,
}

pub fn start_pickaxe_swing_at_nearest_ore(
    actions: Res<ActionState>,
    mut commands: Commands,
    energy: Res<ToolEnergy>,
    inventory: Res<Inventory>,
    player: Query<&Transform, With<OverworldPlayer>>,
    targets: PickaxeSwingTargets,
) {
    let PickaxeSwingTargets {
        mut player_sprites,
        nodes,
        swings_in_progress,
    } = targets;
    if !actions.just_pressed(Action::UseTool) {
        return;
    }
    if !swings_in_progress.is_empty() {
        return;
    }
    let Ok(player_transform) = player.get_single() else {
        return;
    };
    let position = player_transform.translation.truncate();

    let Some((node_entity, node_transform, node)) = nodes
        .iter()
        .filter(|(_, node_transform, _)| {
            position.distance(node_transform.translation.truncate()) <= ORE_NODE_REACH
        })
        .min_by(|first, second| {
            let first_distance = position.distance(first.1.translation.truncate());
            let second_distance = position.distance(second.1.translation.truncate());
            first_distance.total_cmp(&second_distance)
        })
    else {
        return;
    };

    let pickaxe = PickaxeTier::best_owned(&inventory);
    if let Some(blocked) =
        reason_swing_cannot_land(node.kind, node.hits_taken, pickaxe, &energy, &inventory)
    {
        if blocked == SwingOutcome::TooHard {
            queue_mining_sound(&mut commands, "pick_clank", None, 1.0);
        }
        report_swing_outcome(blocked, node.kind);
        return;
    }

    if let Ok(mut player_sprite) = player_sprites.get_single_mut() {
        player_sprite.flip_x = node_transform.translation.x < player_transform.translation.x;
    }
    spawn_pickaxe_swing(&mut commands, node_entity);
}

pub fn land_pickaxe_swing_on_ore_node(
    mut commands: Commands,
    mut energy: ResMut<ToolEnergy>,
    mut inventory: ResMut<Inventory>,
    mut profile: ResMut<PlayerProfile>,
    mut dirty: ResMut<ProfileDirty>,
    mut landed_swings: EventReader<PickaxeSwingLanded>,
    mut nodes: Query<(&mut OreNode, &mut Sprite)>,
) {
    for landed in landed_swings.read() {
        let Ok((mut node, mut sprite)) = nodes.get_mut(landed.target_node) else {
            continue;
        };
        let pickaxe = PickaxeTier::best_owned(&inventory);
        let kind = node.kind;
        let outcome = swing_pickaxe(
            kind,
            &mut node.hits_taken,
            pickaxe,
            &mut energy,
            &mut inventory,
        );

        match outcome {
            SwingOutcome::Cracked { hits_taken } => {
                let crack_darkness =
                    hits_taken as f32 / kind.hits_to_break() as f32 * MAX_CRACK_DARKNESS;
                sprite.color = ore_tint(kind).mix(&CRACKED_ROCK_COLOR, crack_darkness);
            }
            SwingOutcome::BrokeAndDroppedOre => {
                mark_node_depleted(&mut profile, node.id);
                dirty.mark();
                commands.entity(landed.target_node).try_despawn_recursive();
            }
            _ => {}
        }
        let animation = Some(("dwarf_m_pickaxe_swing", landed.animation_frame));
        for (cue, gain) in swing_outcome_sounds(outcome, kind) {
            queue_mining_sound(&mut commands, cue, animation, gain);
        }
        report_swing_outcome(outcome, kind);
    }
}

fn swing_outcome_sounds(outcome: SwingOutcome, kind: OreKind) -> Vec<(&'static str, f32)> {
    const KILLING_BLOW_HIT_GAIN: f32 = 0.501_187_2;
    let (pick_hit, node_break) = match kind {
        OreKind::Copper | OreKind::Iron => ("pick_hit_metal", "node_break_metal"),
    };
    match outcome {
        SwingOutcome::Cracked { .. } => vec![(pick_hit, 1.0)],
        SwingOutcome::BrokeAndDroppedOre => vec![
            (pick_hit, KILLING_BLOW_HIT_GAIN),
            (node_break, 1.0),
            ("node_burst", 1.0),
        ],
        _ => Vec::new(),
    }
}

fn report_swing_outcome(outcome: SwingOutcome, kind: OreKind) {
    match outcome {
        SwingOutcome::Cracked { .. } => {}
        SwingOutcome::BrokeAndDroppedOre => info!("Mined 1 {} ore.", kind.label()),
        SwingOutcome::TooHard => info!("This {} vein needs an Iron Pickaxe.", kind.label()),
        SwingOutcome::NotEnoughEnergy => info!("Too tired to mine {} — sleep first.", kind.label()),
        SwingOutcome::NoPickaxe => info!("You need a pickaxe."),
        SwingOutcome::NoRoomForOre => info!("Inventory full."),
    }
}

pub fn update_mine_interaction_prompt(
    inventory_open: Res<InventoryWindowOpen>,
    inventory: Res<Inventory>,
    player: Query<&Transform, With<OverworldPlayer>>,
    ladders: Query<&Transform, With<MineLadder>>,
    nodes: Query<(&Transform, &OreNode)>,
    mut prompt: ResMut<InteractionPrompt>,
) {
    if inventory_open.0 {
        prompt.clear();
        return;
    }
    let Ok(player_transform) = player.get_single() else {
        prompt.clear();
        return;
    };
    let position = player_transform.translation.truncate();

    let mut candidates = Vec::with_capacity(2);
    if near_ladder(position, &ladders) {
        candidates.push(PromptKind::LeaveMine);
    }
    let nearest_ore_in_reach = nodes
        .iter()
        .map(|(node_transform, node)| {
            (
                position.distance(node_transform.translation.truncate()),
                node.kind,
            )
        })
        .filter(|(distance, _)| *distance <= ORE_NODE_REACH)
        .min_by(|first, second| first.0.total_cmp(&second.0));
    if let Some((_, kind)) = nearest_ore_in_reach {
        let pickaxe = PickaxeTier::best_owned(&inventory);
        candidates.push(match kind {
            OreKind::Copper => PromptKind::MineCopper,
            OreKind::Iron if pickaxe.is_some_and(|owned| owned.can_mine(OreKind::Iron)) => {
                PromptKind::MineIron
            }
            OreKind::Iron => PromptKind::NeedIronPickaxe,
        });
    }
    let kind = best_prompt(&candidates);
    if prompt.kind != kind {
        prompt.set(kind);
    }
}

fn near_ladder(position: Vec2, ladders: &Query<&Transform, With<MineLadder>>) -> bool {
    ladders
        .iter()
        .any(|ladder| position.distance(ladder.translation.truncate()) <= LADDER_REACH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::MiningSound;
    use crate::graphics::world_transform;
    use crate::mining::layout::{OreNode, LADDER_TILE};
    use crate::mining::pickaxe_swing_tests::{
        finish_swing, headless_mine_with_copper_node_beside_player, press_space_for_one_frame,
    };
    use crate::mining::transition_tests::{
        expire_map_transition_cooldown, headless_app_with_real_map_transition_systems,
        move_player_to, press_key_e_for_one_frame, transition_to,
    };
    use crate::overworld::layout::tile_center;

    #[test]
    fn mining_outcomes_request_metal_hits_breaks_and_insufficient_tier_clanks() {
        let (mut app, copper_node) = headless_mine_with_copper_node_beside_player();
        app.add_event::<MiningSound>();
        let mut cursor = app.world().resource::<Events<MiningSound>>().get_cursor();
        let mut collect = |app: &App| -> Vec<MiningSound> {
            cursor
                .read(app.world().resource::<Events<MiningSound>>())
                .copied()
                .collect()
        };
        let frame = Some(("dwarf_m_pickaxe_swing", 3));

        press_space_for_one_frame(&mut app);
        assert!(collect(&app).is_empty());
        finish_swing(&mut app);
        assert_eq!(
            collect(&app),
            vec![MiningSound {
                cue: "pick_hit_metal",
                animation: frame,
                gain: 1.0
            }]
        );

        press_space_for_one_frame(&mut app);
        finish_swing(&mut app);
        assert!(app.world().get_entity(copper_node).is_err());
        assert_eq!(
            collect(&app),
            [
                ("pick_hit_metal", 0.501_187_2),
                ("node_break_metal", 1.0),
                ("node_burst", 1.0),
            ]
            .map(|(cue, gain)| MiningSound {
                cue,
                animation: frame,
                gain,
            })
            .to_vec()
        );

        app.world_mut().spawn((
            world_transform(tile_center(6, 5), 2.0),
            Sprite::default(),
            OreNode {
                id: 1,
                kind: OreKind::Iron,
                hits_taken: 0,
            },
        ));
        press_space_for_one_frame(&mut app);
        assert_eq!(
            collect(&app),
            vec![MiningSound {
                cue: "pick_clank",
                animation: None,
                gain: 1.0
            }]
        );
    }

    #[test]
    fn using_the_exit_ladder_requests_one_climbing_step() {
        let mut app = headless_app_with_real_map_transition_systems();
        app.add_event::<MiningSound>();
        app.update();
        transition_to(&mut app, GameState::Mine);
        expire_map_transition_cooldown(&mut app);
        press_key_e_for_one_frame(&mut app);
        assert!(app.world().resource::<Events<MiningSound>>().is_empty());

        move_player_to(&mut app, tile_center(LADDER_TILE.0, LADDER_TILE.1));
        press_key_e_for_one_frame(&mut app);
        let sounds: Vec<_> = app
            .world()
            .resource::<Events<MiningSound>>()
            .iter_current_update_events()
            .map(|sound| (sound.cue, sound.animation, sound.gain))
            .collect();
        assert_eq!(sounds, vec![("ladder_climb", None, 1.0)]);
    }
}
