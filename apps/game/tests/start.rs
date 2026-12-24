//! Plays the real game. These tests open a window, so they only run with `--ignored`.
use std::{fs, process::Command};

fn shows_the_island(quality: &str) {
    let folder = tempfile::tempdir().unwrap();
    let picture = folder.path().join("island.png");
    let status = Command::new(env!("CARGO_BIN_EXE_island-resort"))
        .args(["--graphics", quality, "--size", "800x500", "--full-resort"])
        .arg("--screenshot")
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

#[test]
#[ignore = "opens a window"]
fn a_click_on_the_beach_builds_a_bungalow() {
    // Space stops the time, so that no guest changes the numbers.
    let script = "wait 2; report; key enter; key space; key 1; move 412 275; wait 0.5; report; \
                  click; wait 0.5; report; key escape; key escape; wait 0.5; report";
    let output = Command::new(env!("CARGO_BIN_EXE_island-resort"))
        .args(["--graphics", "low", "--size", "800x500", "--script", script])
        .output()
        .unwrap();
    assert!(output.status.success());
    let reports = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        reports.lines().collect::<Vec<_>>(),
        [
            "Start: 0 buildings, 0 guests, $2500",
            "Playing: 0 buildings, 0 guests, $2500",
            "Playing: 1 buildings, 0 guests, $2000",
            "Paused: 1 buildings, 0 guests, $2000",
        ]
    );
}
