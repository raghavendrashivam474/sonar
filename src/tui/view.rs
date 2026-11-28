//! # SONAR — Terminal UI Layout & Widget Rendering
//!
//! Renders the SONAR banner, NOW PLAYING track details, live frequency spectrum,
//! playback progress bar, volume status, and keyboard shortcut footer.

use crate::playback::PlaybackSnapshot;
use crate::tui::theme::Theme;
use crate::visualization::SpectrumState;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Gauge, Paragraph};
use ratatui::Frame;

const ASCII_BANNER: &str = r#"
 ███████╗ ██████╗ ███╗   ██╗ █████╗ ██████╗ 
 ██╔════╝██╔═══██╗████╗  ██║██╔══██╗██╔══██╗
 ███████╗██║   ██║██╔██╗ ██║███████║██████╔╝
 ╚════██║██║   ██║██║╚██╗██║██╔══██║██╔══██╗
 ███████║╚██████╔╝██║ ╚████║██║  ██║██║  ██║
 ╚══════╝ ╚═════╝ ╚═╝  ╚═══╝╚═╝  ╚═╝╚═╝  ╚═╝"#;

/// Main draw function rendering all UI panels into the Ratatui frame.
pub fn draw_ui(frame: &mut Frame<'_>, snapshot: &PlaybackSnapshot, spectrum: &SpectrumState) {
    let size = frame.area();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(size);

    draw_header(frame, chunks[0]);
    draw_player_panel(frame, chunks[1], snapshot, spectrum);
    draw_footer(frame, chunks[2], snapshot);
}

fn draw_header(frame: &mut Frame<'_>, area: Rect) {
    let banner_widget = Paragraph::new(ASCII_BANNER)
        .style(Theme::title_style())
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::NONE));
    frame.render_widget(banner_widget, area);
}

fn draw_player_panel(
    frame: &mut Frame<'_>,
    area: Rect,
    snapshot: &PlaybackSnapshot,
    spectrum: &SpectrumState,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Theme::block_style())
        .title(Span::styled(" SONAR — NOW PLAYING ", Theme::title_style()))
        .title_alignment(Alignment::Left);

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let panel_chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3), // Title & Artist
            Constraint::Length(2), // Format & Codec details
            Constraint::Length(3), // Spectrum Visualizer
            Constraint::Length(2), // Progress Gauge & Timers
            Constraint::Length(2), // Volume & Status Badges
        ])
        .split(inner);

    // 1. Title & Artist
    let (title, artist, album) = match snapshot.metadata {
        Some(ref meta) => {
            let t = meta.tags.title.as_deref().unwrap_or("Unknown Title");
            let a = meta.tags.artist.as_deref().unwrap_or("Unknown Artist");
            let al = meta.tags.album.as_deref().unwrap_or("");
            (t, a, al)
        }
        None => ("No Track Loaded", "Press 'O' or load file", ""),
    };

    let title_line = Line::from(vec![
        Span::styled(title, Theme::text_bold()),
        Span::raw("  —  "),
        Span::styled(artist, Theme::title_style()),
        if !album.is_empty() {
            Span::styled(format!("  [{album}]"), Theme::text_muted())
        } else {
            Span::raw("")
        },
    ]);
    frame.render_widget(Paragraph::new(title_line), panel_chunks[0]);

    // 2. Format details
    let format_desc = match snapshot.metadata {
        Some(ref meta) => format!(
            "{} | {} Hz | {} | Bit Depth: {}",
            meta.track.codec,
            meta.track.sample_rate,
            meta.track.channel_layout.as_deref().unwrap_or("Stereo"),
            meta.track
                .bit_depth
                .map(|b| format!("{b}-bit"))
                .unwrap_or_else(|| "N/A".into())
        ),
        None => "No format loaded".to_string(),
    };
    let format_para = Paragraph::new(Span::styled(format_desc, Theme::text_muted()));
    frame.render_widget(format_para, panel_chunks[1]);

    // 3. Spectrum Visualizer
    let bars_text = spectrum.render_ascii_bars();
    let viz_line = Line::from(vec![
        Span::styled("   ", Theme::text_muted()),
        Span::styled(bars_text, Style::default().fg(Theme::SECONDARY)),
    ]);
    frame.render_widget(Paragraph::new(viz_line), panel_chunks[2]);

    // 4. Progress Gauge & Timers
    let elapsed_sec = snapshot.elapsed.as_secs();
    let elapsed_str = format!("{:02}:{:02}", elapsed_sec / 60, elapsed_sec % 60);
    let total_str = match snapshot.total_duration {
        Some(d) => {
            let s = d.as_secs();
            format!("{:02}:{:02}", s / 60, s % 60)
        }
        None => "--:--".to_string(),
    };

    let progress_ratio = snapshot.progress_ratio();
    let gauge_label = format!("{elapsed_str}  /  {total_str}");
    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(Theme::ACCENT).bg(Theme::BG_PANEL))
        .ratio(progress_ratio)
        .label(gauge_label);
    frame.render_widget(gauge, panel_chunks[3]);

    // 5. Volume & Status Badges
    let state_badge = format!("[ {} ]", snapshot.state);
    let vol_pct = (snapshot.volume * 100.0).round() as u32;
    let mute_tag = if snapshot.is_muted { " (MUTED)" } else { "" };
    let vol_text = format!(
        "Volume: {vol_pct}%{mute_tag} | Device: {}",
        snapshot.device_name
    );

    let status_line = Line::from(vec![
        Span::styled(state_badge, Theme::title_style()),
        Span::raw("   "),
        Span::styled(vol_text, Theme::text_muted()),
    ]);
    frame.render_widget(Paragraph::new(status_line), panel_chunks[4]);
}

fn draw_footer(frame: &mut Frame<'_>, area: Rect, snapshot: &PlaybackSnapshot) {
    let keymap_text = "SPACE Play/Pause | S Stop | +/- Volume | M Mute | Q Quit";
    let status_msg = if snapshot.underruns > 0 {
        format!(" (Underruns: {})", snapshot.underruns)
    } else {
        String::new()
    };

    let footer = Paragraph::new(format!("{keymap_text}{status_msg}"))
        .style(Theme::text_muted())
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::TOP)
                .border_style(Theme::block_style()),
        );
    frame.render_widget(footer, area);
}
