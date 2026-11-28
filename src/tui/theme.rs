//! # SONAR — Terminal UI Theme & Color Palette
//!
//! Restrained cyan/green visual identity for SONAR.

use ratatui::style::{Color, Modifier, Style};

/// Standard color palette for the SONAR terminal experience.
pub struct Theme;

impl Theme {
    pub const ACCENT: Color = Color::Rgb(0, 220, 180); // Vibrant Cyan/Mint
    pub const ACCENT_DIM: Color = Color::Rgb(0, 140, 115); // Dim Mint
    pub const SECONDARY: Color = Color::Rgb(80, 200, 120); // Emerald Green
    pub const BG_PANEL: Color = Color::Rgb(18, 22, 26); // Dark Slate
    pub const TEXT_MAIN: Color = Color::Rgb(240, 245, 245); // Soft White
    pub const TEXT_MUTED: Color = Color::Rgb(120, 140, 145); // Slate Gray
    pub const WARN: Color = Color::Rgb(245, 180, 50); // Warm Amber
    pub const ERROR: Color = Color::Rgb(240, 70, 70); // Soft Red

    #[must_use]
    pub fn title_style() -> Style {
        Style::default()
            .fg(Self::ACCENT)
            .add_modifier(Modifier::BOLD)
    }

    #[must_use]
    pub fn text_bold() -> Style {
        Style::default()
            .fg(Self::TEXT_MAIN)
            .add_modifier(Modifier::BOLD)
    }

    #[must_use]
    pub fn text_muted() -> Style {
        Style::default().fg(Self::TEXT_MUTED)
    }

    #[must_use]
    pub fn block_style() -> Style {
        Style::default().fg(Self::ACCENT_DIM)
    }
}
