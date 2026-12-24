//! The island: its shape, what grows on it and where guests can build a resort.
use crate::noise::{ease, mix, random, smooth};

// Each random feature gets its own numbers.
const COAST: u64 = 1;
const HILLS: u64 = 2;
const PALM: u64 = 3;
const PALM_X: u64 = 4;
const PALM_Z: u64 = 5;
const PALM_HEIGHT: u64 = 6;
const PALM_TURN: u64 = 7;

/// Tiles with a bigger difference between their corners are too steep to build on.
const STEEPEST_BUILDING_GROUND: f32 = 0.35;

/// A square of the island, one unit wide. Its corner with the lowest coordinates has the same numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tile {
    pub x: usize,
    pub z: usize,
}

impl Tile {
    pub fn middle(self) -> Place {
        Place {
            x: self.x as f32 + 0.5,
            z: self.z as f32 + 0.5,
        }
    }
}

/// Any point on the map
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub z: f32,
}

impl Place {
    /// The tile below. Places outside the map belong to the nearest tile.
    pub fn tile(self) -> Tile {
        Tile {
            x: tile_and_rest(self.x).0,
            z: tile_and_rest(self.z).0,
        }
    }

    pub fn distance(self, to: Self) -> f32 {
        let (x, z) = (to.x - self.x, to.z - self.z);
        (x * x + z * z).sqrt()
    }

    /// The place on the way to another one after a part of the way, from 0 to 1
    pub fn toward(self, to: Self, part: f32) -> Self {
        Self {
            x: mix(self.x, to.x, part),
            z: mix(self.z, to.z, part),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Water,
    Beach,
    Grass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palm {
    pub x: f32,
    pub z: f32,
    /// From root to crown
    pub height: f32,
    /// In full turns, from 0 to 1
    pub turn: f32,
}

/// The sea is at height 0. Coordinates go from 0 to `Island::SIZE` in both directions.
#[derive(Clone, Debug, PartialEq)]
pub struct Island {
    /// The heights of the tile corners, row by row
    heights: Vec<f32>,
    palms: Vec<Palm>,
}

impl Island {
    /// Tiles along each side, including the sea around the island
    pub const SIZE: usize = 128;
    /// Land below this height is beach.
    pub const BEACH_TOP: f32 = 0.9;

    /// The same seed always gives the same island.
    pub fn new(seed: u64) -> Self {
        let heights = (0..=Self::SIZE)
            .flat_map(|z| (0..=Self::SIZE).map(move |x| corner_height(seed, x, z)))
            .collect();
        let mut island = Self {
            heights,
            palms: Vec::new(),
        };
        island.palms = Self::tiles()
            .filter_map(|tile| island.palm(seed, tile))
            .collect();
        island
    }

    pub fn tiles() -> impl Iterator<Item = Tile> {
        (0..Self::SIZE).flat_map(|z| (0..Self::SIZE).map(move |x| Tile { x, z }))
    }

    pub fn palms(&self) -> &[Palm] {
        &self.palms
    }

    /// This place is always on land.
    pub fn middle(&self) -> Place {
        Place {
            x: Self::SIZE as f32 / 2.0,
            z: Self::SIZE as f32 / 2.0,
        }
    }

    /// The height of a tile corner. Both numbers go up to and including `Island::SIZE`.
    pub fn corner(&self, x: usize, z: usize) -> f32 {
        self.heights[z * (Self::SIZE + 1) + x]
    }

    /// The height at any place. Places outside the map have the height of the nearest edge.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let (column, across) = tile_and_rest(x);
        let (row, down) = tile_and_rest(z);
        mix(
            mix(
                self.corner(column, row),
                self.corner(column + 1, row),
                across,
            ),
            mix(
                self.corner(column, row + 1),
                self.corner(column + 1, row + 1),
                across,
            ),
            down,
        )
    }

    /// A tile with a corner below the sea is water.
    pub fn ground(&self, tile: Tile) -> Ground {
        match self.lowest_and_highest(tile) {
            (lowest, _) if lowest <= 0.0 => Ground::Water,
            (lowest, _) if lowest < Self::BEACH_TOP => Ground::Beach,
            _ => Ground::Grass,
        }
    }

    /// Whether the tile is dry and flat enough for a building
    pub fn is_building_ground(&self, tile: Tile) -> bool {
        let (lowest, highest) = self.lowest_and_highest(tile);
        lowest > 0.0 && highest - lowest <= STEEPEST_BUILDING_GROUND
    }

    fn lowest_and_highest(&self, Tile { x, z }: Tile) -> (f32, f32) {
        let corners = [
            self.corner(x, z),
            self.corner(x + 1, z),
            self.corner(x, z + 1),
            self.corner(x + 1, z + 1),
        ];
        (
            corners.into_iter().fold(f32::INFINITY, f32::min),
            corners.into_iter().fold(f32::NEG_INFINITY, f32::max),
        )
    }

    fn palm(&self, seed: u64, tile: Tile) -> Option<Palm> {
        let chance = match self.ground(tile) {
            Ground::Water => return None,
            Ground::Beach => 0.05,
            Ground::Grass => 0.035,
        };
        let (x, z) = (tile.x as i32, tile.z as i32);
        let pick = |feature| random(seed ^ feature, x, z);
        (pick(PALM) < chance).then(|| Palm {
            x: tile.x as f32 + pick(PALM_X),
            z: tile.z as f32 + pick(PALM_Z),
            height: mix(2.6, 4.4, pick(PALM_HEIGHT)),
            turn: pick(PALM_TURN),
        })
    }
}

/// Splits a coordinate into its tile and how far into the tile it is, from 0 to 1.
fn tile_and_rest(coordinate: f32) -> (usize, f32) {
    let coordinate = coordinate.clamp(0.0, Island::SIZE as f32);
    let tile = (coordinate as usize).min(Island::SIZE - 1);
    (tile, coordinate - tile as f32)
}

fn corner_height(seed: u64, x: usize, z: usize) -> f32 {
    let (x, z) = (x as f32, z as f32);
    let middle = Island::SIZE as f32 / 2.0;
    let (from_middle_x, from_middle_z) = ((x - middle) / middle, (z - middle) / middle);
    // 0 in the middle, 1 at the nearest point of the map's edge
    let distance = (from_middle_x * from_middle_x + from_middle_z * from_middle_z).sqrt();
    // The coast moves in and out by up to 0.2, so land always ends before the edge.
    let bays = mix(
        smooth(seed ^ COAST, x, z, 22.0),
        smooth(seed ^ COAST, x, z, 9.0),
        0.25,
    );
    let inland = 0.72 - distance + (bays - 0.5) * 0.4;
    if inland <= 0.0 {
        return inland * 30.0;
    }
    let hills = mix(
        smooth(seed ^ HILLS, x, z, 26.0),
        smooth(seed ^ HILLS, x, z, 11.0),
        0.2,
    );
    // A flat beach, then a green plain, with hills only further inland
    inland * 7.0 + ease((inland - 0.12) / 0.4) * ease((hills - 0.4) / 0.5) * 11.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// An island without land, except for the given corner heights
    fn sea_with(corners: &[(usize, usize, f32)]) -> Island {
        let mut heights = vec![-1.0; (Island::SIZE + 1) * (Island::SIZE + 1)];
        for (x, z, height) in corners {
            heights[z * (Island::SIZE + 1) + x] = *height;
        }
        Island {
            heights,
            palms: Vec::new(),
        }
    }

    fn tile_with(heights: [f32; 4]) -> Island {
        let [a, b, c, d] = heights;
        sea_with(&[(5, 7, a), (6, 7, b), (5, 8, c), (6, 8, d)])
    }

    fn building_ground(island: &Island) -> usize {
        Island::tiles()
            .filter(|tile| island.is_building_ground(*tile))
            .count()
    }

    const TILE: Tile = Tile { x: 5, z: 7 };

    #[test]
    fn the_lowest_corner_decides_the_ground() {
        assert_eq!(tile_with([0.0, 2.0, 2.0, 2.0]).ground(TILE), Ground::Water);
        assert_eq!(tile_with([2.0, 2.0, 2.0, 0.5]).ground(TILE), Ground::Beach);
        assert_eq!(tile_with([2.0, 0.9, 2.0, 2.0]).ground(TILE), Ground::Grass);
    }

    #[test]
    fn buildings_need_dry_and_flat_ground() {
        assert!(tile_with([1.0, 1.0, 1.0, 1.3]).is_building_ground(TILE));
        assert!(!tile_with([1.0, 1.0, 1.0, 1.4]).is_building_ground(TILE));
        assert!(!tile_with([0.0, 0.1, 0.1, 0.1]).is_building_ground(TILE));
    }

    /// Random seeds almost never find an island this steep.
    #[test]
    fn a_very_hilly_island_has_room_for_a_resort() {
        assert!(building_ground(&Island::new(1_147_890_139_514_594)) >= 1000);
    }

    #[test]
    fn height_between_corners_is_their_mix() {
        let island = tile_with([1.0, 3.0, 5.0, 7.0]);
        assert_eq!(island.height(5.0, 7.0), 1.0);
        assert_eq!(island.height(5.5, 7.0), 2.0);
        assert_eq!(island.height(5.0, 7.5), 3.0);
        assert_eq!(island.height(5.5, 7.5), 4.0);
    }

    #[test]
    fn a_place_knows_its_tile_and_the_way_to_others() {
        let place = TILE.middle();
        assert_eq!(place, Place { x: 5.5, z: 7.5 });
        assert_eq!(place.tile(), TILE);
        let outside = Place { x: -1.0, z: 500.0 };
        assert_eq!(outside.tile(), Tile { x: 0, z: 127 });
        let other = Place { x: 8.5, z: 11.5 };
        assert_eq!(place.distance(other), 5.0);
        assert_eq!(place.toward(other, 0.5), Place { x: 7.0, z: 9.5 });
    }

    #[test]
    fn places_outside_the_map_have_the_height_of_the_edge() {
        let size = Island::SIZE;
        let island = sea_with(&[(0, 0, -3.0), (size, size, -5.0)]);
        assert_eq!(island.height(-10.0, -10.0), -3.0);
        assert_eq!(island.height(1000.0, 1000.0), -5.0);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn same_seed_same_island(seed: u64) {
            prop_assert_eq!(Island::new(seed), Island::new(seed));
        }

        #[test]
        fn different_seeds_give_different_islands(seed: u64) {
            prop_assert_ne!(Island::new(seed), Island::new(seed.wrapping_add(1)));
        }

        #[test]
        fn the_sea_surrounds_every_island(seed: u64) {
            let island = Island::new(seed);
            for i in 0..=Island::SIZE {
                prop_assert!(island.corner(i, 0) < 0.0);
                prop_assert!(island.corner(i, Island::SIZE) < 0.0);
                prop_assert!(island.corner(0, i) < 0.0);
                prop_assert!(island.corner(Island::SIZE, i) < 0.0);
            }
        }

        #[test]
        fn every_island_has_room_for_a_resort(seed: u64) {
            let room = building_ground(&Island::new(seed));
            prop_assert!(room >= 1000, "only {room} tiles");
        }

        #[test]
        fn every_island_has_beach_and_grass_around_a_dry_middle(seed: u64) {
            let island = Island::new(seed);
            prop_assert!(island.ground(island.middle().tile()) != Ground::Water);
            for ground in [Ground::Beach, Ground::Grass] {
                let count = Island::tiles().filter(|tile| island.ground(*tile) == ground).count();
                prop_assert!(count >= 300, "only {count} tiles of {ground:?}");
            }
        }

        #[test]
        fn palms_grow_on_dry_land(seed: u64) {
            let island = Island::new(seed);
            prop_assert!(island.palms().len() >= 50, "only {} palms", island.palms().len());
            for palm in island.palms() {
                prop_assert!(island.height(palm.x, palm.z) > 0.0, "{palm:?} stands in water");
                prop_assert!((2.6..=4.4).contains(&palm.height));
            }
        }
    }
}
