//! The camera, which circles around a place on the island
use bevy::{
    input::{
        gestures::PinchGesture,
        keyboard::Key,
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit},
    },
    prelude::*,
    window::PrimaryWindow,
};
use simulation::Island;

use crate::island::CurrentIsland;

const LOWEST_PITCH: f32 = 0.18;
const HIGHEST_PITCH: f32 = 1.45;
const NEAREST: f32 = 8.0;
const FARTHEST: f32 = 150.0;
/// How much of the world fits on the screen from top to bottom, as a part of the distance.
/// The camera sees an angle of 45 degrees.
const VISIBLE_HEIGHT: f32 = 0.83;

#[derive(Component)]
#[require(Camera3d)]
pub struct IslandCamera;

/// Where the camera is and what it looks at. Angles are in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    /// The place on the island in the middle of the screen
    focus: Vec2,
    turn: f32,
    /// 0 looks at the horizon, a quarter turn looks straight down
    pitch: f32,
    distance: f32,
}

/// What the player did in one frame
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Movement {
    /// To the right and forward on the screen, as a part of the distance to the focus
    pan: Vec2,
    turn: f32,
    pitch: f32,
    /// Positive values go closer
    zoom: f32,
}

impl View {
    fn moved(self, movement: Movement) -> Self {
        let right = Vec2::from_angle(-self.turn);
        let forward = Vec2::new(right.y, -right.x);
        let pan = (right * movement.pan.x + forward * movement.pan.y) * self.distance;
        Self {
            focus: (self.focus + pan).clamp(Vec2::ZERO, Vec2::splat(Island::SIZE as f32)),
            turn: self.turn + movement.turn,
            pitch: (self.pitch + movement.pitch).clamp(LOWEST_PITCH, HIGHEST_PITCH),
            distance: (self.distance * (-movement.zoom).exp()).clamp(NEAREST, FARTHEST),
        }
    }

    /// Goes a part of the way to another view, so that the camera glides.
    fn toward(self, target: Self, part: f32) -> Self {
        Self {
            focus: self.focus.lerp(target.focus, part),
            turn: self.turn.lerp(target.turn, part),
            pitch: self.pitch.lerp(target.pitch, part),
            distance: self.distance.lerp(target.distance, part),
        }
    }

    fn transform(self, island: &Island) -> Transform {
        // The sea bed does not pull the camera down.
        let surface = |place: Vec2| island.height(place.x, place.y).max(0.0);
        let focus = Vec3::new(self.focus.x, surface(self.focus), self.focus.y);
        let back = Quat::from_euler(EulerRot::YXZ, self.turn, -self.pitch, 0.0) * Vec3::Z;
        let mut eye = focus + back * self.distance;
        // Hills must not swallow the camera.
        eye.y = eye.y.max(surface(eye.xz()) + 2.0);
        Transform::from_translation(eye).looking_at(focus, Vec3::Y)
    }
}

#[derive(Resource)]
struct CameraViews {
    current: View,
    target: View,
}

pub fn plugin(app: &mut App) {
    let view = View {
        focus: Vec2::splat(Island::SIZE as f32 / 2.0),
        turn: 0.5,
        pitch: 0.5,
        distance: 88.0,
    };
    app.insert_resource(CameraViews {
        current: view,
        target: view,
    })
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn(IslandCamera);
    })
    .add_systems(Update, (steer_with_keys, steer_with_mouse, glide).chain());
}

fn steer_with_keys(
    mut views: ResMut<CameraViews>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    letters: Res<ButtonInput<Key>>,
) {
    views.target = views
        .target
        .moved(from_keys(&keys, &letters, time.delta_secs()));
}

fn steer_with_mouse(
    mut views: ResMut<CameraViews>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut pinches: MessageReader<PinchGesture>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let mut movement = Movement::default();
    if buttons.pressed(MouseButton::Right) {
        movement.turn = -motion.delta.x * 0.005;
        movement.pitch = motion.delta.y * 0.005;
    } else if buttons.any_pressed([MouseButton::Left, MouseButton::Middle]) {
        // The ground in the middle of the screen follows the mouse.
        movement.pan =
            motion.delta * Vec2::new(-1.0, 1.0) * VISIBLE_HEIGHT / window.height().max(1.0);
    }
    let scrolled = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y * 0.12,
        MouseScrollUnit::Pixel => scroll.delta.y * 0.004,
    };
    movement.zoom = scrolled + pinch(pinches.read()) * 1.5;
    views.target = views.target.moved(movement);
}

/// macOS sometimes reports a pinch that is not a number.
fn pinch<'a>(pinches: impl Iterator<Item = &'a PinchGesture>) -> f32 {
    pinches
        .map(|pinch| pinch.0)
        .filter(|by| by.is_finite())
        .sum()
}

fn from_keys(keys: &ButtonInput<KeyCode>, letters: &ButtonInput<Key>, seconds: f32) -> Movement {
    use KeyCode::*;
    let axis = |less: [KeyCode; 2], more: [KeyCode; 2]| {
        f32::from(keys.any_pressed(more)) - f32::from(keys.any_pressed(less))
    };
    let typed = |letter: &str| f32::from(letters.pressed(Key::Character(letter.into())));
    let pan = Vec2::new(
        axis([KeyA, ArrowLeft], [KeyD, ArrowRight]),
        axis([KeyS, ArrowDown], [KeyW, ArrowUp]),
    );
    Movement {
        pan: pan.normalize_or_zero() * 0.8 * seconds,
        turn: axis([KeyE; 2], [KeyQ; 2]) * 1.6 * seconds,
        pitch: axis([KeyF; 2], [KeyR; 2]) * seconds,
        // These keys are in other places on other keyboards.
        zoom: (typed("+") - typed("-")) * 1.5 * seconds,
    }
}

fn glide(
    mut views: ResMut<CameraViews>,
    time: Res<Time>,
    island: Res<CurrentIsland>,
    mut camera: Single<&mut Transform, With<IslandCamera>>,
) {
    // Independent of the frame rate
    let part = 1.0 - (-12.0 * time.delta_secs()).exp();
    views.current = views.current.toward(views.target, part);
    **camera = views.current.transform(&island);
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;
    use proptest::prelude::*;

    const VIEW: View = View {
        focus: Vec2::new(60.0, 60.0),
        turn: 0.0,
        pitch: 0.5,
        distance: 10.0,
    };

    fn pan(turn: f32, x: f32, y: f32) -> Vec2 {
        let view = View { turn, ..VIEW };
        let pan = Vec2::new(x, y);
        let moved = view.moved(Movement { pan, ..default() });
        moved.focus - view.focus
    }

    #[test]
    fn panning_follows_the_screen() {
        assert!(pan(0.0, 1.0, 0.0).abs_diff_eq(Vec2::new(10.0, 0.0), 0.001));
        assert!(pan(0.0, 0.0, 1.0).abs_diff_eq(Vec2::new(0.0, -10.0), 0.001));
    }

    #[test]
    fn panning_follows_the_camera_after_a_turn() {
        for turn in [0.0, 1.0, FRAC_PI_2, 4.0] {
            let camera = View { turn, ..VIEW }.transform(&Island::new(1));
            let right = camera.right().xz();
            let forward = camera.forward().xz().normalize();
            assert!(pan(turn, 1.0, 0.0).abs_diff_eq(right * 10.0, 0.01));
            assert!(pan(turn, 0.0, 1.0).abs_diff_eq(forward * 10.0, 0.01));
        }
    }

    #[test]
    fn keys_move_turn_and_zoom() {
        let press = |key| {
            let mut keys = ButtonInput::default();
            keys.press(key);
            from_keys(&keys, &ButtonInput::default(), 1.0)
        };
        let typed = |letter: &str| {
            let mut letters = ButtonInput::default();
            letters.press(Key::Character(letter.into()));
            from_keys(&ButtonInput::default(), &letters, 1.0)
        };
        assert!(press(KeyCode::KeyD).pan.x > 0.0);
        assert!(press(KeyCode::ArrowLeft).pan.x < 0.0);
        assert!(press(KeyCode::KeyW).pan.y > 0.0);
        assert!(press(KeyCode::ArrowDown).pan.y < 0.0);
        assert!(press(KeyCode::KeyQ).turn > 0.0);
        assert!(press(KeyCode::KeyE).turn < 0.0);
        assert!(typed("+").zoom > 0.0);
        assert!(typed("-").zoom < 0.0);
        assert!(press(KeyCode::KeyR).pitch > 0.0);
        assert!(press(KeyCode::KeyF).pitch < 0.0);
        assert_eq!(press(KeyCode::KeyX), Movement::default());
    }

    #[test]
    fn broken_pinches_are_ignored() {
        let pinches = [0.5, f32::NAN, 0.25].map(PinchGesture);
        assert_eq!(pinch(pinches.iter()), 0.75);
    }

    fn movement() -> impl Strategy<Value = Movement> {
        let range = || -3f32..3.0;
        (range(), range(), range(), range(), range()).prop_map(|(x, y, turn, pitch, zoom)| {
            Movement {
                pan: Vec2::new(x, y),
                turn,
                pitch,
                zoom,
            }
        })
    }

    proptest! {
        #[test]
        fn the_camera_stays_above_the_island(
            seed in 0u64..20,
            movements in prop::collection::vec(movement(), 0..20),
        ) {
            let island = Island::new(seed);
            let map = Rect::new(0.0, 0.0, Island::SIZE as f32, Island::SIZE as f32);
            let view = movements.into_iter().fold(VIEW, View::moved);
            prop_assert!(map.contains(view.focus));
            prop_assert!((NEAREST..=FARTHEST).contains(&view.distance));
            let camera = view.transform(&island);
            let eye = camera.translation;
            prop_assert!(eye.is_finite() && camera.rotation.is_finite());
            prop_assert!(eye.y >= island.height(eye.x, eye.z).max(0.0) + 1.9);
        }
    }
}
