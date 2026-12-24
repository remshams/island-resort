//! A guest: what they want, how they feel and what they are doing
use crate::{Building, BuildingId, DAY, Kind, Place, STEPS_PER_SECOND, noise::random};

// Each random feature gets its own numbers.
const WANTS: u64 = 101;
const STROLL_X: u64 = 102;
const STROLL_Z: u64 = 103;

const STAY: u32 = 2 * DAY;
/// Guests walk this far in a second.
const SPEED: f32 = 3.0;
/// How far a guest without a plan walks at most in each direction
const STROLL: f32 = 5.0;

/// A guest looks for a building when a want is this strong.
const STRONG_WANT: u32 = 800;
/// A want does not get stronger than this, but it spoils the mood until it is met.
const STRONGEST_WANT: u32 = 1600;

const FIRST_MOOD: u32 = 600;
const HAPPY_MOOD: u32 = 500;
const BEST_MOOD: u32 = 1000;
/// A visit improves the mood by this much.
const TREAT: u32 = 60;
/// A missing building spoils the mood by this much in each step.
const ANNOYANCE: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GuestId(pub(crate) u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Destination {
    Building(Building),
    Boat,
    /// Any place, just for the walk
    Nowhere,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Activity {
    /// The route holds the corners that are left, the next one first.
    Walking {
        to: Destination,
        route: Vec<Place>,
    },
    Visiting {
        building: Building,
        steps_left: u32,
    },
    WaitingForTheBoat,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guest {
    pub(crate) id: GuestId,
    /// The bungalow where they sleep
    pub(crate) home: Building,
    pub(crate) place: Place,
    pub(crate) activity: Activity,
    /// How much they want what each kind of building offers, in the order of `Kind::ALL`
    wants: [u32; 3],
    mood: u32,
    leaves_at: u32,
    spent: i32,
}

impl Guest {
    pub(crate) fn new(seed: u64, id: GuestId, home: Building, place: Place, step: u32) -> Self {
        let wants = Kind::ALL.map(|kind| {
            let part = random(seed ^ WANTS, id.0.cast_signed(), kind as i32);
            (part * STRONG_WANT as f32) as u32
        });
        Self {
            id,
            home,
            place,
            activity: Activity::Walking {
                to: Destination::Nowhere,
                route: Vec::new(),
            },
            wants,
            mood: FIRST_MOOD,
            leaves_at: step + STAY,
            spent: 0,
        }
    }

    pub fn id(&self) -> GuestId {
        self.id
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// The building they are in
    pub fn visits(&self) -> Option<Building> {
        match self.activity {
            Activity::Visiting { building, .. } => Some(building),
            _ => None,
        }
    }

    /// The building they are in or walk to. It keeps a place for them.
    pub(crate) fn needs_place_in(&self) -> Option<BuildingId> {
        match self.activity {
            Activity::Walking {
                to: Destination::Building(building),
                ..
            } => Some(building.id),
            _ => self.visits().map(|building| building.id),
        }
    }

    /// What they paid for all their visits
    pub fn spent(&self) -> i32 {
        self.spent
    }

    pub(crate) fn is_happy(&self) -> bool {
        self.mood >= HAPPY_MOOD
    }

    /// What spoils their mood most: a kind of building that they did not find for a long time
    pub fn misses(&self) -> Option<Kind> {
        Kind::ALL
            .into_iter()
            .find(|kind| self.wants[*kind as usize] == STRONGEST_WANT && !self.goes_home())
    }

    /// Whether they are on the way to the boat
    pub(crate) fn goes_home(&self) -> bool {
        matches!(
            self.activity,
            Activity::WaitingForTheBoat
                | Activity::Walking {
                    to: Destination::Boat,
                    ..
                }
        )
    }

    pub(crate) fn wants_to_go_home(&self, step: u32) -> bool {
        self.mood == 0 || step >= self.leaves_at
    }

    /// Their bungalow is gone.
    pub(crate) fn lose_home(&mut self) {
        self.mood = 0;
    }

    /// The kinds of buildings to look for, the most important one first
    pub(crate) fn strong_wants(&self) -> Vec<Kind> {
        let strength = |kind: &Kind| self.wants[*kind as usize];
        let mut kinds = Kind::ALL.to_vec();
        kinds.retain(|kind| strength(kind) >= STRONG_WANT);
        kinds.sort_by_key(|kind| std::cmp::Reverse(strength(kind)));
        kinds
    }

    /// Time passes: wants grow, and missing something spoils the mood.
    pub(crate) fn get_older(&mut self) {
        if self.goes_home() {
            return;
        }
        for (kind, want) in Kind::ALL.into_iter().zip(&mut self.wants) {
            *want = (*want + growth(kind)).min(STRONGEST_WANT);
            if *want == STRONGEST_WANT {
                self.mood = self.mood.saturating_sub(ANNOYANCE);
            }
        }
    }

    /// The end of a visit: they pay and feel better.
    pub(crate) fn enjoy(&mut self, kind: Kind) {
        self.spent += kind.charge();
        self.wants[kind as usize] = 0;
        self.mood = (self.mood + TREAT).min(BEST_MOOD);
    }

    /// A random place nearby
    pub(crate) fn stroll(&self, seed: u64, step: u32) -> Place {
        let pick = |feature| {
            let part = random(seed ^ feature, self.id.0.cast_signed(), step.cast_signed());
            (part * 2.0 - 1.0) * STROLL
        };
        Place {
            x: self.place.x + pick(STROLL_X),
            z: self.place.z + pick(STROLL_Z),
        }
    }

    /// Walks as far as one step allows and returns whether they are at the end of the route.
    pub(crate) fn walk(&mut self) -> bool {
        let Activity::Walking { route, .. } = &mut self.activity else {
            return false;
        };
        let mut reach = SPEED / STEPS_PER_SECOND as f32;
        while let Some(next) = route.first().copied() {
            let distance = self.place.distance(next);
            if distance > reach {
                self.place = self.place.toward(next, reach / distance);
                return false;
            }
            reach -= distance;
            self.place = next;
            route.remove(0);
        }
        true
    }
}

/// How much stronger a want gets in each step
fn growth(kind: Kind) -> u32 {
    match kind {
        Kind::Bungalow => 1,
        Kind::SnackBar | Kind::BeachBar => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tile;

    const HOME: Building = Building {
        id: BuildingId(0),
        kind: Kind::Bungalow,
        tile: Tile { x: 60, z: 60 },
    };

    fn guest() -> Guest {
        Guest::new(1, GuestId(5), HOME, Place { x: 50.0, z: 50.0 }, 100)
    }

    fn walk(guest: &mut Guest, route: &[Place]) {
        guest.activity = Activity::Walking {
            to: Destination::Nowhere,
            route: route.to_vec(),
        };
    }

    #[test]
    fn new_guests_want_different_things_but_not_much() {
        let wants = |id| Guest::new(1, GuestId(id), HOME, HOME.place(), 0).wants;
        assert_ne!(wants(1), wants(2));
        assert!((0..100).flat_map(wants).all(|want| want < STRONG_WANT));
        assert!((0..100).flat_map(wants).any(|want| want > STRONG_WANT / 2));
        assert!(guest().strong_wants().is_empty());
        assert!(guest().is_happy());
    }

    #[test]
    fn the_strongest_want_comes_first() {
        let mut guest = guest();
        guest.wants = [STRONG_WANT, STRONG_WANT - 1, STRONG_WANT + 1];
        assert_eq!(guest.strong_wants(), [Kind::BeachBar, Kind::Bungalow]);
    }

    #[test]
    fn wants_grow_until_they_spoil_the_mood() {
        let mut guest = guest();
        guest.wants = [0, STRONGEST_WANT - 3, 10];
        guest.get_older();
        assert_eq!(guest.wants, [1, STRONGEST_WANT - 1, 12]);
        assert_eq!((guest.mood, guest.misses()), (FIRST_MOOD, None));
        guest.get_older();
        assert_eq!(guest.wants, [2, STRONGEST_WANT, 14]);
        assert_eq!(guest.mood, FIRST_MOOD - 2);
        assert_eq!(guest.misses(), Some(Kind::SnackBar));
        guest.enjoy(Kind::SnackBar);
        assert_eq!(guest.wants, [2, 0, 14]);
        assert_eq!(guest.spent(), Kind::SnackBar.charge());
        assert_eq!((guest.mood, guest.misses()), (FIRST_MOOD - 2 + 60, None));
    }

    #[test]
    fn the_mood_has_limits() {
        let mut guest = guest();
        guest.mood = 1;
        guest.wants = [STRONGEST_WANT; 3];
        assert!(!guest.is_happy());
        guest.get_older();
        assert_eq!(guest.mood, 0);
        guest.mood = BEST_MOOD - 1;
        guest.enjoy(Kind::BeachBar);
        assert_eq!(guest.mood, BEST_MOOD);
    }

    #[test]
    fn guests_go_home_at_the_end_or_when_they_had_enough() {
        let mut guest = guest();
        assert!(!guest.wants_to_go_home(100 + STAY - 1));
        assert!(guest.wants_to_go_home(100 + STAY));
        guest.mood = 0;
        assert!(guest.wants_to_go_home(100));
    }

    #[test]
    fn the_way_home_does_not_spoil_the_mood() {
        for activity in [
            Activity::WaitingForTheBoat,
            Activity::Walking {
                to: Destination::Boat,
                route: Vec::new(),
            },
        ] {
            let mut guest = guest();
            guest.wants = [STRONGEST_WANT; 3];
            guest.activity = activity;
            assert!(guest.goes_home());
            assert_eq!(guest.misses(), None);
            guest.get_older();
            assert_eq!(guest.mood, FIRST_MOOD);
        }
    }

    #[test]
    fn a_building_keeps_a_place_for_those_on_the_way() {
        let mut guest = guest();
        assert_eq!(guest.needs_place_in(), None);
        guest.activity = Activity::Walking {
            to: Destination::Building(HOME),
            route: Vec::new(),
        };
        assert_eq!(
            (guest.visits(), guest.needs_place_in()),
            (None, Some(HOME.id))
        );
        guest.activity = Activity::Visiting {
            building: HOME,
            steps_left: 1,
        };
        assert_eq!(
            (guest.visits(), guest.needs_place_in()),
            (Some(HOME), Some(HOME.id))
        );
    }

    #[test]
    fn walking_takes_time_and_goes_around_corners() {
        let mut guest = guest();
        let corner = Place { x: 50.25, z: 50.0 };
        let end = Place { x: 50.25, z: 50.1 };
        walk(&mut guest, &[corner, end]);
        assert!(!guest.walk());
        assert!((guest.place.x - 50.15).abs() < 0.001);
        assert!(!guest.walk());
        assert!((guest.place.x - 50.25).abs() < 0.001);
        assert!((guest.place.z - 50.05).abs() < 0.001);
        assert!(guest.walk());
        assert_eq!(guest.place, end);
        guest.activity = Activity::WaitingForTheBoat;
        assert!(!guest.walk());
        // Exactly one step
        guest.place = Place { x: 0.0, z: 0.0 };
        walk(&mut guest, &[Place { x: 0.15, z: 0.0 }]);
        assert!(guest.walk());
    }

    #[test]
    fn strolls_are_the_same_in_every_game() {
        let place = guest().stroll(1, 100);
        assert_eq!((place.x, place.z), (50.900295, 49.37329));
    }

    #[test]
    fn strolls_go_to_different_places_nearby() {
        let guest = guest();
        let places: Vec<_> = (0..200).map(|step| guest.stroll(1, step)).collect();
        let (x, z): (Vec<_>, Vec<_>) = places
            .iter()
            .map(|place| (place.x - 50.0, place.z - 50.0))
            .unzip();
        for offsets in [x, z] {
            assert!(offsets.iter().all(|offset| offset.abs() <= STROLL));
            assert!(offsets.iter().any(|offset| *offset > STROLL * 0.8));
            assert!(offsets.iter().any(|offset| *offset < STROLL * -0.8));
        }
        assert!(places.iter().any(|place| (place.x - place.z).abs() > 1.0));
    }
}
