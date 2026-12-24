//! Screenshots and measurements for developers. The game quits after either.
use std::{path::PathBuf, time::Duration};

use bevy::{
    prelude::*, time::common_conditions::repeating_after_real_delay, window::PrimaryWindow,
    winit::WinitSettings,
};

use crate::{
    graphics::Quality,
    script::{self, Command},
};

/// Shaders are built while the first frames are drawn.
const WARM_UP: Duration = Duration::from_secs(4);
const MEASURE: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq)]
pub enum Capture {
    Screenshot(PathBuf),
    Benchmark,
    Script(Vec<Command>),
}

pub fn plugin(capture: Option<Capture>) -> impl Plugin {
    move |app: &mut App| {
        // Otherwise the game slows down while another window has the focus.
        if capture.is_some() {
            app.insert_resource(WinitSettings::continuous());
        }
        match capture.clone() {
            None => {}
            Some(Capture::Screenshot(path)) => {
                app.add_plugins(script::plugin(vec![
                    Command::Wait(WARM_UP),
                    Command::Screenshot(path),
                ]));
            }
            Some(Capture::Benchmark) => {
                app.add_systems(Update, measure.run_if(repeating_after_real_delay(WARM_UP)));
            }
            Some(Capture::Script(commands)) => {
                app.add_plugins(script::plugin(commands));
            }
        }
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
