use std::collections::HashMap;
use std::env;
use std::f64::consts::TAU;
use std::fmt::Write;
use std::num::NonZeroU16;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ratatui::buffer::{Buffer, CellDiffOption};
use ratatui::crossterm::terminal;
use ratatui::layout::Rect;
use ratatui::style::Color;

use crate::donut::{FREE_RGB, HOLE_RATIO, clockwise_fraction, gradient_rgb};

const MAX_CACHED_DONUTS: usize = 64;
const RATIO_STEPS: f64 = 1000.0;
const RETINA_SCALE: f64 = 2.0;
const RETINA_CELL_WIDTH: f64 = 12.0;

/// A character's size in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellSize {
    pub width: f64,
    pub height: f64,
}

/// Draws donuts as images with the iTerm2 protocol, in terminals that support it.
pub struct DonutImages {
    cell_size: Option<CellSize>,
    cache: HashMap<DonutKey, Vec<Piece>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct DonutKey {
    columns: u16,
    rows: u16,
    ratio_step: u16,
    text: Rect,
    backdrop: Option<[u8; 3]>,
}

/// Part of a donut, positioned relative to its top left corner.
struct Piece {
    area: Rect,
    escape_sequence: String,
}

impl DonutImages {
    pub fn new(cell_size: Option<CellSize>) -> Self {
        Self {
            cell_size,
            cache: HashMap::new(),
        }
    }

    pub fn is_supported(&self) -> bool {
        self.cell_size.is_some()
    }

    /// Redraws everything if the font size changed.
    pub fn set_cell_size(&mut self, cell_size: Option<CellSize>) {
        if self.cell_size != cell_size {
            *self = Self::new(cell_size);
        }
    }

    /// Centers the ring on `text`, which stays uncovered because an image replaces any
    /// text beneath it. The ring is one column narrower than `area`, to leave room for
    /// moving it half a column.
    pub fn render(&mut self, used_ratio: f64, text: Rect, area: Rect, buf: &mut Buffer) {
        let Some(cell_size) = self.cell_size else {
            return;
        };
        let key = DonutKey {
            columns: area.width,
            rows: area.height,
            ratio_step: (used_ratio * RATIO_STEPS).round() as u16,
            text: Rect {
                x: text.x - area.x,
                y: text.y - area.y,
                ..text
            },
            backdrop: backdrop(buf[area.as_position()].bg),
        };
        if self.cache.len() >= MAX_CACHED_DONUTS && !self.cache.contains_key(&key) {
            self.cache.clear();
        }
        let pieces = self
            .cache
            .entry(key)
            .or_insert_with(|| draw_pieces(key, cell_size));
        for piece in pieces {
            place_piece(piece, area, buf);
        }
    }
}

/// Returns `None` if the terminal is not known to display iTerm2 images.
pub fn detect_cell_size() -> Option<CellSize> {
    const FALLBACK: CellSize = CellSize {
        width: 8.0,
        height: 16.0,
    };
    // tmux blocks images unless it is configured to pass them through.
    let program = env::var("TERM_PROGRAM").ok()?;
    if !matches!(program.as_str(), "iTerm.app" | "WezTerm") || env::var_os("TMUX").is_some() {
        return None;
    }
    let size = terminal::window_size().ok();
    Some(
        size.filter(|size| size.width > 0 && size.height > 0 && size.columns > 0 && size.rows > 0)
            .map_or(FALLBACK, |size| CellSize {
                width: f64::from(size.width) / f64::from(size.columns),
                height: f64::from(size.height) / f64::from(size.rows),
            }),
    )
}

fn draw_pieces(key: DonutKey, cell_size: CellSize) -> Vec<Piece> {
    let scale = if cell_size.width < RETINA_CELL_WIDTH {
        RETINA_SCALE
    } else {
        1.0
    };
    let image = DonutImage {
        columns: key.columns,
        rows: key.rows,
        cell_width: (cell_size.width * scale).round() as u32,
        cell_height: (cell_size.height * scale).round() as u32,
        center_column: f64::from(key.text.x) + f64::from(key.text.width) / 2.0,
        used_ratio: f64::from(key.ratio_step) / RATIO_STEPS,
        backdrop: key.backdrop,
    };
    areas_around(key.text, key.columns, key.rows)
        .into_iter()
        .map(|area| Piece {
            area,
            escape_sequence: image_sequence(&image.png(area), area),
        })
        .collect()
}

/// iTerm2 shows its own background through transparent pixels, even in cells with
/// another background, so images have to include that color themselves.
fn backdrop(background: Color) -> Option<[u8; 3]> {
    match background {
        Color::Rgb(red, green, blue) => Some([red, green, blue]),
        _ => None,
    }
}

fn blend_over([red, green, blue, opacity]: [u8; 4], backdrop: [u8; 3]) -> [u8; 4] {
    let opacity = f64::from(opacity) / 255.0;
    let blend = |color: u8, behind: u8| {
        (f64::from(color) * opacity + f64::from(behind) * (1.0 - opacity)).round() as u8
    };
    [
        blend(red, backdrop[0]),
        blend(green, backdrop[1]),
        blend(blue, backdrop[2]),
        255,
    ]
}

fn areas_around(text: Rect, columns: u16, rows: u16) -> Vec<Rect> {
    [
        Rect::new(0, 0, columns, text.y),
        Rect::new(0, text.y, text.x, text.height),
        Rect::new(text.right(), text.y, columns - text.right(), text.height),
        Rect::new(0, text.bottom(), columns, rows - text.bottom()),
    ]
    .into_iter()
    .filter(|area| !area.is_empty())
    .collect()
}

fn place_piece(piece: &Piece, donut: Rect, buf: &mut Buffer) {
    let area = Rect {
        x: donut.x + piece.area.x,
        y: donut.y + piece.area.y,
        ..piece.area
    };
    for position in area.positions() {
        buf[position].set_diff_option(CellDiffOption::Skip);
    }
    buf[area.as_position()]
        .set_symbol(&piece.escape_sequence)
        .set_diff_option(CellDiffOption::ForcedWidth(NonZeroU16::MIN));
}

/// Erases the area, draws the image, and leaves the cursor one column to the right,
/// where ratatui expects it after printing a cell.
fn image_sequence(png: &[u8], area: Rect) -> String {
    let Rect { width, height, .. } = area;
    let mut sequence = String::new();
    for row in 0..height {
        if row > 0 {
            sequence.push_str("\x1b[1B");
        }
        write!(sequence, "\x1b[{width}X").expect("writing to a string cannot fail");
    }
    if height > 1 {
        write!(sequence, "\x1b[{}A", height - 1).expect("writing to a string cannot fail");
    }
    write!(
        sequence,
        "\x1b]1337;File=inline=1;size={};width={width};height={height};\
         preserveAspectRatio=0;doNotMoveCursor=1:{}\x07\x1b[1C",
        png.len(),
        STANDARD.encode(png)
    )
    .expect("writing to a string cannot fail");
    sequence
}

struct DonutImage {
    columns: u16,
    rows: u16,
    cell_width: u32,
    cell_height: u32,
    center_column: f64,
    used_ratio: f64,
    backdrop: Option<[u8; 3]>,
}

impl DonutImage {
    fn png(&self, area: Rect) -> Vec<u8> {
        let left = u32::from(area.x) * self.cell_width;
        let top = u32::from(area.y) * self.cell_height;
        let width = u32::from(area.width) * self.cell_width;
        let height = u32::from(area.height) * self.cell_height;

        let pixels: Vec<u8> = (top..top + height)
            .flat_map(|y| (left..left + width).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let pixel = self.pixel(x, y);
                self.backdrop
                    .map_or(pixel, |backdrop| blend_over(pixel, backdrop))
            })
            .collect();

        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().expect("the image is not empty");
        writer
            .write_image_data(&pixels)
            .expect("there is one pixel per position");
        writer.finish().expect("writing to memory cannot fail");
        png
    }

    /// Returns a color and opacity, with edges blended over one pixel.
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let center_x = self.center_column * f64::from(self.cell_width);
        let center_y = f64::from(u32::from(self.rows) * self.cell_height) / 2.0;
        let ring_width = f64::from(u32::from(self.columns - 1) * self.cell_width);
        let radius = (ring_width / 2.0).min(center_y);
        let (dx, dy) = (f64::from(x) + 0.5 - center_x, f64::from(y) + 0.5 - center_y);
        let distance = dx.hypot(dy);
        let opacity =
            edge_coverage(radius - distance).min(edge_coverage(distance - radius * HOLE_RATIO));
        if opacity == 0.0 {
            return [0; 4];
        }

        let fraction = clockwise_fraction(dx, dy);
        let used = self.used_coverage(fraction, distance);
        let used_color = gradient_rgb(fraction.min(self.used_ratio));
        let blend = |i: usize| {
            let (used_color, free_color) = (f64::from(used_color[i]), f64::from(FREE_RGB[i]));
            (free_color + (used_color - free_color) * used).round() as u8
        };
        [
            blend(0),
            blend(1),
            blend(2),
            (opacity * 255.0).round() as u8,
        ]
    }

    fn used_coverage(&self, fraction: f64, distance: f64) -> f64 {
        if self.used_ratio <= 0.0 {
            return 0.0;
        }
        if self.used_ratio >= 1.0 {
            return 1.0;
        }
        let circumference = TAU * distance;
        let coverage = |fraction: f64| {
            let past_start = edge_coverage(fraction * circumference);
            let before_end = edge_coverage((self.used_ratio - fraction) * circumference);
            past_start.min(before_end)
        };
        // Just left of the top is also just before the start of the used part.
        coverage(fraction).max(coverage(fraction - 1.0))
    }
}

/// How much of a pixel is inside an edge that is `distance` pixels away.
fn edge_coverage(distance: f64) -> f64 {
    (distance + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Style;

    const CELL_SIZE: CellSize = CellSize {
        width: 8.0,
        height: 18.0,
    };

    fn image(used_ratio: f64) -> DonutImage {
        DonutImage {
            columns: 40,
            rows: 20,
            cell_width: 8,
            cell_height: 18,
            center_column: 20.0,
            used_ratio,
            backdrop: None,
        }
    }

    #[test]
    fn ring_is_round_even_when_cells_are_narrow() {
        let image = image(1.0);
        let (width, height) = (320, 360);
        let opaque = |x, y| image.pixel(x, y)[3] == 255;
        let across = (0..width).filter(|&x| opaque(x, height / 2)).count();
        let down = (0..height).filter(|&y| opaque(width / 2, y)).count();
        assert!(across.abs_diff(down) <= 2, "{across} across, {down} down");
    }

    #[test]
    fn used_part_matches_the_ratio() {
        for ratio in [0.0, 0.25, 0.47, 0.84, 1.0] {
            let image = image(ratio);
            let (mut used, mut total) = (0, 0);
            for y in 0..360 {
                for x in 0..320 {
                    let [red, green, blue, opacity] = image.pixel(x, y);
                    total += usize::from(opacity == 255);
                    used += usize::from(opacity == 255 && [red, green, blue] != FREE_RGB);
                }
            }
            let share = used as f64 / total as f64;
            assert!((share - ratio).abs() < 0.01, "{ratio} drew {share}");
        }
    }

    #[test]
    fn edges_are_blended() {
        let image = image(0.5);
        let blended = (0..320).any(|x| (1..255).contains(&image.pixel(x, 60)[3]));
        assert!(blended);
    }

    fn rendered_pixels(background: Color) -> Vec<[u8; 4]> {
        let area = Rect::new(0, 0, 20, 10);
        pixels_above_text(background, Rect::new(8, 4, 3, 1), area)
    }

    fn pixels_above_text(background: Color, text: Rect, area: Rect) -> Vec<[u8; 4]> {
        let mut buf = Buffer::empty(area);
        buf.set_style(area, Style::new().bg(background));
        DonutImages::new(Some(CELL_SIZE)).render(0.5, text, area, &mut buf);

        let (_, image) = buf[(0, 0)].symbol().rsplit_once(':').unwrap();
        let (encoded, _) = image.split_once('\x07').unwrap();
        let png = STANDARD.decode(encoded).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        pixels.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn ring_is_centered_on_text_of_any_width() {
        let area = Rect::new(0, 0, 11, 5);
        let pixels_per_column = CELL_SIZE.width as usize * RETINA_SCALE as usize;
        let row_length = usize::from(area.width) * pixels_per_column;
        let ring_edges = |text| {
            let pixels = pixels_above_text(Color::Reset, text, area);
            let columns = || (0..pixels.len()).filter(|&i| pixels[i][3] > 0);
            let left = columns().map(|i| i % row_length).min().unwrap();
            let right = columns().map(|i| i % row_length).max().unwrap() + 1;
            (left, right)
        };

        let (left, right) = ring_edges(Rect::new(4, 2, 3, 1));
        assert_eq!(left + right, 11 * pixels_per_column);
        let (even_left, even_right) = ring_edges(Rect::new(4, 2, 4, 1));
        assert_eq!(even_left + even_right, 12 * pixels_per_column);
        assert_eq!(right - left, even_right - even_left);
    }

    #[test]
    fn images_are_opaque_over_a_colored_background() {
        let pixels = rendered_pixels(Color::Rgb(1, 2, 3));
        assert_eq!(pixels[0], [1, 2, 3, 255]);
        assert!(pixels.iter().all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn images_are_transparent_over_the_terminal_background() {
        assert_eq!(rendered_pixels(Color::Reset)[0], [0; 4]);
    }

    #[test]
    fn pieces_cover_everything_except_the_text() {
        let text = Rect::new(15, 9, 11, 2);
        let pieces = areas_around(text, 40, 20);
        for position in Rect::new(0, 0, 40, 20).positions() {
            let covering = pieces.iter().filter(|area| area.contains(position)).count();
            assert_eq!(covering, usize::from(!text.contains(position)));
        }
    }

    #[test]
    fn image_reserves_its_cells_and_keeps_the_text_free() {
        let area = Rect::new(2, 1, 40, 20);
        let text = Rect::new(17, 10, 11, 2);
        let mut buf = Buffer::empty(Rect::new(0, 0, 50, 30));
        DonutImages::new(Some(CELL_SIZE)).render(0.5, text, area, &mut buf);

        assert!(buf[(2, 1)].symbol().contains("1337;File=inline=1"));
        assert_eq!(buf[(3, 1)].diff_option, CellDiffOption::Skip);
        assert_eq!(buf[(20, 10)].diff_option, CellDiffOption::None);
    }

    #[test]
    fn unchanged_donuts_are_not_drawn_again() {
        let area = Rect::new(0, 0, 40, 20);
        let text = Rect::new(15, 9, 11, 2);
        let mut buf = Buffer::empty(area);
        let mut images = DonutImages::new(Some(CELL_SIZE));
        images.render(0.5, text, area, &mut buf);
        images.render(0.500_01, text, area, &mut buf);
        assert_eq!(images.cache.len(), 1);
    }
}
