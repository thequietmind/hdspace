mod donut;
mod drives;
mod settings;
mod table;
mod text;
mod ui;

use std::io;
use std::time::{Duration, Instant};

use clap::Parser;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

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
    loop {
        let drives = drives::read_drives()?;
        let next_refresh = Instant::now() + REFRESH_INTERVAL;

        loop {
            terminal
                .draw(|frame| ui::render(&drives, &settings, frame.area(), frame.buffer_mut()))?;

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
                }
            }
        }
    }
}

fn is_quit(key: KeyEvent) -> bool {
    let ctrl_c = key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
    ctrl_c || matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
}
