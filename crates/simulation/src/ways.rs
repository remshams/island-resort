//! Where guests can walk, and how they get from one place to another
use std::collections::VecDeque;

use crate::{Building, BuildingId, Ground, Island, Place, Tile, building::footprint};

/// Tiles of the pier, from the shore to where the boat stops
pub const PIER_LENGTH: usize = 5;

/// What a guest finds on a tile
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Sea,
    Free,
    Building(BuildingId),
}

/// The map as guests see it
#[derive(Clone, Debug, PartialEq)]
pub struct Ways {
    /// One spot per tile, row by row
    spots: Vec<Spot>,
    /// Which tiles guests can reach from the boat without crossing a building
    is_reached: Vec<bool>,
    /// The first tile on land
    landing: Tile,
}

impl Ways {
    pub fn new(island: &Island) -> Self {
        let landing = landing(island);
        let spots = Island::tiles()
            .map(|tile| match island.ground(tile) {
                Ground::Water => Spot::Sea,
                _ => Spot::Free,
            })
            .collect();
        let mut ways = Self {
            spots,
            is_reached: Vec::new(),
            landing,
        };
        for tile in ways.pier() {
            ways.spots[index(tile)] = Spot::Free;
        }
        ways.explore();
        ways
    }

    pub fn landing(&self) -> Tile {
        self.landing
    }

    /// The tiles of the pier, starting with the one on land
    fn pier(&self) -> impl Iterator<Item = Tile> + use<> {
        let Tile { x, z } = self.landing;
        (z..=z + PIER_LENGTH).map(move |z| Tile { x, z })
    }

    /// The end of the pier, where guests get on and off the boat
    pub fn dock(&self) -> Place {
        let Tile { x, z } = self.landing;
        Tile {
            x,
            z: z + PIER_LENGTH,
        }
        .middle()
    }

    pub fn put(&mut self, building: &Building) {
        for tile in footprint(building.tile) {
            self.spots[index(tile)] = Spot::Building(building.id);
        }
        self.explore();
    }

    pub fn take_away(&mut self, building: &Building) {
        for tile in footprint(building.tile) {
            self.spots[index(tile)] = Spot::Free;
        }
        self.explore();
    }

    fn explore(&mut self) {
        let is_free = |tile| self.spots[index(tile)] == Spot::Free;
        let came_from = self.search(self.landing, is_free, |_| false);
        self.is_reached = came_from.iter().map(Option::is_some).collect();
    }

    pub fn building(&self, tile: Tile) -> Option<BuildingId> {
        match self.spots[index(tile)] {
            Spot::Building(id) => Some(id),
            _ => None,
        }
    }

    /// Whether guests can walk from the boat to all these buildings and places
    pub fn connect<'a>(
        &self,
        mut buildings: impl Iterator<Item = &'a Building>,
        mut places: impl Iterator<Item = Place>,
    ) -> bool {
        let is_reached = |tile: Tile| self.is_reached[index(tile)];
        let has_door = |building: &Building| {
            footprint(building.tile)
                .flat_map(|tile| neighbors(tile).take(4))
                .any(is_reached)
        };
        // Whoever is inside a building can leave it like a visitor.
        buildings.all(has_door)
            && places.all(|place| {
                let tile = place.tile();
                is_reached(tile) || self.spots[index(tile)] != Spot::Free
            })
    }

    /// The corners on the way to a place, which is the last of them
    ///
    /// Guests walk around buildings, except for the ones where they start and end.
    pub fn route(&self, from: Place, to: Place) -> Vec<Place> {
        let is_open = |tile| self.is_open(tile, &[from, to]);
        let is_clear = |from, to| Self::on_line(from, to).all(is_open);
        if is_clear(from, to) {
            return vec![to];
        }
        let goal = to.tile();
        let came_from = self.search(from.tile(), is_open, |tile| tile == goal);
        let mut ahead = vec![to];
        let mut tile = goal;
        while let Some(before) = came_from[index(tile)].filter(|before| *before != tile) {
            ahead.push(before.middle());
            tile = before;
        }
        // Tiles only lead in eight directions, so walk straight to the farthest one in sight.
        let mut route = Vec::new();
        let mut here = from;
        while !ahead.is_empty() {
            let in_sight = ahead.iter().position(|place| is_clear(here, *place));
            let next = in_sight.unwrap_or(ahead.len() - 1);
            here = ahead[next];
            ahead.truncate(next);
            route.push(here);
        }
        route
    }

    /// Whether a guest can walk there straight ahead. Whoever is inside a building can leave it.
    pub fn is_free_line(&self, from: Place, to: Place) -> bool {
        self.is_reached[index(to.tile())]
            && Self::on_line(from, to).all(|tile| self.is_open(tile, &[from]))
    }

    /// Whether guests can walk on a tile, when their way starts or ends at the given places.
    /// These may be in a building. A place next to a closed tile may be on it by rounding.
    fn is_open(&self, tile: Tile, ends: &[Place]) -> bool {
        let building = self.building(tile);
        self.is_reached[index(tile)]
            || ends
                .iter()
                .map(|end| end.tile())
                .any(|end| tile == end || (building.is_some() && building == self.building(end)))
    }

    /// All tiles on a straight line
    fn on_line(from: Place, to: Place) -> impl Iterator<Item = Tile> {
        // Where the line goes from one tile into the next, from 0 at the start to 1 at the end
        let crossings = |from: f32, to: f32| {
            let first = from.min(to).floor() as i32 + 1;
            let end = from.max(to).ceil() as i32;
            (first..end).map(move |edge| (edge as f32 - from) / (to - from))
        };
        let mut parts = vec![0.0, 1.0];
        parts.extend(crossings(from.x, to.x));
        parts.extend(crossings(from.z, to.z));
        parts.sort_by(f32::total_cmp);
        (1..parts.len()).map(move |next| {
            let middle = (parts[next - 1] + parts[next]) / 2.0;
            from.toward(to, middle).tile()
        })
    }

    /// Spreads out from the start tile by tile, like water, until it is done. For every tile
    /// that it reached it returns the tile before. The start comes from itself.
    fn search(
        &self,
        start: Tile,
        is_open: impl Fn(Tile) -> bool,
        is_done: impl Fn(Tile) -> bool,
    ) -> Vec<Option<Tile>> {
        let mut came_from = vec![None; self.spots.len()];
        came_from[index(start)] = Some(start);
        let mut next = VecDeque::from([start]);
        while let Some(here) = next.pop_front().filter(|tile| !is_done(*tile)) {
            for tile in neighbors(here) {
                // A diagonal step must not cut the corner of a building.
                let sides = [Tile { x: here.x, ..tile }, Tile { z: here.z, ..tile }];
                let can_go = [tile, sides[0], sides[1]]
                    .into_iter()
                    .all(|tile| tile == here || is_open(tile));
                if can_go && came_from[index(tile)].is_none() {
                    came_from[index(tile)] = Some(here);
                    next.push_back(tile);
                }
            }
        }
        came_from
    }
}

fn index(tile: Tile) -> usize {
    tile.z * Island::SIZE + tile.x
}

/// The tiles around a tile on the map, starting with the four that share a side with it
fn neighbors(Tile { x, z }: Tile) -> impl Iterator<Item = Tile> {
    const AROUND: [(isize, isize); 8] = [
        (0, -1),
        (-1, 0),
        (1, 0),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    // The sea at the edge keeps everyone away from the end of the map.
    let last = Island::SIZE - 1;
    AROUND.into_iter().map(move |(right, down)| Tile {
        x: x.saturating_add_signed(right).min(last),
        z: z.saturating_add_signed(down).min(last),
    })
}

/// The shore south of the middle. No island has more land behind it.
fn landing(island: &Island) -> Tile {
    let Tile { x, z } = island.middle().tile();
    (z..Island::SIZE)
        .map(|z| Tile { x, z })
        .take_while(|tile| island.ground(*tile) != Ground::Water)
        .last()
        .expect("the middle is land")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;
    use proptest::prelude::*;

    /// Land everywhere, with buildings at the given tiles
    fn land_with(buildings: &[(usize, usize)]) -> Ways {
        let mut ways = Ways {
            spots: vec![Spot::Free; Island::SIZE * Island::SIZE],
            is_reached: vec![true; Island::SIZE * Island::SIZE],
            landing: Tile { x: 64, z: 100 },
        };
        for (number, (x, z)) in buildings.iter().enumerate() {
            ways.put(&building(number, *x, *z));
        }
        ways
    }

    fn building(number: usize, x: usize, z: usize) -> Building {
        Building {
            id: BuildingId(number as u32),
            kind: Kind::Bungalow,
            tile: Tile { x, z },
        }
    }

    fn place(x: usize, z: usize) -> Place {
        Tile { x, z }.middle()
    }

    fn length(from: Place, route: &[Place]) -> f32 {
        let starts = [from].into_iter().chain(route.iter().copied());
        starts.zip(route).map(|(from, to)| from.distance(*to)).sum()
    }

    #[test]
    fn a_free_way_is_straight() {
        let route = land_with(&[(20, 20)]).route(place(10, 10), place(30, 12));
        assert_eq!(route, [place(30, 12)]);
    }

    #[test]
    fn a_line_has_all_its_tiles() {
        let tiles = |from: (f32, f32), to: (f32, f32)| -> Vec<_> {
            let [from, to] = [from, to].map(|(x, z)| Place { x, z });
            Ways::on_line(from, to)
                .map(|tile| (tile.x, tile.z))
                .collect()
        };
        assert_eq!(tiles((2.5, 3.5), (2.5, 3.5)), [(2, 3)]);
        assert_eq!(tiles((5.0, 3.0), (5.0, 3.0)), [(5, 3)]);
        assert_eq!(tiles((2.5, 3.5), (4.5, 3.5)), [(2, 3), (3, 3), (4, 3)]);
        // It only touches the corner of the second tile.
        assert_eq!(tiles((2.5, 3.52), (3.5, 4.5)), [(2, 3), (2, 4), (3, 4)]);
        assert_eq!(tiles((3.5, 4.5), (2.5, 3.52)), [(3, 4), (2, 4), (2, 3)]);
    }

    #[test]
    fn guests_walk_around_a_building() {
        let from = place(10, 20);
        let route = land_with(&[(20, 20)]).route(from, place(30, 20));
        assert_eq!(route.last(), Some(&place(30, 20)));
        assert!((2..=4).contains(&route.len()), "{route:?}");
        let length = length(from, &route);
        assert!((20.0..21.5).contains(&length), "{length}");
    }

    #[test]
    fn guests_enter_and_leave_buildings_through_their_walls() {
        let ways = land_with(&[(20, 20), (30, 20)]);
        let route = ways.route(place(20, 20), place(30, 20));
        assert_eq!(route, [place(30, 20)]);
    }

    #[test]
    fn nobody_cuts_the_corner_between_two_buildings() {
        // The footprints touch at a corner.
        let ways = land_with(&[(20, 20), (23, 23)]);
        let route = ways.route(place(20, 23), place(23, 20));
        assert!(route.len() > 1);
        assert!(length(place(20, 23), &route) > 8.0);
    }

    #[test]
    fn a_diagonal_step_needs_both_sides_free() {
        let ways = land_with(&[(20, 20)]);
        let (right, below) = (Tile { x: 22, z: 21 }, Tile { x: 21, z: 22 });
        for (start, end) in [(right, below), (below, right)] {
            let came_from = ways.search(start, |tile| ways.is_reached[index(tile)], |_| false);
            assert_eq!(came_from[index(end)], Some(Tile { x: 22, z: 22 }));
        }
    }

    #[test]
    fn a_place_nobody_can_reach_is_a_straight_way() {
        let mut ways = land_with(&[]);
        for tile in neighbors(Tile { x: 40, z: 40 }) {
            ways.spots[index(tile)] = Spot::Sea;
        }
        ways.explore();
        assert_eq!(ways.route(place(10, 10), place(40, 40)), [place(40, 40)]);
    }

    #[test]
    fn a_building_goes_and_comes() {
        let mut ways = land_with(&[(20, 20)]);
        let corner = Tile { x: 21, z: 19 };
        assert_eq!(ways.building(corner), Some(BuildingId(0)));
        assert!(!ways.is_free_line(place(18, 19), place(22, 19)));
        ways.take_away(&building(0, 20, 20));
        assert_eq!(ways.building(corner), None);
        assert!(ways.is_free_line(place(18, 19), place(22, 19)));
    }

    #[test]
    fn guests_leave_a_building_but_do_not_walk_through_others() {
        let ways = land_with(&[(20, 20), (25, 20)]);
        let inside = place(20, 20);
        assert!(ways.is_free_line(inside, place(20, 24)));
        assert!(ways.is_free_line(inside, place(23, 20)));
        assert!(!ways.is_free_line(inside, place(28, 20)));
        assert!(!ways.is_free_line(inside, place(21, 20)));
    }

    #[test]
    fn nobody_strolls_through_the_sea() {
        let mut ways = land_with(&[]);
        for z in 40..43 {
            ways.spots[index(Tile { x: 40, z })] = Spot::Sea;
        }
        ways.explore();
        // From the edge of the water straight to the land
        assert!(ways.is_free_line(place(40, 41), place(43, 41)));
        assert_eq!(ways.route(place(40, 41), place(43, 41)), [place(43, 41)]);
        assert!(!ways.is_free_line(place(40, 40), place(40, 44)));
    }

    #[test]
    fn nobody_walks_into_a_closed_gap() {
        // Four buildings around the tile (40, 40)
        let ways = land_with(&[(39, 38), (42, 39), (41, 42), (38, 41)]);
        let (inside, gap) = (place(39, 38), place(40, 40));
        assert!(!ways.is_free_line(inside, gap));
        assert!(!ways.route(inside, place(41, 42)).contains(&gap));
    }

    #[test]
    fn buildings_and_guests_must_not_be_cut_off() {
        // Eight buildings around the tiles from (39, 39) to (41, 41)
        let ring: Vec<_> = [37, 40, 43]
            .into_iter()
            .flat_map(|z| [37, 40, 43].map(|x| (x, z)))
            .filter(|tile| *tile != (40, 40))
            .collect();
        let ways = land_with(&ring);
        let outer: Vec<_> = (0..ring.len())
            .map(|number| building(number, ring[number].0, ring[number].1))
            .collect();
        let nobody = || std::iter::empty::<Place>();
        assert!(ways.connect(outer.iter(), nobody()));
        assert!(ways.connect(outer.iter(), [place(37, 37), place(30, 30)].into_iter()));
        assert!(!ways.connect(outer.iter(), [place(40, 40)].into_iter()));
        assert!(!ways.connect([building(9, 40, 40)].iter(), nobody()));
    }

    #[test]
    fn a_tile_has_eight_neighbors_and_the_first_four_share_a_side() {
        let around = |x, z| -> Vec<_> {
            neighbors(Tile { x, z })
                .map(|tile| (tile.x, tile.z))
                .collect()
        };
        assert_eq!(around(5, 7)[..4], [(5, 6), (4, 7), (6, 7), (5, 8)]);
        assert_eq!(around(5, 7)[4..], [(4, 6), (6, 6), (4, 8), (6, 8)]);
        assert_eq!(
            around(0, 127)[..4],
            [(0, 126), (0, 127), (1, 127), (0, 127)]
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn the_pier_leads_from_the_main_island_to_open_water(seed: u64) {
            let island = Island::new(seed);
            let ways = Ways::new(&island);
            let Tile { x, z } = ways.landing();
            prop_assert!(island.ground(ways.landing()) != Ground::Water);
            prop_assert_eq!(ways.dock(), place(x, z + 5));
            for z in z + 1..Island::SIZE {
                prop_assert_eq!(island.ground(Tile { x, z }), Ground::Water);
            }
            let middle = place(64, 64);
            prop_assert!(ways.connect([].iter(), [middle, ways.dock()].into_iter()));
        }

        #[test]
        fn routes_never_cross_the_sea_or_a_building(
            seed in 0u64..50,
            x in 30usize..98,
            z in 30usize..110,
            buildings in prop::collection::vec((40usize..90, 40usize..90), 0..20),
        ) {
            let mut ways = Ways::new(&Island::new(seed));
            for (number, (x, z)) in buildings.into_iter().enumerate() {
                let building = building(number, x, z);
                let is_free = |tile| ways.spots[index(tile)] == Spot::Free;
                if footprint(building.tile).all(is_free) {
                    ways.put(&building);
                }
            }
            let to = place(x, z);
            prop_assume!(ways.is_reached[index(to.tile())]);
            let mut here = ways.dock();
            for next in ways.route(here, to) {
                prop_assert!(ways.is_free_line(here, next), "{:?} to {:?}", here, next);
                here = next;
            }
            prop_assert_eq!(here, to);
        }
    }
}
