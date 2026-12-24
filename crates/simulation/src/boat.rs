//! The timetable of the boat that brings guests and takes them home
use crate::{STEPS_PER_SECOND, noise::ease};

const SAIL: u32 = 6 * STEPS_PER_SECOND;
const STOP: u32 = 6 * STEPS_PER_SECOND;
/// The boat comes back after this many steps.
const ROUND: u32 = 20 * STEPS_PER_SECOND;
/// Steps between two guests who get off
const GET_OFF: u32 = STEPS_PER_SECOND / 4;
/// Where the boat disappears, measured from the pier
const HORIZON: f32 = 90.0;

/// How far the boat is from the pier. It waits out of sight between two rounds.
pub fn distance(step: u32) -> f32 {
    let time = step % ROUND;
    let sailed = |steps: u32| steps as f32 / SAIL as f32;
    if time < SAIL {
        // Fast at the horizon and slow at the pier
        HORIZON * (1.0 - ease(0.5 + sailed(time) / 2.0)) * 2.0
    } else {
        HORIZON * ease(sailed(time.saturating_sub(SAIL + STOP)) / 2.0).min(0.5) * 2.0
    }
}

pub fn is_at_the_pier(step: u32) -> bool {
    (SAIL..SAIL + STOP).contains(&(step % ROUND))
}

/// Whether a guest can get off in this step
pub fn lets_a_guest_off(step: u32) -> bool {
    is_at_the_pier(step) && step.is_multiple_of(GET_OFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boat_comes_stops_and_leaves() {
        let second = |second| distance(second * STEPS_PER_SECOND);
        assert_eq!(second(0), HORIZON);
        assert!((second(3) - 28.125).abs() < 0.001);
        assert_eq!(second(6), 0.0);
        assert_eq!(second(12), 0.0);
        assert!((second(15) - 28.125).abs() < 0.001);
        assert_eq!(second(18), HORIZON);
        assert_eq!(second(19), HORIZON);
        assert_eq!(second(20), HORIZON);
    }

    #[test]
    fn the_boat_never_jumps() {
        for step in 0..ROUND {
            assert!((distance(step + 1) - distance(step)).abs() < 1.2);
        }
    }

    #[test]
    fn guests_get_off_one_by_one_while_the_boat_stops() {
        let steps: Vec<_> = (0..ROUND).filter(|step| lets_a_guest_off(*step)).collect();
        assert_eq!(steps.len(), 24);
        assert_eq!(steps[0], SAIL);
        assert_eq!(steps[1], SAIL + GET_OFF);
        assert!(is_at_the_pier(ROUND + SAIL));
        assert!(!is_at_the_pier(SAIL - 1));
        assert!(!is_at_the_pier(SAIL + STOP));
    }
}
