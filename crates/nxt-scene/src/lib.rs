//! The nxaiTick engine: turns commands into frames.
//!
//! An [`Engine`] owns everything about one chart: the candles, the time and price scales,
//! the theme, the pointer state and the widths of the texts it draws. A host feeds it
//! command buffers with [`Engine::submit`] and asks for a frame with [`Engine::render`].
//! The frame is a display list of rectangles, lines and texts in CSS pixels, already placed
//! on device pixels, split into three layers:
//!
//! - layer 0, the base: background, grid, volume, the main series, the sources (indicators,
//!   host values, compare series), axes and the last-price tag;
//! - layer 1, the drawings: every drawing but the one being placed or dragged
//!   (`drawing_layer.rs`; the drawing engine is the `nxt-drawings` crate);
//! - layer 2, the overlay: the drawing being placed or dragged, the selected drawing's
//!   handles, the crosshair, its two labels, the readout, the legends and the feed state.
//!
//! The plot is split into panes (`panes.rs`) that share the time axis; each has a price
//! scale on the right and one on the left. Sources (`sources.rs`) are drawn in a pane, on
//! one of its scales.
//!
//! The engine keeps the **base** series, the bars the host sent and the candles it built
//! from trades, and shows either that series or one resampled from it to a longer interval
//! (see `live.rs`). The chart types Renko, Kagi, Line Break and Point & Figure build their
//! own elements from those bars (`nxt_core::Derived`); the chart then shows the elements,
//! and everything that counts bars (the time scale, indicators, the crosshair) counts
//! elements.
//!
//! A layer is sent again only when something it shows has changed, so moving the pointer
//! over the plot, or dragging a drawing, repaints the overlay and nothing else.
//!
//! A pointer event on a plot goes to the drawing engine first. When it uses the event (a
//! tool is placing a drawing, or the press is on a drawing or a handle), the chart does not
//! pan or zoom with it; otherwise the chart handles it as before.
//!
//! The engine never sees a font. It asks the host for the widths it needs with
//! `MeasureText` events, read with [`Engine::events_bytes`] after a render, and lays a
//! frame out with estimates until the answers arrive as `TextMetrics` commands. The frame
//! that follows one laid out with estimates repaints the same layers.
//!
//! The wire format of all three buffers is in `docs/reference/protocol.md`; what the chart
//! does is in `docs/plans/2026-12-20-m1-first-chart.md`.
//!
//! The only transcendental functions called are those of `libm` (for the log scale), so a
//! frame is the same bytes on every target, and no sequence of commands makes the engine panic or write a coordinate that
//! is not finite.
#![forbid(unsafe_code)]

mod alert_layer;
mod detect;
mod drawing_layer;
mod frame;
mod input;
mod layout;
mod live;
mod panes;
mod plots;
mod replay_layer;
mod settings;
mod signal_layer;
mod sources;
mod text;
pub mod theme;
mod trading_layer;
mod transformed;

pub use input::{AXIS_DRAG_GAIN, MIN_PINCH_DISTANCE, PINCH_GAIN, WHEEL_GAIN};
pub use layout::{
    AXIS_PADDING, MAX_RATIO, MAX_SIDE, MIN_PRICE_AXIS_WIDTH, MIN_RATIO, TIME_AXIS_HEIGHT,
};
pub use live::{interval_label, period_of, HISTORY_MAX_BARS, HISTORY_MIN_BARS, HISTORY_SCREENS};
pub use nxt_drawings as drawings;
pub use nxt_indicators::Registry;
pub use panes::{
    AUTO_PANE_WEIGHT, MAIN_PANE_WEIGHT, MAX_PANES, MIN_PANE_HEIGHT, PANE_MARGIN, SEPARATOR_GRAB,
};
pub use sources::PLOT_WIDTH;
pub use text::{CACHE_CAPACITY, ESTIMATE_PER_CHAR, FONT, FONT_SIZE};

use frame::Scratch;
use input::Input;
use layout::Layout;
use live::{History, Range};
use nxt_core::{Derived, HeikinAshi, Period, Resampler, ScaleMode, Series, TimeScale, TimeZone};
use nxt_protocol::{
    decode_commands, ChartParams, ChartType, Command, Cursor, DisplayList, EventList, FeedState,
    Interval, Side, Status, Theme,
};
use panes::{Pane, LEFT, RIGHT};
use sources::Source;
use text::{TextCache, LAYERS};

/// The layers of a frame.
pub(crate) const BASE: usize = 0;
/// Every drawing but the one being placed or dragged.
pub(crate) const DRAWINGS: usize = 1;
/// Crosshair, labels, readout, and the drawing being placed or dragged.
pub(crate) const OVERLAY: usize = 2;
use theme::{Palette, STYLE_KEYS};

/// Fraction of the plot height left empty above the highest visible high when the price
/// scale is automatic.
pub const PRICE_MARGIN_TOP: f64 = 0.1;

/// Fraction of the plot height left below the lowest visible low when the price scale is
/// automatic: the volume histogram ([`VOLUME_FRACTION`]) and a little air above it.
pub const PRICE_MARGIN_BOTTOM: f64 = 0.25;

/// Fraction of the plot height the volume histogram may use, at the bottom.
pub const VOLUME_FRACTION: f64 = 0.2;

/// A view of the time scale that is kept through changes of the plot width until the user
/// pans or zooms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// The view of newly loaded data: the last 150 bars or so.
    Default,
    /// The whole series.
    All,
    /// The bars between two times, from SetVisibleRange.
    Range(i64, i64),
}

/// What a pan, a zoom, a fit or a separator drag can change. Two equal values draw the
/// same base layer.
#[derive(Debug, Clone, Copy, PartialEq)]
struct View {
    bar_spacing: f64,
    right_offset: f64,
    /// A hash of the panes' weights and the ranges and modes of their scales.
    panes: u64,
}

/// The bars of the displayed interval: the base series itself, or the bars resampled from
/// it. A function rather than a method, so that it borrows two fields and not the engine.
fn interval_bars<'a>(base: &'a Series, resampled: &'a Option<Resampler>) -> &'a Series {
    resampled.as_ref().map_or(base, Resampler::bars)
}

/// The series the chart shows and counts bars in: the elements of a derived chart type, or
/// the bars of the displayed interval.
fn shown<'a>(
    base: &'a Series,
    resampled: &'a Option<Resampler>,
    derived: &'a Option<Derived>,
) -> &'a Series {
    match derived {
        Some(derived) => derived.series(),
        None => interval_bars(base, resampled),
    }
}

/// One chart: its data, its view and the buffers it hands to a host.
#[derive(Debug)]
pub struct Engine {
    width: f32,
    height: f32,
    dpr: f32,
    theme: Theme,
    /// The bars of the base interval: those the host sent and the candles built from its
    /// trades.
    base: Series,
    /// The period of the base series, from the interval of the last SetBars.
    base_period: Period,
    /// The bars shown when the displayed interval is longer than the base interval. `None`
    /// shows the base series itself, with no second copy.
    resampled: Option<Resampler>,
    /// The interval the host asked to show; `None` shows the base interval.
    interval: Option<Interval>,
    /// The chart's time zone: labels and calendar buckets are in local time.
    zone: TimeZone,
    /// Local time of day at which a trading day starts, in milliseconds.
    session_ms: i64,
    /// Price precision of the last SetBars, which wins over the symbol's.
    bars_precision: Option<u8>,
    /// Price precision of the last SetSymbol.
    symbol_precision: Option<u8>,
    /// The symbol's name; empty until a SetSymbol names one.
    symbol: String,
    /// What the readout starts with: the symbol and the interval, or nothing.
    title: String,
    feed: FeedState,
    history: History,
    /// The visible range the host was last told of.
    range: Option<Range>,
    time: TimeScale,
    /// The panes from top to bottom; the first is the main pane, id 0.
    panes: Vec<Pane>,
    /// Indicators, host sources and compare series, in the order they were added.
    sources: Vec<Source>,
    /// The indicators AddIndicator can make.
    registry: Registry,
    chart_type: ChartType,
    /// The parameters of a derived chart type; [`ChartParams::NONE`] otherwise.
    chart_params: ChartParams,
    /// The Heikin Ashi bars of the displayed series; kept only while the chart type is
    /// Heikin Ashi.
    heikin: HeikinAshi,
    /// The elements of Renko, Kagi, Line Break or Point & Figure, built from the bars of
    /// the displayed interval; `None` for the other chart types.
    derived: Option<Derived>,
    /// The colors SetStyle has set, by style key.
    overrides: [Option<u32>; STYLE_KEYS],
    /// The theme's colors with the overrides.
    palette: Palette,
    /// The next source's first plot color, counted in the palette's plot colors.
    plot_seq: u32,
    /// The fit to apply again when the plot width changes.
    sticky: Option<Fit>,
    /// Width the right price axis wants, in CSS pixels.
    axis_width: f64,
    /// Width the left price axis wants, in CSS pixels; 0 while no scale on the left is used.
    left_width: f64,
    layout: Layout,
    /// Decimals of the main price axis's tick labels, as chosen by the last base layer.
    decimals: u8,
    /// Decimals of the prices the series is written with: of the readout, the crosshair's
    /// price label and the last-price tag. Worked out when the data is replaced and widened
    /// by each new bar.
    price_decimals: u8,
    input: Input,
    /// The cursor the host was last told to show.
    cursor: Cursor,
    text: TextCache,
    /// The drawings and the drawing tools.
    drawings: nxt_drawings::Engine,
    /// The signal overlay: the mapping table, the signals and their drawings.
    signals: nxt_signals::Overlay,
    /// The alerts on line-like drawings.
    alerts: nxt_drawings::Alerts,
    /// The trading overlay: order lines, position lines and trades.
    trading: trading_layer::Trading,
    /// The cursor the drawing engine asked for at the pointer, if any.
    draw_cursor: Option<Cursor>,
    /// Whether each layer must be painted again.
    dirty: [bool; LAYERS],
    display: DisplayList,
    /// The events closed by the last render: what the host reads.
    events: EventList,
    /// The events produced since the last render.
    pending: EventList,
    scratch: Scratch,
    /// The replay: its history, cursor and speed. Off when no replay is on.
    replay: nxt_replay::Replay,
    /// Whether a replay is on. Kept apart from `replay`, which is taken out of the engine
    /// while it drives it.
    replaying: bool,
    /// The chart waits for a click on the bar a replay starts from.
    picking: bool,
    /// The last ReplayState sent.
    replay_report: replay_layer::ReplayReport,
    /// The last Crosshair sent.
    crosshair_report: replay_layer::CrosshairReport,
    /// The mode of the main right scale before the first compare series set it to percent.
    before_compare: Option<ScaleMode>,
    /// Price precision of SetPricePrecision, which wins over the bars' and the symbol's.
    forced_precision: Option<u8>,
    /// A visible range from SetVisibleRange that waits for bars and a width.
    wanted_range: Option<(i64, i64)>,
    /// The calendar of the time axis and the readout.
    calendar: nxt_core::Calendar,
    /// Whether the right scales are drawn on the left of the plot, and the left ones on
    /// its right.
    axis_left: bool,
    /// The panes as last reported by PanesChanged.
    panes_report: Vec<nxt_protocol::PaneState>,
    /// Room to build the next report in, kept between frames.
    panes_scratch: Vec<nxt_protocol::PaneState>,
    /// The time and price of SetCrosshair, shown while no pointer is over the plot.
    linked_crosshair: Option<(i64, f64)>,
    /// How the crosshair is drawn.
    crosshair_mode: nxt_protocol::CrosshairMode,
}

impl Default for Engine {
    fn default() -> Self {
        let base = Series::new();
        let base_period = Period::from_interval_ms(base.interval_ms());
        Engine {
            width: 0.0,
            height: 0.0,
            dpr: 1.0,
            theme: Theme::Dark,
            base,
            base_period,
            resampled: None,
            interval: None,
            zone: TimeZone::utc(),
            session_ms: 0,
            bars_precision: None,
            symbol_precision: None,
            symbol: String::new(),
            title: String::new(),
            feed: FeedState::Live,
            history: History::default(),
            range: None,
            time: TimeScale::new(),
            panes: vec![Pane::new(
                0,
                MAIN_PANE_WEIGHT,
                false,
                (PRICE_MARGIN_TOP, PRICE_MARGIN_BOTTOM),
            )],
            sources: Vec::new(),
            registry: Registry::new(),
            chart_type: ChartType::Candles,
            chart_params: ChartParams::NONE,
            heikin: HeikinAshi::new(),
            derived: None,
            overrides: [None; STYLE_KEYS],
            palette: *theme::palette(Theme::Dark),
            plot_seq: 0,
            sticky: None,
            axis_width: MIN_PRICE_AXIS_WIDTH,
            left_width: 0.0,
            layout: Layout::new(0.0, 0.0, 1.0, MIN_PRICE_AXIS_WIDTH, 0.0),
            decimals: 2,
            price_decimals: 2,
            input: Input::default(),
            cursor: Cursor::Default,
            text: TextCache::default(),
            drawings: nxt_drawings::Engine::new(),
            signals: nxt_signals::Overlay::new(),
            alerts: nxt_drawings::Alerts::new(),
            trading: trading_layer::Trading::default(),
            draw_cursor: None,
            dirty: [true; LAYERS],
            display: DisplayList::new(),
            events: EventList::new(),
            pending: EventList::new(),
            scratch: Scratch::default(),
            replay: nxt_replay::Replay::new(),
            replaying: false,
            picking: false,
            replay_report: replay_layer::ReplayReport::OFF,
            crosshair_report: replay_layer::NO_CROSSHAIR,
            before_compare: None,
            forced_precision: None,
            wanted_range: None,
            calendar: nxt_core::Calendar::Gregorian,
            axis_left: false,
            panes_report: settings::first_report(),
            panes_scratch: Vec::with_capacity(MAX_PANES),
            linked_crosshair: None,
            crosshair_mode: nxt_protocol::CrosshairMode::Normal,
        }
    }
}

impl Engine {
    /// An engine with no drawing area, no bars and the dark theme.
    pub fn new() -> Self {
        Self::default()
    }

    /// An engine whose AddIndicator makes indicators from `registry`: the built-in ones
    /// and those the host registered.
    pub fn with_registry(registry: Registry) -> Self {
        Engine {
            registry,
            ..Self::default()
        }
    }

    /// The indicators AddIndicator can make.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Applies every command in `buf`, in order, or none of them if any is invalid.
    ///
    /// A buffer is checked twice before anything is applied: each message on its own by
    /// the decoder, then the whole buffer against the engine's data (an UpdateBars older
    /// than the last bar, a PrependBars not older than the first, a SetInterval that the
    /// base interval does not build). Either failure applies nothing.
    pub fn submit(&mut self, buf: &[u8]) -> Status {
        let commands = match decode_commands(buf) {
            Ok(commands) => commands,
            Err(error) => return error.into(),
        };
        if !self.accepts(commands.clone()) {
            return Status::BadPayload;
        }
        for command in commands {
            self.apply(command);
        }
        Status::Ok
    }

    fn apply(&mut self, command: Command<'_>) {
        match command {
            Command::Resize { width, height, dpr } => {
                self.width = width;
                self.height = height;
                self.dpr = dpr;
                self.layout = Layout::new(width, height, dpr, self.axis_width, self.left_width);
                self.apply_layout();
                self.apply_wanted_range();
                // The host's surfaces lost their pictures, also when the size is the same.
                self.dirty = [true; LAYERS];
            }
            Command::SetBars {
                price_precision,
                interval_ms,
                bars,
            } => {
                self.replay_drop();
                self.set_bars(price_precision, interval_ms, bars);
            }
            Command::Pointer(pointer) => self.tracked(|engine| {
                // The user's own pointer takes the place of a crosshair set by the host.
                engine.linked_crosshair = None;
                if engine.pick_pointer(&pointer) || engine.trading_pointer(&pointer) {
                    engine.hover(&pointer);
                    return;
                }
                engine.signal_pointer(&pointer);
                if engine.drawing_pointer(&pointer) {
                    engine.hover(&pointer);
                } else {
                    engine.pointer(&pointer);
                }
            }),
            Command::Key {
                key: nxt_protocol::Key::Escape,
                ..
            } if self.trading.dragging() => self.trading_cancel(),
            command @ (Command::SetOrderLine(_)
            | Command::RemoveOrderLine { .. }
            | Command::SetPositionLine(_)
            | Command::RemovePositionLine { .. }
            | Command::SetTrades { .. }
            | Command::ClearTrading { .. }) => self.trading_command(&command),
            Command::SetVisibleRange { from_ms, to_ms } => {
                self.tracked(|engine| engine.set_visible_range(from_ms, to_ms));
            }
            Command::SetPriceRange {
                pane_id,
                side,
                range,
            } => self.tracked(|engine| engine.set_price_range(pane_id, side, range)),
            Command::SetPricePrecision { precision } => self.set_price_precision(precision),
            Command::SetCalendar { calendar } => self.set_calendar(calendar),
            Command::SetPriceAxisSide { side } => self.set_price_axis_side(side),
            Command::SetCrosshairMode { mode } => {
                self.crosshair_mode = mode;
                self.dirty = [true; LAYERS];
            }
            Command::SetCrosshair { at } => self.tracked(|engine| engine.linked_crosshair = at),
            command @ (Command::SetTool { .. }
            | Command::AddDrawing { .. }
            | Command::UpdateDrawing { .. }
            | Command::RemoveDrawing { .. }
            | Command::SetDrawingFlags { .. }
            | Command::ReorderDrawing { .. }
            | Command::Key { .. }
            | Command::SetMagnet { .. }
            | Command::Undo
            | Command::Redo
            | Command::ImportDrawings { .. }
            | Command::ExportDrawings { .. }
            | Command::SetToolDefaults { .. }) => self.drawing_command(&command),
            command @ (Command::SetSignalMap { .. }
            | Command::SetSignals { .. }
            | Command::ClearSignals { .. }) => self.signal_command(&command),
            command @ (Command::SetAlert { .. } | Command::RemoveAlert { .. }) => {
                self.alert_command(&command)
            }
            command @ (Command::QueryValues { .. }
            | Command::ReplayStart { .. }
            | Command::ReplayStop
            | Command::ReplayPlay { .. }
            | Command::ReplayPause
            | Command::ReplayStep { .. }
            | Command::ReplaySeek { .. }
            | Command::Advance { .. }
            | Command::SetSubBars { .. }
            | Command::ReplayPick { .. }) => self.replay_command(&command),
            Command::Detect {
                request_id,
                kinds,
                from_ms,
                to_ms,
                sensitivity,
            } => self.detect(request_id, kinds, from_ms, to_ms, sensitivity),
            Command::Wheel {
                x,
                y: _,
                dx,
                dy,
                modifiers,
            } => self.tracked(|engine| engine.wheel(x, dx, dy, modifiers)),
            Command::SetTheme { theme } => {
                // A theme brings its own colors: SetStyle's replacements go.
                let replaced = self.overrides.iter().any(Option::is_some);
                if theme != self.theme || replaced {
                    self.theme = theme;
                    self.overrides = [None; STYLE_KEYS];
                    self.palette = *theme::palette(theme);
                    self.dirty = [true; LAYERS];
                }
            }
            Command::Fit => self.tracked(Engine::fit),
            Command::TextMetrics {
                font,
                size,
                width,
                text,
            } => {
                let stale = self.text.store(font, size, text, width);
                for (dirty, stale) in self.dirty.iter_mut().zip(stale) {
                    *dirty |= stale;
                }
            }
            Command::Invalidate {
                text_metrics_changed,
            } => {
                if text_metrics_changed {
                    self.text.clear();
                }
                self.dirty = [true; LAYERS];
            }
            Command::UpdateBars { bars } => self.update_bars(bars),
            Command::PrependBars { no_more, bars } => self.prepend_bars(no_more, bars),
            Command::Tick {
                time_ms,
                price,
                size,
            } => self.tick(time_ms, price, size),
            Command::SetInterval { interval } => self.set_interval(interval),
            Command::SetTimeZone { entries } => self.set_time_zone(entries),
            Command::SetFeedState { state } => {
                if state != self.feed {
                    self.feed = state;
                    self.dirty[OVERLAY] = true;
                }
            }
            Command::SetSymbol {
                price_precision,
                session_start_seconds,
                name,
                description: _,
            } => self.set_symbol(price_precision, session_start_seconds, name),
            Command::SetChartType { chart_type, params } => self.set_chart_type(chart_type, params),
            Command::AddPane { pane_id, weight } => {
                if self.pane_index(pane_id).is_none() && self.panes.len() < MAX_PANES {
                    let margins = (PANE_MARGIN, PANE_MARGIN);
                    self.panes
                        .push(Pane::new(pane_id, f64::from(weight), false, margins));
                    self.layout_panes();
                    self.dirty = [true; LAYERS];
                }
            }
            Command::RemovePane { pane_id } => self.remove_pane(pane_id),
            Command::SetPaneWeights { weights } => {
                for (pane_id, weight) in weights.iter() {
                    if let Some(at) = self.pane_index(pane_id) {
                        self.panes[at].weight = f64::from(weight);
                    }
                }
                self.layout_panes();
                self.dirty = [true; LAYERS];
            }
            Command::SetScaleMode {
                pane_id,
                side,
                mode,
            } => {
                if let Some(at) = self.pane_index(pane_id) {
                    let scale = &mut self.panes[at].scales[side_index(side)];
                    let mode = scale_mode(mode);
                    if at == 0 && side_index(side) == RIGHT {
                        // A mode chosen now is the one kept when the compare series go.
                        self.before_compare = None;
                    }
                    if scale.mode != mode {
                        scale.mode = mode;
                        scale.price.set_auto();
                        self.dirty = [true; LAYERS];
                    }
                }
            }
            Command::AddIndicator {
                id,
                kind,
                pane_id,
                side,
                params,
            } => self.add_indicator(id, kind, pane_id, side, params),
            Command::SetIndicatorParams { id, params } => self.set_indicator_params(id, params),
            Command::RemoveSource { id } => self.remove_source(id),
            Command::SetPlotStyle { id, plot, style } => self.set_plot_style(id, plot, style),
            Command::AddCustomSource {
                id,
                pane_id,
                side,
                plots,
                name,
            } => self.add_custom_source(id, pane_id, side, plots, name),
            Command::SetPlotData {
                id,
                plot,
                start_index,
                values,
            } => self.set_plot_data(id, plot, start_index, values),
            Command::AddCompare {
                id,
                rgba,
                interval_ms,
                bars,
                name,
            } => self.add_compare(id, rgba, interval_ms, bars, name),
            Command::SetStyle { key, rgba } => {
                if let Some(slot) = self.overrides.get_mut(key as usize) {
                    *slot = Some(rgba);
                    self.palette = theme::palette(self.theme).with(&self.overrides);
                    self.dirty = [true; LAYERS];
                }
            }
        }
    }

    fn set_chart_type(&mut self, chart_type: ChartType, params: ChartParams) {
        if chart_type == self.chart_type && params == self.chart_params {
            return;
        }
        let was_derived = self.derived.is_some();
        self.chart_type = chart_type;
        self.chart_params = params;
        self.derived = transformed::transform_of(chart_type, params).map(Derived::new);
        if chart_type == ChartType::HeikinAshi {
            self.heikin_rebuild();
        } else {
            // The Heikin Ashi bars are not kept while they are not shown.
            self.heikin = HeikinAshi::new();
        }
        if was_derived || self.derived.is_some() {
            // The bars counted are others: everything that counts them starts again.
            self.derived_replaced();
            return;
        }
        self.panes[0].scales[RIGHT].price.set_auto();
        self.dirty = [true; LAYERS];
    }

    /// Runs `change` and marks the layers it made stale.
    fn tracked(&mut self, change: impl FnOnce(&mut Engine)) {
        let view = self.view();
        let crosshair = self.crosshair();
        change(self);
        if self.view() != view {
            self.dirty = [true; LAYERS];
            self.drawings.invalidate();
        }
        if self.crosshair() != crosshair {
            self.dirty[OVERLAY] = true;
        }
    }

    fn view(&self) -> View {
        View {
            bar_spacing: self.time.bar_spacing(),
            right_offset: self.time.right_offset(),
            panes: self.panes_state(),
        }
    }

    /// Shows the whole series with every price scale automatic.
    fn fit(&mut self) {
        self.time.fit_all();
        self.sticky = Some(Fit::All);
        self.set_all_auto();
    }

    /// Makes every price scale automatic.
    fn set_all_auto(&mut self) {
        for pane in &mut self.panes {
            for scale in &mut pane.scales {
                scale.price.set_auto();
            }
        }
    }

    /// Gives the scales the size of the plot. A view that came from a fit is fitted again
    /// when the width changed.
    fn apply_layout(&mut self) {
        let before = self.time.width();
        self.time.set_width(self.layout.plot_width);
        if self.time.width() != before {
            match self.sticky {
                Some(Fit::Default) => self.time.fit_default(),
                Some(Fit::All) => self.time.fit_all(),
                Some(Fit::Range(from_ms, to_ms)) => self.show_times(from_ms, to_ms),
                None => {}
            }
        }
        self.layout_panes();
    }

    /// Builds a frame and returns it. Also closes the events buffer: after this call
    /// [`events_bytes`](Self::events_bytes) holds everything produced since the previous
    /// render, this frame's requests included.
    ///
    /// The frame is empty while the drawing area has no width or no height. Otherwise it
    /// lists the three layers, and repaints those that changed since the last frame. When
    /// this render asked for a text width, the layers it repainted are repainted again by
    /// the next frame, so a host may drop this one.
    pub fn render(&mut self) -> &[u8] {
        self.display.clear();
        if self.width > 0.0 && self.height > 0.0 {
            let base = self.dirty[BASE];
            // The drawings and the overlay are laid out on the base: drawings are placed
            // by the scales, the crosshair follows the bars and its labels sit on the axes.
            let drawings = base || self.dirty[DRAWINGS];
            let overlay = base || self.dirty[OVERLAY];
            self.text.start_frame();
            if base {
                self.paint_base();
            } else {
                self.display.layer(BASE as u32, false);
            }
            if drawings {
                self.paint_drawings();
            } else {
                self.display.layer(DRAWINGS as u32, false);
            }
            if overlay {
                self.paint_overlay();
            } else {
                self.display.layer(OVERLAY as u32, false);
            }
            let again = self.text.asked();
            self.dirty = [base && again, drawings && again, overlay && again];
            self.ask_for_history();
            self.report_range();
            self.report_crosshair();
        }
        self.report_panes();
        self.report_replay();
        let cursor = self.wanted_cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            self.pending.cursor(cursor);
        }
        std::mem::swap(&mut self.events, &mut self.pending);
        self.pending.clear();
        self.display.as_bytes()
    }

    /// The frame built by the last `render`.
    pub fn display_bytes(&self) -> &[u8] {
        self.display.as_bytes()
    }

    /// The events buffer: everything the engine produced since the previous `render`, up to
    /// and including the last one. Valid until the next `render`. Empty before the first.
    pub fn events_bytes(&self) -> &[u8] {
        self.events.as_bytes()
    }

    /// `(width, height, device pixel ratio)`, as the last `Resize` gave them.
    pub fn viewport(&self) -> (f32, f32, f32) {
        (self.width, self.height, self.dpr)
    }

    /// The base series: the bars the host sent and the candles built from its trades. Its
    /// [`Series::rejected_updates`] and [`Series::ignored_ticks`] count what was refused.
    pub fn base(&self) -> &Series {
        &self.base
    }

    /// The series the chart shows: the base series, or the bars resampled from it to the
    /// displayed interval, or for Renko, Kagi, Line Break and Point & Figure the elements
    /// built from those bars.
    pub fn displayed(&self) -> &Series {
        shown(&self.base, &self.resampled, &self.derived)
    }

    /// The bars of the displayed interval: the base series, or the bars resampled from it.
    /// The same as [`displayed`](Self::displayed) except for the derived chart types.
    pub fn interval_series(&self) -> &Series {
        interval_bars(&self.base, &self.resampled)
    }

    /// The elements of a derived chart type, with how its Kagi lines are drawn; `None`
    /// for the other chart types.
    pub fn derived(&self) -> Option<&Derived> {
        self.derived.as_ref()
    }

    /// The first and last visible bar of the displayed series, as `(first, last)`
    /// indexes; `None` when no bar is in view.
    pub fn visible_bars(&self) -> Option<(usize, usize)> {
        let visible = self.time.visible_range();
        (!visible.is_empty()).then(|| (visible.start, visible.end - 1))
    }

    /// The time scale's state as `(bar spacing, right offset)`.
    pub fn view_state(&self) -> (f64, f64) {
        (self.time.bar_spacing(), self.time.right_offset())
    }

    /// The panes from top to bottom as `(id, weight)`.
    pub fn pane_weights(&self) -> impl Iterator<Item = (u32, f64)> + '_ {
        self.panes.iter().map(|pane| (pane.id, pane.weight))
    }

    /// The panes from top to bottom as `(id, top, height)` in CSS pixels, as the last
    /// layout placed them.
    pub fn pane_rects(&self) -> impl Iterator<Item = (u32, f64, f64)> + '_ {
        let grid = self.layout.grid;
        self.panes
            .iter()
            .map(move |pane| (pane.id, pane.top_css(grid), pane.height_css(grid)))
    }

    /// The ids of the sources, in the order they were added, with the id of the pane each
    /// is drawn in.
    pub fn sources(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.sources.iter().map(|source| (source.id, source.pane))
    }

    /// The values of output `output` of source `id`, one per bar of the displayed series.
    pub fn source_values(&self, id: u32, output: usize) -> Option<&[f64]> {
        let at = self.source_index(id)?;
        self.sources[at]
            .outputs
            .get(output)
            .map(|output| output.values.as_slice())
    }

    /// The mode of a price scale of a pane.
    pub fn scale_mode(&self, pane_id: u32, side: Side) -> Option<nxt_protocol::ScaleMode> {
        let at = self.pane_index(pane_id)?;
        Some(match self.panes[at].scales[side_index(side)].mode {
            ScaleMode::Normal => nxt_protocol::ScaleMode::Normal,
            ScaleMode::Log => nxt_protocol::ScaleMode::Log,
            ScaleMode::Percent => nxt_protocol::ScaleMode::Percent,
            ScaleMode::Indexed => nxt_protocol::ScaleMode::Indexed,
        })
    }

    /// The bars the main series is drawn with: the displayed bars (the elements of a derived
    /// chart type), or their Heikin Ashi bars when the chart type is Heikin Ashi.
    pub fn drawn_bars(&self) -> &Series {
        self.drawn()
    }
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Right => RIGHT,
        Side::Left => LEFT,
    }
}

fn scale_mode(mode: nxt_protocol::ScaleMode) -> ScaleMode {
    match mode {
        nxt_protocol::ScaleMode::Normal => ScaleMode::Normal,
        nxt_protocol::ScaleMode::Log => ScaleMode::Log,
        nxt_protocol::ScaleMode::Percent => ScaleMode::Percent,
        nxt_protocol::ScaleMode::Indexed => ScaleMode::Indexed,
    }
}
