mod donut;
mod drives;
mod images;
mod settings;
mod table;
mod text;
mod ui;

use std::io;
use std::time::{Duration, Instant};

use clap::Parser;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use images::{DonutImages, detect_cell_size};
use settings::Settings;

const REFRESH_INTERVAL: Duration = Duration::from_secs(2);

fn main() -> io::Result<()> {
    let settings = Settings::parse();
    let mut terminal = ratatui::try_init()?;
    let result = run(&mut terminal, settings);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, mut settings: Settings) -> io::Result<()> {
    let mut images = DonutImages::new(None);
    let mut drives = drives::read_drives()?;

    loop {
        let next_refresh = Instant::now() + REFRESH_INTERVAL;

        loop {
            images.set_cell_size(detect_cell_size());
            terminal.draw(|frame| {
                let area = frame.area();
                ui::render(&drives, &settings, &mut images, area, frame.buffer_mut());
            })?;

            if !event::poll(next_refresh.saturating_duration_since(Instant::now()))? {
                break;
            }
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                if is_quit(key) {
                    return Ok(());
                }
                if let KeyCode::Char(key) = key.code {
                    settings.handle_key(key);
                    terminal.clear()?;
                }
            }
        }

        let updated_drives = drives::read_drives()?;
        if updated_drives.len() != drives.len() {
            // Images outside the new layout would otherwise stay on screen.
            terminal.clear()?;
        }
        drives = updated_drives;
    }
}

fn is_quit(key: KeyEvent) -> bool {
    let ctrl_c = key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
    ctrl_c || matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
}
