//! Building and demolishing with the mouse
use bevy::{
    picking::{
        PickingSystems,
        hover::Hovered,
        pointer::{PointerId, PointerLocation},
    },
    prelude::*,
    window::{CursorLeft, PrimaryWindow},
};
use simulation::{Island, Kind, Obstacle, Resort, Tile};

use crate::{
    camera::{self, IslandCamera, PictureNode},
    resort::{self, CurrentResort, Screen},
    widgets::money,
};

/// The mouse may move this many pixels during a click. More is a drag, which moves the camera.
const STEADY: f32 = 6.0;

/// What a click on the island does
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    None,
    Build(Kind),
    Demolish,
}

/// What a click would do right now
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Preview(pub Option<Plan>);

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub tool: Tool,
    pub tile: Tile,
    pub is_possible: bool,
    pub label: String,
}

/// Where the mouse points
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Pointer {
    /// In the window
    pub position: Vec2,
    /// Nothing when a button or a menu is below the mouse
    pub tile: Option<Tile>,
}

/// Reads what the player does with the mouse and the keys for tools.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Input;

pub fn plugin(app: &mut App) {
    app.init_resource::<Tool>()
        .init_resource::<Preview>()
        .init_resource::<Pointer>()
        .add_systems(
            Update,
            (
                choose_with_keys.run_if(in_state(Screen::Playing)),
                point,
                click.run_if(in_state(Screen::Playing)),
                plan,
            )
                .chain()
                .in_set(Input)
                // A click in the last moment of the season still comes before its end.
                .before(resort::pass_time),
        )
        .add_systems(
            PreUpdate,
            forget_mouse
                .after(PickingSystems::ProcessInput)
                .before(PickingSystems::Backend),
        )
        .add_systems(OnExit(Screen::Playing), |mut tool: ResMut<Tool>| {
            *tool = Tool::None;
        });
}

fn choose_with_keys(keys: Res<ButtonInput<KeyCode>>, mut tool: ResMut<Tool>) {
    // The buttons show the same numbers.
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3];
    let chosen = digits
        .into_iter()
        .zip(Kind::ALL.map(Tool::Build))
        .chain([(KeyCode::KeyX, Tool::Demolish)])
        .find(|(key, _)| keys.just_pressed(*key));
    if let Some((_, chosen)) = chosen {
        *tool = tool.toggled(chosen);
    }
}

impl Tool {
    /// The tool after choosing `other`. Choosing the same one again puts it away.
    pub fn toggled(self, other: Self) -> Self {
        if self == other { Self::None } else { other }
    }
}

/// Without this the last place would count until the mouse comes back to the window.
fn forget_mouse(
    mut left: MessageReader<CursorLeft>,
    mice: Query<(&PointerId, &mut PointerLocation)>,
) {
    if left.read().count() == 0 {
        return;
    }
    for (id, mut mouse) in mice {
        if id.is_mouse() {
            mouse.location = None;
        }
    }
}

fn point(
    mut pointer: ResMut<Pointer>,
    mice: Query<(&PointerId, &PointerLocation)>,
    picture: Single<&Hovered, With<PictureNode>>,
    camera: Single<(&Camera, &GlobalTransform), With<IslandCamera>>,
    window: Single<&Window, With<PrimaryWindow>>,
    resort: Res<CurrentResort>,
) {
    let location = mice
        .iter()
        .find(|(id, _)| id.is_mouse())
        .and_then(|(_, mouse)| mouse.location());
    if let Some(location) = location {
        pointer.position = location.position;
    }
    pointer.tile = location
        .filter(|_| picture.get())
        .and_then(|mouse| camera::ray_below(mouse.position, window.size(), camera.0, camera.1))
        .and_then(|ray| tile_below(ray, resort.island()));
}

/// The first tile of the island or the sea that a ray from the camera hits
fn tile_below(ray: Ray3d, island: &Island) -> Option<Tile> {
    const STEP: f32 = 0.1;
    const FARTHEST: f32 = 400.0;
    let hit = (0..(FARTHEST / STEP) as usize)
        .map(|step| ray.get_point(step as f32 * STEP))
        .find(|point| point.y <= island.height(point.x, point.z).max(0.0))?;
    let map = Rect::new(0.0, 0.0, Island::SIZE as f32, Island::SIZE as f32);
    map.contains(hit.xz())
        .then(|| simulation::Place { x: hit.x, z: hit.z }.tile())
}

fn click(
    // Where a press began on the island, as long as it is not a drag
    mut press: Local<Option<Vec2>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pointer: Res<Pointer>,
    tool: Res<Tool>,
    mut resort: ResMut<CurrentResort>,
) {
    if buttons.just_pressed(MouseButton::Left) {
        *press = pointer.tile.map(|_| pointer.position);
    }
    if press.is_some_and(|start| start.distance(pointer.position) > STEADY) {
        *press = None;
    }
    if buttons.just_released(MouseButton::Left)
        && press.take().is_some()
        && let Some(tile) = pointer.tile
    {
        use_tool(&mut resort, *tool, tile);
    }
}

fn use_tool(resort: &mut Resort, tool: Tool, tile: Tile) {
    match tool {
        Tool::None => {}
        Tool::Build(kind) => {
            // The preview already says why it is not possible.
            let _ = resort.build(kind, tile);
        }
        Tool::Demolish => {
            if let Some(id) = resort.building_at(tile).map(|building| building.id) {
                resort.demolish(id);
            }
        }
    }
}

fn plan(
    mut preview: ResMut<Preview>,
    resort: Res<CurrentResort>,
    tool: Res<Tool>,
    pointer: Res<Pointer>,
) {
    let plan = pointer.tile.and_then(|tile| planned(&resort, *tool, tile));
    preview.set_if_neq(Preview(plan));
}

fn planned(resort: &Resort, tool: Tool, tile: Tile) -> Option<Plan> {
    let (tile, is_possible, label) = match tool {
        Tool::None => return None,
        // The mouse is still in the middle of a new building right after the click.
        Tool::Build(_) if resort.building_at(tile).is_some_and(|it| it.tile == tile) => {
            return None;
        }
        Tool::Build(kind) => {
            let result = resort.check(kind, tile);
            let price = || format!("{} {}", name(kind), money(kind.price()));
            (
                tile,
                result.is_ok(),
                result.map_or_else(reason, |()| price()),
            )
        }
        Tool::Demolish => {
            let building = resort.building_at(tile)?;
            let refund = money(building.kind.refund());
            (building.tile, true, format!("Demolish, {refund} back"))
        }
    };
    Some(Plan {
        tool,
        tile,
        is_possible,
        label,
    })
}

pub fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Bungalow => "Bungalow",
        Kind::SnackBar => "Snack bar",
        Kind::BeachBar => "Beach bar",
    }
}

fn reason(obstacle: Obstacle) -> String {
    match obstacle {
        Obstacle::Water => "Too close to the water",
        Obstacle::Slope => "Too steep",
        Obstacle::Occupied => "No room here",
        Obstacle::NoBeach => "Beach bars need the sand of the beach",
        Obstacle::NoWay => "This would block the way for guests",
        Obstacle::NoMoney => "Not enough money",
    }
    .into()
}

#[cfg(test)]
mod tests {
    use bevy::{
        camera::NormalizedRenderTarget,
        picking::pointer::{Location, PointerMap},
    };

    use super::*;

    fn looking_at(target: Vec3, from: Vec3) -> Ray3d {
        Ray3d::new(from, Dir3::new(target - from).unwrap())
    }

    /// A tile where all buildings except beach bars can stand
    fn site(resort: &Resort) -> Tile {
        Island::tiles()
            .find(|tile| resort.check(Kind::Bungalow, *tile).is_ok())
            .unwrap()
    }

    #[test]
    fn the_mouse_finds_the_tile_it_points_at() {
        let island = Island::new(7);
        let camera = Vec3::new(64.0, 60.0, 128.0);
        for tile in [(64, 90), (50, 80), (75, 100)].map(|(x, z)| Tile { x, z }) {
            let middle = tile.middle();
            let target = Vec3::new(
                middle.x,
                island.height(middle.x, middle.z).max(0.0),
                middle.z,
            );
            assert_eq!(tile_below(looking_at(target, camera), &island), Some(tile));
        }
    }

    #[test]
    fn hills_hide_what_is_behind_them() {
        let island = Island::new(7);
        let top = Island::tiles()
            .map(|tile| tile.middle())
            .max_by(|a, b| island.height(a.x, a.z).total_cmp(&island.height(b.x, b.z)))
            .unwrap();
        let above = Vec3::new(top.x, island.height(top.x, top.z) - 0.5, top.z);
        let tile = tile_below(Ray3d::new(above + Vec3::Z * 60.0, Dir3::NEG_Z), &island).unwrap();
        assert!(tile.z >= top.tile().z && tile.z < top.tile().z + 20);
    }

    #[test]
    fn the_sky_and_the_open_sea_have_no_tile() {
        let island = Island::new(7);
        let camera = Vec3::new(64.0, 20.0, 64.0);
        assert_eq!(tile_below(Ray3d::new(camera, Dir3::Y), &island), None);
        let sea = looking_at(Vec3::new(64.0, 0.0, 200.0), camera);
        assert_eq!(tile_below(sea, &island), None);
    }

    /// Presses the mouse, moves it by each distance and lets go.
    fn builds_after(moves: &[f32]) -> bool {
        let mut app = App::new();
        let resort = Resort::new(7);
        let tile = site(&resort);
        let start = Vec2::new(100.0, 100.0);
        app.insert_resource(CurrentResort(resort))
            .insert_resource(Tool::Build(Kind::Bungalow))
            .insert_resource(Pointer {
                position: start,
                tile: Some(tile),
            })
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, click);
        let world = app.world_mut();
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        for distance in moves {
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .clear();
            app.world_mut().resource_mut::<Pointer>().position = start + Vec2::X * *distance;
            app.update();
        }
        let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        buttons.clear();
        buttons.release(MouseButton::Left);
        app.update();
        app.world().resource::<CurrentResort>().buildings().len() == 1
    }

    #[test]
    fn a_click_builds_but_a_drag_moves_the_camera() {
        assert!(builds_after(&[]));
        assert!(builds_after(&[3.0, -5.0]));
        assert!(!builds_after(&[7.0]));
        // Coming back does not make it a click.
        assert!(!builds_after(&[50.0, 0.0]));
    }

    #[test]
    fn a_press_on_a_button_does_not_build_when_it_ends_on_the_island() {
        let mut app = App::new();
        let resort = Resort::new(7);
        let tile = site(&resort);
        app.insert_resource(CurrentResort(resort))
            .insert_resource(Tool::Build(Kind::Bungalow))
            .init_resource::<Pointer>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, click);
        let world = app.world_mut();
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        app.world_mut().resource_mut::<Pointer>().tile = Some(tile);
        let mut buttons = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        buttons.clear();
        buttons.release(MouseButton::Left);
        app.update();
        assert!(
            app.world()
                .resource::<CurrentResort>()
                .buildings()
                .is_empty()
        );
    }

    #[test]
    fn tools_change_the_resort() {
        let mut resort = Resort::new(7);
        let tile = site(&resort);
        use_tool(&mut resort, Tool::None, tile);
        assert!(resort.buildings().is_empty());
        use_tool(&mut resort, Tool::Build(Kind::SnackBar), tile);
        assert_eq!(resort.buildings().len(), 1);
        let edge = Tile {
            x: tile.x + 1,
            ..tile
        };
        use_tool(&mut resort, Tool::Demolish, edge);
        assert!(resort.buildings().is_empty());
        use_tool(&mut resort, Tool::Demolish, edge);
    }

    #[test]
    fn the_preview_says_what_a_click_does() {
        let mut resort = Resort::new(7);
        let tile = site(&resort);
        assert_eq!(planned(&resort, Tool::None, tile), None);
        assert_eq!(planned(&resort, Tool::Demolish, tile), None);
        let build = Tool::Build(Kind::Bungalow);
        let good = planned(&resort, build, tile).unwrap();
        assert!(good.is_possible);
        assert_eq!(good.label, "Bungalow $500");
        resort.build(Kind::Bungalow, tile).unwrap();
        assert_eq!(planned(&resort, build, tile), None);
        let edge = Tile {
            x: tile.x + 1,
            ..tile
        };
        let bad = planned(&resort, build, edge).unwrap();
        assert!(!bad.is_possible);
        assert_eq!(bad.label, "No room here");
        let demolish = planned(&resort, Tool::Demolish, edge).unwrap();
        assert_eq!((demolish.tile, demolish.is_possible), (tile, true));
        assert_eq!(demolish.label, "Demolish, $250 back");
    }

    #[test]
    fn the_mouse_is_nowhere_after_it_left_the_window() {
        let mut app = App::new();
        app.add_message::<CursorLeft>()
            .init_resource::<PointerMap>()
            .add_systems(Update, forget_mouse);
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ONE,
        };
        let mouse = app
            .world_mut()
            .spawn((PointerId::Mouse, PointerLocation::new(location)))
            .id();
        let is_known = |app: &mut App| {
            app.update();
            let place = app.world().get::<PointerLocation>(mouse).unwrap();
            place.location().is_some()
        };
        assert!(is_known(&mut app));
        app.world_mut().write_message(CursorLeft {
            window: Entity::PLACEHOLDER,
        });
        assert!(!is_known(&mut app));
    }

    #[test]
    fn keys_choose_a_tool_and_put_it_away() {
        let mut app = App::new();
        app.init_resource::<Tool>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_systems(Update, choose_with_keys);
        let mut press = |key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
            *app.world().resource::<Tool>()
        };
        assert_eq!(press(KeyCode::Digit1), Tool::Build(Kind::Bungalow));
        assert_eq!(press(KeyCode::Digit2), Tool::Build(Kind::SnackBar));
        assert_eq!(press(KeyCode::Digit3), Tool::Build(Kind::BeachBar));
        assert_eq!(press(KeyCode::KeyX), Tool::Demolish);
        assert_eq!(press(KeyCode::KeyX), Tool::None);
    }
}
