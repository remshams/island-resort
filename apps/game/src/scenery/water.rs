//! The sea around the island
use bevy::{
    asset::embedded_asset,
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use simulation::Island;

use super::surface;
use crate::resort::CurrentResort;

type WaterMaterial = ExtendedMaterial<StandardMaterial, Water>;

/// Adds waves, foam and the color of shallow water. The shader reads the depth from the mesh.
#[derive(Asset, AsBindGroup, Reflect, Clone)]
struct Water {}

impl MaterialExtension for Water {
    fn fragment_shader() -> ShaderRef {
        "embedded://island_resort/scenery/water.wesl".into()
    }
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "water.wesl");
    app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
        .add_systems(Startup, spawn);
}

fn spawn(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
) {
    commands.spawn((
        NotShadowCaster,
        Mesh3d(meshes.add(mesh(resort.island()))),
        MeshMaterial3d(materials.add(WaterMaterial {
            base: StandardMaterial {
                perceptual_roughness: 0.12,
                alpha_mode: AlphaMode::Blend,
                ..default()
            },
            extension: Water {},
        })),
    ));
}

/// One point per tile near the island and only a few on the way to the horizon
fn lines() -> Vec<f32> {
    const OUTSIDE: [f32; 5] = [8.0, 40.0, 200.0, 1000.0, 6000.0];
    let size = Island::SIZE as f32;
    let before = OUTSIDE.iter().rev().map(|distance| -distance);
    let inside = (0..=Island::SIZE).map(|line| line as f32);
    let after = OUTSIDE.iter().map(|distance| size + distance);
    before.chain(inside).chain(after).collect()
}

/// How deep the water is. Outside the map it gets deeper with the distance.
fn depth(island: &Island, x: f32, z: f32) -> f32 {
    let outside = |place: f32| (-place).max(place - Island::SIZE as f32).max(0.0);
    -island.height(x, z) + outside(x).max(outside(z)) * 0.5
}

fn mesh(island: &Island) -> Mesh {
    let lines = lines();
    let places = || {
        lines
            .iter()
            .flat_map(|z| lines.iter().map(move |x| (*x, *z)))
    };
    let positions: Vec<_> = places().map(|(x, z)| Vec3::new(x, 0.0, z)).collect();
    let depths: Vec<_> = places().map(|(x, z)| [depth(island, x, z), 0.0]).collect();
    let normals = vec![Vec3::Y; positions.len()];
    surface::mesh(positions, normals, surface::grid(lines.len(), lines.len()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, depths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery::surface::assert_normals_point_to_the_front;

    #[test]
    fn the_sea_faces_up() {
        assert_normals_point_to_the_front(&mesh(&Island::new(1)));
    }

    #[test]
    fn the_sea_reaches_the_same_distance_on_all_sides() {
        let lines = lines();
        assert!(lines.is_sorted());
        assert_eq!(lines[0], -6000.0);
        assert_eq!(lines[lines.len() - 1], Island::SIZE as f32 + 6000.0);
    }

    #[test]
    fn water_gets_deeper_outside_the_map() {
        let island = Island::new(1);
        let size = Island::SIZE as f32;
        let edge = depth(&island, 0.0, size);
        assert!(edge > 0.0);
        assert_eq!(depth(&island, -10.0, size), edge + 5.0);
        assert_eq!(depth(&island, 0.0, size + 10.0), edge + 5.0);
    }
}
