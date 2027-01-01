use clap::ValueEnum;
use ratatui::buffer::Buffer;
use ratatui::layout::{Flex, Layout, Rect};
use ratatui::style::{Color, Style, Styled, Stylize};
use ratatui::text::Line;
use ratatui::widgets::Widget;

use crate::donut::{DOTS_PER_COLUMN, DOTS_PER_ROW, Donut, DonutStyle, Glyphs, HOLE_RATIO};
use crate::drives::Drive;
use crate::images::DonutImages;
use crate::settings::Settings;
use crate::table::DriveTable;
use crate::text::{MUTED, format_bytes, format_percent, usage_style};

// Not `Color::Black`, which terminal themes can redefine.
const BLACK: Color = Color::Rgb(0, 0, 0);
const TEXT_ON_BLACK: Color = Color::Rgb(230, 230, 230);

const NAME_ROWS: u16 = 1;
const CAPTION_ROWS: u16 = 1;
const GAP_ROWS: u16 = 1;
const EXTRA_TABLE_GAP_ROWS: u16 = 2;
const GAP_COLUMNS: u16 = 2;
const MIN_DONUT_ROWS: u16 = 5;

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

#[derive(Debug, Clone, Copy, PartialEq, ValueEnum)]
pub enum Background {
    Black,
    /// The terminal's own background
    Terminal,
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

pub fn render(
    drives: &[Drive],
    settings: &Settings,
    images: &mut DonutImages,
    area: Rect,
    buf: &mut Buffer,
) {
    if area.is_empty() {
        return;
    }
    if settings.background == Background::Black {
        buf.set_style(area, Style::new().fg(TEXT_ON_BLACK).bg(BLACK));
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
    Line::from(help_text(settings, images, area.width))
        .fg(MUTED)
        .centered()
        .render(footer, buf);

    if drives.is_empty() {
        Line::from("No drives found").centered().render(body, buf);
        return;
    }

    let rendered = match settings.view {
        View::Donuts => render_donuts(drives, settings, images, body, buf),
        View::Table => render_table(drives, settings, body, buf),
        View::Both => {
            render_both(drives, settings, images, body, buf)
                || render_table(drives, settings, body, buf)
        }
    };
    if !rendered {
        render_list(drives, body, buf);
    }
}

fn help_text(settings: &Settings, images: &DonutImages, width: u16) -> &'static str {
    const NO_IMAGES: &str =
        "hdspace · t: view · b: bars · d: donuts (smooth needs iTerm2/WezTerm) · q: quit";
    const FULL: &str = "hdspace · t: view · b: bars · d: donuts · q: quit";
    const SHORT: &str = "hdspace · t: view · q: quit";

    let fits = |text: &str| text.chars().count() <= usize::from(width);
    if settings.donuts == DonutStyle::Smooth && !images.is_supported() && fits(NO_IMAGES) {
        NO_IMAGES
    } else if fits(FULL) {
        FULL
    } else {
        SHORT
    }
}

/// Returns `false` without drawing when the donuts do not fit.
fn render_donuts(
    drives: &[Drive],
    settings: &Settings,
    images: &mut DonutImages,
    area: Rect,
    buf: &mut Buffer,
) -> bool {
    let grid = best_grid(drives.len() as u16, area);
    if grid.donut_rows < MIN_DONUT_ROWS {
        return false;
    }
    render_grid(drives, &grid, settings.donuts, images, area, buf);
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
fn render_both(
    drives: &[Drive],
    settings: &Settings,
    images: &mut DonutImages,
    area: Rect,
    buf: &mut Buffer,
) -> bool {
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
    render_grid(drives, &grid, settings.donuts, images, donut_area, buf);
    table.render(table_area, buf);
    true
}

fn best_grid(count: u16, area: Rect) -> Grid {
    let mut grid = (1..=count)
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
        .expect("there is at least one drive");

    // An even number of rows has no middle row for the percentage.
    if grid.donut_rows > 0 && grid.donut_rows.is_multiple_of(2) {
        grid.donut_rows -= 1;
    }
    grid
}

fn render_grid(
    drives: &[Drive],
    grid: &Grid,
    style: DonutStyle,
    images: &mut DonutImages,
    area: Rect,
    buf: &mut Buffer,
) {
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
            render_tile(drive, grid.donut_rows, style, images, tile, buf);
        }
    }
}

fn render_tile(
    drive: &Drive,
    donut_rows: u16,
    style: DonutStyle,
    images: &mut DonutImages,
    tile: Rect,
    buf: &mut Buffer,
) {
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
    let text = render_center(drive, donut, buf);
    let used_ratio = drive.used_ratio();
    let glyphs = match style {
        DonutStyle::Smooth if images.is_supported() => None,
        DonutStyle::Dots | DonutStyle::Smooth => Some(Glyphs::Braille),
        DonutStyle::Solid => Some(Glyphs::Quadrants),
    };
    match glyphs {
        Some(glyphs) => Donut { used_ratio, glyphs }.render(donut, buf),
        None => {
            let area = Rect {
                x: donut.x - 1,
                width: donut.width + 1,
                ..donut
            };
            images.render(used_ratio, text, area, buf);
        }
    }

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

/// Returns the area that the text takes up.
fn render_center(drive: &Drive, donut: Rect, buf: &mut Buffer) -> Rect {
    let percent = Line::from(format_percent(drive).set_style(usage_style(drive)));
    let free = Line::from(format!("{} free", format_bytes(drive.free_bytes)));
    let hole_columns = (f64::from(donut.width) * HOLE_RATIO) as usize;

    // The hole narrows away from its middle row, so text needs a margin.
    let lines = if free.width() + 4 <= hole_columns {
        vec![percent, free]
    } else {
        vec![percent]
    };

    let middle = donut.y + (donut.height - 1) / 2;
    lines
        .into_iter()
        .zip(middle..)
        .map(|(line, y)| {
            let width = line.width() as u16;
            let area = Rect::new(donut.x + (donut.width - width) / 2, y, width, 1);
            line.render(area, buf);
            area
        })
        .reduce(Rect::union)
        .expect("the percentage is always shown")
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
    use crate::images::CellSize;
    use crate::table::BarStyle;
    use ratatui::buffer::CellDiffOption;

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
            background: Background::Black,
        };
        render(
            drives,
            &settings,
            &mut DonutImages::new(None),
            area,
            &mut buf,
        );
        buf.content.iter().map(|cell| cell.symbol()).collect()
    }

    fn rendered_with(background: Background) -> Buffer {
        let area = Rect::new(0, 0, 150, 45);
        let mut buf = Buffer::empty(area);
        let settings = Settings {
            view: View::Both,
            bars: BarStyle::Solid,
            donuts: DonutStyle::Dots,
            background,
        };
        render(
            &drives(2),
            &settings,
            &mut DonutImages::new(None),
            area,
            &mut buf,
        );
        buf
    }

    #[test]
    fn black_background_fills_the_window_and_keeps_text_light() {
        let buf = rendered_with(Background::Black);
        assert!(buf.content.iter().all(|cell| cell.bg == BLACK));
        assert!(buf.content.iter().all(|cell| cell.fg != Color::Reset));
    }

    #[test]
    fn terminal_background_is_left_alone() {
        let buf = rendered_with(Background::Terminal);
        assert!(buf.content.iter().all(|cell| cell.bg == Color::Reset));
        assert!(buf.content.iter().any(|cell| cell.fg == Color::Reset));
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
            glyphs: Glyphs::Braille,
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
    fn percentage_is_in_the_middle_row_of_the_donut() {
        let width = 150;
        for height in 9..=45 {
            let screen: Vec<char> = screen(&drives(1), View::Donuts, width, height)
                .chars()
                .collect();
            let rows: Vec<String> = screen
                .chunks(usize::from(width))
                .map(String::from_iter)
                .collect();
            let is_ring = |row: &String| row.contains(|c| ('\u{2801}'..='\u{28ff}').contains(&c));
            let top = rows.iter().position(is_ring).unwrap();
            let bottom = rows.iter().rposition(is_ring).unwrap();
            let percentage = rows.iter().position(|row| row.contains("84%")).unwrap();
            assert_eq!(percentage - top, bottom - percentage, "height {height}");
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

    #[test]
    fn smooth_donuts_fall_back_to_dots_and_say_why() {
        let settings = Settings {
            view: View::Donuts,
            bars: BarStyle::Hash,
            donuts: DonutStyle::Smooth,
            background: Background::Black,
        };
        let area = Rect::new(0, 0, 80, 24);
        let mut buf = Buffer::empty(area);
        render(
            &drives(2),
            &settings,
            &mut DonutImages::new(None),
            area,
            &mut buf,
        );
        let screen: String = buf.content.iter().map(|cell| cell.symbol()).collect();
        assert!(screen.contains('⣿'));
        assert!(screen.contains("smooth needs iTerm2/WezTerm"));
        assert!(screen.contains("q: quit"));
    }

    #[test]
    fn smooth_donuts_extend_evenly_around_the_percentage() {
        let settings = Settings {
            view: View::Donuts,
            bars: BarStyle::Solid,
            donuts: DonutStyle::Smooth,
            background: Background::Black,
        };
        let cell_size = CellSize {
            width: 1.0,
            height: 2.0,
        };
        let area = Rect::new(0, 0, 150, 9);
        let mut buf = Buffer::empty(area);
        let mut images = DonutImages::new(Some(cell_size));
        render(&drives(1), &settings, &mut images, area, &mut buf);

        let row = buf
            .content
            .chunks(usize::from(area.width))
            .find(|row| row.iter().any(|cell| cell.symbol() == "%"))
            .unwrap();
        let percentage = row.iter().position(|cell| cell.symbol() == "8").unwrap();
        let image_columns = |cells: &[ratatui::buffer::Cell]| {
            cells
                .iter()
                .filter(|cell| cell.diff_option != CellDiffOption::None)
                .count()
        };
        assert_eq!(
            image_columns(&row[..percentage]),
            image_columns(&row[percentage..])
        );
    }

    #[test]
    fn smooth_donuts_keep_their_text_at_any_size() {
        let settings = Settings {
            view: View::Both,
            bars: BarStyle::Solid,
            donuts: DonutStyle::Smooth,
            background: Background::Black,
        };
        let cell_size = CellSize {
            width: 1.0,
            height: 2.0,
        };
        for (width, height) in [(80, 24), (100, 30), (243, 59)] {
            let area = Rect::new(0, 0, width, height);
            let mut buf = Buffer::empty(area);
            let mut images = DonutImages::new(Some(cell_size));
            render(&drives(5), &settings, &mut images, area, &mut buf);

            let visible: String = buf
                .content
                .iter()
                .filter(|cell| cell.diff_option == CellDiffOption::None)
                .map(|cell| cell.symbol())
                .collect();
            assert_eq!(visible.matches("84%").count(), 10, "{width}x{height}");
            assert!(!visible.contains('⣿'));
        }
    }
}
