//! The island that the game shows
use bevy::prelude::*;
use simulation::Island;

/// World coordinates are the same as island coordinates, with y up.
#[derive(Resource, Deref)]
pub struct CurrentIsland(Island);

pub fn plugin(seed: u64) -> impl Plugin {
    move |app: &mut App| {
        app.insert_resource(CurrentIsland(Island::new(seed)));
    }
}
