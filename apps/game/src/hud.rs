//! The text on top of the island
use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    time::common_conditions::on_timer,
};
use std::time::Duration;

use crate::graphics::{Quality, Sharpness};

const HELP: &str = "Move: WASD or drag    Turn and tilt: Q, E, R, F or right drag    Zoom: wheel or pinch    Graphics: G";

#[derive(Component)]
struct Status;

pub fn plugin(app: &mut App) {
    app.add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_systems(Startup, spawn)
        .add_systems(
            Update,
            update
                .run_if(on_timer(Duration::from_millis(250)).or_else(resource_changed::<Quality>)),
        );
}

fn spawn(mut commands: Commands) {
    let line = |text: &str, top, bottom| {
        (
            Text::new(text),
            TextFont::from_font_size(15.0),
            TextShadow {
                offset: Vec2::splat(1.0),
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                left: px(14),
                top,
                bottom,
                ..default()
            },
        )
    };
    commands.spawn((Status, line("", px(10), auto())));
    commands.spawn(line(HELP, auto(), px(10)));
}

fn update(
    mut text: Single<&mut Text, With<Status>>,
    quality: Res<Quality>,
    sharpness: Res<Sharpness>,
    diagnostics: Res<DiagnosticsStore>,
) {
    let rate = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|fps| fps.smoothed())
        .unwrap_or_default();
    text.0 = format!("{rate:.0} fps    {:?} graphics", *quality);
    if sharpness.0 < 1.0 {
        text.0 += &format!(", {:.0}% sharp", sharpness.0 * 100.0);
    }
}
