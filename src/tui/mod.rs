//! # SONAR — Terminal User Interface Subsystem (S4.4 & S4.5)

pub mod app;
pub mod terminal;
pub mod theme;
pub mod view;

pub use app::run_app;
pub use terminal::TerminalGuard;
pub use theme::Theme;
pub use view::draw_ui;
