//! The palms and how they move in the wind
use std::f32::consts::TAU;

use bevy::prelude::*;
use simulation::{Building, Island, Palm, Tile};

use super::surface;
use crate::{
    construction::{self, Preview},
    resort::CurrentResort,
};

/// The height of the palm model. Palms are scaled to the height they have on the island.
const MODEL_HEIGHT: f32 = 3.5;
const FRONDS: usize = 12;

/// A palm before the wind moves it
#[derive(Component)]
struct Standing(Quat);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(Update, (sway, make_room.after(construction::Input)));
}

fn spawn(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mesh = meshes.add(model());
    let material = materials.add(StandardMaterial {
        perceptual_roughness: 0.75,
        reflectance: 0.25,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    for palm in resort.island().palms() {
        let standing = Quat::from_rotation_y(palm.turn * TAU);
        commands.spawn((
            Standing(standing),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform {
                translation: root(resort.island(), palm),
                rotation: standing,
                scale: Vec3::splat(palm.height / MODEL_HEIGHT),
            },
        ));
    }
}

/// A bit below the ground, so that no gap shows on a slope
fn root(island: &Island, palm: &Palm) -> Vec3 {
    Vec3::new(palm.x, island.height(palm.x, palm.z) - 0.1, palm.z)
}

/// Hides the palms where a building stands or may stand soon. They are back when it is gone.
fn make_room(
    resort: Res<CurrentResort>,
    preview: Res<Preview>,
    mut last: Local<Vec<Tile>>,
    palms: Query<(&Transform, &mut Visibility), With<Standing>>,
) {
    let planned = preview
        .0
        .iter()
        .filter(|plan| plan.is_possible)
        .map(|plan| plan.tile);
    let buildings = resort.buildings().iter().map(|building| building.tile);
    let tiles: Vec<_> = buildings.chain(planned).collect();
    if *last == tiles {
        return;
    }
    *last = tiles;
    for (palm, mut visibility) in palms {
        let is_covered = last.iter().any(|tile| is_covered(palm.translation, *tile));
        visibility.set_if_neq(if is_covered {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

fn is_covered(palm: Vec3, building: Tile) -> bool {
    // Leaves must not grow through the roof.
    const DISTANCE: f32 = Building::SIZE as f32 / 2.0 + 0.8;
    let middle = building.middle();
    (palm.x - middle.x).abs() < DISTANCE && (palm.z - middle.z).abs() < DISTANCE
}

fn sway(time: Res<Time>, mut palms: Query<(&Standing, &mut Transform)>) {
    for (standing, mut transform) in &mut palms {
        transform.rotation = wind(time.elapsed_secs(), transform.translation) * standing.0;
    }
}

/// Gusts travel across the island, so neighbors move almost together.
fn wind(time: f32, place: Vec3) -> Quat {
    let phase = time * 1.3 - place.x * 0.12 - place.z * 0.07;
    let bend = 0.02 + 0.022 * phase.sin() + 0.01 * (phase * 2.7 + place.x).sin();
    Quat::from_euler(EulerRot::XYZ, bend * 0.5, 0.0, -bend)
}

#[derive(Default)]
struct Builder {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    fn point(&mut self, position: Vec3, normal: Vec3, color: LinearRgba) {
        self.positions.push(position);
        self.normals.push(normal.normalize());
        self.colors.push(color.to_f32_array());
    }

    /// Connects the points added since `first`, which form rows of `columns` points.
    fn connect(&mut self, first: usize, columns: usize) {
        let rows = (self.positions.len() - first) / columns;
        let triangles = surface::grid(columns, rows);
        self.indices
            .extend(triangles.into_iter().map(|index| index + first as u32));
    }
}

fn model() -> Mesh {
    let mut builder = Builder::default();
    trunk(&mut builder);
    for frond_number in 0..FRONDS {
        frond(&mut builder, frond_number);
    }
    surface::mesh(builder.positions, builder.normals, builder.indices)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, builder.colors)
}

/// The trunk leans to one side. `up` goes from 0 at the root to 1 at the crown.
fn trunk_middle(up: f32) -> Vec3 {
    Vec3::new(0.55 * up * up, MODEL_HEIGHT * up, 0.0)
}

fn trunk(builder: &mut Builder) {
    const SIDES: usize = 7;
    const RINGS: usize = 9;
    let first = builder.positions.len();
    for ring in 0..=RINGS {
        let up = ring as f32 / RINGS as f32;
        let radius = 0.075 + 0.075 * (1.0 - up).powi(3);
        // Light and dark rings, as old leaves leave them on the bark
        let shade = if ring % 2 == 0 { 1.0 } else { 0.72 };
        for side in 0..=SIDES {
            let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
            let outward = Vec3::new(cos, 0.0, sin);
            builder.point(
                trunk_middle(up) + outward * radius,
                outward,
                LinearRgba::rgb(0.30 * shade, 0.20 * shade, 0.11 * shade),
            );
        }
    }
    builder.connect(first, SIDES + 1);
}

fn frond(builder: &mut Builder, number: usize) {
    const PARTS: usize = 14;
    let turn = number as f32 / FRONDS as f32 * TAU + (number % 3) as f32 * 0.15;
    // Every other frond is young: it stands up more and is shorter.
    let (length, rise) = if number.is_multiple_of(2) {
        (1.75, 1.15)
    } else {
        (2.1, 0.6)
    };
    let along = Vec3::new(turn.cos(), 0.0, turn.sin());
    let across = Vec3::new(-turn.sin(), 0.0, turn.cos());
    let first = builder.positions.len();
    for part in 0..=PARTS {
        let out = part as f32 / PARTS as f32;
        // Rises from the crown and then hangs down.
        let spine =
            trunk_middle(1.0) + along * length * out + Vec3::Y * (rise * out - 1.6 * out * out);
        // Every other part is narrow, which makes the edge look like single leaves.
        let leaves = if part % 2 == 0 { 0.45 } else { 1.0 };
        let width = 0.36 * leaves * (out * 3.0 + 0.1).min(1.0) * (1.0 - out.powi(4)) + 0.01;
        let green = LinearRgba::rgb(0.02, 0.09, 0.01).mix(&LinearRgba::rgb(0.11, 0.25, 0.03), out);
        for side in [1.0, 0.0, -1.0] {
            // Both halves hang down from the spine like a roof.
            let droop = Vec3::Y * -0.4 * width * f32::abs(side);
            builder.point(
                spine + across * side * width + droop,
                Vec3::Y + across * side * 0.6 + along * out * 0.6,
                green,
            );
        }
    }
    builder.connect(first, 3);
}

#[cfg(test)]
mod tests {
    use simulation::{Kind, Place, Resort};

    use super::*;
    use crate::construction::{Plan, Tool};
    use crate::scenery::surface::assert_normals_point_to_the_front;
    use proptest::prelude::*;

    #[test]
    fn the_light_falls_on_the_outside_of_palms() {
        assert_normals_point_to_the_front(&model());
    }

    #[test]
    fn palms_make_room_for_buildings_and_come_back() {
        let mut app = App::new();
        app.insert_resource(CurrentResort(Resort::new(7)))
            .init_resource::<Preview>()
            .add_systems(Update, make_room);
        let resort = app.world().resource::<CurrentResort>();
        let (palm, tile) = resort
            .island()
            .palms()
            .iter()
            .map(|palm| {
                (
                    *palm,
                    Place {
                        x: palm.x,
                        z: palm.z,
                    }
                    .tile(),
                )
            })
            .find(|(_, tile)| resort.check(Kind::Bungalow, *tile).is_ok())
            .unwrap();
        let mut plant = |x| {
            let transform = Transform::from_xyz(x, 1.0, palm.z);
            app.world_mut()
                .spawn((Standing(Quat::IDENTITY), transform, Visibility::default()))
                .id()
        };
        let (palm, neighbor) = (plant(palm.x), plant(palm.x + 5.0));
        let mut is_visible = |change: &dyn Fn(&mut Resort)| {
            change(&mut app.world_mut().resource_mut::<CurrentResort>());
            app.update();
            [palm, neighbor]
                .map(|it| *app.world().get::<Visibility>(it).unwrap() != Visibility::Hidden)
        };
        let build = |resort: &mut Resort| resort.build(Kind::Bungalow, tile).unwrap();
        assert_eq!(is_visible(&build), [false, true]);
        assert_eq!(
            is_visible(&|resort| resort.demolish(resort.buildings()[0].id)),
            [true, true]
        );
        for (is_possible, is_visible) in [(true, false), (false, true)] {
            app.insert_resource(Preview(Some(Plan {
                tool: Tool::Build(Kind::Bungalow),
                tile,
                is_possible,
                label: String::new(),
            })));
            app.update();
            let palm = app.world().get::<Visibility>(palm).unwrap();
            assert_eq!(*palm != Visibility::Hidden, is_visible);
        }
    }

    proptest! {
        #[test]
        fn wind_only_bends_palms_a_little(time in 0f32..100_000.0, x in 0f32..128.0, z in 0f32..128.0) {
            let tip = wind(time, Vec3::new(x, 0.0, z)) * Vec3::Y;
            prop_assert!(tip.angle_between(Vec3::Y) < 0.07);
        }
    }
}
