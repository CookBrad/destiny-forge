use bevy::prelude::*;

#[derive(Component)]
pub(crate) struct ParallaxLayer {
    factor: f32,
    placed_x: f32,
    camera_x_at_placement: f32,
}

impl ParallaxLayer {
    pub(crate) fn new(factor: f32, placed_x: f32, camera_x_at_placement: f32) -> Self {
        Self {
            factor,
            placed_x,
            camera_x_at_placement,
        }
    }
}

pub(crate) fn scroll_parallax_layers(
    camera: Query<&Transform, (With<Camera2d>, Without<ParallaxLayer>)>,
    mut layers: Query<(&ParallaxLayer, &mut Transform), Without<Camera2d>>,
) {
    let Ok(camera) = camera.get_single() else {
        return;
    };
    for (layer, mut transform) in &mut layers {
        transform.translation.x = parallax_x(layer, camera.translation.x);
    }
}

fn parallax_x(layer: &ParallaxLayer, camera_x: f32) -> f32 {
    layer.placed_x + (camera_x - layer.camera_x_at_placement) * (1.0 - layer.factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(factor: f32) -> ParallaxLayer {
        ParallaxLayer::new(factor, 100.0, 640.0)
    }

    #[test]
    fn a_world_locked_layer_stays_where_it_was_placed_when_the_camera_moves() {
        assert_eq!(parallax_x(&layer(1.0), 640.0), 100.0);
        assert_eq!(parallax_x(&layer(1.0), 1400.0), 100.0);
    }

    #[test]
    fn a_camera_locked_layer_moves_exactly_as_far_as_the_camera() {
        assert_eq!(parallax_x(&layer(0.0), 900.0), 360.0);
    }

    #[test]
    fn a_mid_layer_moves_by_the_share_of_camera_travel_it_does_not_follow() {
        assert!((parallax_x(&layer(0.6), 1040.0) - 260.0).abs() < 0.001);
        assert!((parallax_x(&layer(0.85), 1040.0) - 160.0).abs() < 0.001);
    }

    #[test]
    fn scrolling_moves_parallax_layers_with_the_camera_and_leaves_the_camera_alone() {
        let mut app = App::new();
        app.add_systems(Update, scroll_parallax_layers);
        let camera = app
            .world_mut()
            .spawn((Camera2d, Transform::from_xyz(1040.0, 328.0, 0.0)))
            .id();
        let mid = app
            .world_mut()
            .spawn((layer(0.6), Transform::from_xyz(100.0, 0.0, 0.1)))
            .id();
        app.update();
        let moved = app.world().get::<Transform>(mid).unwrap();
        assert!((moved.translation.x - 260.0).abs() < 0.001);
        assert_eq!(moved.translation.y, 0.0);
        assert_eq!(
            app.world().get::<Transform>(camera).unwrap().translation.x,
            1040.0
        );
    }

    #[test]
    fn scrolling_without_a_camera_leaves_layers_where_they_are() {
        let mut app = App::new();
        app.add_systems(Update, scroll_parallax_layers);
        let mid = app
            .world_mut()
            .spawn((layer(0.6), Transform::from_xyz(100.0, 0.0, 0.1)))
            .id();
        app.update();
        assert_eq!(
            app.world().get::<Transform>(mid).unwrap().translation.x,
            100.0
        );
    }
}
