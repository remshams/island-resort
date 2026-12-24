//! The sun and the air
use bevy::{
    light::{
        Atmosphere, EnvironmentMapLight, GeneratedEnvironmentMapLight,
        atmosphere::ScatteringMedium, light_consts::lux,
    },
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::TextureUsages,
    },
};

#[derive(Component)]
pub struct Sun;

pub fn plugin(app: &mut App) {
    // All light comes from the sun and the sky.
    app.insert_resource(GlobalAmbientLight::NONE)
        .add_systems(Startup, spawn)
        .add_observer(watch_sky_light)
        .add_observer(keep_sky_light);
}

/// Bevy filters the light that comes from the sky again in every frame, although the sun
/// stands still. The graphics card starts with a black image and fills it as soon as all
/// shaders are ready, so the game reads that image back until it has light.
///
/// To filter the light again, insert a new `AtmosphereEnvironmentMapLight`. The shadows
/// are black for a few frames then.
fn watch_sky_light(
    added: On<Add<EnvironmentMapLight>>,
    lights: Query<&EnvironmentMapLight>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    if let Ok(light) = lights.get(added.entity)
        && let Some(mut image) = images.get_mut(&light.diffuse_map)
    {
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
        commands
            .entity(added.entity)
            .insert(Readback::texture(light.diffuse_map.clone()));
    }
}

/// Stops the filtering and keeps the finished light.
fn keep_sky_light(image: On<ReadbackComplete>, mut commands: Commands) {
    // Red, green, blue and alpha with 2 bytes each. Alpha is set in a black image too.
    if image.data.chunks(8).any(|pixel| pixel[..6] != [0; 6]) {
        commands
            .entity(image.entity)
            .remove::<(Readback, GeneratedEnvironmentMapLight)>();
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_light_is_filtered_until_it_is_there() {
        let mut app = App::new();
        app.insert_resource(Assets::<Image>::default())
            .add_observer(watch_sky_light)
            .add_observer(keep_sky_light);
        let world = app.world_mut();
        let diffuse_map = world.resource_mut::<Assets<Image>>().add(Image::default());
        let camera = world.spawn(GeneratedEnvironmentMapLight::default()).id();
        world.entity_mut(camera).insert(EnvironmentMapLight {
            diffuse_map,
            ..default()
        });
        let mut read = |data| {
            world.trigger(ReadbackComplete {
                entity: camera,
                data,
            });
            world.flush();
            let camera = world.entity(camera);
            assert!(camera.contains::<EnvironmentMapLight>());
            (
                camera.contains::<Readback>(),
                camera.contains::<GeneratedEnvironmentMapLight>(),
            )
        };
        assert_eq!(read(vec![0, 0, 0, 0, 0, 0, 0, 60]), (true, true));
        assert_eq!(read(vec![0, 0, 0, 60, 0, 0, 0, 0]), (false, false));
    }
}
