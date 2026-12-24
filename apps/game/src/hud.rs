//! What the player sees while playing: goals, tools, speed and advice
use std::time::Duration;

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    time::common_conditions::on_timer,
    ui_widgets::Activate,
    window::PrimaryWindow,
};
use simulation::{HAPPY_GUESTS_GOAL, Kind, MONEY_GOAL, Resort, SEASON_DAYS};

use crate::{
    construction::{self, Pointer, Preview, Tool, name},
    graphics::Quality,
    menu::money,
    resort::{CurrentResort, Screen, Speed},
    widgets::{self, BAD, BRIGHT, Chosen, FAINT, GOOD, button, panel, text, write},
};

/// The numbers at the top
#[derive(Component, Clone, Copy, PartialEq)]
enum Number {
    Money,
    HappyGuests,
    Day,
    Guests,
    Upkeep,
}

/// Shows how close a number is to its goal
#[derive(Component)]
struct Bar(Number);

#[derive(Component)]
struct Advice;

/// Says at the mouse what a click does
#[derive(Component)]
struct Hint;

#[derive(Component)]
struct FrameRate;

/// The buttons
#[derive(Component, Clone, Copy, PartialEq)]
enum Control {
    Tool(Tool),
    Speed(Speed),
    Menu,
}

pub fn plugin(app: &mut App) {
    app.add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_observer(press)
        .add_systems(Startup, spawn_frame_rate)
        .add_systems(OnEnter(Screen::Playing), spawn)
        .add_systems(
            Update,
            (
                fit_window,
                show_numbers,
                show_advice,
                show_hint,
                show_controls,
                show_frame_rate.run_if(
                    on_timer(Duration::from_millis(250)).or_else(resource_changed::<Quality>),
                ),
            )
                .after(construction::Input),
        );
}

/// Keeps the controls readable in large windows and complete in small ones.
fn fit_window(window: Single<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let fitting = (window.width() / 1280.0).min(window.height() / 720.0);
    scale.0 = fitting.clamp(0.5, 1.5);
}

fn press(
    click: On<Activate>,
    controls: Query<&Control>,
    mut tool: ResMut<Tool>,
    mut speed: ResMut<Speed>,
    mut screen: ResMut<NextState<Screen>>,
) {
    match controls.get(click.entity) {
        Ok(Control::Tool(chosen)) => *tool = tool.toggled(*chosen),
        Ok(Control::Speed(chosen)) => *speed = *chosen,
        Ok(Control::Menu) => screen.set(Screen::Paused),
        Err(_) => {}
    }
}

fn spawn(mut commands: Commands) {
    let row = |top, bottom| Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        top,
        bottom,
        justify_content: JustifyContent::Center,
        column_gap: px(10),
        ..default()
    };
    let shown = || (DespawnOnExit(Screen::Playing), Pickable::IGNORE);
    commands
        .spawn((shown(), row(px(12), auto())))
        .with_children(|top| {
            for (number, label) in [
                (Number::Money, "Money"),
                (Number::HappyGuests, "Went home happy"),
                (Number::Day, "Day"),
                (Number::Guests, "Beds in use"),
                (Number::Upkeep, "Upkeep each day"),
            ] {
                top.spawn(panel(Node {
                    flex_direction: FlexDirection::Column,
                    min_width: px(120),
                    row_gap: px(3),
                    ..default()
                }))
                .with_children(|card| {
                    card.spawn(text(label, 13.0, FAINT));
                    card.spawn((number, text("", 19.0, BRIGHT)));
                    card.spawn((
                        Node {
                            width: percent(100),
                            height: px(5),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.15)),
                        children![(
                            Bar(number),
                            Node {
                                height: percent(100),
                                ..default()
                            },
                            BackgroundColor(GOOD),
                        )],
                    ));
                });
            }
            top.spawn(panel(Node {
                column_gap: px(6),
                align_items: AlignItems::Center,
                ..default()
            }))
            .with_children(|card| {
                for (control, label) in [
                    (Control::Speed(Speed::Stopped), "Stop"),
                    (Control::Speed(Speed::Normal), "Normal"),
                    (Control::Speed(Speed::Fast), "Fast"),
                    (Control::Menu, "Menu"),
                ] {
                    card.spawn((
                        control,
                        button(default()),
                        children![text(label, 15.0, BRIGHT)],
                    ));
                }
            });
        });
    commands.spawn((shown(), row(px(96), auto()))).with_child((
        panel(default()),
        children![(Advice, text("", 16.0, BRIGHT))],
    ));
    commands
        .spawn((shown(), row(auto(), px(14))))
        .with_children(|bottom| {
            for (number, kind) in Kind::ALL.into_iter().enumerate() {
                let title = format!("{} {}", number + 1, name(kind));
                let costs = format!("{}, {} a day", money(kind.price()), money(kind.upkeep()));
                tool_button(
                    bottom,
                    Tool::Build(kind),
                    widgets::color(kind),
                    [&title, &costs, offer(kind)],
                );
            }
            tool_button(
                bottom,
                Tool::Demolish,
                BAD,
                ["X Demolish", "Half of the price back", "Click a building"],
            );
        });
    commands.spawn((
        DespawnOnExit(Screen::Playing),
        Hint,
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(px(8), px(4)),
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(widgets::PANEL),
        text("", 15.0, GOOD),
    ));
}

fn tool_button(parent: &mut ChildSpawnerCommands, tool: Tool, color: Color, lines: [&str; 3]) {
    let [title, costs, offer] = lines;
    parent.spawn((
        Control::Tool(tool),
        button(Node {
            flex_direction: FlexDirection::Column,
            min_width: px(190),
            border: UiRect::top(px(5)),
            row_gap: px(2),
            ..default()
        }),
        BorderColor::all(color),
        children![
            text(title, 17.0, BRIGHT),
            text(costs, 13.0, BRIGHT),
            text(offer, 13.0, FAINT),
        ],
    ));
}

fn offer(kind: Kind) -> &'static str {
    match kind {
        Kind::Bungalow => "Beds for 4 guests",
        Kind::SnackBar => "Food for 4 at a time",
        Kind::BeachBar => "Fun for 6 at a time",
    }
}

fn show_numbers(
    resort: Res<CurrentResort>,
    mut numbers: Query<(&Number, &mut Text, &mut TextColor)>,
    mut bars: Query<(&Bar, &mut Node)>,
) {
    for (number, mut text, mut color) in &mut numbers {
        write(&mut text, value(*number, &resort));
        let is_bad = *number == Number::Upkeep && resort.money() < resort.upkeep();
        color.set_if_neq(TextColor(if is_bad { BAD } else { BRIGHT }));
    }
    for (bar, mut node) in &mut bars {
        let width = percent(progress(bar.0, &resort) * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
}

fn value(number: Number, resort: &Resort) -> String {
    match number {
        Number::Money => format!("{} / {}", money(resort.money()), money(MONEY_GOAL)),
        Number::HappyGuests => format!("{} / {HAPPY_GUESTS_GOAL}", resort.happy_guests()),
        Number::Day => format!("{} of {SEASON_DAYS}", resort.day()),
        Number::Guests => format!("{} of {}", resort.guests().len(), beds(resort)),
        Number::Upkeep => money(resort.upkeep()),
    }
}

fn beds(resort: &Resort) -> usize {
    let is_bungalow = |building: &&simulation::Building| building.kind == Kind::Bungalow;
    resort.buildings().iter().filter(is_bungalow).count() * Kind::Bungalow.capacity()
}

/// How full the bar below a number is, from 0 to 1
fn progress(number: Number, resort: &Resort) -> f32 {
    let (part, whole) = match number {
        Number::Money => (resort.money().max(0) as f32, MONEY_GOAL as f32),
        Number::HappyGuests => (resort.happy_guests() as f32, HAPPY_GUESTS_GOAL as f32),
        Number::Day => (resort.season_progress(), 1.0),
        Number::Guests => (resort.guests().len() as f32, beds(resort).max(1) as f32),
        Number::Upkeep => (resort.upkeep() as f32, resort.money().max(1) as f32),
    };
    (part / whole).min(1.0)
}

fn show_advice(resort: Res<CurrentResort>, mut text: Query<&mut Text, With<Advice>>) {
    for mut text in &mut text {
        write(&mut text, advice(&resort));
    }
}

/// The most important thing to do next
fn advice(resort: &Resort) -> String {
    let has = |kind| {
        resort
            .buildings()
            .iter()
            .any(|building| building.kind == kind)
    };
    let missed = most_missed(resort);
    if resort.upkeep() > resort.money() {
        return format!(
            "Careful! At the end of the day you pay {} upkeep.",
            money(resort.upkeep())
        );
    }
    if !has(Kind::Bungalow) {
        return "Build a bungalow near the pier. The boat brings a guest for every free bed."
            .into();
    }
    if !has(Kind::SnackBar) {
        return "Your guests will get hungry. Build a snack bar.".into();
    }
    if !has(Kind::BeachBar) {
        return "Your guests want to have fun. Build a beach bar on the sand.".into();
    }
    if let Some((kind, count)) = missed {
        let (wish, building) = match kind {
            Kind::Bungalow => ("tired", "Shorter ways help."),
            Kind::SnackBar => ("hungry", "Build another snack bar."),
            Kind::BeachBar => ("bored", "Build another beach bar."),
        };
        return format!("{count} guests are {wish} and get annoyed. {building}");
    }
    let is_rich = resort.money() >= MONEY_GOAL;
    match (resort.happy_guests() >= HAPPY_GUESTS_GOAL, is_rich) {
        (true, _) => "Enough guests are happy. Now save money.".into(),
        (_, true) => "You have enough money. Now make more guests happy.".into(),
        _ => "Your guests are happy. More bungalows bring more guests, who also need more bars."
            .into(),
    }
}

/// What at least two guests miss, and how many. One guest alone is no pattern.
fn most_missed(resort: &Resort) -> Option<(Kind, usize)> {
    let count = |kind| {
        let misses = |guest: &&simulation::Guest| guest.misses() == Some(kind);
        resort.guests().iter().filter(misses).count()
    };
    Kind::ALL
        .map(|kind| (kind, count(kind)))
        .into_iter()
        .filter(|(_, count)| *count >= 2)
        .max_by_key(|(_, count)| *count)
}

fn show_hint(
    preview: Res<Preview>,
    pointer: Res<Pointer>,
    window: Single<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    mut hint: Query<(&mut Node, &mut Text, &mut TextColor, &mut Visibility), With<Hint>>,
) {
    let (mouse, width) = (pointer.position / scale.0, window.width() / scale.0);
    for (mut node, mut text, mut color, mut visibility) in &mut hint {
        let Some(plan) = &preview.0 else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        write(&mut text, &plan.label);
        color.set_if_neq(TextColor(if plan.is_possible { GOOD } else { BAD }));
        // On the side of the mouse with more room
        (node.left, node.right) = if mouse.x < width * 0.7 {
            (px(mouse.x + 18.0), auto())
        } else {
            (auto(), px(width - mouse.x + 10.0))
        };
        node.top = px(mouse.y + 12.0);
    }
}

fn show_controls(tool: Res<Tool>, speed: Res<Speed>, mut controls: Query<(&Control, &mut Chosen)>) {
    for (control, mut chosen) in &mut controls {
        chosen.set_if_neq(Chosen(match control {
            Control::Tool(control) => *control == *tool,
            Control::Speed(control) => *control == *speed,
            Control::Menu => false,
        }));
    }
}

fn spawn_frame_rate(mut commands: Commands) {
    commands.spawn((
        FrameRate,
        text("", 12.0, FAINT),
        TextShadow {
            offset: Vec2::splat(1.0),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            left: px(10),
            bottom: px(6),
            ..default()
        },
    ));
}

fn show_frame_rate(
    mut text: Single<&mut Text, With<FrameRate>>,
    quality: Res<Quality>,
    diagnostics: Res<DiagnosticsStore>,
) {
    let rate = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|fps| fps.smoothed())
        .unwrap_or_default();
    text.0 = format!("{rate:.0} fps    {:?} graphics", *quality);
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;
    use simulation::{DAY, Island};

    use super::*;

    fn build(resort: &mut Resort, kind: Kind) {
        let tile = Island::tiles().find(|tile| resort.check(kind, *tile).is_ok());
        resort.build(kind, tile.unwrap()).unwrap();
    }

    #[test]
    fn advice_leads_through_the_first_buildings() {
        let mut resort = Resort::new(7);
        assert!(advice(&resort).starts_with("Build a bungalow"));
        build(&mut resort, Kind::Bungalow);
        assert!(advice(&resort).contains("Build a snack bar"));
        build(&mut resort, Kind::SnackBar);
        assert!(advice(&resort).contains("Build a beach bar"));
        build(&mut resort, Kind::BeachBar);
        assert!(advice(&resort).contains("More bungalows"));
    }

    #[test]
    fn advice_warns_before_the_money_runs_out() {
        let mut resort = Resort::new(7);
        for _ in 0..5 {
            build(&mut resort, Kind::Bungalow);
        }
        assert_eq!(resort.money(), 0);
        assert!(advice(&resort).starts_with("Careful! At the end of the day you pay $150"));
    }

    #[test]
    fn advice_names_what_guests_miss() {
        let mut resort = Resort::new(7);
        for kind in [Kind::Bungalow; 2] {
            build(&mut resort, kind);
        }
        while most_missed(&resort).is_none() {
            resort.step();
        }
        let (kind, count) = most_missed(&resort).unwrap();
        assert!(kind != Kind::Bungalow && count >= 2);
        build(&mut resort, Kind::SnackBar);
        build(&mut resort, Kind::BeachBar);
        assert!(
            advice(&resort).contains("guests are"),
            "{}",
            advice(&resort)
        );
    }

    #[test]
    fn numbers_show_the_way_to_the_goals() {
        let mut resort = Resort::new(7);
        assert_eq!(value(Number::Money, &resort), "$2,500 / $10,000");
        assert_eq!(progress(Number::Money, &resort), 0.25);
        assert_eq!(value(Number::HappyGuests, &resort), "0 / 60");
        assert_eq!(value(Number::Guests, &resort), "0 of 0");
        assert_eq!(progress(Number::Guests, &resort), 0.0);
        build(&mut resort, Kind::Bungalow);
        (0..DAY).for_each(|_| resort.step());
        assert_eq!(value(Number::Guests, &resort), "4 of 4");
        assert_eq!(progress(Number::Guests, &resort), 1.0);
        assert_eq!(value(Number::Day, &resort), "2 of 12");
    }

    #[test]
    fn the_controls_are_there_only_while_playing() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(Screen::Playing)
            .add_systems(OnEnter(Screen::Playing), spawn);
        app.update();
        let mut controls = app.world_mut().query::<&Control>();
        assert_eq!(controls.iter(app.world()).count(), 8);
        app.world_mut()
            .resource_mut::<NextState<Screen>>()
            .set(Screen::Paused);
        app.update();
        assert_eq!(controls.iter(app.world()).count(), 0);
    }

    #[test]
    fn buttons_choose_tools_and_speed() {
        let mut app = App::new();
        app.add_plugins(StatesPlugin)
            .insert_state(Screen::Playing)
            .init_resource::<Tool>()
            .init_resource::<Speed>()
            .add_observer(press)
            .add_systems(Update, show_controls);
        let mut click = |control| {
            let entity = app.world_mut().spawn((control, Chosen(false))).id();
            app.world_mut().trigger(Activate { entity });
            app.update();
            app.world().get::<Chosen>(entity).unwrap().0
        };
        assert!(click(Control::Tool(Tool::Demolish)));
        assert!(click(Control::Speed(Speed::Fast)));
        assert!(!click(Control::Menu));
        assert_eq!(*app.world().resource::<Tool>(), Tool::Demolish);
        assert_eq!(*app.world().resource::<Speed>(), Speed::Fast);
        assert_eq!(*app.world().resource::<State<Screen>>(), Screen::Paused);
    }
}
