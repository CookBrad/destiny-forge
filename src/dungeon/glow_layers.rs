use bevy::prelude::*;

pub(crate) const GLOW_LAYER_DEPTH: f32 = 0.005;

#[derive(Component)]
pub(crate) struct EnvironmentGlowLayer;

pub(crate) fn glow_layer(image: Handle<Image>, size: Vec2) -> impl Bundle {
    (
        Sprite {
            image,
            custom_size: Some(size),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, GLOW_LAYER_DEPTH),
        EnvironmentGlowLayer,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glow_layer_is_a_child_drawn_just_in_front_of_its_parent_at_the_same_size() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let image = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());
        let parent = app
            .world_mut()
            .spawn(Transform::from_xyz(10.0, 20.0, 0.0))
            .with_children(|children| {
                children.spawn(glow_layer(image.clone(), Vec2::new(64.0, 32.0)));
            })
            .id();
        let children = app.world().get::<Children>(parent).unwrap();
        assert_eq!(children.len(), 1);
        let glow = children[0];
        let sprite = app.world().get::<Sprite>(glow).unwrap();
        assert_eq!(sprite.image, image);
        assert_eq!(sprite.custom_size, Some(Vec2::new(64.0, 32.0)));
        let transform = app.world().get::<Transform>(glow).unwrap();
        assert_eq!(transform.translation, Vec3::new(0.0, 0.0, GLOW_LAYER_DEPTH));
        assert!(app.world().get::<EnvironmentGlowLayer>(glow).is_some());
    }
}
