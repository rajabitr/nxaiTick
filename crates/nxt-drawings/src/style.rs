//! The properties of a drawing: one struct with every property, of which each tool uses
//! the few it declares.

use nxt_protocol::{Dash, Level, OwnedValue, PropKey, PropertyValue, Value};

/// One level of a level table: every Fibonacci, pitchfork and Gann tool has one, editable
/// per drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelLine {
    pub ratio: f64,
    pub rgba: u32,
    pub visible: bool,
    pub label: Option<String>,
}

impl LevelLine {
    pub fn new(ratio: f64, rgba: u32) -> Self {
        Self {
            ratio,
            rgba,
            visible: true,
            label: None,
        }
    }
}

/// Horizontal alignment of a drawing's text.
pub const ALIGN_LEFT: i64 = 0;
pub const ALIGN_CENTER: i64 = 1;
pub const ALIGN_RIGHT: i64 = 2;

/// Every property a drawing can have. A tool reads only those it declares.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub line_color: u32,
    pub line_width: f64,
    /// 0 solid, 1 dashed, 2 dotted.
    pub line_dash: i64,
    pub fill_color: u32,
    pub text_color: u32,
    pub font_size: f64,
    pub extend_left: bool,
    pub extend_right: bool,
    pub show_labels: bool,
    pub levels: Vec<LevelLine>,
    pub text: String,
    pub text_align: i64,
    pub background_color: u32,
    pub border_color: u32,
    pub arrow_start: bool,
    pub arrow_end: bool,
    pub icon: i64,
    pub target_color: u32,
    pub stop_color: u32,
    pub show_middle: bool,
    pub reverse: bool,
    pub show_price: bool,
    pub show_stats: bool,
    pub stop_ratio: f64,
    /// Price units per bar of a Gann tool with a fixed scale.
    pub scale_ratio: f64,
}

/// Blue of lines and shapes.
pub const BLUE: u32 = 0x2962_FFFF;

impl Default for Style {
    fn default() -> Self {
        Self {
            line_color: BLUE,
            line_width: 2.0,
            line_dash: 0,
            fill_color: 0x2962_FF33,
            text_color: 0xD1D4_DCFF,
            font_size: 14.0,
            extend_left: false,
            extend_right: false,
            show_labels: true,
            levels: Vec::new(),
            text: String::new(),
            text_align: ALIGN_LEFT,
            background_color: 0,
            border_color: 0,
            arrow_start: false,
            arrow_end: false,
            icon: 0,
            target_color: 0x0898_8140,
            stop_color: 0xF236_4540,
            show_middle: true,
            reverse: false,
            show_price: true,
            show_stats: true,
            stop_ratio: 0.5,
            scale_ratio: 1.0,
        }
    }
}

/// The dash of a `line_dash` value.
pub fn dash(value: i64) -> Dash {
    match value {
        1 => Dash::Dashed,
        2 => Dash::Dotted,
        _ => Dash::Solid,
    }
}

impl Style {
    /// Sets one property from the wire. The value's kind was checked by the decoder.
    pub fn set(&mut self, key: PropKey, value: &Value<'_>) {
        self.set_owned(key, &OwnedValue::from(*value));
    }

    pub fn set_owned(&mut self, key: PropKey, value: &OwnedValue) {
        use OwnedValue as V;
        use PropKey as K;
        match (key, value) {
            (K::LineColor, V::Color(c)) => self.line_color = *c,
            (K::LineWidth, V::Number(n)) => self.line_width = *n,
            (K::LineDash, V::Integer(i)) => self.line_dash = *i,
            (K::FillColor, V::Color(c)) => self.fill_color = *c,
            (K::TextColor, V::Color(c)) => self.text_color = *c,
            (K::FontSize, V::Number(n)) => self.font_size = *n,
            (K::ExtendLeft, V::Boolean(b)) => self.extend_left = *b,
            (K::ExtendRight, V::Boolean(b)) => self.extend_right = *b,
            (K::ShowLabels, V::Boolean(b)) => self.show_labels = *b,
            (K::Levels, V::Levels(levels)) => {
                self.levels = levels
                    .iter()
                    .map(|(ratio, rgba, visible, label)| LevelLine {
                        ratio: *ratio,
                        rgba: *rgba,
                        visible: *visible,
                        label: label.clone(),
                    })
                    .collect();
            }
            (K::Text, V::Text(t)) => self.text.clone_from(t),
            (K::TextAlign, V::Integer(i)) => self.text_align = *i,
            (K::BackgroundColor, V::Color(c)) => self.background_color = *c,
            (K::BorderColor, V::Color(c)) => self.border_color = *c,
            (K::ArrowStart, V::Boolean(b)) => self.arrow_start = *b,
            (K::ArrowEnd, V::Boolean(b)) => self.arrow_end = *b,
            (K::Icon, V::Integer(i)) => self.icon = *i,
            (K::TargetColor, V::Color(c)) => self.target_color = *c,
            (K::StopColor, V::Color(c)) => self.stop_color = *c,
            (K::ShowMiddle, V::Boolean(b)) => self.show_middle = *b,
            (K::Reverse, V::Boolean(b)) => self.reverse = *b,
            (K::ShowPrice, V::Boolean(b)) => self.show_price = *b,
            (K::ShowStats, V::Boolean(b)) => self.show_stats = *b,
            (K::StopRatio, V::Number(n)) => self.stop_ratio = *n,
            (K::ScaleRatio, V::Number(n)) => self.scale_ratio = *n,
            _ => {}
        }
    }

    /// The value of one property, owned.
    pub fn get(&self, key: PropKey) -> OwnedValue {
        use OwnedValue as V;
        use PropKey as K;
        match key {
            K::LineColor => V::Color(self.line_color),
            K::LineWidth => V::Number(self.line_width),
            K::LineDash => V::Integer(self.line_dash),
            K::FillColor => V::Color(self.fill_color),
            K::TextColor => V::Color(self.text_color),
            K::FontSize => V::Number(self.font_size),
            K::ExtendLeft => V::Boolean(self.extend_left),
            K::ExtendRight => V::Boolean(self.extend_right),
            K::ShowLabels => V::Boolean(self.show_labels),
            K::Levels => V::Levels(
                self.levels
                    .iter()
                    .map(|l| (l.ratio, l.rgba, l.visible, l.label.clone()))
                    .collect(),
            ),
            K::Text => V::Text(self.text.clone()),
            K::TextAlign => V::Integer(self.text_align),
            K::BackgroundColor => V::Color(self.background_color),
            K::BorderColor => V::Color(self.border_color),
            K::ArrowStart => V::Boolean(self.arrow_start),
            K::ArrowEnd => V::Boolean(self.arrow_end),
            K::Icon => V::Integer(self.icon),
            K::TargetColor => V::Color(self.target_color),
            K::StopColor => V::Color(self.stop_color),
            K::ShowMiddle => V::Boolean(self.show_middle),
            K::Reverse => V::Boolean(self.reverse),
            K::ShowPrice => V::Boolean(self.show_price),
            K::ShowStats => V::Boolean(self.show_stats),
            K::StopRatio => V::Number(self.stop_ratio),
            K::ScaleRatio => V::Number(self.scale_ratio),
        }
    }

    /// The properties `keys` as owned values, in that order.
    pub fn owned(&self, keys: &[PropKey]) -> Vec<(PropKey, OwnedValue)> {
        keys.iter().map(|key| (*key, self.get(*key))).collect()
    }
}

/// Calls `body` with `properties` borrowed as the encoders take them.
pub fn with_wire<R>(
    properties: &[(PropKey, OwnedValue)],
    body: impl FnOnce(&[(PropKey, PropertyValue<'_>)]) -> R,
) -> R {
    let levels: Vec<Vec<Level<'_>>> = properties
        .iter()
        .map(|(_, value)| match value {
            OwnedValue::Levels(levels) => levels
                .iter()
                .map(|(ratio, rgba, visible, label)| Level {
                    ratio: *ratio,
                    rgba: *rgba,
                    visible: *visible,
                    label: label.as_deref(),
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect();
    let wire: Vec<(PropKey, PropertyValue<'_>)> = properties
        .iter()
        .zip(&levels)
        .map(|((key, value), levels)| {
            let value = match value {
                OwnedValue::Color(c) => PropertyValue::Color(*c),
                OwnedValue::Number(n) => PropertyValue::Number(*n),
                OwnedValue::Integer(i) => PropertyValue::Integer(*i),
                OwnedValue::Boolean(b) => PropertyValue::Boolean(*b),
                OwnedValue::Text(t) => PropertyValue::Text(t),
                OwnedValue::Levels(_) => PropertyValue::Levels(levels),
            };
            (*key, value)
        })
        .collect();
    body(&wire)
}
