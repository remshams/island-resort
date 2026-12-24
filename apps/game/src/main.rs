//! Shows the island and lets the player look around.
mod camera;
mod capture;
mod graphics;
mod hud;
mod island;
mod options;
mod scenery;

use bevy::{prelude::*, window::PresentMode};

use capture::Capture;
use options::Options;

fn main() -> AppExit {
    if std::env::args().any(|argument| argument == "--help") {
        println!("{}", options::USAGE);
        return AppExit::Success;
    }
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(problem) => {
            eprintln!("{problem}\n\n{}", options::USAGE);
            return AppExit::from_code(2);
        }
    };
    let window = Window {
        title: "Island Resort".into(),
        resolution: options.size.into(),
        // Screenshots and measurements need the exact size, but tiling desktops resize windows.
        resizable: options.capture.is_none(),
        // A benchmark measures how fast the game could be, not how fast the screen is.
        present_mode: if options.capture == Some(Capture::Benchmark) {
            PresentMode::AutoNoVsync
        } else {
            PresentMode::AutoVsync
        },
        ..default()
    };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(window),
            ..default()
        }))
        .add_plugins((
            island::plugin(options.seed),
            scenery::plugin,
            camera::plugin,
            graphics::plugin(options.quality, options.capture.is_none()),
            hud::plugin,
            capture::plugin(options.capture),
        ))
        .run()
}
