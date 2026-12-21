//! The two built-in palettes and the colors a host replaces with SetStyle. Colors are
//! `0xRRGGBBAA`.

use nxt_protocol::{StyleKey, Theme};

/// Number of style keys: the keys of SetStyle are `0..STYLE_KEYS`.
pub const STYLE_KEYS: usize = 31;

/// Every color a frame uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The whole drawing area, axes included.
    pub background: u32,
    /// Grid lines inside the plot.
    pub grid: u32,
    /// Axis labels, the letters of the readout and the titles of the legend.
    pub axis_text: u32,
    /// The lines between the panes and around the axes.
    pub separator: u32,
    /// A bar whose close is at or above its open; also its numbers in the readout and the
    /// last-price tag of such a bar.
    pub up: u32,
    /// A bar whose close is below its open.
    pub down: u32,
    /// Volume of an up bar: the up color at reduced alpha.
    pub volume_up: u32,
    /// Volume of a down bar: the down color at reduced alpha.
    pub volume_down: u32,
    /// The two crosshair lines.
    pub crosshair: u32,
    /// Background of the crosshair's price and time labels.
    pub crosshair_label: u32,
    /// Text of the crosshair's labels.
    pub crosshair_label_text: u32,
    /// Text of the last-price tag, on the up or the down color.
    pub last_label_text: u32,
    /// The symbol and interval at the start of the readout.
    pub title_text: u32,
    /// The feed-state label while the feed is stale or reconnecting: a muted amber. An
    /// ended feed is labelled in [`Palette::axis_text`].
    pub feed_notice: u32,
    /// The line of the line, step line, area, baseline and high-low chart types.
    pub line: u32,
    /// The fill under the line of the area chart type.
    pub area_fill: u32,
    /// The fill above the base line of the baseline chart type.
    pub baseline_up_fill: u32,
    /// The fill below the base line of the baseline chart type.
    pub baseline_down_fill: u32,
    /// The fixed levels of indicators, such as 30 and 70 of RSI.
    pub level: u32,
    /// The default colors of the plots of sources, used in turn.
    pub plots: [u32; 8],
    /// Order lines that buy, long positions and the entries of long trades.
    pub buy: u32,
    /// Order lines that sell, short positions and the entries of short trades.
    pub sell: u32,
    /// A position or a trade in profit, and take-profit lines.
    pub profit: u32,
    /// A position or a trade at a loss, and stop-loss lines.
    pub loss: u32,
}

/// The dark palette, which a new engine uses.
pub const DARK: Palette = Palette {
    background: 0x0F13_1AFF,
    grid: 0x1D24_30FF,
    axis_text: 0x9BA6_B7FF,
    separator: 0x2C36_46FF,
    up: 0x34C9_8EFF,
    down: 0xF263_7EFF,
    volume_up: 0x34C9_8E59,
    volume_down: 0xF263_7E59,
    crosshair: 0x8A96_A8FF,
    crosshair_label: 0x3B47_5BFF,
    crosshair_label_text: 0xF3F6_FAFF,
    last_label_text: 0x0B0E_13FF,
    title_text: 0xD5DC_E6FF,
    feed_notice: 0xC9A2_5BFF,
    line: 0x4C8D_F6FF,
    area_fill: 0x4C8D_F633,
    baseline_up_fill: 0x34C9_8E33,
    baseline_down_fill: 0xF263_7E33,
    level: 0x9BA6_B799,
    plots: [
        0xF5A5_24FF,
        0x4C8D_F6FF,
        0xB07C_F6FF,
        0x2EC4_D6FF,
        0xEC6F_C0FF,
        0x9CD3_4BFF,
        0xF080_3CFF,
        0xC8D0_DCFF,
    ],
    buy: 0x3B82_F6FF,
    sell: 0xEF53_50FF,
    profit: 0x34C9_8EFF,
    loss: 0xF263_7EFF,
};

/// The light palette.
pub const LIGHT: Palette = Palette {
    background: 0xFBFC_FDFF,
    grid: 0xE8EC_F1FF,
    axis_text: 0x5560_70FF,
    separator: 0xC9D0_DAFF,
    up: 0x0A8F_66FF,
    down: 0xD63A_57FF,
    volume_up: 0x0A8F_6659,
    volume_down: 0xD63A_5759,
    crosshair: 0x6B76_86FF,
    crosshair_label: 0x2E38_47FF,
    crosshair_label_text: 0xFFFF_FFFF,
    last_label_text: 0xFFFF_FFFF,
    title_text: 0x1F27_33FF,
    feed_notice: 0x9A6A_1CFF,
    line: 0x2563_EBFF,
    area_fill: 0x2563_EB26,
    baseline_up_fill: 0x0A8F_6626,
    baseline_down_fill: 0xD63A_5726,
    level: 0x5560_7099,
    plots: [
        0xD977_06FF,
        0x2563_EBFF,
        0x7C3A_EDFF,
        0x0891_B2FF,
        0xDB27_77FF,
        0x65A3_0DFF,
        0xEA58_0CFF,
        0x4755_69FF,
    ],
    buy: 0x2563_EBFF,
    sell: 0xDC26_26FF,
    profit: 0x0A8F_66FF,
    loss: 0xD63A_57FF,
};

/// The palette of a theme.
pub fn palette(theme: Theme) -> &'static Palette {
    match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    }
}

impl Palette {
    /// The color a style key names.
    pub fn get(&self, key: StyleKey) -> u32 {
        let mut copy = *self;
        *copy.slot_mut(key as usize)
    }

    /// Replaces the color a style key names.
    pub fn set(&mut self, key: StyleKey, rgba: u32) {
        *self.slot_mut(key as usize) = rgba;
    }

    /// The palette with every replacement of `overrides` (indexed by style key) applied.
    pub fn with(mut self, overrides: &[Option<u32>; STYLE_KEYS]) -> Palette {
        for (key, rgba) in overrides.iter().enumerate() {
            if let Some(rgba) = rgba {
                *self.slot_mut(key) = *rgba;
            }
        }
        self
    }

    fn slot_mut(&mut self, key: usize) -> &mut u32 {
        match key {
            0 => &mut self.background,
            1 => &mut self.grid,
            2 => &mut self.axis_text,
            3 => &mut self.separator,
            4 => &mut self.up,
            5 => &mut self.down,
            6 => &mut self.volume_up,
            7 => &mut self.volume_down,
            8 => &mut self.crosshair,
            9 => &mut self.crosshair_label,
            10 => &mut self.crosshair_label_text,
            11 => &mut self.last_label_text,
            12 => &mut self.title_text,
            13 => &mut self.feed_notice,
            14 => &mut self.line,
            15 => &mut self.area_fill,
            16 => &mut self.baseline_up_fill,
            17 => &mut self.baseline_down_fill,
            18 => &mut self.level,
            27 => &mut self.buy,
            28 => &mut self.sell,
            29 => &mut self.profit,
            30 => &mut self.loss,
            key => &mut self.plots[key.saturating_sub(19).min(7)],
        }
    }
}

/// `rgba` with its alpha replaced.
pub fn with_alpha(rgba: u32, alpha: u8) -> u32 {
    (rgba & 0xFFFF_FF00) | u32::from(alpha)
}

/// `rgba` at half its alpha.
pub fn half_alpha(rgba: u32) -> u32 {
    (rgba & 0xFFFF_FF00) | ((rgba & 0xFF) / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_key_names_its_own_color() {
        for key in 0..STYLE_KEYS as u32 {
            let key = StyleKey::from_wire(key).expect("a key");
            let mut palette = DARK;
            palette.set(key, 0x0102_0304);
            assert_eq!(palette.get(key), 0x0102_0304, "{key:?}");
            // No other key changed.
            for other in 0..STYLE_KEYS as u32 {
                let other = StyleKey::from_wire(other).expect("a key");
                if other != key {
                    assert_eq!(palette.get(other), DARK.get(other), "{key:?} {other:?}");
                }
            }
        }
    }

    #[test]
    fn overrides_apply_on_top_of_a_theme() {
        let mut overrides = [None; STYLE_KEYS];
        overrides[StyleKey::Up as usize] = Some(1);
        overrides[StyleKey::Plot7 as usize] = Some(2);
        let palette = LIGHT.with(&overrides);
        assert_eq!(palette.up, 1);
        assert_eq!(palette.plots[7], 2);
        assert_eq!(palette.down, LIGHT.down);
    }

    #[test]
    fn alpha_helpers_keep_the_color() {
        assert_eq!(with_alpha(0x1122_33FF, 0x1F), 0x1122_331F);
        assert_eq!(half_alpha(0x1122_33FF), 0x1122_337F);
        assert_eq!(half_alpha(0x1122_3301), 0x1122_3300);
    }
}
