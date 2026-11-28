//! # SONAR — Interactive Terminal UI Application Loop
//!
//! Dispatches keyboard events (`Space`, `S`, `+`/`-`, `M`, `Q`) to the
//! [`PlaybackDataSource`] and renders at a smooth 30 FPS tick rate.

use crate::playback::{PlaybackCommand, PlaybackDataSource};
use crate::tui::terminal::TerminalGuard;
use crate::tui::view::draw_ui;
use crate::visualization::SpectrumState;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use std::io;
use std::time::Duration;

/// Runs the interactive terminal UI event loop until user quits (`Q` or `Esc`).
pub fn run_app<P: PlaybackDataSource>(mut player: P, spectrum: SpectrumState) -> io::Result<()> {
    let (mut terminal, _guard) = TerminalGuard::init()?;
    let tick_rate = Duration::from_millis(33); // ~30 FPS

    loop {
        let snapshot = player.snapshot();
        terminal.draw(|f| draw_ui(f, &snapshot, &spectrum))?;

        if event::poll(tick_rate)? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => {
                            let _ = player.execute(PlaybackCommand::Shutdown);
                            break;
                        }
                        KeyCode::Char(' ') => {
                            let _ = player.execute(PlaybackCommand::TogglePlayPause);
                        }
                        KeyCode::Char('s') | KeyCode::Char('S') => {
                            let _ = player.execute(PlaybackCommand::Stop);
                        }
                        KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Up => {
                            let _ = player.execute(PlaybackCommand::VolumeUp(0.05));
                        }
                        KeyCode::Char('-') | KeyCode::Char('_') | KeyCode::Down => {
                            let _ = player.execute(PlaybackCommand::VolumeDown(0.05));
                        }
                        KeyCode::Char('m') | KeyCode::Char('M') => {
                            let _ = player.execute(PlaybackCommand::ToggleMute);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::PlaybackSnapshot;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    #[test]
    fn test_headless_tui_rendering_with_test_backend() {
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();

        let snapshot = PlaybackSnapshot::empty();
        let spectrum = SpectrumState::new();

        let res = terminal.draw(|f| draw_ui(f, &snapshot, &spectrum));
        assert!(res.is_ok());

        let buffer = terminal.backend().buffer();
        let text: String = buffer.content().iter().map(|cell| cell.symbol()).collect();

        assert!(text.contains("SONAR"));
        assert!(text.contains("NOW PLAYING"));
        assert!(text.contains("SPACE Play/Pause"));
    }
}
