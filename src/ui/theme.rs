use ratatui::style::{Color, Modifier, Style};

use crate::config::ThemeName;
use crate::model::ProcessCategory;

pub const BORDER: Color = Color::DarkGray;
pub const TEXT_MUTED: Color = Color::DarkGray;
pub const TEXT_BRIGHT: Color = Color::White;
pub const SUCCESS: Color = Color::Green;
pub const WARNING: Color = Color::Yellow;
pub const DANGER: Color = Color::Red;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub accent: Color,
    pub highlight_bg: Color,
}

impl Palette {
    pub fn from_theme(theme: ThemeName) -> Self {
        match theme {
            ThemeName::Cyan => Self {
                accent: Color::Cyan,
                highlight_bg: Color::Rgb(32, 46, 62),
            },
            ThemeName::Emerald => Self {
                accent: Color::Green,
                highlight_bg: Color::Rgb(26, 52, 40),
            },
            ThemeName::Amber => Self {
                accent: Color::Yellow,
                highlight_bg: Color::Rgb(58, 48, 24),
            },
            ThemeName::Rose => Self {
                accent: Color::Magenta,
                highlight_bg: Color::Rgb(56, 30, 50),
            },
            ThemeName::Mono => Self {
                accent: Color::White,
                highlight_bg: Color::Rgb(52, 52, 56),
            },
        }
    }

    pub fn header_brand(self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn row_selected(self) -> Style {
        Style::default()
            .bg(self.highlight_bg)
            .fg(TEXT_BRIGHT)
            .add_modifier(Modifier::BOLD)
    }

    pub fn badge_on(self) -> Style {
        Style::default()
            .fg(Color::Black)
            .bg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn key_style(self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }
}

pub fn category_color(cat: ProcessCategory) -> Color {
    match cat {
        ProcessCategory::DevServer => Color::Green,
        ProcessCategory::Database => Color::Cyan,
        ProcessCategory::Container => Color::Blue,
        ProcessCategory::System => Color::Yellow,
        ProcessCategory::Other => Color::Gray,
    }
}

pub fn table_header() -> Style {
    Style::default()
        .fg(Color::Gray)
        .add_modifier(Modifier::BOLD)
}

pub fn badge_off() -> Style {
    Style::default().fg(Color::Gray)
}
