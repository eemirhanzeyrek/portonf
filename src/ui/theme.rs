use ratatui::style::{Color, Modifier, Style};

use crate::model::ProcessCategory;

pub const ACCENT: Color = Color::Cyan;
pub const BORDER: Color = Color::DarkGray;
pub const BORDER_ACTIVE: Color = Color::Cyan;
pub const TEXT_MUTED: Color = Color::DarkGray;
pub const TEXT_BRIGHT: Color = Color::White;
pub const SUCCESS: Color = Color::Green;
pub const WARNING: Color = Color::Yellow;
pub const DANGER: Color = Color::Red;
pub const HIGHLIGHT_BG: Color = Color::Rgb(32, 46, 62);

pub fn category_color(cat: ProcessCategory) -> Color {
    match cat {
        ProcessCategory::DevServer => Color::Green,
        ProcessCategory::Database => Color::Cyan,
        ProcessCategory::Container => Color::Blue,
        ProcessCategory::System => Color::Yellow,
        ProcessCategory::Other => Color::Gray,
    }
}

pub fn header_brand() -> Style {
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}

pub fn table_header() -> Style {
    Style::default()
        .fg(Color::Gray)
        .add_modifier(Modifier::BOLD)
}

pub fn row_selected() -> Style {
    Style::default()
        .bg(HIGHLIGHT_BG)
        .fg(TEXT_BRIGHT)
        .add_modifier(Modifier::BOLD)
}

pub fn badge_on() -> Style {
    Style::default()
        .fg(Color::Black)
        .bg(ACCENT)
        .add_modifier(Modifier::BOLD)
}

pub fn badge_off() -> Style {
    Style::default().fg(Color::Gray)
}

pub fn key_style() -> Style {
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}
