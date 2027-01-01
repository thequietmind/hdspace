use clap::Parser;

use crate::donut::DonutStyle;
use crate::table::BarStyle;
use crate::ui::{Background, View};

/// Your hard drives, in HD: live donut charts and usage bars.
#[derive(Debug, Clone, Copy, PartialEq, Parser)]
#[command(version)]
pub struct Settings {
    /// What to show first [key: t]
    #[arg(short = 't', long, value_enum, default_value_t = View::Both)]
    pub view: View,

    /// How to draw the usage bars [key: b]
    #[arg(short, long, value_enum, default_value_t = BarStyle::Solid)]
    pub bars: BarStyle,

    /// How to draw the donuts [key: d]
    #[arg(short, long, value_enum, default_value_t = DonutStyle::Smooth)]
    pub donuts: DonutStyle,

    /// What to draw behind everything
    #[arg(long, value_enum, default_value_t = Background::Black)]
    pub background: Background,
}

impl Settings {
    pub fn handle_key(&mut self, key: char) {
        match key {
            't' => self.view = self.view.next(),
            'b' => self.bars = self.bars.next(),
            'd' => self.donuts = self.donuts.next(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULTS: Settings = Settings {
        view: View::Both,
        bars: BarStyle::Solid,
        donuts: DonutStyle::Smooth,
        background: Background::Black,
    };

    #[test]
    fn no_arguments_gives_the_defaults() {
        assert_eq!(Settings::try_parse_from(["hdspace"]).unwrap(), DEFAULTS);
    }

    #[test]
    fn arguments_choose_the_starting_look() {
        let expected = Settings {
            view: View::Table,
            bars: BarStyle::Hash,
            donuts: DonutStyle::Dots,
            background: Background::Terminal,
        };
        let long = "hdspace --view table --bars hash --donuts dots --background terminal";
        let short = "hdspace -t table -b hash -d dots --background terminal";
        for command in [long, short] {
            let parsed = Settings::try_parse_from(command.split(' ')).unwrap();
            assert_eq!(parsed, expected);
        }
    }

    #[test]
    fn unknown_styles_are_rejected() {
        assert!(Settings::try_parse_from(["hdspace", "--bars", "wavy"]).is_err());
    }

    #[test]
    fn each_key_changes_only_its_own_setting() {
        let after = |key| {
            let mut settings = DEFAULTS;
            settings.handle_key(key);
            settings
        };
        assert_eq!(
            after('t'),
            Settings {
                view: View::Donuts,
                ..DEFAULTS
            }
        );
        assert_eq!(
            after('b'),
            Settings {
                bars: BarStyle::Hash,
                ..DEFAULTS
            }
        );
        assert_eq!(
            after('d'),
            Settings {
                donuts: DonutStyle::Dots,
                ..DEFAULTS
            }
        );
        assert_eq!(after('x'), DEFAULTS);
    }

    #[test]
    fn style_keys_toggle_back() {
        let mut settings = DEFAULTS;
        for key in ['b', 'b', 'd', 'd', 'd'] {
            settings.handle_key(key);
        }
        assert_eq!(settings, DEFAULTS);
    }
}
