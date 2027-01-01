use std::f64::consts::TAU;

use clap::ValueEnum;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

pub const DOTS_PER_COLUMN: u16 = 2;
pub const DOTS_PER_ROW: u16 = 4;
pub const HOLE_RATIO: f64 = 0.62;

pub const FREE_RGB: [u8; 3] = [64, 64, 64];
pub const FREE_COLOR: Color = Color::Rgb(FREE_RGB[0], FREE_RGB[1], FREE_RGB[2]);
const GRADIENT: [(f64, [u8; 3]); 3] = [
    (0.0, [80, 220, 140]),
    (0.6, [245, 205, 85]),
    (1.0, [240, 75, 90]),
];

const BRAILLE_BLANK: u32 = 0x2800;
const BRAILLE_BITS: [[u8; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

const QUADRANT_BITS: [[u8; 2]; 2] = [[1, 2], [4, 8]];
const QUADRANTS: [char; 16] = [
    ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
];

#[derive(Debug, Clone, Copy, PartialEq, ValueEnum)]
pub enum DonutStyle {
    /// Braille dots
    Dots,
    /// Blocky solid shapes
    Solid,
    /// Images, in iTerm2 or WezTerm
    Smooth,
}

impl DonutStyle {
    pub fn next(self) -> Self {
        match self {
            Self::Dots => Self::Solid,
            Self::Solid => Self::Smooth,
            Self::Smooth => Self::Dots,
        }
    }
}

/// The characters that a donut is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Glyphs {
    Braille,
    Quadrants,
}

impl Glyphs {
    /// The bit that each part of a character sets, by row and column.
    fn bits(self) -> &'static [[u8; 2]] {
        match self {
            Self::Braille => &BRAILLE_BITS,
            Self::Quadrants => &QUADRANT_BITS,
        }
    }

    fn symbol(self, pattern: u8) -> char {
        match self {
            Self::Braille => char::from_u32(BRAILLE_BLANK + u32::from(pattern)).unwrap_or(' '),
            Self::Quadrants => QUADRANTS[usize::from(pattern)],
        }
    }
}

/// A ring filled clockwise from the top.
pub struct Donut {
    pub used_ratio: f64,
    pub glyphs: Glyphs,
}

/// The parts of one character that the ring covers.
#[derive(Default)]
struct Coverage {
    used_pattern: u8,
    free_pattern: u8,
    first_used_fraction: Option<f64>,
}

impl Donut {
    fn coverage(&self, area: Rect, column: u16, row: u16) -> Coverage {
        let center_x = f64::from(area.width * DOTS_PER_COLUMN) / 2.0;
        let center_y = f64::from(area.height * DOTS_PER_ROW) / 2.0;
        let radius = center_x.min(center_y);
        let bits = self.glyphs.bits();
        let part_height = f64::from(DOTS_PER_ROW) / bits.len() as f64;

        let mut coverage = Coverage::default();
        for (part_row, row_bits) in bits.iter().enumerate() {
            for (part_column, bit) in row_bits.iter().enumerate() {
                let x = f64::from(column * DOTS_PER_COLUMN) + part_column as f64 + 0.5;
                let y = f64::from(row * DOTS_PER_ROW) + (part_row as f64 + 0.5) * part_height;
                let (dx, dy) = (x - center_x, y - center_y);
                let distance = dx.hypot(dy);
                if distance > radius || distance < radius * HOLE_RATIO {
                    continue;
                }
                let fraction = clockwise_fraction(dx, dy);
                if fraction < self.used_ratio {
                    coverage.used_pattern |= bit;
                    coverage.first_used_fraction.get_or_insert(fraction);
                } else {
                    coverage.free_pattern |= bit;
                }
            }
        }
        coverage
    }
}

impl Widget for Donut {
    fn render(self, area: Rect, buf: &mut Buffer) {
        for row in 0..area.height {
            for column in 0..area.width {
                let Coverage {
                    used_pattern,
                    free_pattern,
                    first_used_fraction,
                } = self.coverage(area, column, row);
                let pattern = used_pattern | free_pattern;
                if pattern == 0 {
                    continue;
                }

                let cell = &mut buf[(area.x + column, area.y + row)];
                match first_used_fraction.map(gradient_color) {
                    // A fully covered block can show both colors, one as its background.
                    Some(used_color) if self.glyphs.symbol(pattern) == '█' && free_pattern != 0 =>
                    {
                        cell.set_char(self.glyphs.symbol(used_pattern))
                            .set_fg(used_color)
                            .set_bg(FREE_COLOR);
                    }
                    Some(used_color) if used_pattern.count_ones() >= free_pattern.count_ones() => {
                        cell.set_char(self.glyphs.symbol(pattern))
                            .set_fg(used_color);
                    }
                    _ => {
                        cell.set_char(self.glyphs.symbol(pattern))
                            .set_fg(FREE_COLOR);
                    }
                }
            }
        }
    }
}

pub fn clockwise_fraction(dx: f64, dy: f64) -> f64 {
    dx.atan2(-dy).rem_euclid(TAU) / TAU
}

pub fn gradient_color(ratio: f64) -> Color {
    Color::from(gradient_rgb(ratio))
}

pub fn gradient_rgb(ratio: f64) -> [u8; 3] {
    let ratio = ratio.clamp(0.0, 1.0);
    let segment = usize::from(ratio > GRADIENT[1].0);
    let (start, from) = GRADIENT[segment];
    let (end, to) = GRADIENT[segment + 1];
    let progress = (ratio - start) / (end - start);
    let blend = |i: usize| {
        (f64::from(from[i]) + (f64::from(to[i]) - f64::from(from[i])) * progress).round() as u8
    };
    [blend(0), blend(1), blend(2)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_GLYPHS: [Glyphs; 2] = [Glyphs::Braille, Glyphs::Quadrants];

    fn draw(used_ratio: f64, glyphs: Glyphs) -> Buffer {
        let area = Rect::new(0, 0, 40, 20);
        let mut buf = Buffer::empty(area);
        Donut { used_ratio, glyphs }.render(area, &mut buf);
        buf
    }

    fn used_share(buf: &Buffer) -> f64 {
        let ring: Vec<_> = buf
            .content
            .iter()
            .filter(|cell| cell.symbol() != " ")
            .collect();
        let used = ring.iter().filter(|cell| cell.fg != FREE_COLOR).count();
        used as f64 / ring.len() as f64
    }

    #[test]
    fn colored_share_matches_used_ratio() {
        for glyphs in ALL_GLYPHS {
            for ratio in [0.0, 0.25, 0.5, 0.84, 1.0] {
                let share = used_share(&draw(ratio, glyphs));
                assert!(
                    (share - ratio).abs() < 0.03,
                    "{glyphs:?} {ratio} drew {share}"
                );
            }
        }
    }

    #[test]
    fn fills_clockwise_from_the_top() {
        for glyphs in ALL_GLYPHS {
            let buf = draw(0.25, glyphs);
            assert_ne!(buf[(33, 4)].fg, FREE_COLOR);
            assert_eq!(buf[(6, 4)].fg, FREE_COLOR);
            assert_eq!(buf[(33, 15)].fg, FREE_COLOR);
        }
    }

    #[test]
    fn center_is_left_empty() {
        for glyphs in ALL_GLYPHS {
            assert_eq!(draw(0.5, glyphs)[(20, 10)].symbol(), " ");
        }
    }

    #[test]
    fn solid_style_fills_whole_characters() {
        let buf = draw(1.0, Glyphs::Quadrants);
        assert_eq!(buf[(3, 10)].symbol(), "█");
    }

    #[test]
    fn solid_style_splits_a_character_between_used_and_free() {
        let buf = draw(0.1, Glyphs::Quadrants);
        assert!(
            buf.content
                .iter()
                .any(|cell| cell.fg != FREE_COLOR && cell.bg == FREE_COLOR)
        );
    }
}
