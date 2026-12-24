//! Random numbers that depend only on a seed and a place, so a seed always gives the same island.
//! The code uses only basic arithmetic, which gives the same result on every computer.

/// Mixes the seed and the coordinates into 64 random-looking bits (the SplitMix64 finalizer).
fn hash(seed: u64, x: i32, z: i32) -> u64 {
    let place = (u64::from(x.cast_unsigned()) << 32) | u64::from(z.cast_unsigned());
    let mut bits = seed ^ place.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    bits ^ (bits >> 31)
}

/// A random number from 0 up to, but not including, 1
pub fn random(seed: u64, x: i32, z: i32) -> f32 {
    // An f32 holds 24 bits exactly.
    (hash(seed, x, z) >> 40) as f32 / (1u32 << 24) as f32
}

/// Smooth hills and valleys from 0 to 1, about `size` units wide
pub fn smooth(seed: u64, x: f32, z: f32, size: f32) -> f32 {
    let (x, z) = (x / size, z / size);
    let (left, top) = (x.floor(), z.floor());
    let (column, row) = (left as i32, top as i32);
    let across = ease(x - left);
    let upper = mix(
        random(seed, column, row),
        random(seed, column + 1, row),
        across,
    );
    let lower = mix(
        random(seed, column, row + 1),
        random(seed, column + 1, row + 1),
        across,
    );
    mix(upper, lower, ease(z - top))
}

pub fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

/// Goes from 0 to 1 with a gentle start and end. Values outside stay at 0 or 1.
pub fn ease(amount: f32) -> f32 {
    let amount = amount.clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn neighbors_and_seeds_differ() {
        assert_ne!(random(1, 0, 0), random(1, 1, 0));
        assert_ne!(random(1, 0, 0), random(1, 0, 1));
        assert_ne!(random(1, 1, 0), random(1, 0, 1));
        assert_ne!(random(1, 0, 0), random(2, 0, 0));
    }

    /// An island uses only the upper bits, so pinning an island does not pin the lower ones.
    #[test]
    fn hash_stays_the_same() {
        assert_eq!(hash(7, 1, 2), 9_666_382_561_351_213_437);
    }

    proptest! {
        #[test]
        fn random_numbers_stay_in_range(seed: u64, x: i32, z: i32) {
            prop_assert!((0.0..1.0).contains(&random(seed, x, z)));
        }

        #[test]
        fn hills_have_no_steps(seed: u64, x in -500f32..500.0, z in -500f32..500.0) {
            let here = smooth(seed, x, z, 10.0);
            prop_assert!((0.0..=1.0).contains(&here));
            prop_assert!((smooth(seed, x + 0.01, z, 10.0) - here).abs() < 0.01);
            prop_assert!((smooth(seed, x, z + 0.01, 10.0) - here).abs() < 0.01);
        }
    }
}
