//! Starts the real game. These tests open a window, so they only run with `--ignored`.
use std::{fs, process::Command};

fn shows_the_island(quality: &str) {
    let folder = tempfile::tempdir().unwrap();
    let picture = folder.path().join("island.png");
    let status = Command::new(env!("CARGO_BIN_EXE_island-resort"))
        .args(["--graphics", quality, "--size", "800x500", "--screenshot"])
        .arg(&picture)
        .status()
        .unwrap();
    assert!(status.success());
    // A picture of one color is only a few kilobytes big.
    let size = fs::metadata(&picture).unwrap().len();
    assert!(size > 200_000, "the picture has only {size} bytes");
}

#[test]
#[ignore = "opens a window"]
fn shows_the_island_with_low_graphics() {
    shows_the_island("low");
}

#[test]
#[ignore = "opens a window"]
fn shows_the_island_with_high_graphics() {
    shows_the_island("high");
}
