mod donut;
mod drives;
mod table;
mod text;
mod ui;

use std::io;
use std::time::{Duration, Instant};

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use ui::View;

const REFRESH_INTERVAL: Duration = Duration::from_secs(2);

fn main() -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = run(&mut terminal);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut view = View::Donuts;

    loop {
        let drives = drives::read_drives()?;
        let next_refresh = Instant::now() + REFRESH_INTERVAL;

        loop {
            terminal.draw(|frame| ui::render(&drives, view, frame.area(), frame.buffer_mut()))?;

            if !event::poll(next_refresh.saturating_duration_since(Instant::now()))? {
                break;
            }
            if let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                if is_quit(key) {
                    return Ok(());
                }
                if key.code == KeyCode::Char('t') {
                    view = view.next();
                }
            }
        }
    }
}

fn is_quit(key: KeyEvent) -> bool {
    let ctrl_c = key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
    ctrl_c || matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
}
