//! How much work the graphics card gets
use bevy::{
    anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing},
    camera::{Exposure, Hdr, RenderTarget},
    core_pipeline::{
        prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass},
        tonemapping::Tonemapping,
    },
    light::{
        AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, DirectionalLightShadowMap,
        GeneratedEnvironmentMapLight,
    },
    pbr::{AtmosphereSettings, ScreenSpaceAmbientOcclusion},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        camera::{MipBias, TemporalJitter},
        render_resource::{Extent3d, TextureFormat},
        renderer::RenderAdapterInfo,
    },
    window::PrimaryWindow,
};

use wgpu_types::DeviceType;

use crate::{camera::IslandCamera, scenery::Sun};

/// Low draws at most this many rows of pixels and enlarges the picture to the window.
const MOST_ROWS_ON_LOW: f32 = 1080.0;

/// Experiment: is this word in ISLAND_TEST?
fn test(word: &str) -> bool {
    std::env::var("ISLAND_TEST").is_ok_and(|all| all.split(',').any(|one| one == word))
}

fn test_rows() -> f32 {
    std::env::var("ISLAND_TEST")
        .ok()
        .and_then(|all| {
            all.split(',')
                .find_map(|one| one.strip_prefix("rows=")?.parse().ok())
        })
        .unwrap_or(f32::MAX)
}

/// How much smaller than the window High draws the picture on this computer
#[derive(Resource)]
struct Sharpness(f32);

/// Draws fewer pixels until the game reaches 60 frames per second.
fn adapt_sharpness(
    time: Res<Time<Real>>,
    quality: Res<Quality>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut size: Local<UVec2>,
    mut frames: Local<Vec<f32>>,
    mut sharpness: ResMut<Sharpness>,
) {
    if quality.is_changed() || *size != window.physical_size() {
        *size = window.physical_size();
        sharpness.0 = 1.0;
        frames.clear();
    }
    if *quality == Quality::Low || !(window.focused || test("unfocused")) {
        return;
    }
    frames.push(time.delta_secs());
    if frames.len() == 60 {
        // The middle one, because building shaders makes a few frames very slow.
        frames.sort_unstable_by(f32::total_cmp);
        let rate = 1.0 / frames[30];
        if rate < 55.0 {
            let lowest = (MOST_ROWS_ON_LOW / size.y as f32).min(1.0);
            sharpness.0 = (sharpness.0 * (rate / 60.0).sqrt()).max(lowest);
        }
        println!(
            "{:.1}s: {rate:.0} fps, {:.0} rows",
            time.elapsed_secs(),
            sharpness.0 * size.y as f32
        );
        frames.clear();
    }
}

fn experiments(app: &mut App) {
    use bevy::{diagnostic::DiagnosticsStore, time::common_conditions::once_after_real_delay};
    use std::time::Duration;
    if test("env=freeze") {
        app.add_systems(
            Update,
            (|mut commands: Commands, camera: Single<Entity, With<IslandCamera>>| {
                commands
                    .entity(*camera)
                    .remove::<GeneratedEnvironmentMapLight>();
            })
            .run_if(once_after_real_delay(Duration::from_secs(2))),
        );
    }
    if test("profile") {
        app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
            .add_systems(
                Update,
                (|store: Res<DiagnosticsStore>| {
                    let mut lines: Vec<_> = store
                        .iter()
                        .filter(|one| one.path().as_str().ends_with("elapsed_gpu"))
                        .filter_map(|one| Some((one.average()?, one.path().as_str().to_owned())))
                        .collect();
                    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
                    for (time, path) in lines {
                        println!("{time:.3} ms {path}");
                    }
                })
                .run_if(once_after_real_delay(Duration::from_secs(12))),
            );
    }
}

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

    fn picture_size(self, window: UVec2) -> UVec2 {
        let scale = match self {
            Self::Low => (MOST_ROWS_ON_LOW / window.y as f32).min(1.0),
            Self::High => (test_rows() / window.y as f32).min(1.0),
        };
        (window.as_vec2() * scale)
            .round()
            .as_uvec2()
            .max(UVec2::ONE)
    }
}

/// The picture of the island, which the window shows behind the text
#[derive(Resource)]
struct Picture(Handle<Image>);

/// `quality` is what the player asked for on the command line.
pub fn plugin(quality: Option<Quality>) -> impl Plugin {
    move |app: &mut App| {
        app.add_systems(
            PreStartup,
            move |mut commands: Commands, adapter: Res<RenderAdapterInfo>| {
                commands.insert_resource(
                    quality.unwrap_or_else(|| Quality::suited_to(adapter.device_type)),
                );
            },
        )
        .insert_resource(Sharpness(1.0))
        .add_systems(
            Update,
            adapt_sharpness
                .before(resize_picture)
                .run_if(|| test("dynamic")),
        )
        .add_plugins(experiments)
        .add_systems(PostStartup, show_picture)
        .add_systems(
            Update,
            (switch, resize_picture, apply_to_camera, apply_to_sun).chain(),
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
        Msaa::Off,
    ));
    if !test("env=off") {
        commands
            .entity(*camera)
            .insert(AtmosphereEnvironmentMapLight {
                size: UVec2::splat(if test("env=64") {
                    64
                } else if test("env=32") {
                    32
                } else {
                    128
                }),
                ..default()
            });
    }
    if test("filter=temporal") {
        commands
            .entity(*camera)
            .insert(bevy::light::ShadowFilteringMethod::Temporal);
    }
    if test("filter=hardware") {
        commands
            .entity(*camera)
            .insert(bevy::light::ShadowFilteringMethod::Hardware2x2);
    }
    if test("sky=small") {
        commands.entity(*camera).insert(AtmosphereSettings {
            sky_view_lut_size: UVec2::new(200, 100),
            multiscattering_lut_dirs: 32,
            multiscattering_lut_samples: 10,
            aerial_view_lut_size: UVec3::splat(16),
            ..default()
        });
    }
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

fn resize_picture(
    quality: Res<Quality>,
    sharpness: Res<Sharpness>,
    picture: Res<Picture>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
) {
    let size = (quality.picture_size(window.physical_size()).as_vec2() * sharpness.0)
        .round()
        .as_uvec2();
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
            .remove::<(TemporalAntiAliasing, ScreenSpaceAmbientOcclusion, Bloom)>()
            // Bevy adds these for the effects above, but does not take them away again.
            .remove::<(
                DepthPrepass,
                NormalPrepass,
                MotionVectorPrepass,
                TemporalJitter,
                MipBias,
            )>()
            .insert(Fxaa::default()),
        Quality::High => camera.remove::<Fxaa>().insert((
            TemporalAntiAliasing::default(),
            ScreenSpaceAmbientOcclusion::default(),
            Bloom::NATURAL,
        )),
    };
    if *quality == Quality::High {
        use bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel as Level;
        for (word, quality_level) in [("ssao=low", Level::Low), ("ssao=medium", Level::Medium)] {
            if test(word) {
                camera.insert(ScreenSpaceAmbientOcclusion {
                    quality_level,
                    ..default()
                });
            }
        }
        if test("ssao=off") {
            camera.remove::<(ScreenSpaceAmbientOcclusion, NormalPrepass)>();
        }
        if test("bloom=off") {
            camera.remove::<Bloom>();
        }
        if test("taa=off") {
            camera
                .remove::<(
                    TemporalAntiAliasing,
                    MotionVectorPrepass,
                    TemporalJitter,
                    MipBias,
                )>()
                .insert(Fxaa::default());
        }
    }
}

fn apply_to_sun(mut commands: Commands, quality: Res<Quality>, sun: Single<Entity, With<Sun>>) {
    if !quality.is_changed() {
        return;
    }
    let (size, num_cascades, maximum_distance) = match *quality {
        Quality::Low => (2048, 3, 180.0),
        Quality::High if test("shadow=low") => (2048, 3, 180.0),
        Quality::High if test("shadow=2048") => (2048, 4, 260.0),
        Quality::High if test("shadow=3") => (4096, 3, 260.0),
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
        assert_eq!(Quality::High.picture_size(air), air);
        assert_eq!(Quality::Low.picture_size(air), UVec2::new(1662, 1080));
    }

    #[test]
    fn low_does_not_enlarge_small_windows() {
        let small = UVec2::new(800, 600);
        assert_eq!(Quality::Low.picture_size(small), small);
    }

    #[test]
    fn a_minimized_window_still_has_a_picture() {
        for quality in [Quality::Low, Quality::High] {
            assert_eq!(quality.picture_size(UVec2::ZERO), UVec2::ONE);
        }
    }
}
