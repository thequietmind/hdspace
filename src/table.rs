use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Styled, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::donut::gradient_color;
use crate::drives::Drive;
use crate::text::{MUTED, format_bytes, format_percent, usage_style};

const COLUMNS: usize = 5;
const HEADERS: [&str; COLUMNS] = ["DRIVE", "SIZE", "USED", "FREE", "USE%"];
const PERCENT_WIDTH: usize = 4;
const BRACKETS_WIDTH: usize = 2;
const MIN_BAR_WIDTH: usize = 8;
const MAX_BAR_WIDTH: usize = 40;
const CELL_PADDING: usize = 2;
const FRAME_ROWS: usize = 4;

/// A bordered table with a usage bar per drive, styled after duf.
pub struct DriveTable<'a> {
    drives: &'a [Drive],
    widths: [usize; COLUMNS],
    bar_width: Option<usize>,
}

impl<'a> DriveTable<'a> {
    /// Returns `None` when the table cannot fit, even without usage bars.
    pub fn fitting(drives: &'a [Drive], width: u16, height: u16) -> Option<Self> {
        let widest = |header: &str, value: fn(&Drive) -> String| {
            drives
                .iter()
                .map(|drive| Span::raw(value(drive)).width())
                .fold(header.len(), usize::max)
        };
        let mut table = Self {
            drives,
            widths: [
                widest(HEADERS[0], |drive| drive.name.clone()),
                widest(HEADERS[1], |drive| format_bytes(drive.total_bytes)),
                widest(HEADERS[2], |drive| format_bytes(drive.used_bytes())),
                widest(HEADERS[3], |drive| format_bytes(drive.free_bytes)),
                PERCENT_WIDTH,
            ],
            bar_width: None,
        };

        let spare_width = usize::from(width).checked_sub(table.width())?;
        if table.height() > usize::from(height) {
            return None;
        }

        let bar_width = spare_width.saturating_sub(1).min(MAX_BAR_WIDTH);
        if bar_width >= MIN_BAR_WIDTH {
            table.bar_width = Some(bar_width);
            table.widths[COLUMNS - 1] += bar_width + 1;
        }
        Some(table)
    }

    pub fn height(&self) -> usize {
        self.drives.len() + FRAME_ROWS
    }

    fn width(&self) -> usize {
        self.widths.iter().sum::<usize>() + COLUMNS * (CELL_PADDING + 1) + 1
    }

    fn rule(&self, left: &str, middle: &str, right: &str) -> Line<'static> {
        let segments = self.widths.map(|width| "─".repeat(width + CELL_PADDING));
        Line::from(format!("{left}{}{right}", segments.join(middle))).fg(MUTED)
    }

    fn header(&self) -> Line<'static> {
        let [name, size, used, free, usage] = self.widths;
        row(vec![
            vec![format!("{:<name$}", HEADERS[0]).bold()],
            vec![format!("{:>size$}", HEADERS[1]).bold()],
            vec![format!("{:>used$}", HEADERS[2]).bold()],
            vec![format!("{:>free$}", HEADERS[3]).bold()],
            vec![format!("{:^usage$}", HEADERS[4]).bold()],
        ])
    }

    fn drive_row(&self, drive: &Drive) -> Line<'static> {
        let [name, size, used, free, _] = self.widths;
        let name_padding = " ".repeat(name - Span::raw(&drive.name).width());

        let mut usage = self
            .bar_width
            .map_or_else(Vec::new, |width| usage_bar(drive.used_ratio(), width));
        usage.push(
            format!("{:>PERCENT_WIDTH$}", format_percent(drive)).set_style(usage_style(drive)),
        );

        row(vec![
            vec![format!("{}{name_padding}", drive.name).into()],
            vec![format!("{:>size$}", format_bytes(drive.total_bytes)).into()],
            vec![format!("{:>used$}", format_bytes(drive.used_bytes())).into()],
            vec![format!("{:>free$}", format_bytes(drive.free_bytes)).into()],
            usage,
        ])
    }
}

impl Widget for DriveTable<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let mut lines = vec![
            self.rule("╭", "┬", "╮"),
            self.header(),
            self.rule("├", "┼", "┤"),
        ];
        lines.extend(self.drives.iter().map(|drive| self.drive_row(drive)));
        lines.push(self.rule("╰", "┴", "╯"));

        let top = area.y + area.height.saturating_sub(lines.len() as u16) / 2;
        for (line, y) in lines.into_iter().zip(top..area.bottom()) {
            line.centered().render(
                Rect {
                    y,
                    height: 1,
                    ..area
                },
                buf,
            );
        }
    }
}

fn row(cells: Vec<Vec<Span<'static>>>) -> Line<'static> {
    let mut spans = vec!["│ ".fg(MUTED)];
    let last = cells.len() - 1;
    for (i, cell) in cells.into_iter().enumerate() {
        spans.extend(cell);
        spans.push(if i == last { " │" } else { " │ " }.fg(MUTED));
    }
    Line::from(spans)
}

/// Includes the brackets in `width` and ends with a space.
fn usage_bar(used_ratio: f64, width: usize) -> Vec<Span<'static>> {
    let slots = width - BRACKETS_WIDTH;
    let filled = ((used_ratio * slots as f64).round() as usize).min(slots);

    let mut spans = vec!["[".into()];
    spans.extend((0..filled).map(|slot| "#".fg(gradient_color(slot as f64 / slots as f64))));
    spans.push(".".repeat(slots - filled).fg(MUTED));
    spans.push("] ".into());
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drive(name: &str, free_bytes: u64) -> Drive {
        Drive {
            name: name.to_string(),
            total_bytes: 5_000_000_000_000,
            free_bytes,
        }
    }

    fn rows(drives: &[Drive], width: u16, height: u16) -> Option<Vec<String>> {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        DriveTable::fitting(drives, width, height)?.render(area, &mut buf);
        Some(
            buf.content
                .chunks(usize::from(width))
                .map(|cells| cells.iter().map(|cell| cell.symbol()).collect())
                .collect(),
        )
    }

    #[test]
    fn draws_borders_and_bars() {
        let drives = [
            drive("External", 1_250_000_000_000),
            drive("Work", 5_000_000_000_000),
        ];
        assert_eq!(
            rows(&drives, 57, 6).unwrap(),
            [
                "╭──────────┬────────┬────────┬────────┬─────────────────╮",
                "│ DRIVE    │   SIZE │   USED │   FREE │      USE%       │",
                "├──────────┼────────┼────────┼────────┼─────────────────┤",
                "│ External │ 5.0 TB │ 3.8 TB │ 1.2 TB │ [######..]  75% │",
                "│ Work     │ 5.0 TB │    0 B │ 5.0 TB │ [........]   0% │",
                "╰──────────┴────────┴────────┴────────┴─────────────────╯",
            ]
        );
    }

    #[test]
    fn narrow_table_drops_the_bars() {
        let rows = rows(&[drive("External", 0)], 46, 5).unwrap();
        assert!(rows[3].contains("│ 100% │"));
        assert!(!rows[3].contains('#'));
    }

    #[test]
    fn wide_characters_keep_columns_aligned() {
        let drives = [drive("写真", 0), drive("Work", 0)];
        let area = Rect::new(0, 0, 60, 6);
        let mut buf = Buffer::empty(area);
        DriveTable::fitting(&drives, area.width, area.height)
            .unwrap()
            .render(area, &mut buf);
        let borders = |y| -> Vec<u16> {
            (0..area.width)
                .filter(|&x| buf[(x, y)].symbol() == "│")
                .collect()
        };
        assert_eq!(borders(3), borders(4));
    }

    #[test]
    fn table_that_cannot_fit_is_rejected() {
        let drives = [drive("External", 0)];
        assert!(rows(&drives, 30, 5).is_none());
        assert!(rows(&drives, 80, 4).is_none());
    }
}
