//! Everything there is to see: the ground, the sea, the palms, the sky and the resort
mod boat;
mod buildings;
mod coins;
mod ground;
mod guests;
mod model;
mod palms;
mod sky;
mod surface;
mod water;

use bevy::{prelude::*, shader::load_shader_library};
use simulation::{Building, Island, Place, Resort, Tile};

pub use sky::Sun;

/// The floor of the pier above the sea
const PIER_HEIGHT: f32 = 0.45;

pub fn plugin(app: &mut App) {
    load_shader_library!(app, "noise.wesl");
    app.add_plugins((
        ground::plugin,
        water::plugin,
        palms::plugin,
        sky::plugin,
        buildings::plugin,
        guests::plugin,
        boat::plugin,
        coins::plugin,
    ));
}

/// Where the feet of someone at this place are: on the ground or on the pier
fn floor(resort: &Resort, place: Place) -> Vec3 {
    let shore = resort.landing().middle();
    let is_on_the_pier = (place.x - shore.x).abs() < 1.0 && place.z > shore.z - 0.25;
    let lowest = if is_on_the_pier { PIER_HEIGHT } else { 0.0 };
    let ground = resort.island().height(place.x, place.z);
    Vec3::new(place.x, ground.max(lowest), place.z)
}

/// The middle of the building at the height of its highest corner, so that no ground shows inside
fn foundation(island: &Island, tile: Tile) -> Vec3 {
    let reach = Building::SIZE / 2;
    let lines =
        |middle: usize| middle.saturating_sub(reach)..=(middle + reach + 1).min(Island::SIZE);
    let highest = lines(tile.z)
        .flat_map(|z| lines(tile.x).map(move |x| island.corner(x, z)))
        .fold(0.0, f32::max);
    let middle = tile.middle();
    Vec3::new(middle.x, highest, middle.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_ground_is_higher_than_the_floor() {
        let island = Island::new(7);
        for tile in Island::tiles().filter(|tile| island.is_building_ground(*tile)) {
            let floor = foundation(&island, tile);
            assert!(floor.y >= island.height(floor.x + 1.5, floor.z - 1.5));
            assert!(floor.y >= island.height(floor.x - 1.5, floor.z + 1.5));
        }
    }

    #[test]
    fn guests_walk_on_the_pier_and_not_in_the_water() {
        let resort = Resort::new(7);
        assert_eq!(floor(&resort, resort.dock()).y, PIER_HEIGHT);
        let inland = resort.island().middle();
        let ground = resort.island().height(inland.x, inland.z);
        assert_eq!(
            floor(&resort, inland),
            Vec3::new(inland.x, ground, inland.z)
        );
    }
}
