//! The buildings of the resort and what they offer
use crate::{Place, STEPS_PER_SECOND, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bungalow,
    SnackBar,
    BeachBar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BuildingId(pub(crate) u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Building {
    pub id: BuildingId,
    pub kind: Kind,
    /// The tile in the middle
    pub tile: Tile,
}

impl Building {
    /// Tiles along each side. Every building is a square.
    pub const SIZE: usize = 3;

    pub fn place(&self) -> Place {
        self.tile.middle()
    }
}

/// Tiles on each side of the middle
const REACH: usize = Building::SIZE / 2;

/// The tiles below a building with the given middle. At the edge of the map, tiles repeat.
pub fn footprint(middle: Tile) -> impl Iterator<Item = Tile> {
    let around = move |line: usize| {
        (line.saturating_sub(REACH)..=line + REACH).map(|line| line.min(crate::Island::SIZE - 1))
    };
    around(middle.z).flat_map(move |z| around(middle.x).map(move |x| Tile { x, z }))
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Bungalow, Self::SnackBar, Self::BeachBar];

    /// What it costs to build
    pub fn price(self) -> i32 {
        match self {
            Self::Bungalow => 500,
            Self::SnackBar => 400,
            Self::BeachBar => 600,
        }
    }

    /// What the player gets back for demolishing it
    pub fn refund(self) -> i32 {
        self.price() / 2
    }

    /// What it costs each day
    pub fn upkeep(self) -> i32 {
        match self {
            Self::Bungalow => 30,
            Self::SnackBar => 50,
            Self::BeachBar => 60,
        }
    }

    /// What a guest pays for each visit
    pub fn charge(self) -> i32 {
        match self {
            Self::Bungalow => 60,
            Self::SnackBar => 20,
            Self::BeachBar => 25,
        }
    }

    /// How many guests fit in. A bungalow has as many beds.
    pub fn capacity(self) -> usize {
        match self {
            Self::Bungalow | Self::SnackBar => 4,
            Self::BeachBar => 6,
        }
    }

    pub(crate) fn visit_steps(self) -> u32 {
        STEPS_PER_SECOND
            * match self {
                Self::Bungalow => 8,
                Self::SnackBar => 4,
                Self::BeachBar => 6,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_footprint_is_a_square_around_the_middle() {
        let tiles: Vec<_> = footprint(Tile { x: 5, z: 7 })
            .map(|tile| (tile.x, tile.z))
            .collect();
        assert_eq!(
            tiles,
            [
                (4, 6),
                (5, 6),
                (6, 6),
                (4, 7),
                (5, 7),
                (6, 7),
                (4, 8),
                (5, 8),
                (6, 8)
            ]
        );
    }

    #[test]
    fn a_footprint_stays_on_the_map() {
        for corner in [Tile { x: 0, z: 127 }, Tile { x: 127, z: 0 }] {
            assert!(footprint(corner).all(|tile| tile.x < 128 && tile.z < 128));
        }
    }
}
