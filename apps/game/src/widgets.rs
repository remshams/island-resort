//! The look of buttons, panels, text and amounts of money, which menus and the game share
use bevy::{picking::hover::Hovered, prelude::*, ui_widgets::Button};
use simulation::Kind;

pub const PANEL: Color = Color::srgba(0.02, 0.11, 0.15, 0.86);
pub const BRIGHT: Color = Color::srgb(1.0, 0.97, 0.90);
pub const FAINT: Color = Color::srgb(0.70, 0.80, 0.80);
pub const GOOD: Color = Color::srgb(0.45, 0.85, 0.50);
pub const BAD: Color = Color::srgb(1.0, 0.45, 0.38);
const BUTTON: Color = Color::srgba(0.12, 0.30, 0.35, 0.95);
const HOVERED: Color = Color::srgba(0.20, 0.45, 0.50, 0.95);
const CHOSEN: Color = Color::srgba(0.85, 0.50, 0.15, 0.95);

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, color_buttons);
}

/// Each kind of building has one color for its roof, its button and the sign above the heads of
/// guests who miss it.
pub fn color(kind: Kind) -> Color {
    match kind {
        Kind::Bungalow => Color::srgb(0.88, 0.32, 0.25),
        Kind::SnackBar => Color::srgb(0.98, 0.75, 0.15),
        Kind::BeachBar => Color::srgb(0.15, 0.75, 0.80),
    }
}

/// The button of the tool or speed that is in use
#[derive(Component, Default, PartialEq)]
pub struct Chosen(pub bool);

pub fn text(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text),
        TextFont::from_font_size(size),
        TextColor(color),
        // Only buttons and panels react to the mouse.
        Pickable::IGNORE,
    )
}

pub fn panel(node: Node) -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(px(14), px(10)),
            border_radius: BorderRadius::all(px(10)),
            ..node
        },
        BackgroundColor(PANEL),
    )
}

/// A button without its content. It triggers `Activate` when the player clicks it.
pub fn button(node: Node) -> impl Bundle {
    (
        Button,
        Hovered::default(),
        Chosen::default(),
        Node {
            padding: UiRect::axes(px(12), px(8)),
            border_radius: BorderRadius::all(px(8)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..node
        },
        BackgroundColor(BUTTON),
    )
}

/// Changes a text only when it is different, because every change costs a new layout.
pub fn write(text: &mut Mut<Text>, new: impl AsRef<str>) {
    if text.0 != new.as_ref() {
        text.0 = new.as_ref().into();
    }
}

type ButtonChanged = Or<(Changed<Hovered>, Changed<Chosen>)>;

fn color_buttons(mut buttons: Query<(&Hovered, &Chosen, &mut BackgroundColor), ButtonChanged>) {
    for (hovered, chosen, mut color) in &mut buttons {
        color.0 = match (chosen.0, hovered.get()) {
            (true, _) => CHOSEN,
            (false, true) => HOVERED,
            (false, false) => BUTTON,
        };
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
