//! A simulated player, who shows that the level is neither too easy nor too hard and builds
//! the resort for measurements
use crate::{Building, DAY, Island, Kind, Resort, Tile};

/// Builds what guests need most as soon as there is enough money
struct SimulatedPlayer {
    /// How many days of upkeep must be left after building
    reserve_days: i32,
    /// The player stops building when there are this many buildings.
    most_buildings: usize,
    /// How many bungalows one bar of each kind has to serve
    bungalows_per_bar: usize,
}

impl SimulatedPlayer {
    /// Plays until the end of the game and builds at most once in `hesitation` steps.
    #[cfg(test)]
    fn play(&self, resort: &mut Resort, hesitation: u32) -> crate::Outcome {
        for step in 1u32.. {
            if let Some(outcome) = resort.outcome() {
                return outcome;
            }
            if step.is_multiple_of(hesitation) {
                self.build(resort);
            }
            resort.step();
        }
        unreachable!("every season ends")
    }

    /// Builds one building if it is time for it, and returns whether it did.
    fn build(&self, resort: &mut Resort) -> bool {
        let kind = self.next_kind(resort);
        let reserve = (resort.upkeep() + kind.upkeep()) * self.reserve_days;
        resort.buildings().len() < self.most_buildings
            && resort.money() >= kind.price() + reserve
            && best_site(resort, kind).is_some_and(|tile| resort.build(kind, tile).is_ok())
    }

    fn next_kind(&self, resort: &Resort) -> Kind {
        let count = |kind| {
            let is_kind = |building: &&Building| building.kind == kind;
            resort.buildings().iter().filter(is_kind).count()
        };
        [Kind::SnackBar, Kind::BeachBar]
            .into_iter()
            .find(|kind| count(*kind) * self.bungalows_per_bar < count(Kind::Bungalow))
            .unwrap_or(Kind::Bungalow)
    }
}

/// The free building site with the shortest way from the pier. Lanes of one tile stay free.
pub(crate) fn best_site(resort: &Resort, kind: Kind) -> Option<Tile> {
    const BLOCK: usize = Building::SIZE + 1;
    let pier = resort.landing();
    let landing = pier.middle();
    let mut tiles: Vec<_> = Island::tiles()
        .filter(|tile| tile.x.abs_diff(pier.x) % BLOCK == BLOCK / 2)
        .filter(|tile| tile.z.abs_diff(pier.z) % BLOCK == 0)
        .collect();
    tiles.sort_by(|a, b| {
        let distance = |tile: &Tile| landing.distance(tile.middle());
        distance(a).total_cmp(&distance(b))
    });
    tiles
        .into_iter()
        .find(|tile| resort.check(kind, *tile).is_ok())
}

/// A resort with many buildings and guests, for measurements and pictures. After one or
/// two minutes enough guests have gone home happy to win the season.
pub fn full_resort(seed: u64) -> Resort {
    const PLENTY: i32 = 100_000;
    let player = SimulatedPlayer {
        reserve_days: 0,
        most_buildings: 60,
        bungalows_per_bar: 2,
    };
    let mut resort = Resort::with_money(seed, PLENTY);
    while player.build(&mut resort) {}
    for _ in 0..2 * DAY {
        resort.step();
    }
    resort
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Outcome, STEPS_PER_SECOND};

    /// Someone new to the game: builds what is missing, but not without a reserve
    const CAREFUL: SimulatedPlayer = SimulatedPlayer {
        reserve_days: 2,
        most_buildings: 14,
        bungalows_per_bar: 2,
    };
    const SLOW: u32 = 15 * STEPS_PER_SECOND;
    const QUICK: u32 = STEPS_PER_SECOND;

    fn outcomes(player: SimulatedPlayer, hesitation: u32) -> [Outcome; 6] {
        [7, 1, 2, 3, 4, 5].map(|seed| player.play(&mut Resort::new(seed), hesitation))
    }

    #[test]
    fn a_careful_player_wins() {
        assert_eq!(outcomes(CAREFUL, SLOW), [Outcome::Won; 6]);
    }

    #[test]
    fn a_player_who_spends_everything_runs_out_of_money() {
        let greedy = SimulatedPlayer {
            reserve_days: 0,
            ..CAREFUL
        };
        assert_eq!(outcomes(greedy, QUICK), [Outcome::OutOfMoney; 6]);
    }

    #[test]
    fn a_small_resort_is_not_enough() {
        let content = SimulatedPlayer {
            most_buildings: 6,
            ..CAREFUL
        };
        assert_eq!(outcomes(content, SLOW), [Outcome::SeasonOver; 6]);
    }

    #[test]
    fn a_player_who_never_stops_building_has_no_money_at_the_end() {
        let restless = SimulatedPlayer {
            most_buildings: usize::MAX,
            reserve_days: 1,
            ..CAREFUL
        };
        assert_eq!(outcomes(restless, QUICK), [Outcome::SeasonOver; 6]);
    }

    #[test]
    fn bungalows_alone_are_not_enough() {
        let one_sided = SimulatedPlayer {
            bungalows_per_bar: usize::MAX,
            ..CAREFUL
        };
        assert_eq!(outcomes(one_sided, SLOW), [Outcome::SeasonOver; 6]);
    }

    #[test]
    fn who_does_nothing_does_not_win() {
        let idle = SimulatedPlayer {
            most_buildings: 0,
            ..CAREFUL
        };
        assert_eq!(outcomes(idle, SLOW), [Outcome::SeasonOver; 6]);
    }

    #[test]
    fn the_full_resort_has_many_guests_and_goes_on() {
        let resort = full_resort(7);
        assert_eq!(resort.buildings().len(), 60);
        assert!(resort.guests().len() > 90, "{}", resort.guests().len());
        assert_eq!(resort.outcome(), None);
    }

    #[test]
    fn the_player_builds_bars_in_time_and_keeps_lanes_free() {
        let resort = full_resort(7);
        let kinds: Vec<_> = resort
            .buildings()
            .iter()
            .map(|building| building.kind)
            .collect();
        use Kind::{BeachBar, Bungalow, SnackBar};
        assert_eq!(
            kinds[..7],
            [
                Bungalow, SnackBar, BeachBar, Bungalow, Bungalow, SnackBar, BeachBar
            ]
        );
        let pier = resort.landing();
        for building in resort.buildings() {
            assert_eq!(building.tile.x.abs_diff(pier.x) % 4, 2);
            assert_eq!(building.tile.z.abs_diff(pier.z) % 4, 0);
        }
    }
}
