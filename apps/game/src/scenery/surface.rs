//! Meshes from rows of points
use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

pub fn mesh(positions: Vec<Vec3>, normals: Vec<Vec3>, indices: Vec<u32>) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

/// The triangles between points that are stored row by row. Seen from the front, the next
/// column is to the right and the next row is below.
pub fn grid(columns: usize, rows: usize) -> Vec<u32> {
    (0..rows - 1)
        .flat_map(|row| (0..columns - 1).map(move |column| (row * columns + column) as u32))
        .flat_map(|corner| {
            let below = corner + columns as u32;
            [corner, below, corner + 1, corner + 1, below, below + 1]
        })
        .collect()
}

/// Bevy hides the back of a triangle, or turns the light around when the material shows both
/// sides, so the front must be on the side of the normals.
#[cfg(test)]
pub fn assert_normals_point_to_the_front(mesh: &Mesh) {
    let vectors = |attribute| {
        let values = mesh.attribute(attribute).unwrap().as_float3().unwrap();
        values.iter().copied().map(Vec3::from).collect::<Vec<_>>()
    };
    let positions = vectors(Mesh::ATTRIBUTE_POSITION);
    let normals = vectors(Mesh::ATTRIBUTE_NORMAL);
    let indices: Vec<usize> = match mesh.indices() {
        Some(indices) => indices.iter().collect(),
        None => (0..positions.len()).collect(),
    };
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|index| positions[index]);
        let front = (b - a).cross(c - a);
        let normal: Vec3 = triangle.iter().map(|index| normals[*index]).sum();
        assert!(
            front.dot(normal) > 0.0,
            "the triangle {a} {b} {c} shows its back"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grid_has_two_triangles_per_field() {
        assert_eq!(grid(3, 2), [0, 3, 1, 1, 3, 4, 1, 4, 2, 2, 4, 5]);
    }
}
