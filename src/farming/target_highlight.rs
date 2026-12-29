use bevy::prelude::*;

use crate::graphics::{solid_fill, world_transform, TILE};
use crate::overworld::layout::{tile_center, OverworldEntity};
use crate::overworld::movement::OverworldPlayer;
use crate::overworld::sprites::OverworldArt;
use crate::ui::forge_window::ForgeWindowOpen;
use crate::ui::inventory_window::InventoryWindowOpen;

use super::plots::{target_plot_for_player, CropPlot, PlayerFacing};

const TARGET_HIGHLIGHT_Z: f32 = 1.6;
const HIGHLIGHT_STROKE: f32 = 2.0;
const TARGET_HIGHLIGHT_COLOR: Color = Color::srgba(1.0, 0.96, 0.72, 0.72);

#[derive(Component)]
pub(crate) struct PlotTargetHighlight;

pub(crate) fn spawn_plot_target_highlight(mut commands: Commands, art: Res<OverworldArt>) {
    let inset = TILE * 0.5 - HIGHLIGHT_STROKE * 0.5;
    let vertical_span = TILE - HIGHLIGHT_STROKE * 2.0;
    let edges = [
        (Vec2::new(TILE, HIGHLIGHT_STROKE), Vec2::new(0.0, inset)),
        (Vec2::new(TILE, HIGHLIGHT_STROKE), Vec2::new(0.0, -inset)),
        (
            Vec2::new(HIGHLIGHT_STROKE, vertical_span),
            Vec2::new(-inset, 0.0),
        ),
        (
            Vec2::new(HIGHLIGHT_STROKE, vertical_span),
            Vec2::new(inset, 0.0),
        ),
    ];
    commands
        .spawn((
            world_transform(Vec2::ZERO, TARGET_HIGHLIGHT_Z),
            Visibility::Hidden,
            PlotTargetHighlight,
            OverworldEntity,
        ))
        .with_children(|parent| {
            for (size, offset) in edges {
                parent.spawn((
                    solid_fill(art.grid_line.clone(), size, TARGET_HIGHLIGHT_COLOR),
                    Transform::from_translation(offset.extend(0.0)),
                    OverworldEntity,
                ));
            }
        });
}

type TargetHighlightTransform<'w, 's> = Query<
    'w,
    's,
    (&'static mut Transform, &'static mut Visibility),
    (With<PlotTargetHighlight>, Without<OverworldPlayer>),
>;

pub(crate) fn sync_plot_target_highlight(
    inventory_open: Res<InventoryWindowOpen>,
    forge_open: Res<ForgeWindowOpen>,
    player: Query<(&Transform, &PlayerFacing), With<OverworldPlayer>>,
    plots: Query<&CropPlot>,
    mut highlight: TargetHighlightTransform,
) {
    let Ok((mut transform, mut visibility)) = highlight.get_single_mut() else {
        return;
    };
    if inventory_open.0 || forge_open.0 {
        *visibility = Visibility::Hidden;
        return;
    }
    let Ok((player_transform, facing)) = player.get_single() else {
        *visibility = Visibility::Hidden;
        return;
    };
    let target = target_plot_for_player(
        player_transform.translation.truncate(),
        facing.dir,
        plots.iter(),
    );
    match target {
        Some((tile_x, tile_y)) => {
            transform.translation = tile_center(tile_x, tile_y).extend(TARGET_HIGHLIGHT_Z);
            *visibility = Visibility::Visible;
        }
        None => {
            *visibility = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farming::crops::PlotStage;
    use crate::overworld::sprites::PLAYER_SPRITE_HEIGHT;

    #[test]
    fn highlight_marks_the_exact_plot_targeted_by_the_hero_feet() {
        let mut app = highlight_test_app();
        spawn_player_with_feet(
            &mut app,
            Vec2::new(6.0 * TILE + 16.0, 6.0 * TILE + 30.0),
            Vec2::X,
        );
        app.world_mut().spawn(CropPlot {
            tile_x: 7,
            tile_y: 6,
            stage: PlotStage::Soil,
        });
        app.world_mut().spawn(CropPlot {
            tile_x: 7,
            tile_y: 7,
            stage: PlotStage::Soil,
        });

        app.update();

        let (transform, visibility) = highlight_state(&mut app);
        assert_eq!(visibility, Visibility::Visible);
        assert_eq!(transform.translation.truncate(), tile_center(7, 6));
    }

    #[test]
    fn highlight_hides_when_no_plot_is_targeted_or_a_window_opens() {
        let mut app = highlight_test_app();
        spawn_player_with_feet(&mut app, tile_center(3, 6), Vec2::NEG_X);
        app.world_mut().spawn(CropPlot {
            tile_x: 4,
            tile_y: 6,
            stage: PlotStage::Soil,
        });

        app.update();

        let (_, visibility) = highlight_state(&mut app);
        assert_eq!(visibility, Visibility::Hidden);

        app.world_mut()
            .query_filtered::<&mut PlayerFacing, With<OverworldPlayer>>()
            .single_mut(app.world_mut())
            .dir = Vec2::X;
        app.update();
        assert_eq!(highlight_state(&mut app).1, Visibility::Visible);

        app.world_mut().resource_mut::<InventoryWindowOpen>().0 = true;
        app.update();
        assert_eq!(highlight_state(&mut app).1, Visibility::Hidden);
    }

    fn highlight_test_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(InventoryWindowOpen(false))
            .insert_resource(ForgeWindowOpen(false))
            .add_systems(Update, sync_plot_target_highlight);
        app.world_mut().spawn((
            world_transform(Vec2::ZERO, TARGET_HIGHLIGHT_Z),
            Visibility::Hidden,
            PlotTargetHighlight,
        ));
        app
    }

    fn spawn_player_with_feet(app: &mut App, feet: Vec2, facing: Vec2) {
        let center = Vec2::new(feet.x, feet.y + PLAYER_SPRITE_HEIGHT * 0.5);
        app.world_mut().spawn((
            OverworldPlayer,
            Transform::from_translation(center.extend(5.0)),
            PlayerFacing { dir: facing },
        ));
    }

    fn highlight_state(app: &mut App) -> (Transform, Visibility) {
        let mut query = app
            .world_mut()
            .query_filtered::<(&Transform, &Visibility), With<PlotTargetHighlight>>();
        let (transform, visibility) = query.single(app.world());
        (*transform, *visibility)
    }
}
