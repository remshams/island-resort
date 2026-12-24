//! The ground, from the sea bed to the hills
use bevy::{
    asset::embedded_asset,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use simulation::Island;

use super::surface;
use crate::resort::CurrentResort;

type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundDetails>;

/// Adds details that are too small for the mesh.
#[derive(Asset, AsBindGroup, Reflect, Clone)]
struct GroundDetails {}

impl MaterialExtension for GroundDetails {
    fn fragment_shader() -> ShaderRef {
        "embedded://island_resort/scenery/ground.wesl".into()
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "ground.wesl");
    app.add_plugins(MaterialPlugin::<GroundMaterial>::default())
        .add_systems(Startup, spawn);
}

fn spawn(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(mesh(resort.island()))),
        MeshMaterial3d(materials.add(GroundMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.95,
                reflectance: 0.15,
                ..default()
            },
            extension: GroundDetails {},
        })),
    ));
}

fn mesh(island: &Island) -> Mesh {
    let places = || (0..=Island::SIZE).flat_map(|z| (0..=Island::SIZE).map(move |x| (x, z)));
    let positions: Vec<_> = places()
        .map(|(x, z)| Vec3::new(x as f32, island.corner(x, z), z as f32))
        .collect();
    let normals: Vec<_> = places()
        .map(|(x, z)| normal(island, x as f32, z as f32))
        .collect();
    let colors: Vec<_> = normals
        .iter()
        .zip(&positions)
        .map(|(normal, position)| color(*position, normal.y))
        .collect();
    surface::mesh(
        positions,
        normals,
        surface::grid(Island::SIZE + 1, Island::SIZE + 1),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
}

fn normal(island: &Island, x: f32, z: f32) -> Vec3 {
    Vec3::new(
        island.height(x - 1.0, z) - island.height(x + 1.0, z),
        2.0,
        island.height(x, z - 1.0) - island.height(x, z + 1.0),
    )
    .normalize()
}

fn color(place: Vec3, upward: f32) -> [f32; 4] {
    let wet_sand = LinearRgba::rgb(0.45, 0.34, 0.19);
    let sand = LinearRgba::rgb(0.80, 0.65, 0.40);
    let meadow = LinearRgba::rgb(0.20, 0.36, 0.06);
    let forest = LinearRgba::rgb(0.07, 0.20, 0.03);
    let rock = LinearRgba::rgb(0.24, 0.20, 0.16);

    // Patches of lighter and darker green
    let patches = 0.5 + 0.25 * ((place.x * 0.31).sin() + (place.z * 0.27 + place.x * 0.11).sin());
    let height = place.y + (patches - 0.5) * 0.5;
    let grass = meadow.mix(&forest, (patches * 0.6 + height * 0.05).clamp(0.0, 1.0));
    wet_sand
        .mix(&sand, smoothstep(-0.2, 0.35, height))
        .mix(
            &grass,
            smoothstep(Island::BEACH_TOP - 0.15, Island::BEACH_TOP + 0.35, height),
        )
        .mix(&rock, smoothstep(0.80, 0.66, upward))
        .to_f32_array()
}

fn smoothstep(from: f32, to: f32, value: f32) -> f32 {
    let amount = ((value - from) / (to - from)).clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery::surface::assert_normals_point_to_the_front;

    #[test]
    fn the_ground_faces_up() {
        assert_normals_point_to_the_front(&mesh(&Island::new(1)));
    }
}
