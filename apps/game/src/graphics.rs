//! How much work the graphics card gets
use bevy::{
    anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing},
    camera::{Exposure, Hdr, RenderTarget},
    core_pipeline::{
        prepass::{DepthPrepass, MotionVectorPrepass},
        tonemapping::Tonemapping,
    },
    light::{AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    pbr::AtmosphereSettings,
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        camera::{MipBias, TemporalJitter},
        render_resource::{Extent3d, TextureFormat},
        renderer::RenderAdapterInfo,
    },
    window::{Monitor, OnMonitor, PrimaryWindow},
};

use wgpu_types::DeviceType;

use crate::{camera::IslandCamera, scenery::Sun};

/// Low draws at most this many rows of pixels and enlarges the picture to the window.
const MOST_ROWS_ON_LOW: f32 = 1080.0;

/// Seconds until High tries to draw more pixels again. Each failed attempt doubles them,
/// because it costs a slow computer some frames.
const SHORTEST_WAIT: f32 = 10.0;
const LONGEST_WAIT: f32 = 300.0;

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    High,
}

impl Quality {
    fn other(self) -> Self {
        match self {
            Self::Low => Self::High,
            Self::High => Self::Low,
        }
    }

    /// Graphics cards with their own memory can handle high quality.
    fn suited_to(device: DeviceType) -> Self {
        match device {
            DeviceType::DiscreteGpu => Self::High,
            _ => Self::Low,
        }
    }

    fn picture_size(self, window: UVec2, sharpness: f32) -> UVec2 {
        let scale = match self {
            Self::Low => low_scale(window),
            Self::High => sharpness,
        };
        (window.as_vec2() * scale)
            .round()
            .as_uvec2()
            .max(UVec2::ONE)
    }
}

fn low_scale(window: UVec2) -> f32 {
    (MOST_ROWS_ON_LOW / window.y as f32).min(1.0)
}

/// How many of the window's rows High draws on this computer, 1 for all of them
#[derive(Resource)]
pub struct Sharpness(pub f32);

/// Finds a sharpness that reaches the wanted frame rate.
struct Pace {
    /// Seconds that each frame of the current measurement took
    frames: Vec<f32>,
    /// Seconds since the sharpness changed
    steady: f32,
    /// How many of them it takes to try a higher sharpness
    wait: f32,
    /// The sharpness before the last attempt, until it worked or failed
    before: Option<f32>,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            // The first two seconds don't count, because shaders are built.
            steady: -2.0,
            wait: SHORTEST_WAIT,
            before: None,
        }
    }
}

impl Pace {
    /// Takes the time of one frame and gives the sharpness for the next one.
    fn next(&mut self, sharpness: f32, lowest: f32, frame: f32, wanted_rate: f32) -> f32 {
        self.steady += frame;
        if self.steady < 0.0 {
            return sharpness;
        }
        self.frames.push(frame);
        if self.frames.len() < 35 {
            return sharpness;
        }
        // The first frames may still have the sharpness from before a change, and one slow
        // frame says nothing about the graphics card.
        let mut frames = self.frames.split_off(5);
        self.frames.clear();
        frames.sort_unstable_by(f32::total_cmp);
        frames.pop();
        let speed = frames.len() as f32 / frames.iter().sum::<f32>() / wanted_rate;
        if speed < 0.95 {
            self.steady = 0.0;
            if let Some(before) = self.before.take() {
                self.wait = (self.wait * 2.0).min(LONGEST_WAIT);
                return before;
            }
            if sharpness > lowest {
                // Something changed, so earlier failures say nothing about the next attempt.
                self.wait = SHORTEST_WAIT;
            }
            // The time grows with the number of pixels, the square of the rows.
            return (sharpness * speed.sqrt() * 0.97).max(lowest);
        }
        if self.steady >= SHORTEST_WAIT && self.before.take().is_some() {
            // The last attempt worked.
            self.wait = SHORTEST_WAIT;
        }
        if sharpness < 1.0 && self.steady >= self.wait {
            // Another program may have caused the slow frames.
            self.steady = 0.0;
            self.before = Some(sharpness);
            return (sharpness * 1.25).min(1.0);
        }
        sharpness
    }
}

/// The picture of the island, which the window shows behind the text
#[derive(Resource)]
struct Picture(Handle<Image>);

/// `quality` is what the player asked for on the command line. Without `adapt`, High always
/// draws every pixel, so that measurements and screenshots can be compared.
pub fn plugin(quality: Option<Quality>, adapt: bool) -> impl Plugin {
    move |app: &mut App| {
        app.insert_resource(Sharpness(1.0))
            .add_systems(
                PreStartup,
                move |mut commands: Commands, adapter: Res<RenderAdapterInfo>| {
                    commands.insert_resource(
                        quality.unwrap_or_else(|| Quality::suited_to(adapter.device_type)),
                    );
                },
            )
            .add_systems(PostStartup, show_picture)
            .add_systems(
                Update,
                (
                    switch,
                    adapt_sharpness.run_if(move || adapt),
                    resize_picture,
                    apply_to_camera,
                    apply_to_sun,
                )
                    .chain(),
            );
    }
}

fn show_picture(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<IslandCamera>>,
) {
    let picture = images.add(Image::new_target_texture(
        1,
        1,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    commands.entity(*camera).insert((
        RenderTarget::from(picture.clone()),
        Hdr,
        Exposure { ev100: 13.2 },
        Tonemapping::AcesFitted,
        AtmosphereSettings::default(),
        // The sky module stops the filtering as soon as the light is there.
        AtmosphereEnvironmentMapLight::default(),
        Msaa::Off,
    ));
    commands.spawn((
        Camera2d,
        // After the island camera, so that the window shows the picture of this frame
        Camera {
            order: 1,
            ..default()
        },
        Msaa::Off,
        IsDefaultUiCamera,
    ));
    commands.spawn((
        ImageNode::new(picture.clone()),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        GlobalZIndex(-1),
    ));
    commands.insert_resource(Picture(picture));
}

fn switch(mut quality: ResMut<Quality>, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::KeyG) {
        *quality = quality.other();
    }
}

/// Draws fewer pixels on High while the computer can't reach 60 frames per second.
fn adapt_sharpness(
    time: Res<Time<Real>>,
    quality: Res<Quality>,
    window: Single<(&Window, Option<&OnMonitor>), With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    mut size: Local<UVec2>,
    mut pace: Local<Pace>,
    mut sharpness: ResMut<Sharpness>,
) {
    let (window, monitor) = *window;
    if quality.is_changed() || *size != window.physical_size() {
        *size = window.physical_size();
        *pace = Pace::default();
        sharpness.0 = 1.0;
    }
    if *quality == Quality::Low {
        return;
    }
    // Bevy slows the game down on purpose while another window has the focus.
    if !window.focused {
        pace.frames.clear();
        return;
    }
    // A slower screen shows fewer frames, however few pixels they have.
    let screen_rate = monitor
        .and_then(|on| monitors.get(on.0).ok()?.refresh_rate_millihertz)
        .filter(|&rate| rate > 0)
        .map_or(60.0, |rate| rate as f32 / 1000.0);
    sharpness.0 = pace.next(
        sharpness.0,
        low_scale(*size),
        time.delta_secs(),
        screen_rate.min(60.0),
    );
}

fn resize_picture(
    quality: Res<Quality>,
    sharpness: Res<Sharpness>,
    picture: Res<Picture>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
) {
    let size = quality.picture_size(window.physical_size(), sharpness.0);
    if let Some(mut image) = images.get_mut(&picture.0)
        && image.size() != size
    {
        image.resize(Extent3d {
            width: size.x,
            height: size.y,
            ..default()
        });
    }
}

fn apply_to_camera(
    mut commands: Commands,
    quality: Res<Quality>,
    camera: Single<Entity, With<IslandCamera>>,
) {
    if !quality.is_changed() {
        return;
    }
    let mut camera = commands.entity(*camera);
    match *quality {
        Quality::Low => camera
            .remove::<(TemporalAntiAliasing, Bloom)>()
            // Bevy adds these for the effects above, but does not take them away again.
            .remove::<(DepthPrepass, MotionVectorPrepass, TemporalJitter, MipBias)>()
            .insert(Fxaa::default()),
        Quality::High => camera
            .remove::<Fxaa>()
            .insert((TemporalAntiAliasing::default(), Bloom::NATURAL)),
    };
}

fn apply_to_sun(mut commands: Commands, quality: Res<Quality>, sun: Single<Entity, With<Sun>>) {
    if !quality.is_changed() {
        return;
    }
    let (size, num_cascades, maximum_distance) = match *quality {
        Quality::Low => (2048, 3, 180.0),
        Quality::High => (4096, 4, 260.0),
    };
    commands.insert_resource(DirectionalLightShadowMap { size });
    commands.entity(*sun).insert(
        CascadeShadowConfigBuilder {
            num_cascades,
            maximum_distance,
            first_cascade_far_bound: 45.0,
            ..default()
        }
        .build(),
    );
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn low_is_the_same_after_trying_high() {
        let mut app = App::new();
        app.insert_resource(Quality::Low)
            .add_systems(Update, apply_to_camera);
        // Hdr is always there, but Bloom would add it too.
        let camera = app.world_mut().spawn((IslandCamera, Hdr)).id();
        let mut components_with = |quality| {
            *app.world_mut().resource_mut::<Quality>() = quality;
            app.update();
            let components = app.world().inspect_entity(camera).unwrap();
            components.map(|(id, _)| id).collect::<HashSet<_>>()
        };
        let low = components_with(Quality::Low);
        assert_ne!(components_with(Quality::High), low);
        assert_eq!(components_with(Quality::Low), low);
    }

    #[test]
    fn only_separate_graphics_cards_start_with_high() {
        assert_eq!(Quality::suited_to(DeviceType::DiscreteGpu), Quality::High);
        assert_eq!(Quality::suited_to(DeviceType::IntegratedGpu), Quality::Low);
    }

    #[test]
    fn low_draws_fewer_pixels_in_the_same_shape() {
        let air = UVec2::new(2560, 1664);
        assert_eq!(Quality::High.picture_size(air, 1.0), air);
        assert_eq!(Quality::Low.picture_size(air, 1.0), UVec2::new(1662, 1080));
    }

    #[test]
    fn low_does_not_enlarge_small_windows() {
        let small = UVec2::new(800, 600);
        assert_eq!(Quality::Low.picture_size(small, 1.0), small);
    }

    #[test]
    fn a_minimized_window_still_has_a_picture() {
        for quality in [Quality::Low, Quality::High] {
            let size = quality.picture_size(UVec2::ZERO, 1.0);
            assert_eq!(size, UVec2::ONE);
        }
    }

    /// Plays for some seconds on a computer that needs `cost` seconds for every pixel of the
    /// window, with a screen that shows 60 frames per second. Like on a real computer, a
    /// new sharpness is only seen three frames later. Gives the sharpness of every frame.
    fn play(pace: &mut Pace, sharpness: f32, cost: f32, seconds: f32) -> Vec<f32> {
        let mut played = 0.0;
        let mut all = vec![sharpness; 4];
        while played < seconds {
            let shown = all[all.len() - 4];
            let frame = (cost * shown * shown).max(1.0 / 60.0);
            played += frame;
            all.push(pace.next(all[all.len() - 1], 0.4, frame, 60.0));
        }
        all
    }

    #[test]
    fn a_slow_computer_soon_draws_just_enough_pixels() {
        let sharpness = play(&mut Pace::default(), 1.0, 0.05, 8.0);
        let last = sharpness.last().unwrap();
        let frame = 0.05 * last * last;
        assert!((0.0145..0.0175).contains(&frame), "{frame}");
    }

    #[test]
    fn slow_frames_at_the_start_and_single_ones_change_nothing() {
        let mut pace = Pace::default();
        for frame in 0..600 {
            let time = if frame < 10 || frame % 35 == 7 {
                0.2
            } else {
                1.0 / 60.0
            };
            assert_eq!(pace.next(1.0, 0.4, time, 60.0), 1.0);
        }
    }

    #[test]
    fn the_sharpness_comes_back_after_each_moment_of_load() {
        let mut pace = Pace::default();
        for (cost, most, seconds) in [(0.08, 0.5, 70.0), (0.022, 0.95, 60.0)].repeat(4) {
            let loaded = play(&mut pace, 1.0, cost, 5.0);
            let loaded = *loaded.last().unwrap();
            assert!(loaded < most);
            assert_eq!(play(&mut pace, loaded, 0.01, seconds).last(), Some(&1.0));
        }
    }

    #[test]
    fn a_slow_computer_gets_its_sharpness_back_too() {
        let mut pace = Pace::default();
        let usual = *play(&mut pace, 1.0, 0.03, 600.0).last().unwrap();
        let loaded = *play(&mut pace, usual, 0.08, 5.0).last().unwrap();
        let later = *play(&mut pace, loaded, 0.03, 60.0).last().unwrap();
        assert!(later * 1.25 > usual, "{usual}, {loaded}, {later}");
    }

    #[test]
    fn a_slow_computer_rarely_tries_to_draw_more() {
        let mut pace = Pace::default();
        play(&mut pace, 1.0, 0.05, 8.0);
        let sharpness = play(&mut pace, 0.56, 0.05, 1200.0);
        let sharper = sharpness.iter().filter(|&&one| one > 0.6).count();
        assert!((30..400).contains(&sharper), "{sharper} slow frames");
        assert_eq!(sharpness.last(), Some(&0.56));
    }

    #[test]
    fn short_slow_moments_cause_no_attempts_at_the_lowest_sharpness() {
        let mut pace = Pace::default();
        play(&mut pace, 1.0, 0.104, 8.0);
        let mut sharper = 0;
        for _ in 0..60 {
            let sharpness = play(&mut pace, 0.4, 0.104, 20.0);
            sharper += sharpness.iter().filter(|&&one| one > 0.4).count();
            play(&mut pace, *sharpness.last().unwrap(), 0.2, 1.5);
        }
        assert!((30..400).contains(&sharper), "{sharper} slow frames");
    }

    /// The sharpness after 10 seconds with 30 frames per second in a window with 2160 rows
    fn sharpness_at_30_fps(quality: Quality, focused: bool, screen_millihertz: u32) -> f32 {
        let mut app = App::new();
        app.insert_resource(quality)
            .insert_resource(Sharpness(1.0))
            .init_resource::<Time<Real>>()
            .add_systems(Update, adapt_sharpness);
        let monitor = app.world_mut().spawn(Monitor {
            name: None,
            physical_height: 2160,
            physical_width: 3840,
            physical_position: IVec2::ZERO,
            refresh_rate_millihertz: Some(screen_millihertz),
            scale_factor: 1.0,
            video_modes: Vec::new(),
        });
        let monitor = monitor.id();
        app.world_mut().spawn((
            Window {
                resolution: UVec2::new(3840, 2160).into(),
                focused,
                ..default()
            },
            PrimaryWindow,
            OnMonitor(monitor),
        ));
        for _ in 0..300 {
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .update_with_duration(std::time::Duration::from_secs_f32(1.0 / 30.0));
            app.update();
        }
        app.world().resource::<Sharpness>().0
    }

    #[test]
    fn high_never_draws_fewer_rows_than_low() {
        assert_eq!(sharpness_at_30_fps(Quality::High, true, 60_000), 0.5);
        // Some screens don't know their rate.
        assert_eq!(sharpness_at_30_fps(Quality::High, true, 0), 0.5);
    }

    #[test]
    fn only_a_slow_graphics_card_costs_sharpness() {
        assert_eq!(sharpness_at_30_fps(Quality::Low, true, 60_000), 1.0);
        assert_eq!(sharpness_at_30_fps(Quality::High, false, 60_000), 1.0);
        assert_eq!(sharpness_at_30_fps(Quality::High, true, 30_000), 1.0);
    }
}
