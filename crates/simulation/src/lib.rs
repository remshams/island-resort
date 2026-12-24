//! The rules of the game. This crate knows nothing about graphics, files or real time.
mod island;
mod noise;

pub use island::{Ground, Island, Palm, Tile};
