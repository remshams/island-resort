//! Plays the game with a list of commands instead of a person, for tests and videos
//!
//! The commands become the same messages as a real mouse and keyboard send, so everything
//! after them is the real game.
use std::{fs, path::PathBuf, time::Duration};

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::MouseButtonInput,
    },
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    window::{CursorMoved, PrimaryWindow, WindowEvent},
};

use crate::resort::{CurrentResort, Screen};

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Wait(Duration),
    /// To a place in the window
    Move(Vec2),
    Button(ButtonState),
    Key(KeyCode, ButtonState),
    Screenshot(PathBuf),
    /// Prints the state of the resort.
    Report,
}

/// Reads commands such as "wait 2; key enter; move 640 400; click; report".
pub fn parse(text: &str) -> Result<Vec<Command>, String> {
    let lines = text.split([';', '\n']).map(str::trim);
    let commands: Result<Vec<_>, _> = lines
        .filter(|line| !line.is_empty())
        .map(|line| commands(line).ok_or_else(|| format!("unknown command {line}")))
        .collect();
    Ok(commands?.concat())
}

fn commands(line: &str) -> Option<Vec<Command>> {
    use ButtonState::{Pressed, Released};
    let words: Vec<_> = line.split_whitespace().collect();
    let command = match words[..] {
        ["wait", seconds] => {
            Command::Wait(Duration::try_from_secs_f32(seconds.parse().ok()?).ok()?)
        }
        ["move", x, y] => Command::Move(Vec2::new(x.parse().ok()?, y.parse().ok()?)),
        ["press"] => Command::Button(Pressed),
        ["release"] => Command::Button(Released),
        ["click"] => return Some([Pressed, Released].map(Command::Button).into()),
        ["key", name] => {
            let key = key(name)?;
            return Some(
                [Pressed, Released]
                    .map(|state| Command::Key(key, state))
                    .into(),
            );
        }
        ["screenshot", file] => Command::Screenshot(file.into()),
        ["report"] => Command::Report,
        _ => return None,
    };
    Some(vec![command])
}

fn key(name: &str) -> Option<KeyCode> {
    Some(match name {
        "1" => KeyCode::Digit1,
        "2" => KeyCode::Digit2,
        "3" => KeyCode::Digit3,
        "x" => KeyCode::KeyX,
        "t" => KeyCode::KeyT,
        "space" => KeyCode::Space,
        "enter" => KeyCode::Enter,
        "escape" => KeyCode::Escape,
        _ => return None,
    })
}

pub fn plugin(commands: Vec<Command>) -> impl Plugin {
    move |app: &mut App| {
        app.add_systems(
            PreUpdate,
            play(commands.clone()).before(bevy::input::InputSystems),
        );
    }
}

/// Plays one command in each frame and quits after the last one.
fn play(commands: Vec<Command>) -> impl FnMut(Hands, Res<Time<Real>>, MessageWriter<AppExit>) {
    let mut commands = commands.into_iter();
    let mut resume_at = Duration::ZERO;
    move |mut hands, time, mut exit| {
        if time.elapsed() < resume_at {
            return;
        }
        match commands.next() {
            Some(Command::Wait(duration)) => resume_at = time.elapsed() + duration,
            Some(command) => hands.follow(command),
            None if hands.is_done() => {
                exit.write(AppExit::Success);
            }
            None => {}
        }
    }
}

/// Everything a command can touch
#[derive(bevy::ecs::system::SystemParam)]
struct Hands<'w, 's> {
    window: Single<'w, 's, Entity, With<PrimaryWindow>>,
    events: MessageWriter<'w, WindowEvent>,
    buttons: MessageWriter<'w, MouseButtonInput>,
    keys: MessageWriter<'w, KeyboardInput>,
    commands: Commands<'w, 's>,
    screenshots: Query<'w, 's, (), With<Screenshot>>,
    resort: Res<'w, CurrentResort>,
    screen: Res<'w, State<Screen>>,
}

impl Hands<'_, '_> {
    fn follow(&mut self, command: Command) {
        match command {
            Command::Move(position) => {
                self.events.write(
                    CursorMoved {
                        window: *self.window,
                        position,
                        delta: None,
                    }
                    .into(),
                );
            }
            Command::Button(state) => self.button(state),
            Command::Key(key, state) => self.key(key, state),
            Command::Screenshot(path) => {
                self.commands
                    .spawn(Screenshot::primary_window())
                    .observe(save(path));
            }
            Command::Report => println!(
                "{:?}: {} buildings, {} guests, ${}",
                self.screen.get(),
                self.resort.buildings().len(),
                self.resort.guests().len(),
                self.resort.money(),
            ),
            Command::Wait(_) => {}
        }
    }

    fn button(&mut self, state: ButtonState) {
        let input = MouseButtonInput {
            button: MouseButton::Left,
            state,
            window: *self.window,
        };
        self.buttons.write(input);
        self.events.write(input.into());
    }

    fn key(&mut self, key_code: KeyCode, state: ButtonState) {
        self.keys.write(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state,
            text: None,
            repeat: false,
            window: *self.window,
        });
    }

    /// Whether all screenshots are saved
    fn is_done(&self) -> bool {
        self.screenshots.is_empty()
    }
}

/// Saves a screenshot. The game quits with an error when that fails.
fn save(path: PathBuf) -> impl FnMut(On<ScreenshotCaptured>, MessageWriter<AppExit>) {
    move |captured, mut exit| {
        let changed = || fs::metadata(&path).and_then(|file| file.modified()).ok();
        let before = changed();
        // It only logs when it fails.
        save_to_disk(path.clone())(captured);
        if changed() == before {
            exit.write(AppExit::error());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_is_a_list_of_commands() {
        let script = "wait 1.5; move 640 400; click\nkey enter; screenshot a.png; report;";
        assert_eq!(
            parse(script),
            Ok(vec![
                Command::Wait(Duration::from_millis(1500)),
                Command::Move(Vec2::new(640.0, 400.0)),
                Command::Button(ButtonState::Pressed),
                Command::Button(ButtonState::Released),
                Command::Key(KeyCode::Enter, ButtonState::Pressed),
                Command::Key(KeyCode::Enter, ButtonState::Released),
                Command::Screenshot("a.png".into()),
                Command::Report,
            ])
        );
        for mistake in ["jump", "wait", "wait -1", "move 1", "key q"] {
            assert_eq!(parse(mistake), Err(format!("unknown command {mistake}")));
        }
    }
}
