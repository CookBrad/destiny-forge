use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::overworld::movement::OverworldPlayer;

use super::action_bar_art::ActionBarHud;

const BAR_EDGE_MARGIN: f32 = 14.0;
const FRAME_HEIGHT: f32 = 78.0;
const NEAR_BOTTOM_SCREEN_DISTANCE: f32 = BAR_EDGE_MARGIN + FRAME_HEIGHT;

pub(super) fn move_action_bar_away_from_player_near_bottom(
    player: Query<&Transform, With<OverworldPlayer>>,
    camera: Query<
        (&Transform, &OrthographicProjection),
        (With<Camera2d>, Without<OverworldPlayer>),
    >,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut screen_edge: ResMut<ActionBarScreenEdge>,
    mut roots: Query<&mut Node, With<ActionBarHud>>,
) {
    let Some(distance_from_bottom) =
        player_distance_from_bottom_of_screen(&player, &camera, &windows)
    else {
        return;
    };
    let next_edge = action_bar_screen_edge_for_distance(distance_from_bottom);
    if *screen_edge != next_edge {
        *screen_edge = next_edge;
    }
    for mut root in &mut roots {
        if action_bar_root_is_on_edge(&root, next_edge) {
            continue;
        }
        place_action_bar_root(&mut root, next_edge);
    }
}

fn player_distance_from_bottom_of_screen(
    player: &Query<&Transform, With<OverworldPlayer>>,
    camera: &Query<
        (&Transform, &OrthographicProjection),
        (With<Camera2d>, Without<OverworldPlayer>),
    >,
    windows: &Query<&Window, With<PrimaryWindow>>,
) -> Option<f32> {
    let player_y = player.get_single().ok()?.translation.y;
    let (camera_transform, projection) = camera.get_single().ok()?;
    let window_height = windows.get_single().ok()?.height();
    distance_from_bottom_of_screen(
        player_y,
        camera_transform.translation.y,
        window_height,
        projection.scale,
    )
}

fn distance_from_bottom_of_screen(
    player_y: f32,
    camera_y: f32,
    window_height: f32,
    projection_scale: f32,
) -> Option<f32> {
    if !player_y.is_finite()
        || !camera_y.is_finite()
        || !window_height.is_finite()
        || !projection_scale.is_finite()
        || projection_scale <= 0.0
    {
        return None;
    }
    let half_view_height = window_height * 0.5 * projection_scale;
    Some((player_y - camera_y + half_view_height) / projection_scale)
}

fn action_bar_screen_edge_for_distance(distance_from_bottom: f32) -> ActionBarScreenEdge {
    if distance_from_bottom <= NEAR_BOTTOM_SCREEN_DISTANCE {
        ActionBarScreenEdge::Top
    } else {
        ActionBarScreenEdge::Bottom
    }
}

fn action_bar_root_is_on_edge(root: &Node, edge: ActionBarScreenEdge) -> bool {
    match edge {
        ActionBarScreenEdge::Bottom => {
            root.bottom == Val::Px(BAR_EDGE_MARGIN) && root.top == Val::Auto
        }
        ActionBarScreenEdge::Top => {
            root.top == Val::Px(BAR_EDGE_MARGIN) && root.bottom == Val::Auto
        }
    }
}

fn place_action_bar_root(root: &mut Node, edge: ActionBarScreenEdge) {
    match edge {
        ActionBarScreenEdge::Bottom => {
            root.top = Val::Auto;
            root.bottom = Val::Px(BAR_EDGE_MARGIN);
        }
        ActionBarScreenEdge::Top => {
            root.bottom = Val::Auto;
            root.top = Val::Px(BAR_EDGE_MARGIN);
        }
    }
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ActionBarScreenEdge {
    #[default]
    Bottom,
    Top,
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;
    use bevy::window::{PrimaryWindow, WindowResolution};

    use crate::overworld::movement::OverworldPlayer;

    use super::{
        move_action_bar_away_from_player_near_bottom, ActionBarHud, ActionBarScreenEdge,
        BAR_EDGE_MARGIN,
    };

    const WINDOW_WIDTH: f32 = 1280.0;
    const WINDOW_HEIGHT: f32 = 720.0;

    #[test]
    fn a_player_centered_on_screen_keeps_the_action_bar_at_the_bottom() {
        let mut app = position_app(0.0, 0.0, 1.0);
        app.update();
        assert_eq!(screen_edge(&app), ActionBarScreenEdge::Bottom);
        assert_eq!(root_node(&mut app).bottom, Val::Px(BAR_EDGE_MARGIN));
        assert_eq!(root_node(&mut app).top, Val::Auto);
    }

    #[test]
    fn a_player_near_the_bottom_edge_moves_the_action_bar_to_the_top() {
        let mut app = position_app(-268.0, 0.0, 1.0);
        app.update();
        assert_eq!(screen_edge(&app), ActionBarScreenEdge::Top);
        assert_eq!(root_node(&mut app).top, Val::Px(BAR_EDGE_MARGIN));
        assert_eq!(root_node(&mut app).bottom, Val::Auto);
    }

    #[test]
    fn leaving_the_bottom_edge_returns_the_action_bar_to_the_bottom() {
        let mut app = position_app(-268.0, 0.0, 1.0);
        app.update();
        assert_eq!(screen_edge(&app), ActionBarScreenEdge::Top);

        set_player_y(&mut app, 0.0);
        app.update();
        assert_eq!(screen_edge(&app), ActionBarScreenEdge::Bottom);
        assert_eq!(root_node(&mut app).bottom, Val::Px(BAR_EDGE_MARGIN));
        assert_eq!(root_node(&mut app).top, Val::Auto);
    }

    #[test]
    fn a_player_just_outside_the_near_bottom_distance_keeps_the_action_bar_at_the_bottom() {
        let mut app = position_app(-267.0, 0.0, 1.0);
        app.update();
        assert_eq!(screen_edge(&app), ActionBarScreenEdge::Bottom);
        assert_eq!(root_node(&mut app).bottom, Val::Px(BAR_EDGE_MARGIN));
    }

    #[test]
    fn a_respawned_bottom_bar_moves_to_the_top_while_the_player_stays_near_the_bottom() {
        let mut app = position_app(-268.0, 0.0, 1.0);
        app.update();
        assert_eq!(screen_edge(&app), ActionBarScreenEdge::Top);

        let root = root_entity(&mut app);
        app.world_mut().entity_mut(root).insert(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(BAR_EDGE_MARGIN),
            width: Val::Percent(100.0),
            ..default()
        });
        app.update();
        assert_eq!(screen_edge(&app), ActionBarScreenEdge::Top);
        assert_eq!(root_node(&mut app).top, Val::Px(BAR_EDGE_MARGIN));
        assert_eq!(root_node(&mut app).bottom, Val::Auto);
    }

    fn position_app(player_y: f32, camera_y: f32, projection_scale: f32) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<ActionBarScreenEdge>()
            .add_systems(Update, move_action_bar_away_from_player_near_bottom);
        app.world_mut()
            .spawn((OverworldPlayer, Transform::from_xyz(0.0, player_y, 0.0)));
        let mut projection = OrthographicProjection::default_2d();
        projection.scale = projection_scale;
        app.world_mut().spawn((
            Camera2d,
            Transform::from_xyz(0.0, camera_y, 0.0),
            projection,
        ));
        app.world_mut().spawn((
            Window {
                resolution: WindowResolution::new(WINDOW_WIDTH, WINDOW_HEIGHT),
                ..default()
            },
            PrimaryWindow,
        ));
        app.world_mut().spawn((
            ActionBarHud,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(BAR_EDGE_MARGIN),
                width: Val::Percent(100.0),
                ..default()
            },
        ));
        app
    }

    fn screen_edge(app: &App) -> ActionBarScreenEdge {
        *app.world().resource::<ActionBarScreenEdge>()
    }

    fn root_node(app: &mut App) -> Node {
        app.world_mut()
            .query_filtered::<&Node, With<ActionBarHud>>()
            .single(app.world())
            .clone()
    }

    fn set_player_y(app: &mut App, player_y: f32) {
        let mut players = app
            .world_mut()
            .query_filtered::<&mut Transform, With<OverworldPlayer>>();
        players.single_mut(app.world_mut()).translation.y = player_y;
    }

    fn root_entity(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<ActionBarHud>>()
            .single(app.world())
    }
}
