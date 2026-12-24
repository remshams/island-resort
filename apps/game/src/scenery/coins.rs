//! A coin rises from a building whenever a guest pays
use bevy::{light::NotShadowCaster, prelude::*};
use simulation::{BuildingId, GuestId, Resort, Tile};

use super::{
    foundation,
    model::{Model, glow},
};
use crate::resort::{CurrentResort, PartOfResort, Screen, Speed};

const SECONDS: f32 = 1.2;
const START: f32 = 2.8;
const RISE: f32 = 1.8;

#[derive(Component)]
struct Coin(Timer);

#[derive(Resource)]
struct Look(Handle<Mesh>, Handle<StandardMaterial>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(Update, (pay, rise).run_if(in_state(Screen::Playing)));
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let gold = Color::srgb(1.0, 0.80, 0.20);
    let edge = Transform::from_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2));
    let coin = Model::new().add(Cylinder::new(0.38, 0.1).mesh().resolution(14), gold, edge);
    commands.insert_resource(Look(
        meshes.add(coin.build()),
        materials.add(glow(Color::WHITE)),
    ));
}

/// Someone in a building
#[derive(Clone, Copy, PartialEq)]
struct Visit(GuestId, BuildingId, Tile);

fn visits(resort: &Resort) -> Vec<Visit> {
    let visit = |guest: &simulation::Guest| {
        let building = guest.visits()?;
        Some(Visit(guest.id(), building, guest.place().tile()))
    };
    resort.guests().iter().filter_map(visit).collect()
}

/// The places of the visits that ended with a payment. Demolishing ends visits without one.
fn paid(before: &[Visit], resort: &Resort) -> Vec<Tile> {
    let now = visits(resort);
    let stands = |id| resort.buildings().iter().any(|building| building.id == id);
    before
        .iter()
        .filter(|visit| !now.contains(visit) && stands(visit.1))
        .map(|visit| visit.2)
        .collect()
}

fn pay(
    mut commands: Commands,
    resort: Res<CurrentResort>,
    look: Res<Look>,
    mut last: Local<Vec<Visit>>,
) {
    if !resort.is_changed() {
        return;
    }
    for tile in paid(&last, &resort) {
        let roof = foundation(resort.island(), tile) + Vec3::Y * START;
        commands.spawn((
            PartOfResort,
            Coin(Timer::from_seconds(SECONDS, TimerMode::Once)),
            NotShadowCaster,
            Mesh3d(look.0.clone()),
            MeshMaterial3d(look.1.clone()),
            Transform::from_translation(roof),
        ));
    }
    *last = visits(&resort);
}

fn rise(
    mut commands: Commands,
    time: Res<Time>,
    speed: Res<Speed>,
    coins: Query<(Entity, &mut Coin, &mut Transform)>,
) {
    if *speed == Speed::Stopped {
        return;
    }
    for (entity, mut coin, mut transform) in coins {
        if coin.0.tick(time.delta()).just_finished() {
            commands.entity(entity).despawn();
        }
        transform.translation.y += RISE / SECONDS * time.delta_secs();
        transform.rotate_y(5.0 * time.delta_secs());
        // It shrinks away at the end.
        transform.scale = Vec3::splat((coin.0.fraction_remaining() * 4.0).min(1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coins_rise_where_guests_pay() {
        let mut resort = simulation::full_resort(7);
        for _ in 0..200 {
            let before = visits(&resort);
            let earned = resort.accounts().earned;
            resort.step();
            let sum: i32 = paid(&before, &resort)
                .into_iter()
                .map(|tile| resort.building_at(tile).unwrap().kind.charge())
                .sum();
            assert_eq!(sum, resort.accounts().earned - earned);
        }
    }

    #[test]
    fn demolishing_pays_nothing() {
        let mut resort = simulation::full_resort(7);
        let before = visits(&resort);
        resort.demolish(before[0].1);
        assert!(paid(&before, &resort).is_empty());
    }
}
