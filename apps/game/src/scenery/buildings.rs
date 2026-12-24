//! The buildings, and the preview of the next one
use bevy::{light::NotShadowCaster, prelude::*};
use simulation::{BuildingId, Kind};

use super::{
    foundation,
    model::{Model, glow, material},
};
use crate::{
    construction::{Preview, Tool},
    resort::{CurrentResort, PartOfResort},
    widgets::{self, BAD, GOOD},
};

#[derive(Component)]
struct Shown(BuildingId);

#[derive(Resource)]
struct Looks {
    /// In the order of `Kind::ALL`
    meshes: [Handle<Mesh>; 3],
    material: Handle<StandardMaterial>,
    possible: Handle<StandardMaterial>,
    impossible: Handle<StandardMaterial>,
}

/// What shows a click before the player makes it
#[derive(Component, PartialEq)]
enum PreviewPart {
    Building,
    /// The colored square below, which also marks a building to demolish
    Square,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare).add_systems(
        Update,
        (
            show_buildings,
            show_preview.after(crate::construction::Input),
        ),
    );
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glass = |color: Color| {
        materials.add(StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            ..glow(color.with_alpha(0.6))
        })
    };
    let (possible, impossible) = (glass(GOOD), glass(BAD));
    let looks = Looks {
        meshes: Kind::ALL.map(|kind| meshes.add(model(kind))),
        material: materials.add(material()),
        possible,
        impossible,
    };
    let see_through = (
        Visibility::Hidden,
        NotShadowCaster,
        MeshMaterial3d(looks.possible.clone()),
        Transform::default(),
    );
    let side = simulation::Building::SIZE as f32;
    commands.spawn((
        PreviewPart::Building,
        Mesh3d(looks.meshes[0].clone()),
        see_through.clone(),
    ));
    let square = meshes.add(Cuboid::new(side, 0.12, side));
    commands.spawn((PreviewPart::Square, Mesh3d(square), see_through));
    commands.insert_resource(looks);
}

fn show_buildings(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    looks: Res<Looks>,
    shown: Query<(Entity, &Shown)>,
) {
    if !resort.is_changed() {
        return;
    }
    let buildings = resort.buildings();
    for (entity, shown) in shown {
        if buildings.iter().all(|building| building.id != shown.0) {
            commands.entity(entity).despawn();
        }
    }
    for building in buildings {
        if shown.iter().all(|(_, shown)| shown.0 != building.id) {
            commands.spawn((
                PartOfResort,
                Shown(building.id),
                Mesh3d(looks.meshes[building.kind as usize].clone()),
                MeshMaterial3d(looks.material.clone()),
                Transform::from_translation(foundation(resort.island(), building.tile)),
            ));
        }
    }
}

type PreviewQuery<'a> = (
    &'a PreviewPart,
    &'a mut Transform,
    &'a mut Visibility,
    &'a mut Mesh3d,
    &'a mut MeshMaterial3d<StandardMaterial>,
);

fn show_preview(
    preview: Res<Preview>,
    resort: Res<CurrentResort>,
    looks: Res<Looks>,
    parts: Query<PreviewQuery>,
) {
    if !preview.is_changed() {
        return;
    }
    for (part, mut transform, mut visibility, mut mesh, mut material) in parts {
        let Some(plan) = &preview.0 else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Visible;
        transform.translation = foundation(resort.island(), plan.tile) + Vec3::Y * 0.1;
        // Demolishing is possible, but red is the better warning.
        let is_good = plan.is_possible && plan.tool != Tool::Demolish;
        material.0 = if is_good {
            looks.possible.clone()
        } else {
            looks.impossible.clone()
        };
        if *part == PreviewPart::Building {
            match plan.tool {
                Tool::Build(kind) => mesh.0 = looks.meshes[kind as usize].clone(),
                _ => *visibility = Visibility::Hidden,
            }
        }
    }
}

fn model(kind: Kind) -> Mesh {
    match kind {
        Kind::Bungalow => bungalow(),
        Kind::SnackBar => snack_bar(),
        Kind::BeachBar => beach_bar(),
    }
    .build()
}

const WOOD: Color = Color::srgb(0.62, 0.43, 0.27);
const DARK_WOOD: Color = Color::srgb(0.36, 0.23, 0.15);
const WALL: Color = Color::srgb(0.97, 0.92, 0.82);
const GLASS: Color = Color::srgb(0.35, 0.62, 0.75);
const STRAW: Color = Color::srgb(0.80, 0.65, 0.35);

/// A wooden floor that reaches into the ground, for places that are not flat
fn floor(color: Color) -> Model {
    Model::new().block(color, [2.9, 1.6, 2.9], [0.0, -0.65, 0.0])
}

fn bungalow() -> Model {
    let roof = widgets::color(Kind::Bungalow);
    floor(WOOD)
        .block(WALL, [2.2, 1.3, 1.9], [0.0, 0.8, -0.25])
        .roof(roof, 4, 2.05, 1.15, [0.0, 1.4, -0.1])
        .block(DARK_WOOD, [0.55, 0.95, 0.08], [0.0, 0.6, 0.72])
        .block(GLASS, [0.45, 0.45, 0.08], [-0.7, 0.85, 0.72])
        .block(GLASS, [0.45, 0.45, 0.08], [0.7, 0.85, 0.72])
        .block(GLASS, [0.08, 0.45, 0.7], [1.11, 0.85, -0.25])
        .block(GLASS, [0.08, 0.45, 0.7], [-1.11, 0.85, -0.25])
        .post(WOOD, 0.06, 1.3, [-1.3, 0.1, 1.2])
        .post(WOOD, 0.06, 1.3, [1.3, 0.1, 1.2])
}

fn snack_bar() -> Model {
    let color = widgets::color(Kind::SnackBar);
    let bun = Color::srgb(0.80, 0.50, 0.20);
    let mut model = floor(Color::srgb(0.75, 0.70, 0.62))
        .block(WALL, [2.2, 1.5, 1.2], [0.0, 0.9, -0.6])
        .block(DARK_WOOD, [1.8, 0.7, 0.08], [0.0, 1.15, 0.0])
        .block(WOOD, [2.3, 0.1, 0.5], [0.0, 0.8, 0.2]);
    // Stripes on the awning
    for stripe in 0..7 {
        let color = if stripe % 2 == 0 { color } else { Color::WHITE };
        let x = (stripe as f32 - 3.0) * 0.36;
        model = model.add(
            Cuboid::new(0.36, 0.08, 1.1),
            color,
            Transform::from_xyz(x, 1.6, 0.35).with_rotation(Quat::from_rotation_x(0.35)),
        );
    }
    // A burger tells from far away what this is.
    model
        .block(color, [2.4, 0.15, 1.4], [0.0, 1.72, -0.6])
        .post(bun, 0.5, 0.22, [0.0, 1.8, -0.6])
        .post(Color::srgb(0.35, 0.65, 0.20), 0.56, 0.08, [0.0, 2.02, -0.6])
        .post(Color::srgb(0.35, 0.16, 0.08), 0.52, 0.16, [0.0, 2.1, -0.6])
        .ball(bun, 0.5, [0.0, 2.25, -0.6])
}

fn beach_bar() -> Model {
    let color = widgets::color(Kind::BeachBar);
    let mut model = floor(STRAW)
        .post(WOOD, 0.85, 0.85, [-0.35, 0.1, -0.35])
        .post(DARK_WOOD, 0.95, 0.08, [-0.35, 0.95, -0.35])
        .post(DARK_WOOD, 0.08, 1.9, [-0.35, 0.1, -0.35])
        .roof(STRAW, 12, 1.15, 0.95, [-0.35, 1.75, -0.35])
        .roof(color, 12, 0.6, 0.4, [-0.35, 2.4, -0.35]);
    for [x, z] in [[0.85, 0.75], [-0.75, 0.9]] {
        model = model
            .post(Color::WHITE, 0.04, 1.4, [x, 0.1, z])
            .roof(color, 8, 0.65, 0.3, [x, 1.4, z])
            .block(Color::WHITE, [0.35, 0.12, 0.8], [x + 0.2, 0.25, z]);
    }
    model
}

#[cfg(test)]
mod tests {
    use simulation::Island;

    use super::*;
    use crate::scenery::surface::assert_normals_point_to_the_front;

    #[test]
    fn the_light_falls_on_the_outside_of_buildings() {
        for kind in Kind::ALL {
            assert_normals_point_to_the_front(&model(kind));
        }
    }

    #[test]
    fn buildings_stay_on_their_tiles() {
        for kind in Kind::ALL {
            let mesh = model(kind);
            let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
            for [x, _, z] in positions.as_float3().unwrap() {
                assert!(
                    x.abs() <= 1.55 && z.abs() <= 1.55,
                    "{kind:?} reaches {x} {z}"
                );
            }
        }
    }

    #[test]
    fn the_scene_follows_the_resort() {
        let mut app = App::new();
        app.insert_resource(CurrentResort(simulation::Resort::new(7)))
            .insert_resource(Looks {
                meshes: Default::default(),
                material: default(),
                possible: default(),
                impossible: default(),
            })
            .add_systems(Update, show_buildings);
        let mut count = |change: &dyn Fn(&mut simulation::Resort)| {
            change(&mut app.world_mut().resource_mut::<CurrentResort>());
            app.update();
            let mut shown = app.world_mut().query::<&Shown>();
            shown.iter(app.world()).count()
        };
        let build = |resort: &mut simulation::Resort| {
            let tile = Island::tiles().find(|tile| resort.check(Kind::Bungalow, *tile).is_ok());
            resort.build(Kind::Bungalow, tile.unwrap()).unwrap();
        };
        assert_eq!(count(&build), 1);
        assert_eq!(count(&build), 2);
        assert_eq!(
            count(&|resort| resort.demolish(resort.buildings()[0].id)),
            1
        );
    }
}
