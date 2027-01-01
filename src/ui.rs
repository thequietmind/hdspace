use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style, Styled, Stylize};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::donut::{DOTS_PER_COLUMN, DOTS_PER_ROW, Donut, HOLE_RATIO, gradient_color};
use crate::drives::Drive;

const NAME_ROWS: u16 = 1;
const CAPTION_ROWS: u16 = 1;
const GAP_ROWS: u16 = 1;
const GAP_COLUMNS: u16 = 2;
const MIN_DONUT_ROWS: u16 = 6;
const MUTED: Color = Color::Rgb(140, 145, 165);

struct Grid {
    columns: u16,
    rows: u16,
    donut_rows: u16,
}

pub fn render(drives: &[Drive], area: Rect, buf: &mut Buffer) {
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
    Line::from("hdspace · q to quit")
        .fg(MUTED)
        .centered()
        .render(footer, buf);

    if drives.is_empty() {
        Line::from("No drives found").centered().render(body, buf);
        return;
    }

    let grid = best_grid(drives.len() as u16, body);
    if grid.donut_rows < MIN_DONUT_ROWS {
        render_list(drives, body, buf);
    } else {
        render_grid(drives, &grid, body, buf);
    }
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

fn render_grid(drives: &[Drive], grid: &Grid, area: Rect, buf: &mut Buffer) {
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
            render_tile(drive, grid.donut_rows, tile, buf);
        }
    }
}

fn render_tile(drive: &Drive, donut_rows: u16, tile: Rect, buf: &mut Buffer) {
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

fn usage_style(drive: &Drive) -> Style {
    Style::new().fg(gradient_color(drive.used_ratio())).bold()
}

fn format_percent(drive: &Drive) -> String {
    format!("{:.0}%", drive.used_ratio() * 100.0)
}

/// Uses decimal units, like Finder.
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == UNITS.len() - 1 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drives(count: usize) -> Vec<Drive> {
        (0..count)
            .map(|i| Drive {
                name: format!("Drive{i}"),
                total_bytes: 5_000_000_000_000,
                free_bytes: 800_000_000_000,
            })
            .collect()
    }

    fn screen(drives: &[Drive], width: u16, height: u16) -> String {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        render(drives, area, &mut buf);
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }

    #[test]
    fn every_drive_is_shown_in_a_roomy_window() {
        let screen = screen(&drives(6), 150, 45);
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
        let standard = screen(&drives(6), 80, 24);
        assert_eq!(standard.matches(" 4.2 TB of 5.0 TB ").count(), 6);

        let narrow = screen(&drives(6), 15, 70);
        assert_eq!(narrow.matches(" 800 GB free ").count(), 6);
    }

    #[test]
    fn small_window_falls_back_to_a_list() {
        let screen = screen(&drives(6), 40, 8);
        assert_eq!(screen.matches("84%").count(), 6);
        assert!(!screen.contains("used"));
    }

    #[test]
    fn any_window_size_renders_without_panicking() {
        for count in 0..8 {
            let drives = drives(count);
            for width in 0..90 {
                for height in 0..40 {
                    screen(&drives, width, height);
                }
            }
        }
    }

    #[test]
    fn bytes_use_finder_style_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(293_837_746_176), "294 GB");
        assert_eq!(format_bytes(999_600_000_000), "1.0 TB");
        assert_eq!(format_bytes(5_000_964_280_320), "5.0 TB");
    }
}
