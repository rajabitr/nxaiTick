//! Commands of the chart model: the chart type, panes and their price scales, indicators,
//! sources the host computes, compare series and theme colors.

use crate::commands::{put_bar, Bars, Command, BAR_LEN};
use crate::draw::Dash;
use crate::wire::{
    f32_at, f64_at, i64_at, items_at, pad8, padded_str_at, put_f32, put_f64, put_header,
    put_padded_str, put_u32, u32_at, wire_enum,
};
use crate::{tag, DecodeError};

/// The id of the main pane, which every engine has and which cannot be removed.
pub const MAIN_PANE: u32 = 0;

/// The id of the main series. No other source may use it.
pub const MAIN_SOURCE: u32 = 0;

/// A `pane_id` of AddIndicator and AddCustomSource that leaves the pane to the core: the
/// main pane for an overlay, a new pane whose id is the source's id otherwise. No pane and
/// no source has this id.
pub const DEFAULT_PANE: u32 = 0xFFFF_FFFF;

/// Bit 0 of the `flags` of a SetPlotStyle: the plot is not drawn.
pub const PLOT_HIDDEN: u32 = 1;

/// The widest line a SetPlotStyle may ask for, in CSS pixels.
pub const MAX_PLOT_WIDTH: f32 = 16.0;

/// The most plots one AddCustomSource may declare.
pub const MAX_CUSTOM_PLOTS: u32 = 64;

const SET_CHART_TYPE_LEN: usize = 8;
const SET_CHART_TYPE_PARAMS_LEN: usize = 24;
const ADD_PANE_LEN: usize = 8;
const REMOVE_PANE_LEN: usize = 8;
const PANE_WEIGHTS_HEAD_LEN: usize = 8;
const PANE_WEIGHT_LEN: usize = 8;
const SET_SCALE_MODE_LEN: usize = 16;
const ADD_INDICATOR_HEAD_LEN: usize = 24;
const SET_INDICATOR_PARAMS_HEAD_LEN: usize = 8;
const REMOVE_SOURCE_LEN: usize = 8;
const SET_PLOT_STYLE_LEN: usize = 24;
const ADD_CUSTOM_SOURCE_HEAD_LEN: usize = 24;
const CUSTOM_PLOT_LEN: usize = 8;
const SET_PLOT_DATA_HEAD_LEN: usize = 16;
const ADD_COMPARE_HEAD_LEN: usize = 24;
const SET_STYLE_LEN: usize = 8;
const VALUE_LEN: usize = 8;

wire_enum! {
    /// How the main series is drawn.
    ChartType {
        Candles = 0 => "candles",
        /// Rising candles have an empty body.
        HollowCandles = 1 => "hollow-candles",
        /// OHLC bars: a vertical line with a tick left at the open and right at the close.
        Bars = 2 => "bars",
        /// A line through the closes.
        Line = 3 => "line",
        /// Horizontal steps through the closes.
        StepLine = 4 => "step-line",
        /// A line through the closes with the area below it filled.
        Area = 5 => "area",
        /// A line through the closes, filled up or down to a base line in the middle of
        /// the price range.
        Baseline = 6 => "baseline",
        /// A vertical line from the low to the high of each bar.
        HighLow = 7 => "high-low",
        /// Columns from the bottom of the pane up to each close.
        Columns = 8 => "columns",
        /// Candles of the Heikin Ashi bars computed from the series.
        HeikinAshi = 9 => "heikin-ashi",
        /// Renko bricks built from the closes. Takes [`ChartParams`].
        Renko = 10 => "renko",
        /// Kagi lines built from the closes. Takes [`ChartParams`].
        Kagi = 11 => "kagi",
        /// Line Break lines built from the closes. Takes [`ChartParams`].
        LineBreak = 12 => "line-break",
        /// Point & Figure columns built from the closes. Takes [`ChartParams`].
        PointFigure = 13 => "point-figure",
    }
}

impl ChartType {
    /// Whether the type builds its own elements (bricks, lines, columns) from the closes,
    /// with their own x axis, and takes [`ChartParams`].
    pub fn is_derived(self) -> bool {
        matches!(
            self,
            ChartType::Renko | ChartType::Kagi | ChartType::LineBreak | ChartType::PointFigure
        )
    }
}

/// `mode` of [`ChartParams`]: a fixed price difference.
pub const CHART_MODE_FIXED: u32 = 0;
/// `mode` of [`ChartParams`]: the average true range over `count` bars.
pub const CHART_MODE_ATR: u32 = 1;
/// `mode` of [`ChartParams`]: a percentage of the price (Kagi only).
pub const CHART_MODE_PERCENT: u32 = 2;
/// Bit 0 of the `flags` of [`ChartParams`]: Renko bricks show wicks.
pub const RENKO_WICKS: u32 = 1;
/// The longest average true range a chart type may use.
pub const MAX_CHART_ATR_LENGTH: u32 = 500;
/// The most lines a Line Break turn may break, and the most boxes a Point & Figure turn
/// may take.
pub const MAX_CHART_COUNT: u32 = 10;

/// The parameters of Renko, Kagi, Line Break and Point & Figure, as SetChartType carries
/// them. Every other chart type has [`ChartParams::NONE`].
///
/// | Type | `mode` | `value` | `count` | `flags` |
/// |---|---|---|---|---|
/// | Renko | fixed or ATR | box size (fixed) | ATR length (ATR) | [`RENKO_WICKS`] |
/// | Kagi | fixed, ATR or percent | reversal amount or percentage | ATR length (ATR) | 0 |
/// | Line Break | fixed | 0 | lines, 1 to 10 | 0 |
/// | Point & Figure | fixed | box size | reversal boxes, 1 to 10 | 0 |
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartParams {
    /// [`CHART_MODE_FIXED`], [`CHART_MODE_ATR`] or [`CHART_MODE_PERCENT`].
    pub mode: u32,
    /// A box size, a reversal amount or a percentage; 0 when the mode does not use it.
    pub value: f64,
    /// An ATR length, a number of lines or a number of boxes; 0 when unused.
    pub count: u32,
    /// [`RENKO_WICKS`] or 0.
    pub flags: u32,
}

impl ChartParams {
    /// No parameters: what the chart types 0 to 9 have.
    pub const NONE: ChartParams = ChartParams {
        mode: CHART_MODE_FIXED,
        value: 0.0,
        count: 0,
        flags: 0,
    };

    /// What [`encode_set_chart_type`] sends for `chart_type`: Renko and Kagi on a 14-bar
    /// ATR, three-line break, Point & Figure with a box of 1 and a three-box reversal.
    pub fn default_for(chart_type: ChartType) -> ChartParams {
        let atr = ChartParams {
            mode: CHART_MODE_ATR,
            count: 14,
            ..ChartParams::NONE
        };
        match chart_type {
            ChartType::Renko | ChartType::Kagi => atr,
            ChartType::LineBreak => ChartParams {
                count: 3,
                ..ChartParams::NONE
            },
            ChartType::PointFigure => ChartParams {
                value: 1.0,
                count: 3,
                ..ChartParams::NONE
            },
            _ => ChartParams::NONE,
        }
    }

    /// Whether these are valid parameters of `chart_type`, as the decoder checks them.
    pub fn valid_for(&self, chart_type: ChartType) -> bool {
        let positive = self.value.is_finite() && self.value > 0.0;
        let atr = self.value == 0.0 && (1..=MAX_CHART_ATR_LENGTH).contains(&self.count);
        let counted = (1..=MAX_CHART_COUNT).contains(&self.count);
        match chart_type {
            ChartType::Renko => {
                self.flags & !RENKO_WICKS == 0
                    && match self.mode {
                        CHART_MODE_FIXED => positive && self.count == 0,
                        CHART_MODE_ATR => atr,
                        _ => false,
                    }
            }
            ChartType::Kagi => {
                self.flags == 0
                    && match self.mode {
                        CHART_MODE_FIXED => positive && self.count == 0,
                        CHART_MODE_ATR => atr,
                        CHART_MODE_PERCENT => positive && self.value <= 100.0 && self.count == 0,
                        _ => false,
                    }
            }
            ChartType::LineBreak => {
                self.mode == CHART_MODE_FIXED && self.value == 0.0 && counted && self.flags == 0
            }
            ChartType::PointFigure => {
                self.mode == CHART_MODE_FIXED && positive && counted && self.flags == 0
            }
            _ => *self == ChartParams::NONE,
        }
    }
}

wire_enum! {
    /// Which of the two price scales of a pane.
    Side {
        Right = 0 => "right",
        Left = 1 => "left",
    }
}

wire_enum! {
    /// How a price scale maps values to heights.
    ScaleMode {
        /// Linear in the value.
        Normal = 0 => "normal",
        /// Linear in the logarithm of the value. Values at or below zero are not drawn.
        Log = 1 => "log",
        /// Each source as its change in percent from its value at the first visible bar.
        Percent = 2 => "percent",
        /// Each source scaled so that its value at the first visible bar is 100.
        Indexed = 3 => "indexed",
    }
}

wire_enum! {
    /// How a plot of a host-computed source is drawn.
    PlotKind {
        Line = 0 => "line",
        StepLine = 1 => "step-line",
        /// Bars up or down from zero.
        Histogram = 2 => "histogram",
        /// Columns up from zero, like volume.
        Columns = 3 => "columns",
        Dots = 4 => "dots",
        /// A horizontal line across the pane at the last value.
        Level = 5 => "level",
        /// Not drawn; shown in the legend.
        Hidden = 6 => "hidden",
    }
}

wire_enum! {
    /// A theme color that SetStyle replaces.
    StyleKey {
        Background = 0 => "background",
        Grid = 1 => "grid",
        AxisText = 2 => "axis-text",
        Separator = 3 => "separator",
        Up = 4 => "up",
        Down = 5 => "down",
        VolumeUp = 6 => "volume-up",
        VolumeDown = 7 => "volume-down",
        Crosshair = 8 => "crosshair",
        CrosshairLabel = 9 => "crosshair-label",
        CrosshairLabelText = 10 => "crosshair-label-text",
        LastLabelText = 11 => "last-label-text",
        TitleText = 12 => "title-text",
        FeedNotice = 13 => "feed-notice",
        /// The line of the line, step line, area and high-low chart types.
        Line = 14 => "line",
        AreaFill = 15 => "area-fill",
        BaselineUpFill = 16 => "baseline-up-fill",
        BaselineDownFill = 17 => "baseline-down-fill",
        /// The horizontal levels of indicators, such as 30 and 70 of RSI.
        Level = 18 => "level",
        Plot0 = 19 => "plot-0",
        Plot1 = 20 => "plot-1",
        Plot2 = 21 => "plot-2",
        Plot3 = 22 => "plot-3",
        Plot4 = 23 => "plot-4",
        Plot5 = 24 => "plot-5",
        Plot6 = 25 => "plot-6",
        Plot7 = 26 => "plot-7",
        /// Order lines that buy, long positions and the entries of long trades.
        Buy = 27 => "buy",
        /// Order lines that sell, short positions and the entries of short trades.
        Sell = 28 => "sell",
        /// A position or a trade in profit.
        Profit = 29 => "profit",
        /// A position or a trade at a loss, and stop-loss lines.
        Loss = 30 => "loss",
    }
}

/// How one plot is drawn, as SetPlotStyle sets it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlotStyle {
    /// Color, `0xRRGGBBAA`.
    pub rgba: u32,
    /// Line width in CSS pixels, greater than 0 and at most [`MAX_PLOT_WIDTH`].
    pub width: f32,
    pub dash: Dash,
    /// Not drawn. Still shown in the legend.
    pub hidden: bool,
}

/// A list of `f64` still in the buffer it arrived in: the parameters of an indicator or the
/// values of a plot.
#[derive(Clone, Copy)]
pub struct Values<'a> {
    values: &'a [[u8; VALUE_LEN]],
}

impl<'a> Values<'a> {
    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Value `index`, or `None` past the end.
    pub fn get(&self, index: usize) -> Option<f64> {
        self.values.get(index).map(|bytes| f64_at(bytes, 0))
    }

    /// The values in buffer order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = f64> + DoubleEndedIterator + 'a {
        self.values.iter().map(|bytes| f64_at(bytes, 0))
    }
}

impl PartialEq for Values<'_> {
    fn eq(&self, other: &Self) -> bool {
        // Bit for bit, so that two NaN values with the same bits are equal.
        self.iter()
            .map(f64::to_bits)
            .eq(other.iter().map(f64::to_bits))
    }
}

impl std::fmt::Debug for Values<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// The `(pane_id, weight)` pairs of a SetPaneWeights.
#[derive(Clone, Copy)]
pub struct PaneWeights<'a> {
    items: &'a [[u8; PANE_WEIGHT_LEN]],
}

fn pane_weight_at(bytes: &[u8; PANE_WEIGHT_LEN]) -> (u32, f32) {
    (u32_at(bytes, 0), f32_at(bytes, 4))
}

impl<'a> PaneWeights<'a> {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The pairs in buffer order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (u32, f32)> + 'a {
        self.items.iter().map(pane_weight_at)
    }
}

impl PartialEq for PaneWeights<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for PaneWeights<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// The plots of an AddCustomSource: how each is drawn and its color.
#[derive(Clone, Copy)]
pub struct CustomPlots<'a> {
    items: &'a [[u8; CUSTOM_PLOT_LEN]],
}

fn custom_plot_at(bytes: &[u8; CUSTOM_PLOT_LEN]) -> (PlotKind, u32) {
    // The decoder has checked every kind.
    let kind = PlotKind::from_wire(u32_at(bytes, 0)).unwrap_or(PlotKind::Hidden);
    (kind, u32_at(bytes, 4))
}

impl<'a> CustomPlots<'a> {
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Plot `index` as `(kind, rgba)`, or `None` past the end.
    pub fn get(&self, index: usize) -> Option<(PlotKind, u32)> {
        self.items.get(index).map(custom_plot_at)
    }

    /// The plots in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (PlotKind, u32)> + 'a {
        self.items.iter().map(custom_plot_at)
    }
}

impl PartialEq for CustomPlots<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for CustomPlots<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// Whether `id` may name a pane other than the main one: not 0, not [`DEFAULT_PANE`].
fn is_pane_id(id: u32) -> bool {
    id != MAIN_PANE && id != DEFAULT_PANE
}

/// Whether `id` may name a source other than the main series.
fn is_source_id(id: u32) -> bool {
    id != MAIN_SOURCE && id != DEFAULT_PANE
}

fn positive(weight: f32) -> bool {
    weight.is_finite() && weight > 0.0
}

/// Checks and decodes one command of the chart model. `tag` is known to be one of them.
pub(crate) fn chart_command(
    tag: u16,
    payload: &[u8],
    deep: bool,
) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    match tag {
        tag::CMD_SET_CHART_TYPE => {
            if payload.len() < SET_CHART_TYPE_LEN {
                return bad;
            }
            let Some(chart_type) = ChartType::from_wire(u32_at(payload, 0)) else {
                return bad;
            };
            if !chart_type.is_derived() {
                if payload.len() != SET_CHART_TYPE_LEN || u32_at(payload, 4) != 0 {
                    return bad;
                }
                return Ok(Command::SetChartType {
                    chart_type,
                    params: ChartParams::NONE,
                });
            }
            if payload.len() != SET_CHART_TYPE_PARAMS_LEN {
                return bad;
            }
            let params = ChartParams {
                mode: u32_at(payload, 4),
                value: f64_at(payload, 8),
                count: u32_at(payload, 16),
                flags: u32_at(payload, 20),
            };
            if !params.valid_for(chart_type) {
                return bad;
            }
            Ok(Command::SetChartType { chart_type, params })
        }
        tag::CMD_ADD_PANE => {
            if payload.len() != ADD_PANE_LEN {
                return bad;
            }
            let pane_id = u32_at(payload, 0);
            let weight = f32_at(payload, 4);
            if !is_pane_id(pane_id) || !positive(weight) {
                return bad;
            }
            Ok(Command::AddPane { pane_id, weight })
        }
        tag::CMD_REMOVE_PANE => {
            if payload.len() != REMOVE_PANE_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            let pane_id = u32_at(payload, 0);
            if !is_pane_id(pane_id) {
                return bad;
            }
            Ok(Command::RemovePane { pane_id })
        }
        tag::CMD_SET_PANE_WEIGHTS => {
            if payload.len() < PANE_WEIGHTS_HEAD_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            let count = u32_at(payload, 0);
            let weights = PaneWeights {
                items: items_at::<PANE_WEIGHT_LEN>(payload, PANE_WEIGHTS_HEAD_LEN, count)?,
            };
            if deep
                && !weights
                    .iter()
                    .all(|(pane_id, weight)| pane_id != DEFAULT_PANE && positive(weight))
            {
                return bad;
            }
            Ok(Command::SetPaneWeights { weights })
        }
        tag::CMD_SET_SCALE_MODE => {
            if payload.len() != SET_SCALE_MODE_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            let pane_id = u32_at(payload, 0);
            let side = Side::from_wire(u32_at(payload, 4));
            let mode = ScaleMode::from_wire(u32_at(payload, 8));
            match (side, mode) {
                (Some(side), Some(mode)) if pane_id != DEFAULT_PANE => Ok(Command::SetScaleMode {
                    pane_id,
                    side,
                    mode,
                }),
                _ => bad,
            }
        }
        tag::CMD_ADD_INDICATOR => {
            if payload.len() < ADD_INDICATOR_HEAD_LEN || u32_at(payload, 20) != 0 {
                return bad;
            }
            let id = u32_at(payload, 0);
            let kind = u32_at(payload, 4);
            let pane_id = u32_at(payload, 8);
            let side = Side::from_wire(u32_at(payload, 12));
            let count = u32_at(payload, 16);
            let params = Values {
                values: items_at::<VALUE_LEN>(payload, ADD_INDICATOR_HEAD_LEN, count)?,
            };
            match side {
                Some(side) if is_source_id(id) => Ok(Command::AddIndicator {
                    id,
                    kind,
                    pane_id,
                    side,
                    params,
                }),
                _ => bad,
            }
        }
        tag::CMD_SET_INDICATOR_PARAMS => {
            if payload.len() < SET_INDICATOR_PARAMS_HEAD_LEN {
                return bad;
            }
            let id = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            let params = Values {
                values: items_at::<VALUE_LEN>(payload, SET_INDICATOR_PARAMS_HEAD_LEN, count)?,
            };
            if !is_source_id(id) {
                return bad;
            }
            Ok(Command::SetIndicatorParams { id, params })
        }
        tag::CMD_REMOVE_SOURCE => {
            if payload.len() != REMOVE_SOURCE_LEN || u32_at(payload, 4) != 0 {
                return bad;
            }
            let id = u32_at(payload, 0);
            if !is_source_id(id) {
                return bad;
            }
            Ok(Command::RemoveSource { id })
        }
        tag::CMD_SET_PLOT_STYLE => {
            if payload.len() != SET_PLOT_STYLE_LEN {
                return bad;
            }
            let id = u32_at(payload, 0);
            let plot = u32_at(payload, 4);
            let rgba = u32_at(payload, 8);
            let width = f32_at(payload, 12);
            let dash = Dash::from_wire(u32_at(payload, 16));
            let flags = u32_at(payload, 20);
            let Some(dash) = dash else {
                return bad;
            };
            let valid = is_source_id(id)
                && width.is_finite()
                && width > 0.0
                && width <= MAX_PLOT_WIDTH
                && flags & !PLOT_HIDDEN == 0;
            if !valid {
                return bad;
            }
            Ok(Command::SetPlotStyle {
                id,
                plot,
                style: PlotStyle {
                    rgba,
                    width,
                    dash,
                    hidden: flags & PLOT_HIDDEN != 0,
                },
            })
        }
        tag::CMD_ADD_CUSTOM_SOURCE => {
            if payload.len() < ADD_CUSTOM_SOURCE_HEAD_LEN || u32_at(payload, 20) != 0 {
                return bad;
            }
            let id = u32_at(payload, 0);
            let pane_id = u32_at(payload, 4);
            let side = Side::from_wire(u32_at(payload, 8));
            let count = u32_at(payload, 12);
            let name_len = u32_at(payload, 16);
            if !(1..=MAX_CUSTOM_PLOTS).contains(&count) {
                return bad;
            }
            // `count` is at most 64, so this cannot overflow.
            let name_at = ADD_CUSTOM_SOURCE_HEAD_LEN + count as usize * CUSTOM_PLOT_LEN;
            if payload.len() < name_at {
                return bad;
            }
            let (head, tail) = payload.split_at(name_at);
            let plots = CustomPlots {
                items: items_at::<CUSTOM_PLOT_LEN>(head, ADD_CUSTOM_SOURCE_HEAD_LEN, count)?,
            };
            let name = padded_str_at(tail, 0, name_len)?;
            let kinds_valid = plots
                .items
                .iter()
                .all(|bytes| PlotKind::from_wire(u32_at(bytes, 0)).is_some());
            match side {
                Some(side) if is_source_id(id) && kinds_valid => Ok(Command::AddCustomSource {
                    id,
                    pane_id,
                    side,
                    plots,
                    name,
                }),
                _ => bad,
            }
        }
        tag::CMD_SET_PLOT_DATA => {
            if payload.len() < SET_PLOT_DATA_HEAD_LEN {
                return bad;
            }
            let id = u32_at(payload, 0);
            let plot = u32_at(payload, 4);
            let start_index = u32_at(payload, 8) as i32;
            let count = u32_at(payload, 12);
            let values = Values {
                values: items_at::<VALUE_LEN>(payload, SET_PLOT_DATA_HEAD_LEN, count)?,
            };
            // NaN is "no value"; an infinity is never a value.
            if !is_source_id(id) || (deep && values.iter().any(f64::is_infinite)) {
                return bad;
            }
            Ok(Command::SetPlotData {
                id,
                plot,
                start_index,
                values,
            })
        }
        tag::CMD_ADD_COMPARE => {
            if payload.len() < ADD_COMPARE_HEAD_LEN {
                return bad;
            }
            let id = u32_at(payload, 0);
            let rgba = u32_at(payload, 4);
            let interval_ms = i64_at(payload, 8);
            let count = u32_at(payload, 16);
            let name_len = u32_at(payload, 20);
            // In `u64` the product cannot wrap, whatever the width of `usize`.
            let name_at = ADD_COMPARE_HEAD_LEN as u64 + u64::from(count) * BAR_LEN as u64;
            if name_at > payload.len() as u64 {
                return bad;
            }
            let (head, tail) = payload.split_at(name_at as usize);
            let bars = Bars::from_items(items_at::<BAR_LEN>(head, ADD_COMPARE_HEAD_LEN, count)?);
            let name = padded_str_at(tail, 0, name_len)?;
            if !is_source_id(id) || interval_ms <= 0 || (deep && !bars.valid()) {
                return bad;
            }
            Ok(Command::AddCompare {
                id,
                rgba,
                interval_ms,
                bars,
                name,
            })
        }
        tag::CMD_SET_STYLE => {
            if payload.len() != SET_STYLE_LEN {
                return bad;
            }
            match StyleKey::from_wire(u32_at(payload, 0)) {
                Some(key) => Ok(Command::SetStyle {
                    key,
                    rgba: u32_at(payload, 4),
                }),
                None => bad,
            }
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

fn put_values(out: &mut Vec<u8>, values: &[f64]) {
    out.reserve(values.len() * VALUE_LEN);
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

/// Appends a `SetChartType` command to `out`: 16 bytes, or 32 with the parameters of
/// [`ChartParams::default_for`] for Renko, Kagi, Line Break and Point & Figure.
pub fn encode_set_chart_type(out: &mut Vec<u8>, chart_type: ChartType) {
    encode_set_chart_type_params(out, chart_type, ChartParams::default_for(chart_type));
}

/// Appends a `SetChartType` command to `out`. Renko, Kagi, Line Break and Point & Figure
/// carry `params` (32 bytes, written as given); the other types ignore them (16 bytes).
pub fn encode_set_chart_type_params(out: &mut Vec<u8>, chart_type: ChartType, params: ChartParams) {
    if !chart_type.is_derived() {
        put_header(out, tag::CMD_SET_CHART_TYPE, SET_CHART_TYPE_LEN);
        put_u32(out, chart_type as u32);
        put_u32(out, 0);
        return;
    }
    put_header(out, tag::CMD_SET_CHART_TYPE, SET_CHART_TYPE_PARAMS_LEN);
    put_u32(out, chart_type as u32);
    put_u32(out, params.mode);
    put_f64(out, params.value);
    put_u32(out, params.count);
    put_u32(out, params.flags);
}

/// Appends an `AddPane` command to `out`: 16 bytes. The values are written as given.
pub fn encode_add_pane(out: &mut Vec<u8>, pane_id: u32, weight: f32) {
    put_header(out, tag::CMD_ADD_PANE, ADD_PANE_LEN);
    put_u32(out, pane_id);
    put_f32(out, weight);
}

/// Appends a `RemovePane` command to `out`: 16 bytes.
pub fn encode_remove_pane(out: &mut Vec<u8>, pane_id: u32) {
    put_header(out, tag::CMD_REMOVE_PANE, REMOVE_PANE_LEN);
    put_u32(out, pane_id);
    put_u32(out, 0);
}

/// Appends a `SetPaneWeights` command to `out`: 16 bytes and 8 more for each pair.
pub fn encode_set_pane_weights(out: &mut Vec<u8>, weights: &[(u32, f32)]) {
    debug_assert!(
        u32::try_from(weights.len()).is_ok(),
        "count must fit in u32"
    );
    put_header(
        out,
        tag::CMD_SET_PANE_WEIGHTS,
        PANE_WEIGHTS_HEAD_LEN + weights.len() * PANE_WEIGHT_LEN,
    );
    put_u32(out, weights.len() as u32);
    put_u32(out, 0);
    for &(pane_id, weight) in weights {
        put_u32(out, pane_id);
        put_f32(out, weight);
    }
}

/// Appends a `SetScaleMode` command to `out`: 24 bytes.
pub fn encode_set_scale_mode(out: &mut Vec<u8>, pane_id: u32, side: Side, mode: ScaleMode) {
    put_header(out, tag::CMD_SET_SCALE_MODE, SET_SCALE_MODE_LEN);
    put_u32(out, pane_id);
    put_u32(out, side as u32);
    put_u32(out, mode as u32);
    put_u32(out, 0);
}

/// Appends an `AddIndicator` command to `out`: 32 bytes and 8 more for each parameter.
pub fn encode_add_indicator(
    out: &mut Vec<u8>,
    id: u32,
    kind: u32,
    pane_id: u32,
    side: Side,
    params: &[f64],
) {
    debug_assert!(u32::try_from(params.len()).is_ok(), "count must fit in u32");
    put_header(
        out,
        tag::CMD_ADD_INDICATOR,
        ADD_INDICATOR_HEAD_LEN + params.len() * VALUE_LEN,
    );
    put_u32(out, id);
    put_u32(out, kind);
    put_u32(out, pane_id);
    put_u32(out, side as u32);
    put_u32(out, params.len() as u32);
    put_u32(out, 0);
    put_values(out, params);
}

/// Appends a `SetIndicatorParams` command to `out`: 16 bytes and 8 more for each parameter.
pub fn encode_set_indicator_params(out: &mut Vec<u8>, id: u32, params: &[f64]) {
    debug_assert!(u32::try_from(params.len()).is_ok(), "count must fit in u32");
    put_header(
        out,
        tag::CMD_SET_INDICATOR_PARAMS,
        SET_INDICATOR_PARAMS_HEAD_LEN + params.len() * VALUE_LEN,
    );
    put_u32(out, id);
    put_u32(out, params.len() as u32);
    put_values(out, params);
}

/// Appends a `RemoveSource` command to `out`: 16 bytes.
pub fn encode_remove_source(out: &mut Vec<u8>, id: u32) {
    put_header(out, tag::CMD_REMOVE_SOURCE, REMOVE_SOURCE_LEN);
    put_u32(out, id);
    put_u32(out, 0);
}

/// Appends a `SetPlotStyle` command to `out`: 32 bytes.
pub fn encode_set_plot_style(out: &mut Vec<u8>, id: u32, plot: u32, style: &PlotStyle) {
    put_header(out, tag::CMD_SET_PLOT_STYLE, SET_PLOT_STYLE_LEN);
    put_u32(out, id);
    put_u32(out, plot);
    put_u32(out, style.rgba);
    put_f32(out, style.width);
    put_u32(out, style.dash as u32);
    put_u32(out, if style.hidden { PLOT_HIDDEN } else { 0 });
}

/// Appends an `AddCustomSource` command to `out`: 32 bytes, 8 more for each plot, then the
/// name padded with zero bytes to a multiple of 8.
pub fn encode_add_custom_source(
    out: &mut Vec<u8>,
    id: u32,
    pane_id: u32,
    side: Side,
    plots: &[(PlotKind, u32)],
    name: &str,
) {
    debug_assert!(u32::try_from(plots.len()).is_ok(), "count must fit in u32");
    debug_assert!(u32::try_from(name.len()).is_ok(), "name must fit in u32");
    put_header(
        out,
        tag::CMD_ADD_CUSTOM_SOURCE,
        ADD_CUSTOM_SOURCE_HEAD_LEN + plots.len() * CUSTOM_PLOT_LEN + pad8(name.len()),
    );
    put_u32(out, id);
    put_u32(out, pane_id);
    put_u32(out, side as u32);
    put_u32(out, plots.len() as u32);
    put_u32(out, name.len() as u32);
    put_u32(out, 0);
    for &(kind, rgba) in plots {
        put_u32(out, kind as u32);
        put_u32(out, rgba);
    }
    put_padded_str(out, name);
}

/// Appends a `SetPlotData` command to `out`: 24 bytes and 8 more for each value.
pub fn encode_set_plot_data(
    out: &mut Vec<u8>,
    id: u32,
    plot: u32,
    start_index: i32,
    values: &[f64],
) {
    debug_assert!(u32::try_from(values.len()).is_ok(), "count must fit in u32");
    put_header(
        out,
        tag::CMD_SET_PLOT_DATA,
        SET_PLOT_DATA_HEAD_LEN + values.len() * VALUE_LEN,
    );
    put_u32(out, id);
    put_u32(out, plot);
    out.extend_from_slice(&start_index.to_le_bytes());
    put_u32(out, values.len() as u32);
    put_values(out, values);
}

/// Appends an `AddCompare` command to `out`: 32 bytes, 48 more for each bar, then the name
/// padded with zero bytes to a multiple of 8.
pub fn encode_add_compare(
    out: &mut Vec<u8>,
    id: u32,
    rgba: u32,
    interval_ms: i64,
    bars: &[crate::Bar],
    name: &str,
) {
    debug_assert!(u32::try_from(bars.len()).is_ok(), "count must fit in u32");
    debug_assert!(u32::try_from(name.len()).is_ok(), "name must fit in u32");
    put_header(
        out,
        tag::CMD_ADD_COMPARE,
        ADD_COMPARE_HEAD_LEN + bars.len() * BAR_LEN + pad8(name.len()),
    );
    put_u32(out, id);
    put_u32(out, rgba);
    out.extend_from_slice(&interval_ms.to_le_bytes());
    put_u32(out, bars.len() as u32);
    put_u32(out, name.len() as u32);
    out.reserve(bars.len() * BAR_LEN);
    for bar in bars {
        put_bar(out, bar);
    }
    put_padded_str(out, name);
}

/// Appends a `SetStyle` command to `out`: 16 bytes.
pub fn encode_set_style(out: &mut Vec<u8>, key: StyleKey, rgba: u32) {
    put_header(out, tag::CMD_SET_STYLE, SET_STYLE_LEN);
    put_u32(out, key as u32);
    put_u32(out, rgba);
}

#[cfg(test)]
mod tests {
    use crate::commands::bar_at;

    #[test]
    fn a_bar_reads_back_as_it_was_written() {
        let bar = crate::Bar {
            time_ms: -5,
            open: 1.0,
            high: 2.0,
            low: 0.5,
            close: 1.5,
            volume: 7.0,
        };
        let mut out = Vec::new();
        super::put_bar(&mut out, &bar);
        let bytes: [u8; 48] = out.try_into().expect("48 bytes");
        assert_eq!(bar_at(&bytes), bar);
    }
}
