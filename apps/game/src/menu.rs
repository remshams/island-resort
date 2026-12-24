//! The menus: before the first season, during a break and after the season
use bevy::{prelude::*, ui_widgets::Activate};
use simulation::{HAPPY_GUESTS_GOAL, MONEY_GOAL, Outcome, Resort, SEASON_DAYS};

use crate::{
    construction::Tool,
    resort::{CurrentResort, Screen, StartOver},
    widgets::{self, BRIGHT, FAINT, text},
};

#[derive(Component, Clone, Copy, Debug, PartialEq)]
enum Choice {
    /// Also continues after a break
    Play,
    StartOver,
    Quit,
}

pub fn plugin(app: &mut App) {
    app.add_observer(choose)
        .add_systems(Update, open_or_close.after(crate::construction::Input))
        .add_systems(OnEnter(Screen::Start), show_start)
        .add_systems(OnEnter(Screen::Paused), show_break)
        .add_systems(OnEnter(Screen::Ended), show_end);
}

fn choose(
    click: On<Activate>,
    choices: Query<&Choice>,
    mut commands: Commands,
    mut screen: ResMut<NextState<Screen>>,
    mut exit: MessageWriter<AppExit>,
) {
    match choices.get(click.entity) {
        Ok(Choice::Play) => screen.set(Screen::Playing),
        Ok(Choice::StartOver) => {
            commands.trigger(StartOver);
            screen.set(Screen::Playing);
        }
        Ok(Choice::Quit) => {
            exit.write(AppExit::Success);
        }
        Err(_) => {}
    }
}

/// Escape first puts away the tool, then opens the menu.
fn open_or_close(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    mut next: ResMut<NextState<Screen>>,
    mut tool: ResMut<Tool>,
    mut commands: Commands,
) {
    let next_screen = if keys.just_pressed(KeyCode::Escape) {
        match screen.get() {
            Screen::Playing if *tool != Tool::None => {
                *tool = Tool::None;
                return;
            }
            Screen::Playing => Screen::Paused,
            Screen::Paused => Screen::Playing,
            Screen::Start | Screen::Ended => return,
        }
    } else if keys.just_pressed(KeyCode::Enter) && *screen.get() != Screen::Playing {
        if *screen.get() == Screen::Ended {
            commands.trigger(StartOver);
        }
        Screen::Playing
    } else {
        return;
    };
    next.set(next_screen);
}

fn show_start(mut commands: Commands) {
    let goal = format!(
        "You have {SEASON_DAYS} days to turn this island into a holiday resort. Send {HAPPY_GUESTS_GOAL} guests home happy and save {}. If your money runs out, the season is over.",
        money(MONEY_GOAL)
    );
    show(
        &mut commands,
        Screen::Start,
        "Island Resort",
        &[
            &goal,
            "The boat brings a guest for every free bed. Guests want to sleep in a bungalow, eat at a snack bar and have fun at a beach bar. They pay for each visit, and every building costs upkeep at the end of the day.",
            CONTROLS,
        ],
        &[("Play", Choice::Play), ("Quit", Choice::Quit)],
    );
}

const CONTROLS: &str = "Move: W A S D or drag      Turn and tilt: Q E R F or right drag
Zoom: wheel, pinch, + and -      Build: 1 2 3      Demolish: X
Stop time: Space      Fast: T      Graphics: G      Menu: Esc";

fn show_break(mut commands: Commands) {
    show(
        &mut commands,
        Screen::Paused,
        "Paused",
        &[CONTROLS],
        &[
            ("Continue", Choice::Play),
            ("Start over", Choice::StartOver),
            ("Quit", Choice::Quit),
        ],
    );
}

fn show_end(mut commands: Commands, resort: Res<CurrentResort>) {
    let (title, reason) = verdict(&resort);
    show(
        &mut commands,
        Screen::Ended,
        title,
        &[&reason, &summary(&resort)],
        &[("Play again", Choice::StartOver), ("Quit", Choice::Quit)],
    );
}

fn verdict(resort: &Resort) -> (&'static str, String) {
    match resort.outcome() {
        Some(Outcome::Won) => (
            "You won!",
            format!(
                "Everybody talks about your resort. You reached both goals on day {}.",
                resort.day()
            ),
        ),
        Some(Outcome::OutOfMoney) => (
            "Out of money",
            "You could not pay the upkeep of your buildings. Keep some money back at the end of each day."
                .into(),
        ),
        _ => (
            "The season is over",
            format!("{} Try to grow earlier.", missing(resort)),
        ),
    }
}

/// Says which goals the player did not reach.
fn missing(resort: &Resort) -> String {
    let guests = HAPPY_GUESTS_GOAL.saturating_sub(resort.happy_guests());
    let short = MONEY_GOAL - resort.money();
    match (guests, short) {
        (0, _) => format!("You are {} short of the goal.", money(short)),
        (_, ..=0) => format!("You needed {guests} more happy guests."),
        _ => format!(
            "You needed {guests} more happy guests and {}.",
            money(short)
        ),
    }
}

fn summary(resort: &Resort) -> String {
    let accounts = resort.accounts();
    format!(
        "Happy guests: {}      Annoyed guests: {}\nGuests paid {}      Buildings cost {}      Upkeep {}\nMoney at the end: {}",
        resort.happy_guests(),
        resort.annoyed_guests(),
        money(accounts.earned),
        money(accounts.built - accounts.refunded),
        money(accounts.upkeep),
        money(resort.money()),
    )
}

/// For example "$1,250" or "-$60"
pub fn money(amount: i32) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let sign = if amount < 0 { "-" } else { "" };
    format!("{sign}${grouped}")
}

fn show(
    commands: &mut Commands,
    screen: Screen,
    title: &str,
    paragraphs: &[&str],
    choices: &[(&str, Choice)],
) {
    commands
        .spawn((
            DespawnOnExit(screen),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(1),
            BackgroundColor(Color::srgba(0.0, 0.05, 0.08, 0.35)),
        ))
        .with_children(|screen| {
            screen
                .spawn(widgets::panel(Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(18),
                    max_width: px(760),
                    ..default()
                }))
                .with_children(|panel| {
                    panel.spawn(text(title, 44.0, BRIGHT));
                    for (index, paragraph) in paragraphs.iter().enumerate() {
                        let color = if index == 0 { BRIGHT } else { FAINT };
                        panel.spawn((
                            text(*paragraph, 16.0, color),
                            TextLayout::justify(Justify::Center),
                        ));
                    }
                    panel
                        .spawn(Node {
                            column_gap: px(12),
                            margin: UiRect::vertical(px(8)),
                            ..default()
                        })
                        .with_children(|row| {
                            for (label, choice) in choices {
                                row.spawn((
                                    *choice,
                                    widgets::button(Node {
                                        min_width: px(150),
                                        ..default()
                                    }),
                                    children![text(*label, 20.0, BRIGHT)],
                                ));
                            }
                        });
                });
        });
}

#[cfg(test)]
mod tests {
    use bevy::state::app::StatesPlugin;

    use super::*;

    fn app(screen: Screen) -> App {
        let mut app = App::new();
        app.add_plugins((StatesPlugin, crate::resort::plugin(7, false), plugin))
            .add_message::<AppExit>()
            .init_resource::<Time>()
            .init_resource::<Tool>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_state(screen);
        app.update();
        app
    }

    fn press(app: &mut App, key: KeyCode) -> Screen {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        *app.world().resource::<State<Screen>>().get()
    }

    fn choices(app: &mut App) -> Vec<(Entity, Choice)> {
        let mut query = app.world_mut().query::<(Entity, &Choice)>();
        query
            .iter(app.world())
            .map(|(entity, choice)| (entity, *choice))
            .collect()
    }

    fn click(app: &mut App, choice: Choice) -> Screen {
        let (entity, _) = choices(app)
            .into_iter()
            .find(|(_, other)| *other == choice)
            .unwrap();
        app.world_mut().trigger(Activate { entity });
        app.update();
        *app.world().resource::<State<Screen>>().get()
    }

    #[test]
    fn enter_starts_the_game_and_escape_opens_the_menu() {
        let mut app = app(Screen::Start);
        assert_eq!(press(&mut app, KeyCode::Escape), Screen::Start);
        assert_eq!(press(&mut app, KeyCode::Enter), Screen::Playing);
        assert_eq!(press(&mut app, KeyCode::Enter), Screen::Playing);
        assert_eq!(press(&mut app, KeyCode::Escape), Screen::Paused);
        assert_eq!(press(&mut app, KeyCode::Escape), Screen::Playing);
    }

    #[test]
    fn escape_puts_the_tool_away_first() {
        let mut app = app(Screen::Playing);
        app.insert_resource(Tool::Demolish);
        assert_eq!(press(&mut app, KeyCode::Escape), Screen::Playing);
        assert_eq!(*app.world().resource::<Tool>(), Tool::None);
        assert_eq!(press(&mut app, KeyCode::Escape), Screen::Paused);
    }

    #[test]
    fn every_menu_closes_with_its_buttons() {
        for (screen, choice) in [
            (Screen::Start, Choice::Play),
            (Screen::Paused, Choice::Play),
            (Screen::Paused, Choice::StartOver),
            (Screen::Ended, Choice::StartOver),
        ] {
            let mut app = app(screen);
            assert_eq!(click(&mut app, choice), Screen::Playing);
            assert_eq!(choices(&mut app), []);
        }
    }

    #[test]
    fn only_a_new_season_forgets_the_old_one() {
        for (choice, day) in [(Choice::Play, 2), (Choice::StartOver, 1)] {
            let mut app = app(Screen::Paused);
            let mut resort = app.world_mut().resource_mut::<CurrentResort>();
            (0..simulation::DAY).for_each(|_| resort.step());
            click(&mut app, choice);
            assert_eq!(app.world().resource::<CurrentResort>().day(), day);
        }
        let mut app = app(Screen::Ended);
        let mut resort = app.world_mut().resource_mut::<CurrentResort>();
        (0..simulation::DAY).for_each(|_| resort.step());
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.world().resource::<CurrentResort>().day(), 1);
    }

    #[test]
    fn quit_leaves_the_game() {
        let mut app = app(Screen::Start);
        click(&mut app, Choice::Quit);
        assert_eq!(app.world().resource::<Messages<AppExit>>().len(), 1);
    }

    #[test]
    fn money_is_easy_to_read() {
        let amounts = [0, 60, 999, 1000, 12_345, 1_234_567, -60, -1500];
        let texts = [
            "$0",
            "$60",
            "$999",
            "$1,000",
            "$12,345",
            "$1,234,567",
            "-$60",
            "-$1,500",
        ];
        assert_eq!(amounts.map(money), texts);
    }

    #[test]
    fn a_lost_season_names_what_is_missing() {
        assert_eq!(
            missing(&Resort::new(7)),
            "You needed 60 more happy guests and $7,500."
        );
        assert_eq!(missing(&simulation::full_resort(7)).matches('$').count(), 0);
    }
}
