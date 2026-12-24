//! Screenshots, measurements and a pressed key for developers. The game quits after a screenshot
//! or measurement.
use std::{fs, path::PathBuf, time::Duration};

use bevy::{
    input::InputSystems,
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk},
    time::common_conditions::{once_after_real_delay, repeating_after_real_delay},
    window::PrimaryWindow,
    winit::WinitSettings,
};

use crate::graphics::Quality;

/// Shaders are built while the first frames are drawn, and again after switching the graphics.
const WARM_UP: Duration = Duration::from_secs(4);
const MEASURE: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
pub enum Capture {
    Screenshot(PathBuf),
    Benchmark,
}

pub fn plugin(capture: Option<Capture>, switch_graphics: bool) -> impl Plugin {
    move |app: &mut App| {
        if switch_graphics {
            app.add_systems(
                PreUpdate,
                (|mut keys: ResMut<ButtonInput<KeyCode>>| keys.press(KeyCode::KeyG))
                    .after(InputSystems)
                    .run_if(once_after_real_delay(WARM_UP)),
            );
        }
        // Otherwise the game slows down while another window has the focus.
        if capture.is_some() {
            app.insert_resource(WinitSettings::continuous());
        }
        match capture.clone() {
            None => {}
            Some(Capture::Screenshot(path)) => {
                app.add_systems(
                    Update,
                    take_screenshot(path).run_if(once_after_real_delay(WARM_UP * 2)),
                );
            }
            Some(Capture::Benchmark) => {
                app.add_systems(Update, measure.run_if(repeating_after_real_delay(WARM_UP)));
            }
        }
    }
}

fn take_screenshot(path: PathBuf) -> impl Fn(Commands) {
    move |mut commands| {
        let path = path.clone();
        commands.spawn(Screenshot::primary_window()).observe(
            move |captured: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                let changed = || fs::metadata(&path).and_then(|file| file.modified()).ok();
                let before = changed();
                // It only logs when it fails.
                save_to_disk(path.clone())(captured);
                exit.write(if changed() == before {
                    AppExit::error()
                } else {
                    AppExit::Success
                });
            },
        );
    }
}

fn measure(
    time: Res<Time<Real>>,
    mut frames: Local<Vec<Duration>>,
    quality: Res<Quality>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    frames.push(time.delta());
    if time.elapsed() >= WARM_UP + MEASURE {
        let (average, slowest) = rates(&mut frames);
        // scripts/speed.sh reads this line.
        println!(
            "{:?} graphics, window of {}x{} pixels: {average:.0} fps on average, {slowest:.0} fps in the slowest 1% of frames",
            *quality,
            window.physical_width(),
            window.physical_height(),
        );
        exit.write(AppExit::Success);
    }
}

/// Frames per second on average and in the slowest hundredth of the frames
fn rates(frames: &mut [Duration]) -> (f32, f32) {
    let rate =
        |frames: &[Duration]| frames.len() as f32 / frames.iter().sum::<Duration>().as_secs_f32();
    frames.sort_unstable();
    let slowest = frames.len().div_ceil(100);
    (rate(frames), rate(&frames[frames.len() - slowest..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slowest_frames_count_on_their_own() {
        let mut frames = vec![Duration::from_millis(10); 198];
        frames.insert(50, Duration::from_millis(40));
        frames.insert(90, Duration::from_millis(60));
        let (average, slowest) = rates(&mut frames);
        assert!((average - 200.0 / 2.08).abs() < 0.1);
        assert!((slowest - 20.0).abs() < 0.1);
    }
}
