use std::f64::consts::TAU;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

pub const DOTS_PER_COLUMN: u16 = 2;
pub const DOTS_PER_ROW: u16 = 4;
pub const HOLE_RATIO: f64 = 0.62;

const FREE_COLOR: Color = Color::Rgb(68, 71, 90);
const GRADIENT: [(f64, [u8; 3]); 3] = [
    (0.0, [80, 220, 140]),
    (0.6, [245, 205, 85]),
    (1.0, [240, 75, 90]),
];

const BRAILLE_BLANK: u32 = 0x2800;
const BRAILLE_BITS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// A ring filled clockwise from the top.
pub struct Donut {
    pub used_ratio: f64,
}

impl Widget for Donut {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let center_x = f64::from(area.width * DOTS_PER_COLUMN) / 2.0;
        let center_y = f64::from(area.height * DOTS_PER_ROW) / 2.0;
        let radius = center_x.min(center_y);

        for row in 0..area.height {
            for column in 0..area.width {
                let mut pattern = 0;
                let mut used_fractions = Vec::new();
                let mut free_dots = 0;

                for (dot_row, bits) in BRAILLE_BITS.iter().enumerate() {
                    for (dot_column, bit) in bits.iter().enumerate() {
                        let x = f64::from(column * DOTS_PER_COLUMN) + dot_column as f64 + 0.5;
                        let y = f64::from(row * DOTS_PER_ROW) + dot_row as f64 + 0.5;
                        let (dx, dy) = (x - center_x, y - center_y);
                        let distance = dx.hypot(dy);
                        if distance > radius || distance < radius * HOLE_RATIO {
                            continue;
                        }
                        pattern |= bit;
                        let fraction = clockwise_fraction(dx, dy);
                        if fraction < self.used_ratio {
                            used_fractions.push(fraction);
                        } else {
                            free_dots += 1;
                        }
                    }
                }

                if pattern == 0 {
                    continue;
                }
                let color = if used_fractions.len() >= free_dots {
                    gradient_color(used_fractions[0])
                } else {
                    FREE_COLOR
                };
                let symbol = char::from_u32(BRAILLE_BLANK + pattern).unwrap_or(' ');
                buf[(area.x + column, area.y + row)]
                    .set_char(symbol)
                    .set_fg(color);
            }
        }
    }
}

fn clockwise_fraction(dx: f64, dy: f64) -> f64 {
    dx.atan2(-dy).rem_euclid(TAU) / TAU
}

pub fn gradient_color(ratio: f64) -> Color {
    let ratio = ratio.clamp(0.0, 1.0);
    let segment = usize::from(ratio > GRADIENT[1].0);
    let (start, from) = GRADIENT[segment];
    let (end, to) = GRADIENT[segment + 1];
    let progress = (ratio - start) / (end - start);
    let blend = |i: usize| {
        (f64::from(from[i]) + (f64::from(to[i]) - f64::from(from[i])) * progress).round() as u8
    };
    Color::Rgb(blend(0), blend(1), blend(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(used_ratio: f64) -> Buffer {
        let area = Rect::new(0, 0, 40, 20);
        let mut buf = Buffer::empty(area);
        Donut { used_ratio }.render(area, &mut buf);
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
        for ratio in [0.0, 0.25, 0.5, 0.84, 1.0] {
            let share = used_share(&draw(ratio));
            assert!((share - ratio).abs() < 0.03, "{ratio} drew {share}");
        }
    }

    #[test]
    fn fills_clockwise_from_the_top() {
        let buf = draw(0.25);
        assert_ne!(buf[(33, 4)].fg, FREE_COLOR);
        assert_eq!(buf[(6, 4)].fg, FREE_COLOR);
        assert_eq!(buf[(33, 15)].fg, FREE_COLOR);
    }

    #[test]
    fn center_is_left_empty() {
        assert_eq!(draw(0.5)[(20, 10)].symbol(), " ");
    }
}
