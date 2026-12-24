//! The boat and the pier where it stops
use std::f32::consts::PI;

use bevy::prelude::*;
use simulation::{PIER_LENGTH, Resort};

use super::{
    PIER_HEIGHT,
    model::{Model, material},
};
use crate::resort::CurrentResort;

/// From the end of the pier to the middle of the boat
const GAP: f32 = 3.0;

#[derive(Component)]
struct Boat;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn).add_systems(Update, sail);
}

fn spawn(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let material = materials.add(material());
    let shore = resort.landing().middle();
    commands.spawn((
        Mesh3d(meshes.add(pier())),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(shore.x, PIER_HEIGHT, shore.z),
    ));
    commands.spawn((
        Boat,
        Mesh3d(meshes.add(boat())),
        MeshMaterial3d(material),
        Transform::from_translation(place(&resort)),
    ));
}

fn place(resort: &Resort) -> Vec3 {
    let dock = resort.dock();
    Vec3::new(dock.x, 0.0, dock.z + GAP + resort.boat_distance())
}

fn sail(resort: Res<CurrentResort>, time: Res<Time>, mut boat: Single<&mut Transform, With<Boat>>) {
    let target = place(&resort);
    let ahead = target.z - boat.translation.z;
    // The boat jumps back when a new season starts.
    let part = if ahead.abs() > 20.0 {
        1.0
    } else {
        1.0 - (-10.0 * time.delta_secs()).exp()
    };
    boat.translation.z += ahead * part;
    boat.translation.y = 0.06 * (time.elapsed_secs() * 1.7).sin();
    // The bow points to the island on the way in and to the sea on the way out.
    let turn = if ahead > 0.005 {
        PI
    } else if ahead < -0.005 {
        0.0
    } else {
        return;
    };
    let turn = Quat::from_rotation_y(turn);
    let turn_part = 1.0 - (-2.0 * time.delta_secs()).exp();
    boat.rotation = boat.rotation.slerp(turn, turn_part);
}

/// Starts at the middle of the tile on the shore.
fn pier() -> Mesh {
    const PLANK: Color = Color::srgb(0.66, 0.50, 0.34);
    const OLD_PLANK: Color = Color::srgb(0.55, 0.40, 0.27);
    let mut model = Model::new();
    for plank in 0..=PIER_LENGTH * 2 {
        let color = if plank % 2 == 0 { PLANK } else { OLD_PLANK };
        model = model.block(color, [1.5, 0.1, 0.46], [0.0, -0.05, plank as f32 * 0.5]);
    }
    for pair in 1..=PIER_LENGTH / 2 {
        for side in [-0.7, 0.7] {
            model = model.post(OLD_PLANK, 0.09, 3.3, [side, -3.0, pair as f32 * 2.4]);
        }
    }
    model.build()
}

/// The bow points to -z.
fn boat() -> Mesh {
    let hull = Color::srgb(0.95, 0.95, 0.95);
    let stripe = Color::srgb(0.10, 0.35, 0.60);
    let glass = Color::srgb(0.15, 0.30, 0.40);
    Model::new()
        .block(stripe, [1.9, 0.5, 3.6], [0.0, 0.1, 0.4])
        .block(hull, [2.0, 0.4, 3.7], [0.0, 0.5, 0.4])
        .add(
            // A box on its edge makes the bow.
            Cuboid::new(1.41, 0.4, 1.41),
            hull,
            Transform::from_xyz(0.0, 0.5, -1.45).with_rotation(Quat::from_rotation_y(PI / 4.0)),
        )
        .block(
            Color::srgb(0.70, 0.52, 0.35),
            [1.7, 0.06, 3.3],
            [0.0, 0.72, 0.4],
        )
        .block(hull, [1.3, 0.8, 1.3], [0.0, 1.1, -0.2])
        .block(glass, [1.34, 0.35, 1.34], [0.0, 1.25, -0.2])
        .block(stripe, [1.6, 0.1, 3.0], [0.0, 1.55, 0.5])
        .post(hull, 0.05, 0.85, [-0.7, 0.7, 1.9])
        .post(hull, 0.05, 0.85, [0.7, 0.7, 1.9])
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery::surface::assert_normals_point_to_the_front;

    #[test]
    fn the_light_falls_on_the_outside_of_the_boat_and_the_pier() {
        assert_normals_point_to_the_front(&boat());
        assert_normals_point_to_the_front(&pier());
    }

    #[test]
    fn the_boat_turns_around_at_the_pier() {
        let mut app = App::new();
        app.insert_resource(CurrentResort(Resort::new(7)))
            .init_resource::<Time>()
            .add_systems(Update, sail);
        app.world_mut().spawn((Boat, Transform::default()));
        let mut bow_after = |seconds: u32| {
            for _ in 0..seconds * simulation::STEPS_PER_SECOND {
                app.world_mut().resource_mut::<CurrentResort>().step();
                let step = std::time::Duration::from_millis(50);
                app.world_mut().resource_mut::<Time>().advance_by(step);
                app.update();
            }
            let mut boat = app.world_mut().query_filtered::<&Transform, With<Boat>>();
            boat.single(app.world()).unwrap().rotation * Vec3::NEG_Z
        };
        assert!(bow_after(5).z < -0.9);
        assert!(bow_after(12).z > 0.9);
    }
}
