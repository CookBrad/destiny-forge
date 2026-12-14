use bevy::prelude::*;

use super::camera::spawn_camera;
use super::sprite_registry::register_sprite_registry;

pub struct GraphicsPlugin;

impl Plugin for GraphicsPlugin {
    fn build(&self, app: &mut App) {
        register_sprite_registry(app);
        app.add_systems(Startup, spawn_camera);
    }
}
