//! Commands: what a host tells the core.

use crate::chart::{
    chart_command, ChartParams, ChartType, CustomPlots, PaneWeights, PlotStyle, ScaleMode, Side,
    StyleKey, Values,
};
use crate::drawing::{drawing_command, Anchors, DrawingHeader, Key, Magnet, Properties, Reorder};
use crate::signals::{AlertCondition, AlertRepeat, SignalScope, Signals, Templates};
use crate::wire::{
    f32_at, f64_at, i64_at, items_at, pad8, padded_str_at, put_f32, put_header,
    put_header_with_flags, put_padded_str, put_u32, u32_at, wire_enum, Messages,
};
use crate::{tag, DecodeError};

/// Size of a `Resize` payload in bytes: three `f32` and one reserved `u32`.
const RESIZE_LEN: usize = 16;

/// Size of the fixed part of a `SetBars` payload in bytes: `count`, `price_precision` and
/// `interval_ms`.
const SET_BARS_HEAD_LEN: usize = 16;

/// Size of one bar in a `SetBars` payload in bytes: an `i64` and five `f64`.
pub(crate) const BAR_LEN: usize = 48;

/// Size of a `Pointer` payload in bytes.
const POINTER_LEN: usize = 32;

/// Size of a `Wheel` payload in bytes.
const WHEEL_LEN: usize = 24;

/// Size of a `SetTheme` payload in bytes.
const SET_THEME_LEN: usize = 8;

/// Size of the fixed part of a `TextMetrics` payload in bytes: `font`, `size`, `width` and
/// `byte_len`.
const TEXT_METRICS_HEAD_LEN: usize = 16;

/// Size of the fixed part of an `UpdateBars` and a `PrependBars` payload in bytes: `count`
/// and a `u32` of flags or reserved bits.
const BARS_HEAD_LEN: usize = 8;

/// Size of a `Tick` payload in bytes.
const TICK_LEN: usize = 24;

/// Size of a `SetInterval` payload in bytes.
const SET_INTERVAL_LEN: usize = 8;

/// Size of the fixed part of a `SetTimeZone` payload in bytes.
const SET_TIME_ZONE_HEAD_LEN: usize = 8;

/// Size of one entry of a `SetTimeZone` payload in bytes.
const ZONE_ENTRY_LEN: usize = 16;

/// Size of a `SetFeedState` payload in bytes.
const SET_FEED_STATE_LEN: usize = 8;

/// Size of the fixed part of a `SetSymbol` payload in bytes.
const SET_SYMBOL_HEAD_LEN: usize = 16;

/// Flag bit 0 of a `PrependBars`: no bars older than these exist.
pub const PREPEND_NO_MORE: u32 = 1;

/// Largest offset from UTC a `SetTimeZone` accepts, in seconds: 18 hours either way.
pub const MAX_OFFSET_SECONDS: i32 = 18 * 3600;

/// Seconds in a day. A session start is less than this.
pub const SECONDS_PER_DAY: u32 = 86_400;

/// The `price_precision` of a `SetBars` that leaves the number of decimal places to the core.
pub const PRICE_PRECISION_AUTO: u32 = 0xFFFF_FFFF;

/// The most decimal places a `SetBars` can ask for.
pub const MAX_PRICE_PRECISION: u32 = 12;

/// Bits of the `modifiers` field of `Pointer` and `Wheel`: the keys held down. A command with
/// any other bit set is rejected.
pub mod modifier {
    pub const SHIFT: u32 = 1;
    pub const CONTROL: u32 = 2;
    pub const ALT: u32 = 4;
    pub const META: u32 = 8;
    /// Every bit that is defined.
    pub const ALL: u32 = SHIFT | CONTROL | ALT | META;
}

wire_enum! {
    /// What a pointer did.
    PointerKind {
        Down = 1 => "down",
        Move = 2 => "move",
        Up = 3 => "up",
        Cancel = 4 => "cancel",
        /// The pointer left the chart.
        Leave = 5 => "leave",
        /// The host detected a double click, by the rules of its platform.
        DoubleClick = 6 => "double-click",
    }
}

wire_enum! {
    /// The device behind a pointer.
    PointerType {
        Mouse = 0 => "mouse",
        Touch = 1 => "touch",
        Pen = 2 => "pen",
    }
}

wire_enum! {
    /// One of the palettes built into the core.
    Theme {
        Dark = 0 => "dark",
        Light = 1 => "light",
    }
}

wire_enum! {
    /// The unit of an interval.
    IntervalUnit {
        Second = 1 => "second",
        Minute = 2 => "minute",
        Hour = 3 => "hour",
        Day = 4 => "day",
        /// A calendar week, from Monday.
        Week = 5 => "week",
        /// A calendar month.
        Month = 6 => "month",
    }
}

wire_enum! {
    /// What the host's feed is doing, as the chart shows it.
    FeedState {
        Live = 0 => "live",
        /// Connected, but no data has come for a while.
        Stale = 1 => "stale",
        Reconnecting = 2 => "reconnecting",
        /// The feed has finished and sends nothing more.
        Ended = 3 => "ended",
    }
}

/// An interval as a unit and a count: 15 minutes, 4 hours, 1 week.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval {
    pub unit: IntervalUnit,
    /// At least 1. A second, minute or hour interval is at most one day long.
    pub count: u32,
}

impl Interval {
    /// Whether the decoder accepts this interval: a count of at least 1, and no more than a
    /// day for the units of fixed length.
    pub fn is_valid(&self) -> bool {
        let most = match self.unit {
            IntervalUnit::Second => SECONDS_PER_DAY,
            IntervalUnit::Minute => 1_440,
            IntervalUnit::Hour => 24,
            IntervalUnit::Day | IntervalUnit::Week | IntervalUnit::Month => u32::MAX,
        };
        (1..=most).contains(&self.count)
    }
}

/// One entry of a `SetTimeZone`: from `from_ms` on, local time is UTC plus `offset_seconds`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneEntry {
    /// Milliseconds since the Unix epoch (UTC).
    pub from_ms: i64,
    /// Seconds to add to UTC, `-MAX_OFFSET_SECONDS..=MAX_OFFSET_SECONDS`.
    pub offset_seconds: i32,
}

fn zone_entry_at(bytes: &[u8; ZONE_ENTRY_LEN]) -> ZoneEntry {
    ZoneEntry {
        from_ms: i64_at(bytes, 0),
        offset_seconds: u32_at(bytes, 8) as i32,
    }
}

/// The entries of a `SetTimeZone` command, still in the buffer they arrived in. Like
/// [`Bars`], each entry is read when it is asked for.
#[derive(Clone, Copy)]
pub struct ZoneEntries<'a> {
    entries: &'a [[u8; ZONE_ENTRY_LEN]],
}

impl<'a> ZoneEntries<'a> {
    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Entry `index`, or `None` past the end.
    pub fn get(&self, index: usize) -> Option<ZoneEntry> {
        self.entries.get(index).map(zone_entry_at)
    }

    /// The entries in buffer order, which is increasing `from_ms`.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = ZoneEntry> + DoubleEndedIterator + 'a {
        self.entries.iter().map(zone_entry_at)
    }

    /// Whether `from_ms` strictly increases, every offset is in range and every reserved
    /// field is zero.
    fn valid(&self) -> bool {
        let mut previous = None;
        self.entries.iter().all(|bytes| {
            let entry = zone_entry_at(bytes);
            let later = previous.is_none_or(|time| entry.from_ms > time);
            previous = Some(entry.from_ms);
            later
                && (-MAX_OFFSET_SECONDS..=MAX_OFFSET_SECONDS).contains(&entry.offset_seconds)
                && u32_at(bytes, 12) == 0
        })
    }
}

impl PartialEq for ZoneEntries<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for ZoneEntries<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// The payload of a `Pointer` command.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub kind: PointerKind,
    /// The host's number for this pointer. It tells two fingers apart.
    pub pointer_id: u32,
    /// CSS pixels from the left edge of the chart. May be negative or beyond the chart
    /// while a captured pointer is dragged outside.
    pub x: f32,
    /// CSS pixels from the top edge of the chart.
    pub y: f32,
    /// The buttons held down, as a bit mask in the numbering of the DOM: 1 primary,
    /// 2 secondary, 4 middle. Not checked.
    pub buttons: u32,
    /// Bits of [`modifier`].
    pub modifiers: u32,
    pub pointer_type: PointerType,
}

/// One bar of a series.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// Opening time in milliseconds since the Unix epoch.
    pub time_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[inline]
pub(crate) fn bar_at(bytes: &[u8; BAR_LEN]) -> Bar {
    Bar {
        time_ms: i64_at(bytes, 0),
        open: f64_at(bytes, 8),
        high: f64_at(bytes, 16),
        low: f64_at(bytes, 24),
        close: f64_at(bytes, 32),
        volume: f64_at(bytes, 40),
    }
}

/// The bars of a `SetBars` command, still in the buffer they arrived in.
///
/// [`decode_commands`] has checked them: times strictly increase and every price and volume
/// is finite. Each bar is read from the bytes when it is asked for; nothing is copied or
/// allocated, and a copy of this value is two words.
#[derive(Clone, Copy)]
pub struct Bars<'a> {
    bars: &'a [[u8; BAR_LEN]],
}

impl<'a> Bars<'a> {
    pub(crate) fn from_items(bars: &'a [[u8; BAR_LEN]]) -> Self {
        Bars { bars }
    }

    /// Number of bars.
    pub fn len(&self) -> usize {
        self.bars.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bars.is_empty()
    }

    /// Bar `index`, counted from the oldest, or `None` past the end.
    pub fn get(&self, index: usize) -> Option<Bar> {
        self.bars.get(index).map(bar_at)
    }

    /// The bars from the oldest to the newest.
    pub fn iter(&self) -> BarIter<'a> {
        BarIter {
            bars: self.bars.iter(),
        }
    }

    /// The oldest bar.
    pub fn first(&self) -> Option<Bar> {
        self.get(0)
    }

    /// The newest bar.
    pub fn last(&self) -> Option<Bar> {
        self.bars.last().map(bar_at)
    }

    /// Whether times strictly increase and every price and volume is finite.
    pub(crate) fn valid(&self) -> bool {
        let mut previous = None;
        self.iter().all(|bar| {
            let later = previous.is_none_or(|time| bar.time_ms > time);
            previous = Some(bar.time_ms);
            later
                && bar.open.is_finite()
                && bar.high.is_finite()
                && bar.low.is_finite()
                && bar.close.is_finite()
                && bar.volume.is_finite()
        })
    }
}

impl<'a> IntoIterator for Bars<'a> {
    type Item = Bar;
    type IntoIter = BarIter<'a>;

    fn into_iter(self) -> BarIter<'a> {
        self.iter()
    }
}

impl<'a> IntoIterator for &Bars<'a> {
    type Item = Bar;
    type IntoIter = BarIter<'a>;

    fn into_iter(self) -> BarIter<'a> {
        self.iter()
    }
}

/// Two sets of bars are equal when they hold equal bars in the same order.
impl PartialEq for Bars<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl std::fmt::Debug for Bars<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// Iterator over [`Bars`]. Cloning it is cheap and gives a second walk from the same place.
#[derive(Debug, Clone)]
pub struct BarIter<'a> {
    bars: std::slice::Iter<'a, [u8; BAR_LEN]>,
}

impl Iterator for BarIter<'_> {
    type Item = Bar;

    #[inline]
    fn next(&mut self) -> Option<Bar> {
        self.bars.next().map(bar_at)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.bars.size_hint()
    }

    fn nth(&mut self, n: usize) -> Option<Bar> {
        self.bars.nth(n).map(bar_at)
    }
}

impl DoubleEndedIterator for BarIter<'_> {
    fn next_back(&mut self) -> Option<Bar> {
        self.bars.next_back().map(bar_at)
    }
}

impl ExactSizeIterator for BarIter<'_> {}

/// A decoded command. `SetBars` and `TextMetrics` borrow from the buffer they were decoded
/// from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command<'a> {
    /// The drawing area changed. Sizes are in CSS pixels; `dpr` is the device pixel ratio.
    Resize {
        width: f32,
        height: f32,
        dpr: f32,
    },
    /// Replaces the series. No bars clears it.
    SetBars {
        /// Decimal places of a price label, `0..=`[`MAX_PRICE_PRECISION`], or
        /// [`PRICE_PRECISION_AUTO`].
        price_precision: u32,
        /// Nominal time between two bars in milliseconds, greater than 0.
        interval_ms: i64,
        bars: Bars<'a>,
    },
    /// A pointer went down, moved, went up, was cancelled, left, or double-clicked.
    Pointer(Pointer),
    /// The wheel turned, or a trackpad scrolled or pinched, at `(x, y)`. Deltas are in CSS
    /// pixels. `modifiers` are bits of [`modifier`].
    Wheel {
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        modifiers: u32,
    },
    /// Selects a built-in palette.
    SetTheme {
        theme: Theme,
    },
    /// Shows the whole series and returns the price scale to automatic.
    Fit,
    /// The host's answer to a `MeasureText` event: `text` in font role `font` at `size` CSS
    /// pixels is `width` CSS pixels wide.
    TextMetrics {
        font: u32,
        size: f32,
        width: f32,
        text: &'a str,
    },
    /// Marks every layer dirty, so the next frame repaints all of them. With
    /// `text_metrics_changed` (header flag [`INVALIDATE_TEXT_METRICS`]) the widths the host
    /// measured are also no longer valid: the engine forgets them and asks again.
    Invalidate {
        text_metrics_changed: bool,
    },
    /// Newer bars for the series: the first replaces the last bar when it has its time,
    /// and the rest are appended. Times strictly increase.
    UpdateBars {
        bars: Bars<'a>,
    },
    /// Older bars for the series, in increasing time. `no_more` says that no bars older
    /// than these exist. No bars and `no_more` is the answer "there is no more history".
    PrependBars {
        no_more: bool,
        bars: Bars<'a>,
    },
    /// A trade: `size` at `price` at `time_ms`.
    Tick {
        time_ms: i64,
        price: f64,
        size: f64,
    },
    /// The interval the chart shows.
    SetInterval {
        interval: Interval,
    },
    /// The chart's time zone as offsets from UTC. No entries is UTC.
    SetTimeZone {
        entries: ZoneEntries<'a>,
    },
    /// The state of the host's feed.
    SetFeedState {
        state: FeedState,
    },
    /// The instrument: its name and description, the price precision (as in `SetBars`) and
    /// when its trading day starts, in seconds after local midnight.
    SetSymbol {
        price_precision: u32,
        session_start_seconds: u32,
        name: &'a str,
        description: &'a str,
    },
    /// How the main series is drawn. `params` is [`ChartParams::NONE`] for the types that
    /// take none.
    SetChartType {
        chart_type: ChartType,
        params: ChartParams,
    },
    /// A new pane below the others. `pane_id` is neither [`MAIN_PANE`](crate::MAIN_PANE) nor
    /// [`DEFAULT_PANE`](crate::DEFAULT_PANE); `weight` is finite and greater than 0.
    AddPane {
        pane_id: u32,
        weight: f32,
    },
    /// Removes a pane and every source in it. Never the main pane.
    RemovePane {
        pane_id: u32,
    },
    /// New height weights for some panes.
    SetPaneWeights {
        weights: PaneWeights<'a>,
    },
    /// The mode of one price scale.
    SetScaleMode {
        pane_id: u32,
        side: Side,
        mode: ScaleMode,
    },
    /// An indicator of `kind` with `params`, in pane `pane_id` ([`DEFAULT_PANE`](crate::DEFAULT_PANE) for the
    /// indicator's own choice) on the price scale at `side`.
    AddIndicator {
        id: u32,
        kind: u32,
        pane_id: u32,
        side: Side,
        params: Values<'a>,
    },
    /// New parameters for an indicator.
    SetIndicatorParams {
        id: u32,
        params: Values<'a>,
    },
    /// Removes an indicator, a host-computed source or a compare series.
    RemoveSource {
        id: u32,
    },
    /// How plot `plot` of source `id` is drawn.
    SetPlotStyle {
        id: u32,
        plot: u32,
        style: PlotStyle,
    },
    /// A source whose values the host computes and sends with SetPlotData.
    AddCustomSource {
        id: u32,
        pane_id: u32,
        side: Side,
        plots: CustomPlots<'a>,
        name: &'a str,
    },
    /// Values of plot `plot` of a host-computed source, from bar `start_index` of the
    /// displayed series on. NaN is "no value".
    SetPlotData {
        id: u32,
        plot: u32,
        start_index: i32,
        values: Values<'a>,
    },
    /// A second instrument drawn as a line over the main series, aligned by time.
    AddCompare {
        id: u32,
        rgba: u32,
        interval_ms: i64,
        bars: Bars<'a>,
        name: &'a str,
    },
    /// Replaces one color of the theme.
    SetStyle {
        key: StyleKey,
        rgba: u32,
    },
    /// Arms a drawing tool, or picks a cursor tool. `stays` keeps a drawing tool armed after
    /// it has made one drawing.
    SetTool {
        tool: u32,
        stays: bool,
    },
    /// A drawing made by code.
    AddDrawing {
        header: DrawingHeader,
        anchors: Anchors<'a>,
        properties: Properties<'a>,
    },
    /// New anchors, a new pane or new property values for a drawing. No anchors keep the
    /// anchors, `pane` [`DEFAULT_PANE`](crate::DEFAULT_PANE) keeps the pane, and properties
    /// not listed keep their values.
    UpdateDrawing {
        id: u32,
        pane: u32,
        anchors: Anchors<'a>,
        properties: Properties<'a>,
    },
    /// Removes a drawing, or every drawing for [`ALL_DRAWINGS`](crate::ALL_DRAWINGS).
    RemoveDrawing {
        id: u32,
    },
    /// Sets the bits of `mask` of a drawing's flags (or of every drawing's) to `values`.
    SetDrawingFlags {
        id: u32,
        mask: u32,
        values: u32,
    },
    /// Moves a drawing above or below others.
    ReorderDrawing {
        id: u32,
        op: Reorder,
    },
    /// A key for the drawing engine, with the modifiers held.
    Key {
        key: Key,
        modifiers: u32,
    },
    SetMagnet {
        mode: Magnet,
    },
    Undo,
    Redo,
    /// Drawings saved as JSON. `replace` removes every drawing first.
    ImportDrawings {
        replace: bool,
        json: &'a str,
    },
    /// Asks for every drawing as JSON, answered by an `Exported` event with `request_id`.
    ExportDrawings {
        request_id: u32,
    },
    /// The properties new drawings of `tool` start with.
    SetToolDefaults {
        tool: u32,
        properties: Properties<'a>,
    },
    /// The templates that draw signals of type `kind`; none removes them.
    SetSignalMap {
        kind: &'a str,
        templates: Templates<'a>,
    },
    /// Signals to draw. Without `merge` they replace every signal held.
    SetSignals {
        merge: bool,
        signals: Signals<'a>,
    },
    /// Removes signals.
    ClearSignals {
        scope: SignalScope<'a>,
    },
    /// An alert on edge `edge` of a line-like drawing. Setting an id again replaces the
    /// alert and arms it.
    SetAlert {
        alert_id: u32,
        drawing_id: u32,
        edge: u32,
        condition: AlertCondition,
        repeat: AlertRepeat,
        label: &'a str,
    },
    /// Removes an alert, or every alert for [`ALL_ALERTS`](crate::ALL_ALERTS).
    RemoveAlert {
        alert_id: u32,
    },
    /// Runs the pattern detector over the displayed series from `from_ms` to `to_ms`,
    /// answered by a Detected event with `request_id`.
    Detect {
        request_id: u32,
        kinds: u32,
        from_ms: i64,
        to_ms: i64,
        sensitivity: f64,
    },
    /// Asks for `count` values of every plot of source `source_id` from bar `from_index`
    /// of the displayed series on, answered by a Values event with `request_id`. Source
    /// [`MAIN_SOURCE`](crate::MAIN_SOURCE) is the main series.
    QueryValues {
        request_id: u32,
        source_id: u32,
        from_index: i32,
        count: u32,
    },
    /// Starts a replay whose last visible bar is the last one at or before `at_ms`. A
    /// `sub_interval_ms` above 0 forms each bar from sub-bars of that interval.
    ReplayStart {
        at_ms: i64,
        sub_interval_ms: i64,
    },
    /// Leaves the replay: every bar is shown again.
    ReplayStop,
    /// Moves on by itself, `speed` steps per second of `Advance` time, or one step per
    /// `Advance` for [`SPEED_PER_FRAME`](crate::SPEED_PER_FRAME).
    ReplayPlay {
        speed: f64,
    },
    /// Stops moving on by itself.
    ReplayPause,
    /// Moves `steps` steps on, or back when negative.
    ReplayStep {
        steps: i32,
    },
    /// Moves to the last step at or before `at_ms`.
    ReplaySeek {
        at_ms: i64,
    },
    /// Real time since the previous `Advance`, in milliseconds: the host's clock.
    Advance {
        elapsed_ms: f64,
    },
    /// Bars of a shorter interval that replay forms the chart's bars from.
    SetSubBars {
        interval_ms: i64,
        bars: Bars<'a>,
    },
    /// Turns on or off the mode where a click on a bar starts the replay there.
    ReplayPick {
        on: bool,
    },
    /// Adds an order line, or replaces the one with its id.
    SetOrderLine(crate::OrderLine<'a>),
    /// Removes an order line.
    RemoveOrderLine {
        id: u32,
    },
    /// Adds a position line, or replaces the one with its id.
    SetPositionLine(crate::PositionLine<'a>),
    /// Removes a position line.
    RemovePositionLine {
        id: u32,
    },
    /// Trades to mark on the chart. Without `append` they replace the trades held.
    SetTrades {
        append: bool,
        trades: crate::TradeMarks<'a>,
    },
    /// Removes the order lines, the position lines or the trades: bits of
    /// [`trading_scope`](crate::trading_scope).
    ClearTrading {
        scope: u32,
    },
    /// Shows the bars from the first at or after `from_ms` to the last at or before
    /// `to_ms`, edge to edge.
    SetVisibleRange {
        from_ms: i64,
        to_ms: i64,
    },
    /// The range of one price scale, in the units of its axis labels; `None` makes it
    /// automatic.
    SetPriceRange {
        pane_id: u32,
        side: crate::Side,
        range: Option<(f64, f64)>,
    },
    /// Decimals of the prices, which win over those of SetBars and SetSymbol, or
    /// [`PRICE_PRECISION_AUTO`] to leave them to those.
    SetPricePrecision {
        precision: u32,
    },
    /// The calendar of the time labels.
    SetCalendar {
        calendar: crate::Calendar,
    },
    /// Where the right price scales are drawn: on the right (the default) or on the left,
    /// with the left scales then on the right.
    SetPriceAxisSide {
        side: crate::Side,
    },
    /// Shows the crosshair at a time and a price, as if a pointer were there, while no
    /// pointer is over the plot; `None` takes it away. For charts that follow each other's
    /// crosshair. A pointer over the chart takes its place.
    SetCrosshair {
        at: Option<(i64, f64)>,
    },
    /// How the crosshair is drawn: as the pointer, snapped to the bar's prices, or not at
    /// all.
    SetCrosshairMode {
        mode: crate::CrosshairMode,
    },
}

/// Header flag of an `Invalidate` command: the host's text metrics changed, for example
/// because a font finished loading. The only flag any command accepts.
pub const INVALIDATE_TEXT_METRICS: u16 = 0x0001;

/// Checks and decodes one command whose framing is already known to be valid.
///
/// The bars of a `SetBars` are walked only when `deep` is set. [`decode_commands`] sets it;
/// [`Commands`] reads a buffer that has passed that check and does not walk them again.
fn command(tag: u16, flags: u16, payload: &[u8], deep: bool) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    // Reading the tag first is what puts `UnknownTag` ahead of every `BadPayload`.
    match tag {
        tag::CMD_RESIZE
        | tag::CMD_SET_BARS
        | tag::CMD_POINTER
        | tag::CMD_WHEEL
        | tag::CMD_SET_THEME
        | tag::CMD_FIT
        | tag::CMD_TEXT_METRICS
        | tag::CMD_INVALIDATE
        | tag::CMD_UPDATE_BARS
        | tag::CMD_PREPEND_BARS
        | tag::CMD_TICK
        | tag::CMD_SET_INTERVAL
        | tag::CMD_SET_TIME_ZONE
        | tag::CMD_SET_FEED_STATE
        | tag::CMD_SET_SYMBOL => {}
        tag::CMD_SET_CHART_TYPE..=tag::CMD_SET_STYLE => {
            // None of these has a flag.
            if flags != 0 {
                return Err(DecodeError::BadPayload);
            }
            return chart_command(tag, payload, deep);
        }
        tag::CMD_SET_TOOL..=tag::CMD_SET_TOOL_DEFAULTS => {
            if flags != 0 {
                return Err(DecodeError::BadPayload);
            }
            return drawing_command(tag, payload);
        }
        tag::CMD_SET_SIGNAL_MAP..=tag::CMD_DETECT => {
            if flags != 0 {
                return Err(DecodeError::BadPayload);
            }
            return crate::signals::signal_command(tag, payload);
        }
        tag::CMD_QUERY_VALUES | tag::CMD_REPLAY_START..=tag::CMD_REPLAY_PICK => {
            if flags != 0 {
                return Err(DecodeError::BadPayload);
            }
            return crate::replay::replay_command(tag, payload, deep);
        }
        tag::CMD_SET_ORDER_LINE..=tag::CMD_CLEAR_TRADING => {
            if flags != 0 {
                return Err(DecodeError::BadPayload);
            }
            return crate::trading::trading_command(tag, payload);
        }
        tag::CMD_SET_VISIBLE_RANGE..=tag::CMD_SET_CROSSHAIR_MODE => {
            if flags != 0 {
                return Err(DecodeError::BadPayload);
            }
            return crate::view::view_command(tag, payload);
        }
        _ => return Err(DecodeError::UnknownTag),
    }
    // Only Invalidate has a flag; every other bit, and any flag on another command, is
    // refused.
    let allowed = if tag == tag::CMD_INVALIDATE {
        INVALIDATE_TEXT_METRICS
    } else {
        0
    };
    if flags & !allowed != 0 {
        return bad;
    }
    match tag {
        tag::CMD_RESIZE => {
            if payload.len() != RESIZE_LEN {
                return bad;
            }
            let width = f32_at(payload, 0);
            let height = f32_at(payload, 4);
            let dpr = f32_at(payload, 8);
            let reserved = u32_at(payload, 12);
            let valid = reserved == 0
                && width.is_finite()
                && height.is_finite()
                && dpr.is_finite()
                && width >= 0.0
                && height >= 0.0
                && dpr > 0.0;
            if !valid {
                return bad;
            }
            Ok(Command::Resize { width, height, dpr })
        }
        tag::CMD_SET_BARS => {
            if payload.len() < SET_BARS_HEAD_LEN {
                return bad;
            }
            let count = u32_at(payload, 0);
            let price_precision = u32_at(payload, 4);
            let interval_ms = i64_at(payload, 8);
            let bars = Bars {
                bars: items_at::<BAR_LEN>(payload, SET_BARS_HEAD_LEN, count)?,
            };
            let valid = (price_precision <= MAX_PRICE_PRECISION
                || price_precision == PRICE_PRECISION_AUTO)
                && interval_ms > 0
                && (!deep || bars.valid());
            if !valid {
                return bad;
            }
            Ok(Command::SetBars {
                price_precision,
                interval_ms,
                bars,
            })
        }
        tag::CMD_POINTER => {
            if payload.len() != POINTER_LEN {
                return bad;
            }
            let kind = PointerKind::from_wire(u32_at(payload, 0));
            let pointer_id = u32_at(payload, 4);
            let x = f32_at(payload, 8);
            let y = f32_at(payload, 12);
            let buttons = u32_at(payload, 16);
            let modifiers = u32_at(payload, 20);
            let pointer_type = PointerType::from_wire(u32_at(payload, 24));
            let reserved = u32_at(payload, 28);
            let (Some(kind), Some(pointer_type)) = (kind, pointer_type) else {
                return bad;
            };
            let valid =
                reserved == 0 && modifiers & !modifier::ALL == 0 && x.is_finite() && y.is_finite();
            if !valid {
                return bad;
            }
            Ok(Command::Pointer(Pointer {
                kind,
                pointer_id,
                x,
                y,
                buttons,
                modifiers,
                pointer_type,
            }))
        }
        tag::CMD_WHEEL => {
            if payload.len() != WHEEL_LEN {
                return bad;
            }
            let x = f32_at(payload, 0);
            let y = f32_at(payload, 4);
            let dx = f32_at(payload, 8);
            let dy = f32_at(payload, 12);
            let modifiers = u32_at(payload, 16);
            let reserved = u32_at(payload, 20);
            let valid = reserved == 0
                && modifiers & !modifier::ALL == 0
                && x.is_finite()
                && y.is_finite()
                && dx.is_finite()
                && dy.is_finite();
            if !valid {
                return bad;
            }
            Ok(Command::Wheel {
                x,
                y,
                dx,
                dy,
                modifiers,
            })
        }
        tag::CMD_SET_THEME => {
            if payload.len() != SET_THEME_LEN {
                return bad;
            }
            let theme = Theme::from_wire(u32_at(payload, 0));
            let reserved = u32_at(payload, 4);
            match theme {
                Some(theme) if reserved == 0 => Ok(Command::SetTheme { theme }),
                _ => bad,
            }
        }
        tag::CMD_FIT => {
            if !payload.is_empty() {
                return bad;
            }
            Ok(Command::Fit)
        }
        tag::CMD_TEXT_METRICS => {
            if payload.len() < TEXT_METRICS_HEAD_LEN {
                return bad;
            }
            let font = u32_at(payload, 0);
            let size = f32_at(payload, 4);
            let width = f32_at(payload, 8);
            let byte_len = u32_at(payload, 12);
            let text = padded_str_at(payload, TEXT_METRICS_HEAD_LEN, byte_len)?;
            let valid = size.is_finite() && width.is_finite() && size >= 0.0 && width >= 0.0;
            if !valid {
                return bad;
            }
            Ok(Command::TextMetrics {
                font,
                size,
                width,
                text,
            })
        }
        tag::CMD_INVALIDATE => {
            if !payload.is_empty() {
                return bad;
            }
            Ok(Command::Invalidate {
                text_metrics_changed: flags & INVALIDATE_TEXT_METRICS != 0,
            })
        }
        tag::CMD_UPDATE_BARS | tag::CMD_PREPEND_BARS => {
            if payload.len() < BARS_HEAD_LEN {
                return bad;
            }
            let count = u32_at(payload, 0);
            let bits = u32_at(payload, 4);
            let bars = Bars {
                bars: items_at::<BAR_LEN>(payload, BARS_HEAD_LEN, count)?,
            };
            let allowed = if tag == tag::CMD_PREPEND_BARS {
                PREPEND_NO_MORE
            } else {
                0
            };
            if bits & !allowed != 0 || (deep && !bars.valid()) {
                return bad;
            }
            if tag == tag::CMD_UPDATE_BARS {
                Ok(Command::UpdateBars { bars })
            } else {
                Ok(Command::PrependBars {
                    no_more: bits & PREPEND_NO_MORE != 0,
                    bars,
                })
            }
        }
        tag::CMD_TICK => {
            if payload.len() != TICK_LEN {
                return bad;
            }
            let time_ms = i64_at(payload, 0);
            let price = f64_at(payload, 8);
            let size = f64_at(payload, 16);
            if !price.is_finite() || !size.is_finite() || size < 0.0 {
                return bad;
            }
            Ok(Command::Tick {
                time_ms,
                price,
                size,
            })
        }
        tag::CMD_SET_INTERVAL => {
            if payload.len() != SET_INTERVAL_LEN {
                return bad;
            }
            let Some(unit) = IntervalUnit::from_wire(u32_at(payload, 0)) else {
                return bad;
            };
            let interval = Interval {
                unit,
                count: u32_at(payload, 4),
            };
            if !interval.is_valid() {
                return bad;
            }
            Ok(Command::SetInterval { interval })
        }
        tag::CMD_SET_TIME_ZONE => {
            if payload.len() < SET_TIME_ZONE_HEAD_LEN {
                return bad;
            }
            let count = u32_at(payload, 0);
            let reserved = u32_at(payload, 4);
            let entries = ZoneEntries {
                entries: items_at::<ZONE_ENTRY_LEN>(payload, SET_TIME_ZONE_HEAD_LEN, count)?,
            };
            if reserved != 0 || (deep && !entries.valid()) {
                return bad;
            }
            Ok(Command::SetTimeZone { entries })
        }
        tag::CMD_SET_FEED_STATE => {
            if payload.len() != SET_FEED_STATE_LEN {
                return bad;
            }
            let state = FeedState::from_wire(u32_at(payload, 0));
            match state {
                Some(state) if u32_at(payload, 4) == 0 => Ok(Command::SetFeedState { state }),
                _ => bad,
            }
        }
        tag::CMD_SET_SYMBOL => {
            if payload.len() < SET_SYMBOL_HEAD_LEN {
                return bad;
            }
            let price_precision = u32_at(payload, 0);
            let session_start_seconds = u32_at(payload, 4);
            let name_len = u32_at(payload, 8);
            let description_len = u32_at(payload, 12);
            // In `u64` the sum cannot wrap. The name ends where its padding does.
            let name_end = SET_SYMBOL_HEAD_LEN as u64 + ((u64::from(name_len) + 7) & !7);
            if name_end > payload.len() as u64 {
                return bad;
            }
            let (head, tail) = payload.split_at(name_end as usize);
            let name = padded_str_at(head, SET_SYMBOL_HEAD_LEN, name_len)?;
            let description = padded_str_at(tail, 0, description_len)?;
            let valid = (price_precision <= MAX_PRICE_PRECISION
                || price_precision == PRICE_PRECISION_AUTO)
                && session_start_seconds < SECONDS_PER_DAY;
            if !valid {
                return bad;
            }
            Ok(Command::SetSymbol {
                price_precision,
                session_start_seconds,
                name,
                description,
            })
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

/// The commands of a buffer that [`decode_commands`] has accepted, in buffer order.
///
/// Each command is decoded from the borrowed buffer when it is asked for; nothing is
/// allocated.
#[derive(Debug, Clone)]
pub struct Commands<'a> {
    messages: Messages<'a>,
}

impl<'a> Iterator for Commands<'a> {
    type Item = Command<'a>;

    fn next(&mut self) -> Option<Command<'a>> {
        // `decode_commands` has already checked every message, so neither step fails here.
        let (tag, flags, payload) = self.messages.next()?.ok()?;
        command(tag, flags, payload, false).ok()
    }
}

/// Validates every message in `buf`, then returns an iterator over its commands.
///
/// All or nothing: if any message is invalid the result is an error and no command is
/// returned. The error is the one of the first invalid message; see [`DecodeError`] for the
/// order of the checks. Neither the validation nor the returned iterator allocates.
pub fn decode_commands(buf: &[u8]) -> Result<Commands<'_>, DecodeError> {
    for message in Messages::new(buf) {
        let (tag, flags, payload) = message?;
        command(tag, flags, payload, true)?;
    }
    Ok(Commands {
        messages: Messages::new(buf),
    })
}

/// Appends a `Resize` command to `out`: 24 bytes, with flags and the reserved field zero.
///
/// The values are written as given. [`decode_commands`] rejects a size that is not finite, a
/// negative width or height, and a `dpr` that is not greater than zero.
pub fn encode_resize(out: &mut Vec<u8>, width: f32, height: f32, dpr: f32) {
    put_header(out, tag::CMD_RESIZE, RESIZE_LEN);
    put_f32(out, width);
    put_f32(out, height);
    put_f32(out, dpr);
    put_u32(out, 0);
}

/// Appends a `SetBars` command to `out`: 24 bytes and 48 more for each bar.
///
/// The values are written as given. [`decode_commands`] rejects a `price_precision` above
/// [`MAX_PRICE_PRECISION`] that is not [`PRICE_PRECISION_AUTO`], an `interval_ms` that is not
/// greater than zero, times that do not strictly increase, and a price or volume that is not
/// finite.
pub fn encode_set_bars(out: &mut Vec<u8>, price_precision: u32, interval_ms: i64, bars: &[Bar]) {
    debug_assert!(
        u32::try_from(bars.len()).is_ok(),
        "bar count must fit in u32"
    );
    put_header(
        out,
        tag::CMD_SET_BARS,
        SET_BARS_HEAD_LEN + bars.len() * BAR_LEN,
    );
    put_u32(out, bars.len() as u32);
    put_u32(out, price_precision);
    out.extend_from_slice(&interval_ms.to_le_bytes());
    out.reserve(bars.len() * BAR_LEN);
    for bar in bars {
        out.extend_from_slice(&bar.time_ms.to_le_bytes());
        for value in [bar.open, bar.high, bar.low, bar.close, bar.volume] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// Appends a `Pointer` command to `out`: 40 bytes, with flags and the reserved field zero.
///
/// The values are written as given. [`decode_commands`] rejects a coordinate that is not
/// finite and a `modifiers` with a bit outside [`modifier::ALL`].
pub fn encode_pointer(out: &mut Vec<u8>, pointer: &Pointer) {
    put_header(out, tag::CMD_POINTER, POINTER_LEN);
    put_u32(out, pointer.kind as u32);
    put_u32(out, pointer.pointer_id);
    put_f32(out, pointer.x);
    put_f32(out, pointer.y);
    put_u32(out, pointer.buttons);
    put_u32(out, pointer.modifiers);
    put_u32(out, pointer.pointer_type as u32);
    put_u32(out, 0);
}

/// Appends a `Wheel` command to `out`: 32 bytes, with flags and the reserved field zero.
///
/// The values are written as given. [`decode_commands`] rejects a value that is not finite
/// and a `modifiers` with a bit outside [`modifier::ALL`].
pub fn encode_wheel(out: &mut Vec<u8>, x: f32, y: f32, dx: f32, dy: f32, modifiers: u32) {
    put_header(out, tag::CMD_WHEEL, WHEEL_LEN);
    put_f32(out, x);
    put_f32(out, y);
    put_f32(out, dx);
    put_f32(out, dy);
    put_u32(out, modifiers);
    put_u32(out, 0);
}

/// Appends a `SetTheme` command to `out`: 16 bytes, with flags and the reserved field zero.
pub fn encode_set_theme(out: &mut Vec<u8>, theme: Theme) {
    put_header(out, tag::CMD_SET_THEME, SET_THEME_LEN);
    put_u32(out, theme as u32);
    put_u32(out, 0);
}

/// Appends a `Fit` command to `out`: a header and no payload.
pub fn encode_fit(out: &mut Vec<u8>) {
    put_header(out, tag::CMD_FIT, 0);
}

/// Appends a `TextMetrics` command to `out`: 24 bytes, then `text` padded with zero bytes to
/// a multiple of 8.
///
/// The values are written as given. [`decode_commands`] rejects a `size` or `width` that is
/// negative or not finite.
pub fn encode_text_metrics(out: &mut Vec<u8>, font: u32, size: f32, width: f32, text: &str) {
    debug_assert!(
        u32::try_from(text.len()).is_ok(),
        "text length must fit in u32"
    );
    put_header(
        out,
        tag::CMD_TEXT_METRICS,
        TEXT_METRICS_HEAD_LEN + pad8(text.len()),
    );
    put_u32(out, font);
    put_f32(out, size);
    put_f32(out, width);
    put_u32(out, text.len() as u32);
    put_padded_str(out, text);
}

/// Appends an `Invalidate` command to `out`: a header and no payload, flags 0.
pub fn encode_invalidate(out: &mut Vec<u8>) {
    put_header(out, tag::CMD_INVALIDATE, 0);
}

/// Appends an `Invalidate` command that says the text metrics changed: a header with flag
/// [`INVALIDATE_TEXT_METRICS`] and no payload.
pub fn encode_invalidate_text_metrics(out: &mut Vec<u8>) {
    put_header_with_flags(out, tag::CMD_INVALIDATE, INVALIDATE_TEXT_METRICS, 0);
}

/// Writes one bar: its time and its five values.
pub(crate) fn put_bar(out: &mut Vec<u8>, bar: &Bar) {
    out.extend_from_slice(&bar.time_ms.to_le_bytes());
    for value in [bar.open, bar.high, bar.low, bar.close, bar.volume] {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

/// Writes `count`, a `u32` of flags and the bars of an `UpdateBars` or a `PrependBars`.
fn put_bars(out: &mut Vec<u8>, tag: u16, bits: u32, bars: &[Bar]) {
    debug_assert!(
        u32::try_from(bars.len()).is_ok(),
        "bar count must fit in u32"
    );
    put_header(out, tag, BARS_HEAD_LEN + bars.len() * BAR_LEN);
    put_u32(out, bars.len() as u32);
    put_u32(out, bits);
    out.reserve(bars.len() * BAR_LEN);
    for bar in bars {
        out.extend_from_slice(&bar.time_ms.to_le_bytes());
        for value in [bar.open, bar.high, bar.low, bar.close, bar.volume] {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// Appends an `UpdateBars` command to `out`: 16 bytes and 48 more for each bar.
///
/// The values are written as given. [`decode_commands`] rejects times that do not strictly
/// increase and a price or volume that is not finite. Whether the first bar is new enough
/// for the series is checked by the engine.
pub fn encode_update_bars(out: &mut Vec<u8>, bars: &[Bar]) {
    put_bars(out, tag::CMD_UPDATE_BARS, 0, bars);
}

/// Appends a `PrependBars` command to `out`: 16 bytes and 48 more for each bar. `no_more`
/// sets flag bit 0, [`PREPEND_NO_MORE`].
pub fn encode_prepend_bars(out: &mut Vec<u8>, no_more: bool, bars: &[Bar]) {
    let bits = if no_more { PREPEND_NO_MORE } else { 0 };
    put_bars(out, tag::CMD_PREPEND_BARS, bits, bars);
}

/// Appends a `Tick` command to `out`: 32 bytes.
pub fn encode_tick(out: &mut Vec<u8>, time_ms: i64, price: f64, size: f64) {
    put_header(out, tag::CMD_TICK, TICK_LEN);
    out.extend_from_slice(&time_ms.to_le_bytes());
    out.extend_from_slice(&price.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
}

/// Appends a `SetInterval` command to `out`: 16 bytes.
pub fn encode_set_interval(out: &mut Vec<u8>, interval: Interval) {
    put_header(out, tag::CMD_SET_INTERVAL, SET_INTERVAL_LEN);
    put_u32(out, interval.unit as u32);
    put_u32(out, interval.count);
}

/// Appends a `SetTimeZone` command to `out`: 16 bytes and 16 more for each entry.
pub fn encode_set_time_zone(out: &mut Vec<u8>, entries: &[ZoneEntry]) {
    debug_assert!(
        u32::try_from(entries.len()).is_ok(),
        "entry count must fit in u32"
    );
    put_header(
        out,
        tag::CMD_SET_TIME_ZONE,
        SET_TIME_ZONE_HEAD_LEN + entries.len() * ZONE_ENTRY_LEN,
    );
    put_u32(out, entries.len() as u32);
    put_u32(out, 0);
    for entry in entries {
        out.extend_from_slice(&entry.from_ms.to_le_bytes());
        out.extend_from_slice(&entry.offset_seconds.to_le_bytes());
        put_u32(out, 0);
    }
}

/// Appends a `SetFeedState` command to `out`: 16 bytes.
pub fn encode_set_feed_state(out: &mut Vec<u8>, state: FeedState) {
    put_header(out, tag::CMD_SET_FEED_STATE, SET_FEED_STATE_LEN);
    put_u32(out, state as u32);
    put_u32(out, 0);
}

/// Appends a `SetSymbol` command to `out`: 24 bytes, then the name and the description,
/// each padded with zero bytes to a multiple of 8.
pub fn encode_set_symbol(
    out: &mut Vec<u8>,
    price_precision: u32,
    session_start_seconds: u32,
    name: &str,
    description: &str,
) {
    debug_assert!(
        u32::try_from(name.len()).is_ok() && u32::try_from(description.len()).is_ok(),
        "string lengths must fit in u32"
    );
    put_header(
        out,
        tag::CMD_SET_SYMBOL,
        SET_SYMBOL_HEAD_LEN + pad8(name.len()) + pad8(description.len()),
    );
    put_u32(out, price_precision);
    put_u32(out, session_start_seconds);
    put_u32(out, name.len() as u32);
    put_u32(out, description.len() as u32);
    put_padded_str(out, name);
    put_padded_str(out, description);
}
