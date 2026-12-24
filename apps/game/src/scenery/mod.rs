//! Everything there is to see: the ground, the sea, the palms and the sky
mod ground;
mod palms;
mod sky;
mod surface;
mod water;

use bevy::{prelude::*, shader::load_shader_library};

pub use sky::Sun;

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "noise.wesl");
    app.add_plugins((ground::plugin, water::plugin, palms::plugin, sky::plugin));
}
