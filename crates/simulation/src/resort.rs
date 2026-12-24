//! The resort: buildings, guests and money, from the first day of the season to the last
use crate::{
    Building, BuildingId, DAY, Guest, GuestId, Island, Kind, Place, Tile, boat,
    building::footprint,
    guest::{Activity, Destination},
    ways::Ways,
};

pub const SEASON_DAYS: u32 = 12;
/// The player wins with this many happy guests and this much money at the same time.
pub const HAPPY_GUESTS_GOAL: u32 = 60;
pub const MONEY_GOAL: i32 = 10_000;
const FIRST_MONEY: i32 = 2500;

/// Why a building can't stand somewhere
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Obstacle {
    Water,
    Slope,
    /// Something is there already.
    Occupied,
    /// Beach bars belong on the beach.
    NoBeach,
    /// Guests could not get there, or no longer to another building.
    NoWay,
    NoMoney,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Won,
    OutOfMoney,
    SeasonOver,
}

/// Where the money came from and where it went
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Accounts {
    pub start: i32,
    /// What guests paid
    pub earned: i32,
    pub upkeep: i32,
    /// The price of all buildings
    pub built: i32,
    /// What came back for demolished buildings
    pub refunded: i32,
}

impl Accounts {
    pub fn money(&self) -> i32 {
        self.start + self.earned + self.refunded - self.upkeep - self.built
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resort {
    seed: u64,
    island: Island,
    ways: Ways,
    step: u32,
    buildings: Vec<Building>,
    /// In the order of their arrival, and so of their ids
    guests: Vec<Guest>,
    accounts: Accounts,
    /// The number for the next building or guest
    next_id: u32,
    happy_guests: u32,
    annoyed_guests: u32,
    outcome: Option<Outcome>,
}

impl Resort {
    pub fn new(seed: u64) -> Self {
        Self::with_money(seed, FIRST_MONEY)
    }

    pub(crate) fn with_money(seed: u64, money: i32) -> Self {
        let island = Island::new(seed);
        Self {
            seed,
            ways: Ways::new(&island),
            island,
            step: 0,
            buildings: Vec::new(),
            guests: Vec::new(),
            accounts: Accounts {
                start: money,
                ..Accounts::default()
            },
            next_id: 0,
            happy_guests: 0,
            annoyed_guests: 0,
            outcome: None,
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn island(&self) -> &Island {
        &self.island
    }

    pub fn buildings(&self) -> &[Building] {
        &self.buildings
    }

    /// Everyone on the island, sorted by id
    pub fn guests(&self) -> &[Guest] {
        &self.guests
    }

    pub fn accounts(&self) -> Accounts {
        self.accounts
    }

    pub fn money(&self) -> i32 {
        self.accounts.money()
    }

    /// Guests who went home happy
    pub fn happy_guests(&self) -> u32 {
        self.happy_guests
    }

    /// Guests who went home annoyed
    pub fn annoyed_guests(&self) -> u32 {
        self.annoyed_guests
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// The day of the last step, starting with 1
    pub fn day(&self) -> u32 {
        self.step.saturating_sub(1) / DAY + 1
    }

    /// How much of the season is over, from 0 to 1
    pub fn season_progress(&self) -> f32 {
        self.step as f32 / (SEASON_DAYS * DAY) as f32
    }

    /// The tile on the shore where the pier starts
    pub fn landing(&self) -> Tile {
        self.ways.landing()
    }

    /// Where guests get on and off the boat
    pub fn dock(&self) -> Place {
        self.ways.dock()
    }

    /// How far the boat is from the pier
    pub fn boat_distance(&self) -> f32 {
        boat::distance(self.step)
    }

    pub fn building_at(&self, tile: Tile) -> Option<&Building> {
        self.ways.building(tile).and_then(|id| self.building(id))
    }

    fn building(&self, id: BuildingId) -> Option<&Building> {
        self.buildings.iter().find(|building| building.id == id)
    }

    /// Whether the building can stand there, with the tile in its middle
    pub fn check(&self, kind: Kind, tile: Tile) -> Result<(), Obstacle> {
        self.check_ground(kind, tile)?;
        if !self.is_reachable_with(kind, tile) {
            return Err(Obstacle::NoWay);
        }
        if self.money() < kind.price() {
            return Err(Obstacle::NoMoney);
        }
        Ok(())
    }

    fn check_ground(&self, kind: Kind, tile: Tile) -> Result<(), Obstacle> {
        use crate::Ground::{Beach, Water};
        let any = |is_bad: &dyn Fn(Tile) -> bool| footprint(tile).any(is_bad);
        if any(&|tile| self.island.ground(tile) == Water) {
            Err(Obstacle::Water)
        } else if any(&|tile| self.ways.building(tile).is_some() || tile == self.landing()) {
            Err(Obstacle::Occupied)
        } else if any(&|tile| !self.island.is_building_ground(tile)) {
            Err(Obstacle::Slope)
        } else if kind == Kind::BeachBar && self.island.ground(tile) != Beach {
            Err(Obstacle::NoBeach)
        } else {
            Ok(())
        }
    }

    /// Whether guests can still go everywhere with another building
    fn is_reachable_with(&self, kind: Kind, tile: Tile) -> bool {
        let building = self.next_building(kind, tile);
        let mut ways = self.ways.clone();
        ways.put(&building);
        let buildings = self.buildings.iter().chain([&building]);
        // Keep the way inland open, or nobody could build there later.
        let inland = self.island.middle();
        let guests = self.guests.iter().map(|guest| guest.place);
        ways.connect(buildings, guests.chain([inland]))
    }

    fn next_building(&self, kind: Kind, tile: Tile) -> Building {
        Building {
            id: BuildingId(self.next_id),
            kind,
            tile,
        }
    }

    pub fn build(&mut self, kind: Kind, tile: Tile) -> Result<(), Obstacle> {
        self.check(kind, tile)?;
        let building = self.next_building(kind, tile);
        self.next_id += 1;
        self.accounts.built += kind.price();
        self.ways.put(&building);
        self.buildings.push(building);
        // It may stand in the way of someone.
        for index in 0..self.guests.len() {
            if let Activity::Walking { to, .. } = self.guests[index].activity {
                self.guests[index].activity = self.walk_to(&self.guests[index], to);
            }
        }
        Ok(())
    }

    /// Takes the building away. Guests who live there go home annoyed.
    pub fn demolish(&mut self, id: BuildingId) {
        let Some(index) = self.buildings.iter().position(|building| building.id == id) else {
            return;
        };
        let building = self.buildings.remove(index);
        self.ways.take_away(&building);
        self.accounts.refunded += building.kind.refund();
        for index in 0..self.guests.len() {
            let guest = &mut self.guests[index];
            let is_homeless = guest.home.id == id;
            if is_homeless {
                guest.lose_home();
            }
            if is_homeless || guest.needs_place_in() == Some(id) {
                self.guests[index].activity = self.next_activity(&self.guests[index]);
            }
        }
    }

    /// Lets one step of time pass. Nothing changes after the end of the game.
    pub fn step(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        self.welcome_guest();
        for index in 0..self.guests.len() {
            self.live(index);
        }
        self.say_goodbye();
        self.step += 1;
        if self.step.is_multiple_of(DAY) {
            self.accounts.upkeep += self.upkeep();
        }
        self.outcome = self.judge();
    }

    /// What all buildings cost each day
    pub fn upkeep(&self) -> i32 {
        self.buildings
            .iter()
            .map(|building| building.kind.upkeep())
            .sum()
    }

    fn judge(&self) -> Option<Outcome> {
        if self.money() < 0 {
            Some(Outcome::OutOfMoney)
        } else if self.happy_guests >= HAPPY_GUESTS_GOAL && self.money() >= MONEY_GOAL {
            Some(Outcome::Won)
        } else if self.step >= SEASON_DAYS * DAY {
            Some(Outcome::SeasonOver)
        } else {
            None
        }
    }

    pub fn beds(&self) -> usize {
        self.bungalows().count() * Kind::Bungalow.capacity()
    }

    pub fn beds_in_use(&self) -> usize {
        self.bungalows()
            .map(|bungalow| self.residents(bungalow))
            .sum()
    }

    fn bungalows(&self) -> impl Iterator<Item = &Building> {
        self.buildings
            .iter()
            .filter(|building| building.kind == Kind::Bungalow)
    }

    fn residents(&self, bungalow: &Building) -> usize {
        let lives_there = |guest: &&Guest| guest.home.id == bungalow.id;
        self.guests.iter().filter(lives_there).count()
    }

    /// A guest gets off the boat if there is a free bed.
    fn welcome_guest(&mut self) {
        if !boat::lets_a_guest_off(self.step) {
            return;
        }
        let Some(home) = self.free_bungalow() else {
            return;
        };
        let id = GuestId(self.next_id);
        self.next_id += 1;
        let mut guest = Guest::new(self.seed, id, home, self.dock(), self.step);
        guest.activity = self.walk_to(&guest, Destination::Building(home));
        self.guests.push(guest);
    }

    fn free_bungalow(&self) -> Option<Building> {
        self.bungalows()
            .find(|bungalow| self.residents(bungalow) < bungalow.kind.capacity())
            .copied()
    }

    /// Guests at the pier leave with the boat and remember how it was.
    fn say_goodbye(&mut self) {
        if !boat::is_at_the_pier(self.step) {
            return;
        }
        for guest in self
            .guests
            .extract_if(.., |guest| guest.activity == Activity::WaitingForTheBoat)
        {
            if guest.is_happy() {
                self.happy_guests += 1;
            } else {
                self.annoyed_guests += 1;
            }
        }
    }

    /// One step in the life of a guest
    fn live(&mut self, index: usize) {
        let guest = &mut self.guests[index];
        guest.get_older();
        let is_there = guest.walk();
        match &mut guest.activity {
            Activity::Walking { to, .. } if is_there => {
                let to = *to;
                self.guests[index].activity = self.arrive(&self.guests[index], to);
            }
            Activity::Visiting {
                building,
                steps_left,
            } => {
                *steps_left -= 1;
                if *steps_left == 0 {
                    let kind = building.kind;
                    guest.enjoy(kind);
                    self.accounts.earned += kind.charge();
                    self.guests[index].activity = self.next_activity(&self.guests[index]);
                }
            }
            _ => {}
        }
    }

    fn arrive(&self, guest: &Guest, at: Destination) -> Activity {
        match at {
            Destination::Boat => Activity::WaitingForTheBoat,
            Destination::Nowhere => self.next_activity(guest),
            Destination::Building(building) => Activity::Visiting {
                building,
                steps_left: building.kind.visit_steps(),
            },
        }
    }

    /// Goes home, looks for a building with what the guest wants, or takes a walk
    fn next_activity(&self, guest: &Guest) -> Activity {
        let to = if guest.wants_to_go_home(self.step) {
            Destination::Boat
        } else {
            guest
                .strong_wants()
                .into_iter()
                .find_map(|kind| self.find_building(guest, kind))
                .map_or(Destination::Nowhere, Destination::Building)
        };
        self.walk_to(guest, to)
    }

    /// Their own bungalow, or the nearest building with a free place
    fn find_building(&self, guest: &Guest, kind: Kind) -> Option<Building> {
        if kind == Kind::Bungalow {
            return Some(guest.home);
        }
        let distance = |building: &Building| guest.place.distance(building.place());
        self.buildings
            .iter()
            .copied()
            .filter(|building| building.kind == kind && self.has_free_place(building))
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    fn has_free_place(&self, building: &Building) -> bool {
        let is_there = |guest: &&Guest| guest.needs_place_in() == Some(building.id);
        self.guests.iter().filter(is_there).count() < building.kind.capacity()
    }

    fn walk_to(&self, guest: &Guest, to: Destination) -> Activity {
        let route = match to {
            Destination::Building(building) => self.ways.route(guest.place, building.place()),
            Destination::Boat => self.ways.route(guest.place, self.dock()),
            // Guests with a wall in front of them stay where they are.
            Destination::Nowhere => Some(guest.stroll(self.seed, self.step))
                .filter(|place| self.ways.is_free_line(guest.place, *place))
                .into_iter()
                .collect(),
        };
        Activity::Walking { to, route }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEPS_PER_SECOND;
    use crate::player::best_site;
    use proptest::prelude::*;

    const SEED: u64 = 7;
    const RICH: i32 = 1_000_000;

    /// Builds near the pier and returns the id of the new building.
    fn build(resort: &mut Resort, kind: Kind) -> BuildingId {
        let tile = best_site(resort, kind).unwrap();
        assert_eq!(resort.build(kind, tile), Ok(()));
        resort.buildings().last().unwrap().id
    }

    fn resort_with(money: i32, kinds: &[Kind]) -> Resort {
        let mut resort = Resort::with_money(SEED, money);
        for kind in kinds {
            build(&mut resort, *kind);
        }
        resort
    }

    fn pass(resort: &mut Resort, steps: u32) {
        for _ in 0..steps {
            resort.step();
        }
    }

    fn pass_until(resort: &mut Resort, is_done: impl Fn(&Resort) -> bool) {
        for _ in 0..3 * DAY {
            if is_done(resort) {
                return;
            }
            resort.step();
        }
        panic!("it did not happen in three days");
    }

    fn find_tile(resort: &Resort, is_right: impl Fn(Tile) -> bool) -> Tile {
        Island::tiles()
            .find(|tile| is_right(*tile) && *tile != resort.landing())
            .unwrap()
    }

    #[test]
    fn building_costs_its_price() {
        let mut resort = Resort::new(SEED);
        let tile = best_site(&resort, Kind::SnackBar).unwrap();
        assert!(resort.building_at(tile).is_none());
        assert_eq!(resort.build(Kind::SnackBar, tile), Ok(()));
        assert_eq!(resort.money(), 2500 - 400);
        assert_eq!(resort.building_at(tile), Some(&resort.buildings()[0]));
        let edge = Tile {
            x: tile.x + 1,
            ..tile
        };
        assert_eq!(resort.building_at(edge), Some(&resort.buildings()[0]));
        assert_eq!(
            resort.building_at(Tile {
                x: tile.x + 2,
                ..tile
            }),
            None
        );
    }

    #[test]
    fn the_last_money_is_enough() {
        let mut resort = Resort::with_money(SEED, Kind::BeachBar.price());
        build(&mut resort, Kind::BeachBar);
        assert_eq!(resort.money(), 0);
        let tile = best_site(&resort, Kind::Bungalow);
        assert_eq!(tile, None);
    }

    #[test]
    fn a_building_needs_its_own_dry_flat_place() {
        let resort = resort_with(RICH, &[Kind::Bungalow]);
        let check = |kind, tile| resort.check(kind, tile);
        let island = resort.island();
        let bungalow = resort.buildings()[0].tile;
        assert_eq!(
            check(Kind::Bungalow, Tile { x: 0, z: 0 }),
            Err(Obstacle::Water)
        );
        assert_eq!(check(Kind::SnackBar, bungalow), Err(Obstacle::Occupied));
        let overlapping = Tile {
            x: bungalow.x + 2,
            ..bungalow
        };
        assert_eq!(check(Kind::SnackBar, overlapping), Err(Obstacle::Occupied));
        let shore = resort.landing();
        let on_the_way = Tile {
            z: shore.z - 1,
            ..shore
        };
        assert_eq!(check(Kind::SnackBar, on_the_way), Err(Obstacle::Occupied));
        let dry = |tile| footprint(tile).all(|tile| island.ground(tile) != crate::Ground::Water);
        let hill = find_tile(&resort, |tile| {
            dry(tile) && !island.is_building_ground(tile)
        });
        assert_eq!(check(Kind::Bungalow, hill), Err(Obstacle::Slope));
        let inland = best_inland(&resort);
        assert_eq!(check(Kind::BeachBar, inland), Err(Obstacle::NoBeach));
        assert_eq!(check(Kind::SnackBar, inland), Ok(()));
    }

    fn best_inland(resort: &Resort) -> Tile {
        find_tile(resort, |tile| {
            resort.island().ground(tile) == crate::Ground::Grass
                && resort.check(Kind::Bungalow, tile).is_ok()
        })
    }

    #[test]
    fn money_is_needed_last() {
        let resort = Resort::with_money(SEED, 499);
        let tile = best_inland(&Resort::new(SEED));
        assert_eq!(resort.check(Kind::Bungalow, tile), Err(Obstacle::NoMoney));
        assert_eq!(resort.check(Kind::SnackBar, tile), Ok(()));
    }

    #[test]
    fn nobody_can_wall_in_the_pier() {
        let mut resort = Resort::with_money(SEED, RICH);
        let Tile { x, z } = resort.landing();
        let behind = Tile { x, z: z - 2 };
        let left = Tile { x: x - 3, z: z - 1 };
        let right = Tile { x: x + 3, z: z - 1 };
        assert_eq!(resort.build(Kind::Bungalow, behind), Ok(()));
        assert_eq!(resort.build(Kind::Bungalow, left), Ok(()));
        assert_eq!(resort.check(Kind::Bungalow, right), Err(Obstacle::NoWay));
    }

    #[test]
    fn half_of_the_price_comes_back() {
        let mut resort = resort_with(2500, &[Kind::SnackBar, Kind::Bungalow]);
        let tile = resort.buildings()[0].tile;
        resort.demolish(resort.buildings()[0].id);
        assert_eq!(resort.money(), 2500 - 400 - 500 + 200);
        assert_eq!(resort.buildings().len(), 1);
        assert_eq!(resort.check(Kind::SnackBar, tile), Ok(()));
        // It is gone, so nothing happens.
        resort.demolish(BuildingId(0));
        assert_eq!(resort.money(), 1800);
    }

    #[test]
    fn guests_come_one_by_one_until_all_beds_are_taken() {
        let mut resort = Resort::new(SEED);
        pass(&mut resort, 10 * STEPS_PER_SECOND);
        assert!(resort.guests().is_empty());
        build(&mut resort, Kind::Bungalow);
        resort.step();
        assert_eq!(resort.guests().len(), 1);
        assert!(resort.guests()[0].place().distance(resort.dock()) < 0.2);
        resort.step();
        assert_eq!(resort.guests().len(), 1);
        pass(&mut resort, STEPS_PER_SECOND);
        assert_eq!(resort.guests().len(), 4);
        pass(&mut resort, STEPS_PER_SECOND);
        assert_eq!(resort.guests().len(), 4);
    }

    #[test]
    fn a_guest_moves_in_and_pays_for_the_night() {
        let mut resort = resort_with(2500, &[Kind::Bungalow]);
        let home = resort.buildings()[0];
        pass_until(&mut resort, |resort| {
            resort
                .guests()
                .first()
                .is_some_and(|guest| guest.visits() == Some(home))
        });
        assert_eq!(resort.guests()[0].place(), home.place());
        assert_eq!(resort.accounts().earned, 0);
        pass(&mut resort, Kind::Bungalow.visit_steps() - 1);
        assert_eq!(resort.accounts().earned, 0);
        resort.step();
        assert_eq!(resort.accounts().earned, 60);
        assert_eq!(resort.guests()[0].visits(), None);
    }

    #[test]
    fn nobody_stays_in_a_building_after_the_visit() {
        let mut resort = resort_with(RICH, &Kind::ALL);
        let mut waited = 0;
        for _ in 0..DAY {
            resort.step();
            let is_stuck = |guest: &Guest| {
                guest.visits().is_none()
                    && (resort.buildings().iter()).any(|it| it.place() == guest.place())
            };
            waited = if resort.guests().iter().any(is_stuck) {
                waited + 1
            } else {
                0
            };
            assert!(waited < STEPS_PER_SECOND);
        }
    }

    #[test]
    fn guests_with_everything_go_home_happy() {
        let mut resort = resort_with(RICH, &Kind::ALL);
        pass_until(&mut resort, |resort| resort.happy_guests() >= 4);
        assert_eq!(resort.annoyed_guests(), 0);
    }

    #[test]
    fn guests_without_food_and_fun_go_home_annoyed() {
        let mut resort = resort_with(RICH, &[Kind::Bungalow]);
        pass_until(&mut resort, |resort| {
            resort
                .guests()
                .iter()
                .any(|guest| guest.misses() == Some(Kind::SnackBar))
        });
        pass_until(&mut resort, |resort| resort.annoyed_guests() >= 4);
        assert_eq!(resort.happy_guests(), 0);
    }

    #[test]
    fn guests_lose_their_bungalow_and_go_home() {
        let mut resort = resort_with(RICH, &[Kind::Bungalow, Kind::Bungalow]);
        pass_until(&mut resort, |resort| resort.guests().len() == 8);
        let gone = resort.buildings()[0].id;
        resort.demolish(gone);
        for guest in resort.guests() {
            assert_eq!(guest.goes_home(), guest.home.id == gone);
        }
        // The other guests still have beds.
        assert_eq!((resort.beds(), resort.beds_in_use()), (4, 4));
        assert_eq!(resort.free_bungalow(), None);
        pass_until(&mut resort, |resort| resort.annoyed_guests() == 4);
    }

    #[test]
    fn visitors_of_a_demolished_bar_look_for_another() {
        let mut resort = resort_with(RICH, &[Kind::Bungalow, Kind::SnackBar, Kind::SnackBar]);
        let visited_bar = |resort: &Resort| {
            let bars = resort.guests().iter().filter_map(Guest::visits);
            let mut bars = bars.filter(|building| building.kind == Kind::SnackBar);
            bars.next().map(|bar| bar.id)
        };
        pass_until(&mut resort, |resort| visited_bar(resort).is_some());
        let bar = visited_bar(&resort);
        let earned = resort.accounts().earned;
        resort.demolish(bar.unwrap());
        assert!(
            resort
                .guests()
                .iter()
                .all(|guest| guest.needs_place_in() != bar)
        );
        assert!(resort.guests().iter().all(|guest| !guest.goes_home()));
        assert_eq!(resort.accounts().earned, earned);
        let other = resort.buildings()[1].id;
        assert!(
            resort
                .guests()
                .iter()
                .any(|guest| guest.needs_place_in() == Some(other))
        );
    }

    #[test]
    fn guests_walk_around_a_new_building() {
        let mut resort = resort_with(RICH, &[Kind::Bungalow]);
        pass_until(&mut resort, |resort| !resort.guests().is_empty());
        let route = |resort: &Resort| match &resort.guests()[0].activity {
            Activity::Walking { route, .. } => route.clone(),
            activity => panic!("{activity:?}"),
        };
        let home = resort.buildings()[0];
        resort.demolish(home.id);
        let far = (0..home.tile.z - 6)
            .rev()
            .map(|z| Tile { z, ..home.tile })
            .find(|tile| resort.check(Kind::Bungalow, *tile).is_ok())
            .unwrap();
        assert_eq!(resort.build(Kind::Bungalow, far), Ok(()));
        let far = *resort.buildings().last().unwrap();
        resort.guests[0].activity = resort.walk_to(&resort.guests[0], Destination::Building(far));
        let direct = route(&resort);
        assert_eq!(resort.build(Kind::Bungalow, home.tile), Ok(()));
        assert_ne!(route(&resort), direct);
        assert_eq!(route(&resort).last(), Some(&far.place()));
    }

    #[test]
    fn guests_choose_the_nearest_bar_with_a_free_place() {
        let mut resort = resort_with(
            RICH,
            &[
                Kind::Bungalow,
                Kind::SnackBar,
                Kind::SnackBar,
                Kind::Bungalow,
            ],
        );
        pass_until(&mut resort, |resort| resort.guests().len() == 8);
        let [_, near, far, _] = resort.buildings()[..] else {
            panic!("there are four buildings")
        };
        let mut guest = resort.guests()[7].clone();
        guest.place = near.place();
        assert_eq!(resort.find_building(&guest, Kind::SnackBar), Some(near));
        guest.place = far.place();
        assert_eq!(resort.find_building(&guest, Kind::SnackBar), Some(far));
        for visitor in &mut resort.guests[..4] {
            visitor.activity = Activity::Visiting {
                building: far,
                steps_left: 1,
            };
        }
        assert_eq!(resort.find_building(&guest, Kind::SnackBar), Some(near));
        assert_eq!(
            resort.find_building(&guest, Kind::Bungalow),
            Some(guest.home)
        );
        assert_eq!(resort.find_building(&guest, Kind::BeachBar), None);
    }

    #[test]
    fn every_day_costs_upkeep() {
        let mut resort = resort_with(2500, &[Kind::SnackBar, Kind::BeachBar]);
        assert_eq!(resort.upkeep(), 110);
        assert_eq!(resort.day(), 1);
        pass(&mut resort, DAY - 1);
        assert_eq!(resort.money(), 1500);
        assert_eq!(resort.day(), 1);
        resort.step();
        assert_eq!(resort.money(), 1390);
        assert_eq!(resort.day(), 1);
        resort.step();
        assert_eq!(resort.money(), 1390);
        assert_eq!(resort.day(), 2);
    }

    #[test]
    fn the_game_is_lost_without_money() {
        let mut resort = resort_with(600, &[Kind::BeachBar]);
        pass(&mut resort, DAY);
        assert_eq!(resort.money(), -60);
        assert_eq!(resort.outcome(), Some(Outcome::OutOfMoney));
        let end = resort.clone();
        resort.step();
        assert_eq!(resort, end);
    }

    #[test]
    fn no_money_is_not_yet_a_loss() {
        let mut resort = resort_with(660, &[Kind::BeachBar]);
        pass(&mut resort, DAY);
        assert_eq!(resort.money(), 0);
        assert_eq!(resort.outcome(), None);
    }

    #[test]
    fn the_season_ends_after_the_last_day() {
        let mut resort = Resort::new(SEED);
        pass(&mut resort, SEASON_DAYS * DAY - 1);
        assert_eq!(resort.outcome(), None);
        assert_eq!(resort.day(), SEASON_DAYS);
        assert!(resort.season_progress() < 1.0);
        resort.step();
        assert_eq!(resort.outcome(), Some(Outcome::SeasonOver));
        assert_eq!(resort.day(), SEASON_DAYS);
        assert_eq!(resort.season_progress(), 1.0);
    }

    #[test]
    fn both_goals_win_only_together() {
        let outcome = |happy_guests, money| {
            let mut resort = Resort::with_money(SEED, money);
            resort.happy_guests = happy_guests;
            resort.step();
            resort.outcome()
        };
        assert_eq!(outcome(HAPPY_GUESTS_GOAL, MONEY_GOAL), Some(Outcome::Won));
        assert_eq!(outcome(HAPPY_GUESTS_GOAL - 1, MONEY_GOAL), None);
        assert_eq!(outcome(HAPPY_GUESTS_GOAL, MONEY_GOAL - 1), None);
    }

    #[test]
    fn a_resort_shows_what_it_was_made_from() {
        let resort = Resort::new(3);
        assert_eq!(resort.seed(), 3);
        assert_eq!(resort.island(), &Island::new(3));
        assert_eq!(resort.boat_distance(), boat::distance(0));
        let shore = resort.landing().middle();
        assert_eq!(resort.dock().distance(shore), 5.0);
    }

    #[derive(Clone, Debug)]
    enum Action {
        Build(Kind, usize, usize),
        Demolish(prop::sample::Index),
        Wait(u32),
    }

    fn action() -> impl Strategy<Value = Action> {
        prop_oneof![
            3 => (prop::sample::select(&Kind::ALL[..]), 0usize..30, 0usize..30)
                .prop_map(|(kind, x, z)| Action::Build(kind, x, z)),
            1 => any::<prop::sample::Index>().prop_map(Action::Demolish),
            3 => (0u32..600).prop_map(Action::Wait),
        ]
    }

    fn arrived(resort: &Resort) -> u32 {
        resort.guests().len() as u32 + resort.happy_guests() + resort.annoyed_guests()
    }

    /// One step, compared with what the guests were doing before it
    fn step_and_check(resort: &mut Resort) -> Result<(), TestCaseError> {
        let before = resort.clone();
        resort.step();
        let paid: i32 = before
            .guests()
            .iter()
            .map(|guest| match guest.activity {
                Activity::Visiting {
                    building,
                    steps_left: 1,
                } => building.kind.charge(),
                _ => 0,
            })
            .sum();
        let upkeep = if resort.step.is_multiple_of(DAY) {
            before.upkeep()
        } else {
            0
        };
        prop_assert_eq!(resort.money(), before.money() + paid - upkeep);

        prop_assert!(arrived(resort) - arrived(&before) <= 1);
        let is_at_the_pier = before.boat_distance() == 0.0;
        prop_assert!(is_at_the_pier || resort.guests().len() == before.guests().len());
        prop_assert!(resort.guests().is_sorted_by(|a, b| a.id() < b.id()));
        for building in resort.buildings() {
            let capacity = building.kind.capacity();
            let count = |is_there: &dyn Fn(&&Guest) -> bool| {
                resort.guests().iter().filter(is_there).count()
            };
            prop_assert!(count(&|guest| guest.home.id == building.id) <= capacity);
            prop_assert!(count(&|guest| guest.needs_place_in() == Some(building.id)) <= capacity);
        }
        for guest in resort.guests() {
            let place = guest.place();
            // A straight way may touch the corner of a tile in the water.
            let is_on_the_pier =
                (place.x - resort.dock().x).abs() < 0.75 && place.z > resort.landing().z as f32;
            let height = resort.island().height(place.x, place.z);
            prop_assert!(is_on_the_pier || height > -0.1, "{guest:?} swims");
            let never_enclosed = resort.ways.connect([].iter(), [place].into_iter());
            prop_assert!(never_enclosed, "{guest:?} is enclosed");
        }
        Ok(())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn money_and_guests_never_change_without_a_reason(
            seed in 0u64..50,
            actions in prop::collection::vec(action(), 1..40),
        ) {
            let mut resort = Resort::with_money(seed, 20_000);
            for action in actions {
                match action {
                    Action::Build(kind, x, z) => {
                        let Tile { x: pier_x, z: pier_z } = resort.landing();
                        let tile = Tile { x: pier_x + x - 15, z: pier_z - z };
                        let before = resort.money();
                        let cost = resort.build(kind, tile).map_or(0, |()| kind.price());
                        prop_assert_eq!(resort.money(), before - cost);
                    }
                    Action::Demolish(index) => {
                        if resort.buildings().is_empty() {
                            continue;
                        }
                        let building = *index.get(resort.buildings());
                        let before = resort.money();
                        let guests = resort.guests().len();
                        resort.demolish(building.id);
                        prop_assert_eq!(resort.money(), before + building.kind.price() / 2);
                        prop_assert_eq!(resort.guests().len(), guests);
                    }
                    Action::Wait(steps) => {
                        for _ in 0..steps {
                            step_and_check(&mut resort)?;
                        }
                    }
                }
            }
        }
    }
}
