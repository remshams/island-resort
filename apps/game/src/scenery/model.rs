//! Models made of simple shapes, like toys
use bevy::prelude::*;

/// Adds a shape with one color to a model.
pub struct Model(Option<Mesh>);

impl Model {
    pub fn new() -> Self {
        Self(None)
    }

    pub fn add(mut self, shape: impl Into<Mesh>, color: Color, place: Transform) -> Self {
        let shape: Mesh = shape.into();
        let shape = shape
            .transformed_by(place)
            // Every triangle gets its own direction, so that the edges stay sharp.
            .with_duplicated_vertices()
            .with_computed_flat_normals();
        let colors = vec![color.to_linear().to_f32_array(); shape.count_vertices()];
        let shape = shape.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        match &mut self.0 {
            Some(model) => model
                .merge(&shape)
                .expect("all shapes have the same attributes"),
            None => self.0 = Some(shape),
        }
        self
    }

    /// Adds a box with its middle at the given place.
    pub fn block(self, color: Color, size: [f32; 3], [x, y, z]: [f32; 3]) -> Self {
        let [width, height, depth] = size;
        self.add(
            Cuboid::new(width, height, depth),
            color,
            Transform::from_xyz(x, y, z),
        )
    }

    /// Adds a cone, or a pyramid with four sides, with its bottom at the given place.
    pub fn roof(
        self,
        color: Color,
        sides: u32,
        radius: f32,
        height: f32,
        bottom: [f32; 3],
    ) -> Self {
        let [x, y, z] = bottom;
        // A pyramid gets its sides parallel to the walls.
        let turn = if sides == 4 {
            std::f32::consts::FRAC_PI_4
        } else {
            0.0
        };
        self.add(
            Cone { radius, height }.mesh().resolution(sides),
            color,
            Transform::from_xyz(x, y + height / 2.0, z).with_rotation(Quat::from_rotation_y(turn)),
        )
    }

    /// Adds an upright post or drum with its bottom at the given place.
    pub fn post(self, color: Color, radius: f32, height: f32, bottom: [f32; 3]) -> Self {
        let [x, y, z] = bottom;
        self.add(
            Cylinder::new(radius, height).mesh().resolution(10),
            color,
            Transform::from_xyz(x, y + height / 2.0, z),
        )
    }

    pub fn ball(self, color: Color, radius: f32, [x, y, z]: [f32; 3]) -> Self {
        self.add(
            Sphere::new(radius).mesh().uv(10, 6),
            color,
            Transform::from_xyz(x, y, z),
        )
    }

    pub fn build(self) -> Mesh {
        self.0.expect("a model has at least one shape")
    }
}

/// A color that shines on its own, for signs that must stand out in the sun
pub fn glow(color: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: (color.to_linear() * 2.5).with_alpha(color.alpha()).into(),
        unlit: true,
        ..default()
    }
}

/// The material for all models. The colors are part of the mesh.
pub fn material() -> StandardMaterial {
    StandardMaterial {
        perceptual_roughness: 0.8,
        reflectance: 0.25,
        ..default()
    }
}
