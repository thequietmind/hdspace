use ratatui::style::{Color, Style};

use crate::donut::gradient_color;
use crate::drives::Drive;

pub const MUTED: Color = Color::Rgb(146, 146, 146);

pub fn usage_style(drive: &Drive) -> Style {
    Style::new().fg(gradient_color(drive.used_ratio())).bold()
}

pub fn format_percent(drive: &Drive) -> String {
    format!("{:.0}%", drive.used_ratio() * 100.0)
}

/// Uses decimal units, like Finder.
pub fn format_bytes(bytes: u64) -> String {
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

    #[test]
    fn bytes_use_finder_style_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(293_837_746_176), "294 GB");
        assert_eq!(format_bytes(999_600_000_000), "1.0 TB");
        assert_eq!(format_bytes(5_000_964_280_320), "5.0 TB");
    }
}
