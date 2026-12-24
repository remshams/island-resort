//! The sun and the air
use bevy::{
    light::{Atmosphere, atmosphere::ScatteringMedium, light_consts::lux},
    prelude::*,
};

#[derive(Component)]
pub struct Sun;

pub fn plugin(app: &mut App) {
    // All light comes from the sun and the sky.
    app.insert_resource(GlobalAmbientLight::NONE)
        .add_systems(Startup, spawn);
}

fn spawn(mut commands: Commands, mut mediums: ResMut<Assets<ScatteringMedium>>) {
    commands.spawn(Atmosphere::earth(
        mediums.add(ScatteringMedium::earth(256, 256)),
    ));
    commands.spawn((
        Sun,
        DirectionalLight {
            // The atmosphere takes away a part of it.
            illuminance: lux::RAW_SUNLIGHT,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(-0.75, 0.75, 0.45).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
