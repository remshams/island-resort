//! The guests on their walks, with a sign above the head of everyone who misses something
use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{light::NotShadowCaster, prelude::*};
use simulation::{Guest, GuestId, Kind, Resort};

use super::{
    floor, foundation,
    model::{Model, glow, material},
};
use crate::{
    resort::{CurrentResort, PartOfResort},
    widgets,
};

/// Guests are a bit too big for their doors, so that they can be seen from above.
const SIZE: f32 = 1.3;

const SHIRTS: [Color; 6] = [
    Color::srgb(0.90, 0.25, 0.35),
    Color::srgb(0.20, 0.45, 0.85),
    Color::srgb(0.95, 0.95, 0.90),
    Color::srgb(0.60, 0.30, 0.70),
    Color::srgb(0.20, 0.65, 0.35),
    Color::srgb(0.98, 0.55, 0.20),
];

#[derive(Component)]
struct Shown(GuestId);

/// The sign above the head, as a child of the guest
#[derive(Component)]
struct Sign;

/// All guests share a few meshes and materials, so the graphics card draws them together.
#[derive(Resource)]
struct Looks {
    guests: Vec<Handle<Mesh>>,
    material: Handle<StandardMaterial>,
    sign: Handle<Mesh>,
    /// In the order of `Kind::ALL`
    signs: [Handle<StandardMaterial>; 3],
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(Update, (welcome, walk, show_signs).chain());
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Looks {
        guests: SHIRTS.map(|shirt| meshes.add(guest(shirt))).to_vec(),
        material: materials.add(material()),
        sign: meshes.add(sign()),
        signs: Kind::ALL.map(|kind| materials.add(glow(widgets::color(kind)))),
    });
}

/// Adds the guests who got off the boat.
fn welcome(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    looks: Res<Looks>,
    shown: Query<&Shown>,
) {
    let newest = shown.iter().map(|shown| shown.0).max();
    let new = |guest: &&Guest| newest.is_none_or(|newest| guest.id() > newest);
    // The newest guests are at the end.
    for (index, guest) in resort
        .guests()
        .iter()
        .enumerate()
        .rev()
        .take_while(|(_, guest)| new(guest))
    {
        commands.spawn((
            PartOfResort,
            Shown(guest.id()),
            Mesh3d(looks.guests[index % looks.guests.len()].clone()),
            MeshMaterial3d(looks.material.clone()),
            Transform::from_translation(floor(&resort, guest.place()))
                .with_scale(Vec3::splat(SIZE)),
            Visibility::default(),
            children![(
                Sign,
                NotShadowCaster,
                Mesh3d(looks.sign.clone()),
                MeshMaterial3d(looks.signs[0].clone()),
                Transform::from_xyz(0.0, 1.85, 0.0),
                Visibility::Hidden,
            )],
        ));
    }
}

fn find<'a>(resort: &'a CurrentResort, shown: &Shown) -> Option<&'a Guest> {
    let guests = resort.guests();
    let index = guests
        .binary_search_by_key(&shown.0, |guest| guest.id())
        .ok()?;
    Some(&guests[index])
}

fn walk(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    time: Res<Time>,
    guests: Query<(Entity, &Shown, &mut Transform, &mut Visibility)>,
) {
    // The simulation moves in steps. Gliding after it hides them, at any frame rate.
    let part = 1.0 - (-10.0 * time.delta_secs()).exp();
    for (entity, shown, mut transform, mut visibility) in guests {
        let Some(guest) = find(&resort, shown) else {
            commands.entity(entity).despawn();
            continue;
        };
        let place = visible_place(&resort, guest);
        visibility.set_if_neq(match place {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
        let place = place.unwrap_or_else(|| floor(&resort, guest.place()));
        *transform = follow(*transform, place, part);
    }
}

/// Bungalows hide their guests. At a bar they stand around it, where everybody sees them.
fn visible_place(resort: &Resort, guest: &Guest) -> Option<Vec3> {
    let Some(building) = guest.visits() else {
        return Some(floor(resort, guest.place()));
    };
    // The others who are there have the first places.
    let seat = (resort.guests().iter())
        .take_while(|other| other.id() < guest.id())
        .filter(|other| other.visits() == Some(building))
        .count() as f32;
    let offset = match building.kind {
        Kind::Bungalow => return None,
        // In front of the counter
        Kind::SnackBar => Vec3::new(seat * 0.6 - 0.9, 0.0, 1.0),
        Kind::BeachBar => {
            Quat::from_rotation_y(seat * TAU / Kind::BeachBar.capacity() as f32)
                * Vec3::new(0.0, 0.0, 1.25)
        }
    };
    let above_the_floor = Vec3::Y * 0.15;
    Some(foundation(resort.island(), building.tile) + offset + above_the_floor)
}

/// Goes a part of the way to a place and looks where it goes.
fn follow(from: Transform, to: Vec3, part: f32) -> Transform {
    let way = (to - from.translation).with_y(0.0);
    let looks_ahead = if way.length() > 0.05 {
        Quat::from_rotation_y(way.x.atan2(way.z))
    } else {
        from.rotation
    };
    Transform {
        translation: from.translation.lerp(to, part),
        rotation: from.rotation.slerp(looks_ahead, part),
        ..from
    }
}

fn show_signs(
    resort: Res<CurrentResort>,
    looks: Res<Looks>,
    guests: Query<&Shown>,
    signs: Query<
        (
            &ChildOf,
            &mut Visibility,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<Sign>,
    >,
) {
    for (guest, mut visibility, mut material) in signs {
        let guest = guests.get(guest.parent()).ok();
        let missed = guest.and_then(|shown| find(&resort, shown)?.misses());
        visibility.set_if_neq(match missed {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
        if let Some(kind) = missed {
            material.set_if_neq(MeshMaterial3d(looks.signs[kind as usize].clone()));
        }
    }
}

fn guest(shirt: Color) -> Mesh {
    let skin = Color::srgb(0.90, 0.66, 0.50);
    let straw = Color::srgb(0.92, 0.80, 0.50);
    Model::new()
        .post(Color::srgb(0.25, 0.35, 0.50), 0.16, 0.4, [0.0, 0.0, 0.0])
        .post(shirt, 0.22, 0.5, [0.0, 0.4, 0.0])
        .ball(skin, 0.19, [0.0, 1.05, 0.0])
        .post(straw, 0.30, 0.04, [0.0, 1.13, 0.0])
        .post(straw, 0.17, 0.14, [0.0, 1.15, 0.0])
        .build()
}

/// A diamond: a ball with so few corners that it has eight sides
fn sign() -> Mesh {
    let shape = Sphere::new(0.36).mesh().uv(4, 2);
    let upright = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))
        .with_scale(Vec3::new(1.0, 1.0, 1.25));
    Model::new().add(shape, Color::WHITE, upright).build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenery::surface::assert_normals_point_to_the_front;

    #[test]
    fn nobody_stands_in_someone_else_at_a_bar() {
        let mut resort = simulation::full_resort(7);
        for _ in 0..100 {
            (0..10).for_each(|_| resort.step());
            let guests = resort.guests().iter();
            let places: Vec<_> = guests
                .filter(|guest| guest.visits().is_some())
                .filter_map(|guest| visible_place(&resort, guest))
                .collect();
            assert!(places.len() > 1);
            for (index, place) in places.iter().enumerate() {
                let mut others = places[..index].iter();
                assert!(others.all(|other| other.distance(*place) > 0.5));
            }
        }
    }

    #[test]
    fn the_light_falls_on_the_outside_of_guests() {
        assert_normals_point_to_the_front(&guest(SHIRTS[0]));
        assert_normals_point_to_the_front(&sign());
    }

    #[test]
    fn guests_look_where_they_go() {
        let start = Transform::from_xyz(5.0, 1.0, 5.0);
        let there = follow(start, Vec3::new(6.0, 1.0, 5.0), 1.0);
        assert_eq!(there.translation, Vec3::new(6.0, 1.0, 5.0));
        assert!((there.rotation * Vec3::Z).abs_diff_eq(Vec3::X, 0.001));
        let waiting = follow(there, there.translation, 0.5);
        assert!(waiting.rotation.abs_diff_eq(there.rotation, 0.001));
    }

    #[test]
    fn the_scene_shows_everyone_who_is_not_asleep() {
        let mut app = App::new();
        app.insert_resource(CurrentResort(simulation::full_resort(7)))
            .init_resource::<Time>()
            .insert_resource(Looks {
                guests: vec![default(); 6],
                material: default(),
                sign: default(),
                signs: default(),
            })
            .add_systems(Update, (welcome, walk, show_signs).chain());
        let mut shown = |change: &dyn Fn(&mut Resort)| {
            change(&mut app.world_mut().resource_mut::<CurrentResort>());
            app.update();
            app.update();
            let world = app.world_mut();
            let mut query = world.query_filtered::<&Visibility, With<Shown>>();
            let all = query.iter(world).count();
            let outside = query
                .iter(world)
                .filter(|it| **it == Visibility::Inherited)
                .count();
            let resort = world.resource::<CurrentResort>();
            let guests = resort.guests();
            assert_eq!(all, guests.len());
            let sleeps = |guest: &&Guest| {
                let building = guest.visits();
                building.is_some_and(|building| building.kind == Kind::Bungalow)
            };
            assert_eq!(outside, all - guests.iter().filter(sleeps).count());
        };
        shown(&|_| {});
        // Some leave and others come.
        shown(&|resort| (0..3 * simulation::DAY).for_each(|_| resort.step()));
    }
}
