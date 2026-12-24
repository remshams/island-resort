//! The resort that is played: which screen the player sees and how fast time passes
use bevy::prelude::*;
use simulation::{Resort, STEPS_PER_SECOND, full_resort};

/// World coordinates are the same as island coordinates, with y up.
#[derive(Resource, Deref, DerefMut)]
pub struct CurrentResort(pub Resort);

/// Time only passes while the player is playing.
#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Screen {
    #[default]
    Start,
    Playing,
    Paused,
    /// The season was won or lost.
    Ended,
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speed {
    Stopped,
    #[default]
    Normal,
    Fast,
}

impl Speed {
    fn rate(self) -> f32 {
        match self {
            Self::Stopped => 0.0,
            Self::Normal => 1.0,
            Self::Fast => 3.0,
        }
    }

    /// The speed after pressing the key of `other`, which also turns it off again
    fn toggled(self, other: Self) -> Self {
        if self == other { Self::Normal } else { other }
    }
}

/// Something that shows a part of the resort and goes away with it
#[derive(Component, Default)]
pub struct PartOfResort;

/// The player wants a new season on the same island.
#[derive(Event)]
pub struct StartOver;

/// `is_full` starts in the middle of a season with many buildings and guests.
pub fn plugin(seed: u64, is_full: bool) -> impl Plugin {
    move |app: &mut App| {
        let (resort, screen) = if is_full {
            (full_resort(seed), Screen::Playing)
        } else {
            (Resort::new(seed), Screen::Start)
        };
        app.insert_resource(CurrentResort(resort))
            .init_resource::<Speed>()
            .insert_state(screen)
            .add_observer(start_over)
            .add_systems(
                Update,
                (change_speed, pass_time)
                    .chain()
                    .run_if(in_state(Screen::Playing)),
            );
    }
}

fn start_over(
    _: On<StartOver>,
    mut commands: Commands,
    mut resort: ResMut<CurrentResort>,
    mut speed: ResMut<Speed>,
    mut screen: ResMut<NextState<Screen>>,
    parts: Query<Entity, With<PartOfResort>>,
) {
    resort.0 = Resort::new(resort.seed());
    *speed = Speed::Normal;
    screen.set(Screen::Playing);
    for part in parts {
        commands.entity(part).despawn();
    }
}

fn change_speed(mut speed: ResMut<Speed>, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::Space) {
        *speed = speed.toggled(Speed::Stopped);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        *speed = speed.toggled(Speed::Fast);
    }
}

pub fn pass_time(
    mut resort: ResMut<CurrentResort>,
    speed: Res<Speed>,
    time: Res<Time>,
    mut screen: ResMut<NextState<Screen>>,
    // Parts of a step that did not fit into earlier frames
    mut left_over: Local<f32>,
) {
    *left_over += time.delta_secs() * speed.rate() * STEPS_PER_SECOND as f32;
    while *left_over >= 1.0 {
        *left_over -= 1.0;
        resort.step();
    }
    if resort.outcome().is_some() {
        screen.set(Screen::Ended);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::state::app::StatesPlugin;
    use simulation::{Island, Kind, SEASON_DAYS};

    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, plugin(7, false)))
            .init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_state(Screen::Playing);
        app
    }

    fn pass(app: &mut App, seconds: u32) {
        for _ in 0..seconds * 10 {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(100));
            app.update();
        }
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(key);
        app.update();
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.clear();
    }

    fn boat(app: &App) -> f32 {
        app.world().resource::<CurrentResort>().boat_distance()
    }

    fn after(seconds: u32) -> f32 {
        let mut resort = Resort::new(7);
        (0..seconds * STEPS_PER_SECOND).for_each(|_| resort.step());
        resort.boat_distance()
    }

    #[test]
    fn keys_change_how_fast_time_passes() {
        let mut app = app();
        pass(&mut app, 1);
        assert!((boat(&app) - after(1)).abs() < 1.2);
        press(&mut app, KeyCode::Space);
        let stopped = boat(&app);
        pass(&mut app, 5);
        assert_eq!(boat(&app), stopped);
        press(&mut app, KeyCode::Space);
        press(&mut app, KeyCode::KeyT);
        pass(&mut app, 1);
        assert!((after(5)..after(4)).contains(&boat(&app)));
        press(&mut app, KeyCode::KeyT);
        assert_eq!(*app.world().resource::<Speed>(), Speed::Normal);
    }

    #[test]
    fn time_stands_still_in_menus() {
        let mut app = app();
        app.insert_state(Screen::Paused);
        let before = boat(&app);
        pass(&mut app, 3);
        assert_eq!(boat(&app), before);
    }

    #[test]
    fn the_end_of_the_season_is_the_end_of_the_game() {
        let mut app = app();
        app.insert_resource(Speed::Fast);
        pass(&mut app, SEASON_DAYS * 40 / 3 + 2);
        assert_eq!(*app.world().resource::<State<Screen>>(), Screen::Ended);
    }

    #[test]
    fn starting_over_clears_the_resort() {
        let mut app = app();
        let part = app.world_mut().spawn(PartOfResort).id();
        let mut resort = app.world_mut().resource_mut::<CurrentResort>();
        let tile = Island::tiles()
            .find(|tile| resort.build(Kind::Bungalow, *tile).is_ok())
            .unwrap();
        assert!(resort.building_at(tile).is_some());
        app.insert_resource(Speed::Fast);
        app.world_mut().trigger(StartOver);
        app.update();
        assert_eq!(app.world().resource::<CurrentResort>().0, Resort::new(7));
        assert_eq!(*app.world().resource::<Speed>(), Speed::Normal);
        assert!(app.world().get_entity(part).is_err());
    }
}
