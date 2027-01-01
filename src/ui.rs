use clap::ValueEnum;
use ratatui::buffer::Buffer;
use ratatui::layout::{Flex, Layout, Rect};
use ratatui::style::{Styled, Stylize};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::donut::{DOTS_PER_COLUMN, DOTS_PER_ROW, Donut, DonutStyle, HOLE_RATIO};
use crate::drives::Drive;
use crate::settings::Settings;
use crate::table::DriveTable;
use crate::text::{MUTED, format_bytes, format_percent, usage_style};

const NAME_ROWS: u16 = 1;
const CAPTION_ROWS: u16 = 1;
const GAP_ROWS: u16 = 1;
const EXTRA_TABLE_GAP_ROWS: u16 = 2;
const GAP_COLUMNS: u16 = 2;
const MIN_DONUT_ROWS: u16 = 6;

#[derive(Debug, Clone, Copy, PartialEq, ValueEnum)]
pub enum View {
    Donuts,
    Table,
    Both,
}

impl View {
    pub fn next(self) -> Self {
        match self {
            Self::Donuts => Self::Table,
            Self::Table => Self::Both,
            Self::Both => Self::Donuts,
        }
    }
}

struct Grid {
    columns: u16,
    rows: u16,
    donut_rows: u16,
}

impl Grid {
    fn height(&self) -> u16 {
        self.rows * (NAME_ROWS + self.donut_rows + CAPTION_ROWS + GAP_ROWS)
    }
}

pub fn render(drives: &[Drive], settings: &Settings, area: Rect, buf: &mut Buffer) {
    if area.is_empty() {
        return;
    }
    let body = Rect {
        height: area.height - 1,
        ..area
    };
    let footer = Rect {
        y: area.bottom() - 1,
        height: 1,
        ..area
    };
    Line::from(help_text(area.width))
        .fg(MUTED)
        .centered()
        .render(footer, buf);

    if drives.is_empty() {
        Line::from("No drives found").centered().render(body, buf);
        return;
    }

    let rendered = match settings.view {
        View::Donuts => render_donuts(drives, settings, body, buf),
        View::Table => render_table(drives, settings, body, buf),
        View::Both => {
            render_both(drives, settings, body, buf) || render_table(drives, settings, body, buf)
        }
    };
    if !rendered {
        render_list(drives, body, buf);
    }
}

fn help_text(width: u16) -> &'static str {
    const FULL: &str = "hdspace · t: view · b: bars · d: donuts · q: quit";
    const SHORT: &str = "hdspace · t: view · q: quit";
    if FULL.chars().count() <= usize::from(width) {
        FULL
    } else {
        SHORT
    }
}

/// Returns `false` without drawing when the donuts do not fit.
fn render_donuts(drives: &[Drive], settings: &Settings, area: Rect, buf: &mut Buffer) -> bool {
    let grid = best_grid(drives.len() as u16, area);
    if grid.donut_rows < MIN_DONUT_ROWS {
        return false;
    }
    render_grid(drives, &grid, settings.donuts, area, buf);
    true
}

/// Returns `false` without drawing when the table does not fit.
fn render_table(drives: &[Drive], settings: &Settings, area: Rect, buf: &mut Buffer) -> bool {
    let Some(table) = DriveTable::fitting(drives, settings.bars, area.width, area.height) else {
        return false;
    };
    table.render(area, buf);
    true
}

/// Returns `false` without drawing when the donuts and table do not both fit.
fn render_both(drives: &[Drive], settings: &Settings, area: Rect, buf: &mut Buffer) -> bool {
    let Some(table) = DriveTable::fitting(drives, settings.bars, area.width, area.height) else {
        return false;
    };
    let table_rows = table.height() as u16;
    let space_for_donuts = Rect {
        height: area.height - table_rows,
        ..area
    };
    let grid = best_grid(drives.len() as u16, space_for_donuts);
    if grid.donut_rows < MIN_DONUT_ROWS {
        return false;
    }

    let spare_rows = space_for_donuts.height - grid.height();
    let [donut_area, table_area] = Layout::vertical([grid.height(), table_rows])
        .flex(Flex::Center)
        .spacing(spare_rows.min(EXTRA_TABLE_GAP_ROWS))
        .areas(area);
    render_grid(drives, &grid, settings.donuts, donut_area, buf);
    table.render(table_area, buf);
    true
}

fn best_grid(count: u16, area: Rect) -> Grid {
    (1..=count)
        .map(|columns| {
            let rows = count.div_ceil(columns);
            let available_columns = (area.width / columns).saturating_sub(GAP_COLUMNS);
            let available_rows =
                (area.height / rows).saturating_sub(NAME_ROWS + CAPTION_ROWS + GAP_ROWS);
            let rows_that_fit_width = available_columns * DOTS_PER_COLUMN / DOTS_PER_ROW;
            Grid {
                columns,
                rows,
                donut_rows: available_rows.min(rows_that_fit_width),
            }
        })
        .max_by_key(|grid| grid.donut_rows)
        .expect("there is at least one drive")
}

fn render_grid(drives: &[Drive], grid: &Grid, style: DonutStyle, area: Rect, buf: &mut Buffer) {
    let tile_width = area.width / grid.columns;
    let tile_height = area.height / grid.rows;

    for (row, row_drives) in drives.chunks(usize::from(grid.columns)).enumerate() {
        let left = area.x + (area.width - tile_width * row_drives.len() as u16) / 2;
        for (column, drive) in row_drives.iter().enumerate() {
            let tile = Rect::new(
                left + column as u16 * tile_width,
                area.y + row as u16 * tile_height,
                tile_width,
                tile_height,
            );
            render_tile(drive, grid.donut_rows, style, tile, buf);
        }
    }
}

fn render_tile(drive: &Drive, donut_rows: u16, style: DonutStyle, tile: Rect, buf: &mut Buffer) {
    let donut_columns = donut_rows * DOTS_PER_ROW / DOTS_PER_COLUMN;
    let content_rows = NAME_ROWS + donut_rows + CAPTION_ROWS;
    let top = tile.y + (tile.height - content_rows) / 2;
    let text_row = |y| Rect::new(tile.x + 1, y, tile.width - GAP_COLUMNS, 1);

    Line::from(drive.name.as_str())
        .bold()
        .centered()
        .render(text_row(top), buf);

    let donut = Rect::new(
        tile.x + (tile.width - donut_columns) / 2,
        top + NAME_ROWS,
        donut_columns,
        donut_rows,
    );
    Donut {
        used_ratio: drive.used_ratio(),
        style,
    }
    .render(donut, buf);
    render_center(drive, donut, buf);

    let caption_area = text_row(donut.bottom());
    Line::from(caption(drive, caption_area.width))
        .fg(MUTED)
        .centered()
        .render(caption_area, buf);
}

/// Picks the most detailed caption that fits, since a clipped size is misleading.
fn caption(drive: &Drive, width: u16) -> String {
    let used = format_bytes(drive.used_bytes());
    let total = format_bytes(drive.total_bytes);
    [
        format!("{used} of {total} used"),
        format!("{used} of {total}"),
    ]
    .into_iter()
    .find(|caption| caption.len() <= usize::from(width))
    .unwrap_or_else(|| format!("{} free", format_bytes(drive.free_bytes)))
}

fn render_center(drive: &Drive, donut: Rect, buf: &mut Buffer) {
    let percent = Line::from(format_percent(drive).set_style(usage_style(drive))).centered();
    let free = Line::from(format!("{} free", format_bytes(drive.free_bytes))).centered();
    let middle = donut.y + (donut.height - 1) / 2;
    let hole_columns = (f64::from(donut.width) * HOLE_RATIO) as usize;

    // The hole narrows away from its middle row, so text needs a margin.
    if free.width() + 4 <= hole_columns {
        percent.render(
            Rect {
                y: middle,
                height: 1,
                ..donut
            },
            buf,
        );
        free.render(
            Rect {
                y: middle + 1,
                height: 1,
                ..donut
            },
            buf,
        );
    } else {
        percent.render(
            Rect {
                y: middle,
                height: 1,
                ..donut
            },
            buf,
        );
    }
}

fn render_list(drives: &[Drive], area: Rect, buf: &mut Buffer) {
    for (drive, row) in drives.iter().zip(area.rows()) {
        Line::from(vec![
            format!("{:>4} ", format_percent(drive)).set_style(usage_style(drive)),
            format!("{:>7} free  ", format_bytes(drive.free_bytes)).into(),
            drive.name.as_str().bold(),
        ])
        .render(row, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::BarStyle;

    fn drives(count: usize) -> Vec<Drive> {
        (0..count)
            .map(|i| Drive {
                name: format!("Drive{i}"),
                total_bytes: 5_000_000_000_000,
                free_bytes: 800_000_000_000,
            })
            .collect()
    }

    fn screen(drives: &[Drive], view: View, width: u16, height: u16) -> String {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        let settings = Settings {
            view,
            bars: BarStyle::Hash,
            donuts: DonutStyle::Dots,
        };
        render(drives, &settings, area, &mut buf);
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn every_drive_is_shown_in_a_roomy_window() {
        let screen = screen(&drives(6), View::Donuts, 150, 45);
        for i in 0..6 {
            assert!(screen.contains(&format!("Drive{i}")));
        }
        assert_eq!(screen.matches("4.2 TB of 5.0 TB used").count(), 6);
        assert_eq!(screen.matches("800 GB free").count(), 6);
    }

    #[test]
    fn center_text_does_not_recolor_the_ring() {
        let drive = &drives(1)[0];
        let area = Rect::new(0, 0, 40, 20);
        let mut ring = Buffer::empty(area);
        Donut {
            used_ratio: drive.used_ratio(),
            style: DonutStyle::Dots,
        }
        .render(area, &mut ring);

        let mut with_text = ring.clone();
        render_center(drive, area, &mut with_text);

        for (before, after) in ring.content.iter().zip(&with_text.content) {
            if before.symbol() != " " {
                assert_eq!(before, after);
            }
        }
    }

    #[test]
    fn captions_are_never_clipped() {
        let standard = screen(&drives(6), View::Donuts, 80, 24);
        assert_eq!(standard.matches(" 4.2 TB of 5.0 TB ").count(), 6);

        let narrow = screen(&drives(6), View::Donuts, 15, 70);
        assert_eq!(narrow.matches(" 800 GB free ").count(), 6);
    }

    #[test]
    fn small_window_falls_back_to_a_list() {
        let screen = screen(&drives(6), View::Donuts, 40, 8);
        assert_eq!(screen.matches("84%").count(), 6);
        assert!(!screen.contains("used"));
    }

    #[test]
    fn any_window_size_renders_without_panicking() {
        for count in 0..8 {
            let drives = drives(count);
            for width in 0..90 {
                for height in 0..40 {
                    for view in [View::Donuts, View::Table, View::Both] {
                        screen(&drives, view, width, height);
                    }
                }
            }
        }
    }

    #[test]
    fn table_view_shows_bars_without_donuts() {
        let screen = screen(&drives(6), View::Table, 100, 30);
        assert_eq!(screen.matches('[').count(), 6);
        assert!(!screen.contains('⣿'));
    }

    #[test]
    fn both_view_shows_donuts_and_table() {
        let screen = screen(&drives(6), View::Both, 150, 45);
        assert_eq!(screen.matches('[').count(), 6);
        assert_eq!(screen.matches("4.2 TB of 5.0 TB").count(), 6);
    }

    #[test]
    fn both_view_centers_donuts_and_table_as_a_group() {
        let (width, height) = (243, 59);
        let screen: Vec<char> = screen(&drives(5), View::Both, width, height)
            .chars()
            .collect();
        let rows: Vec<String> = screen
            .chunks(usize::from(width))
            .map(String::from_iter)
            .collect();
        let row_with = |text: &str| rows.iter().position(|row| row.contains(text)).unwrap();

        assert_eq!(row_with("╭") - row_with("4.2 TB of 5.0 TB"), 4);

        let blank_above = row_with("Drive0");
        let blank_below = row_with("hdspace") - row_with("╰") - 1;
        assert!(blank_above.abs_diff(blank_below) <= 1);
    }

    #[test]
    fn both_view_keeps_only_the_table_when_short() {
        let screen = screen(&drives(6), View::Both, 80, 14);
        assert_eq!(screen.matches('[').count(), 6);
        assert!(!screen.contains('⣿'));
    }

    #[test]
    fn switching_views_returns_to_the_start() {
        let views = [View::Donuts, View::Table, View::Both, View::Donuts];
        for pair in views.windows(2) {
            assert_eq!(pair[0].next(), pair[1]);
        }
    }
}
