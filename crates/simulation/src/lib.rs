//! The rules of the game. This crate knows nothing about graphics, files or real time.
mod boat;
mod building;
mod guest;
mod island;
mod noise;
mod player;
mod resort;
mod ways;

pub use building::{Building, BuildingId, Kind};
pub use guest::{Guest, GuestId};
pub use island::{Ground, Island, Palm, Place, Tile};
pub use player::{SimulatedPlayer, full_resort};
pub use resort::{Accounts, HAPPY_GUESTS_GOAL, MONEY_GOAL, Obstacle, Outcome, Resort, SEASON_DAYS};
pub use ways::PIER_LENGTH;

/// Game time passes in steps of the same length.
pub const STEPS_PER_SECOND: u32 = 20;
/// Steps in a day of the season
pub const DAY: u32 = 40 * STEPS_PER_SECOND;
