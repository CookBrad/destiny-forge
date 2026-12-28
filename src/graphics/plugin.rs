use bevy::prelude::*;

use super::camera::spawn_camera;
use super::painted_sprites::{generate_painted_mipmaps, load_painted_sprites};
use super::sprite_registry::register_sprite_registry;

pub struct GraphicsPlugin;

impl Plugin for GraphicsPlugin {
    fn build(&self, app: &mut App) {
        register_sprite_registry(app);
        app.add_systems(Startup, (spawn_camera, load_painted_sprites))
            .add_systems(PostUpdate, generate_painted_mipmaps);
    }
}
