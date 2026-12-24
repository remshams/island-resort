//! Starts the real game. This test opens windows, so it only runs with `--ignored`.
use std::{fs, process::Command};

use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, Image, ImageSampler, ImageType},
};

/// The PNG file that the game saves when it starts with these options
fn screenshot(options: &[&str]) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let picture = folder.path().join("island.png");
    let status = Command::new(env!("CARGO_BIN_EXE_island-resort"))
        .args(["--size", "800x500", "--screenshot"])
        .arg(&picture)
        .args(options)
        .status()
        .unwrap();
    assert!(status.success());
    let png = fs::read(&picture).unwrap();
    // A picture of one color is only a few kilobytes big. On macOS, a window that another one
    // covers has no picture at all.
    let size = png.len();
    assert!(
        size > 200_000,
        "{options:?}: the picture has only {size} bytes"
    );
    png
}

/// The average difference between two pictures, where 255 is black against white
fn difference(one: &[u8], other: &[u8]) -> f32 {
    let [one, other] = [one, other].map(|png| {
        Image::from_buffer(
            png,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .unwrap()
        .data
        .unwrap()
    });
    assert_eq!(one.len(), other.len());
    let sum: u64 = one
        .iter()
        .zip(&other)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / one.len() as f32
}

#[test]
#[ignore = "opens windows"]
fn shows_the_island_from_the_start_and_after_switching_the_graphics() {
    for (before, after) in [("low", "high"), ("high", "low")] {
        let expected = screenshot(&["--graphics", after]);
        let switched = screenshot(&["--graphics", before, "--switch-graphics"]);
        let difference = difference(&expected, &switched);
        // Waves cause less than 0.5, and pictures with Low and High differ by more than 3.
        assert!(
            difference < 1.5,
            "{before} to {after} differs by {difference}"
        );
    }
}
