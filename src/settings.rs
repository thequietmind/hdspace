use crate::donut::DonutStyle;
use crate::table::BarStyle;
use crate::ui::View;

/// How the drives are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub view: View,
    pub bars: BarStyle,
    pub donuts: DonutStyle,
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
        view: View::Donuts,
        bars: BarStyle::Hash,
        donuts: DonutStyle::Dots,
    };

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
                view: View::Table,
                ..DEFAULTS
            }
        );
        assert_eq!(
            after('b'),
            Settings {
                bars: BarStyle::Solid,
                ..DEFAULTS
            }
        );
        assert_eq!(
            after('d'),
            Settings {
                donuts: DonutStyle::Solid,
                ..DEFAULTS
            }
        );
        assert_eq!(after('x'), DEFAULTS);
    }

    #[test]
    fn style_keys_toggle_back() {
        let mut settings = DEFAULTS;
        for key in ['b', 'b', 'd', 'd'] {
            settings.handle_key(key);
        }
        assert_eq!(settings, DEFAULTS);
    }
}
