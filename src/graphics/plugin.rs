use bevy::prelude::*;

use super::camera::spawn_camera;
use super::environment_registry::{
    prepare_environment_images, EnvironmentImages, EnvironmentRegistry,
};
use super::painted_sprites::{generate_painted_mipmaps, load_painted_sprites};
use super::sprite_registry::register_sprite_registry;

pub struct GraphicsPlugin;

impl Plugin for GraphicsPlugin {
    fn build(&self, app: &mut App) {
        register_sprite_registry(app);
        app.insert_resource(EnvironmentRegistry::load())
            .init_resource::<EnvironmentImages>()
            .add_systems(PostUpdate, prepare_environment_images);
        app.add_systems(Startup, (spawn_camera, load_painted_sprites))
            .add_systems(PostUpdate, generate_painted_mipmaps);
    }
}
