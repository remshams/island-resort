//! The camera, which circles around a place on the island
use bevy::{
    input::{
        ButtonState,
        gestures::PinchGesture,
        keyboard::{Key, KeyboardInput},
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
    mut typed: MessageReader<KeyboardInput>,
    mut zoom_key: Local<Option<ZoomKey>>,
) {
    let mut movement = from_keys(&keys, time.delta_secs());
    if let Some(pressed) = typed.read().filter_map(ZoomKey::typed).last() {
        *zoom_key = Some(pressed);
    }
    *zoom_key = zoom_key.filter(|key| keys.pressed(key.place));
    movement.zoom = zoom_key.map_or(0.0, |key| key.speed) * time.delta_secs();
    views.target = views.target.moved(movement);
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
        movement.pan = drag(motion.delta, window.height(), views.target.pitch);
    }
    let scrolled = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y * 0.12,
        MouseScrollUnit::Pixel => scroll.delta.y * 0.004,
    };
    movement.zoom = scrolled + pinch(pinches.read()) * 1.5;
    views.target = views.target.moved(movement);
}

/// Moves the ground in the middle of the screen as far as the mouse, or further where a hill
/// lifts the camera.
fn drag(mouse: Vec2, window_height: f32, pitch: f32) -> Vec2 {
    let pan = mouse * VISIBLE_HEIGHT / window_height.max(1.0);
    // The lower the camera, the more ground fits into the same height on the screen.
    Vec2::new(-pan.x, pan.y / pitch.sin())
}

/// macOS sometimes reports a pinch that is not a number.
fn pinch<'a>(pinches: impl Iterator<Item = &'a PinchGesture>) -> f32 {
    pinches
        .map(|pinch| pinch.0)
        .filter(|by| by.is_finite())
        .sum()
}

/// The key that typed "+" or "-", which is in other places on other keyboards
///
/// It remembers the place and not the character, because letting go of Shift first changes the
/// character of a held key.
#[derive(Clone, Copy)]
struct ZoomKey {
    place: KeyCode,
    speed: f32,
}

impl ZoomKey {
    fn typed(input: &KeyboardInput) -> Option<Self> {
        let Key::Character(typed) = &input.logical_key else {
            return None;
        };
        let speed = match typed.as_str() {
            "+" | "=" => 1.5,
            "-" => -1.5,
            _ => return None,
        };
        (input.state == ButtonState::Pressed).then_some(Self {
            place: input.key_code,
            speed,
        })
    }
}

fn from_keys(keys: &ButtonInput<KeyCode>, seconds: f32) -> Movement {
    use KeyCode::*;
    let axis = |less: [KeyCode; 2], more: [KeyCode; 2]| {
        f32::from(keys.any_pressed(more)) - f32::from(keys.any_pressed(less))
    };
    let pan = Vec2::new(
        axis([KeyA, ArrowLeft], [KeyD, ArrowRight]),
        axis([KeyS, ArrowDown], [KeyW, ArrowUp]),
    );
    Movement {
        pan: pan.normalize_or_zero() * 0.8 * seconds,
        turn: axis([KeyE; 2], [KeyQ; 2]) * 1.6 * seconds,
        pitch: axis([KeyF; 2], [KeyR; 2]) * seconds,
        zoom: 0.0,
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
    use bevy::input::{
        mouse::{MouseButtonInput, MouseMotion, MouseWheel},
        touch::TouchPhase,
    };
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
    fn keys_move_turn_and_tilt() {
        let press = |key| {
            let mut keys = ButtonInput::default();
            keys.press(key);
            from_keys(&keys, 1.0)
        };
        assert!(press(KeyCode::KeyD).pan.x > 0.0);
        assert!(press(KeyCode::ArrowLeft).pan.x < 0.0);
        assert!(press(KeyCode::KeyW).pan.y > 0.0);
        assert!(press(KeyCode::ArrowDown).pan.y < 0.0);
        assert!(press(KeyCode::KeyQ).turn > 0.0);
        assert!(press(KeyCode::KeyE).turn < 0.0);
        assert!(press(KeyCode::KeyR).pitch > 0.0);
        assert!(press(KeyCode::KeyF).pitch < 0.0);
        assert_eq!(press(KeyCode::KeyX), Movement::default());
    }

    /// Reads the input as the game does, but opens no window.
    fn app() -> App {
        let view = View {
            distance: 88.0,
            ..VIEW
        };
        let mut app = App::new();
        app.add_plugins(bevy::input::InputPlugin)
            .init_resource::<Time>()
            .insert_resource(CameraViews {
                current: view,
                target: view,
            })
            .add_systems(Update, (steer_with_keys, steer_with_mouse).chain());
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app
    }

    fn type_key(letter: &str, state: ButtonState) -> KeyboardInput {
        KeyboardInput {
            key_code: KeyCode::BracketRight,
            logical_key: Key::Character(letter.into()),
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }

    #[test]
    fn typing_plus_and_minus_zooms() {
        let speed =
            |letter| ZoomKey::typed(&type_key(letter, ButtonState::Pressed)).map(|key| key.speed);
        assert_eq!(speed("+"), Some(1.5));
        assert_eq!(speed("="), Some(1.5));
        assert_eq!(speed("-"), Some(-1.5));
        assert_eq!(speed("x"), None);
        assert!(ZoomKey::typed(&type_key("+", ButtonState::Released)).is_none());
    }

    #[test]
    fn zoom_lasts_until_the_key_is_let_go() {
        let mut app = app();
        let mut distance_after = |input: Option<KeyboardInput>| {
            if let Some(input) = input {
                app.world_mut().write_message(input);
            }
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(100));
            app.update();
            app.world().resource::<CameraViews>().target.distance
        };
        let start = distance_after(None);
        let pressed = distance_after(Some(type_key("+", ButtonState::Pressed)));
        let held = distance_after(None);
        // Without Shift, the same key types another character.
        let released = distance_after(Some(type_key("]", ButtonState::Released)));
        assert!(pressed < start);
        assert!(held < pressed);
        assert_eq!(released, held);
        assert_eq!(distance_after(None), held);
    }

    /// Where the camera goes after one frame with this input
    fn after(input: impl FnOnce(&mut World)) -> View {
        let mut app = app();
        input(app.world_mut());
        app.update();
        app.world().resource::<CameraViews>().target
    }

    /// Moves the mouse to the right and down.
    fn after_dragging_with(buttons: &[MouseButton]) -> View {
        after(|world| {
            world.write_message_batch(buttons.iter().map(|button| MouseButtonInput {
                button: *button,
                state: ButtonState::Pressed,
                window: Entity::PLACEHOLDER,
            }));
            let delta = Vec2::new(20.0, 10.0);
            world.write_message(MouseMotion { delta });
        })
    }

    #[test]
    fn the_right_button_turns_and_tilts() {
        let start = after(|_| {});
        let turned = after_dragging_with(&[MouseButton::Right]);
        assert!(turned.turn < start.turn);
        assert!(turned.pitch > start.pitch);
        assert_eq!(turned.focus, start.focus);
        // It wins over the other buttons.
        assert_eq!(
            after_dragging_with(&[MouseButton::Left, MouseButton::Right]),
            turned
        );
    }

    #[test]
    fn the_other_buttons_drag_the_ground() {
        let start = after(|_| {});
        for button in [MouseButton::Left, MouseButton::Middle] {
            let dragged = after_dragging_with(&[button]);
            assert!(dragged.focus.x < start.focus.x);
            assert!(dragged.focus.y < start.focus.y);
            assert_eq!((dragged.turn, dragged.pitch), (start.turn, start.pitch));
        }
        assert_eq!(after_dragging_with(&[]), start);
    }

    #[test]
    fn scrolling_and_pinching_zoom() {
        let scroll = |unit, y| {
            let wheel = MouseWheel {
                unit,
                x: 0.0,
                y,
                window: Entity::PLACEHOLDER,
                phase: TouchPhase::Moved,
            };
            after(|world| {
                world.write_message(wheel);
            })
            .distance
        };
        let start = after(|_| {}).distance;
        let line = scroll(MouseScrollUnit::Line, 1.0);
        // A trackpad scrolls by pixels, and a pixel is much less than a line.
        let pixel = scroll(MouseScrollUnit::Pixel, 1.0);
        assert!(line < pixel && pixel < start);
        assert!(scroll(MouseScrollUnit::Line, -1.0) > start);
        let pinched = after(|world| {
            world.write_message(PinchGesture(0.1));
        });
        assert!(pinched.distance < start);
    }

    #[test]
    fn dragging_moves_the_ground_as_far_as_the_mouse() {
        let mouse = Vec2::new(100.0, 100.0);
        let from_above = drag(mouse, 830.0, FRAC_PI_2);
        assert!(from_above.abs_diff_eq(Vec2::new(-0.1, 0.1), 0.001));
        // Half of the height is visible at an angle of 30 degrees.
        let at_an_angle = drag(mouse, 830.0, 30f32.to_radians());
        assert!(at_an_angle.abs_diff_eq(Vec2::new(-0.1, 0.2), 0.001));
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
