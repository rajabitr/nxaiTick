//! Randomized tests with a small deterministic generator: whatever the bytes, no decoder and
//! no dump panics, and whatever valid values are encoded, decoding gives them back.

mod common;

use common::Rng;
use nxt_protocol::{
    decode_commands, decode_display_list, decode_events, dump_display_list, dump_events,
    encode_fit, encode_invalidate, encode_invalidate_text_metrics, encode_pointer,
    encode_prepend_bars, encode_resize, encode_set_bars, encode_set_feed_state,
    encode_set_interval, encode_set_symbol, encode_set_theme, encode_set_time_zone,
    encode_text_metrics, encode_tick, encode_update_bars, encode_wheel, Align, Bar, Baseline,
    Command, Cursor, Dash, DecodeError, DisplayList, DrawOp, Event, EventList, FeedState, Interval,
    IntervalUnit, Pointer, PointerKind, PointerType, TextStyle, Theme, ZoneEntry,
    PRICE_PRECISION_AUTO,
};
use nxt_protocol::{
    encode_add_compare, encode_add_custom_source, encode_add_indicator, encode_add_pane,
    encode_remove_pane, encode_remove_source, encode_set_chart_type_params,
    encode_set_indicator_params, encode_set_pane_weights, encode_set_plot_data,
    encode_set_plot_style, encode_set_scale_mode, encode_set_style, ChartParams, ChartType,
    PlotKind, PlotStyle, ScaleMode, Side, StyleKey,
};
use nxt_protocol::{
    encode_add_drawing, encode_export_drawings, encode_import_drawings, encode_key, encode_redo,
    encode_remove_drawing, encode_reorder_drawing, encode_set_drawing_flags, encode_set_magnet,
    encode_set_tool, encode_set_tool_defaults, encode_undo, encode_update_drawing, Anchor,
    DrawingHeader, DrawingRecord, Key, Level, Magnet, OwnedValue, PathVerb, PropKey, PropertyValue,
    RejectCode, Reorder, ValueKind, DEFAULT_PANE,
};
use nxt_protocol::{
    encode_advance, encode_query_values, encode_replay_pause, encode_replay_pick,
    encode_replay_play, encode_replay_seek, encode_replay_start, encode_replay_step,
    encode_replay_stop, encode_set_sub_bars, ReplayMode, MAX_QUERY_BARS, MAX_REPLAY_SPEED,
    MIN_REPLAY_SPEED,
};
use nxt_protocol::{
    encode_clear_signals, encode_detect, encode_remove_alert, encode_set_alert,
    encode_set_signal_map, encode_set_signals, AlertCondition, AlertFiredRef, AlertRepeat,
    AnchorRef, Direction, DirectionFilter, SignalScope, SignalSpec, TemplateSpec,
};
use nxt_protocol::{
    encode_clear_trading, encode_remove_order_line, encode_remove_position_line,
    encode_set_order_line, encode_set_position_line, encode_set_trades, DragPhase, OrderKind,
    OrderLine, PositionLine, TradeMark, TradeSide,
};
use nxt_protocol::{
    encode_set_calendar, encode_set_crosshair, encode_set_crosshair_mode,
    encode_set_price_axis_side, encode_set_price_precision, encode_set_price_range,
    encode_set_visible_range, Calendar, CrosshairMode, OrderStyle, PaneState, ScaleState,
};

/// `f64` values as their bits, so that NaN compares equal to itself.
fn bits(values: impl Iterator<Item = f64>) -> Vec<u64> {
    values.map(f64::to_bits).collect()
}

fn floats(bits: &[u64]) -> Vec<f64> {
    bits.iter().copied().map(f64::from_bits).collect()
}

const CHART_TYPES: [ChartType; 14] = [
    ChartType::Candles,
    ChartType::HollowCandles,
    ChartType::Bars,
    ChartType::Line,
    ChartType::StepLine,
    ChartType::Area,
    ChartType::Baseline,
    ChartType::HighLow,
    ChartType::Columns,
    ChartType::HeikinAshi,
    ChartType::Renko,
    ChartType::Kagi,
    ChartType::LineBreak,
    ChartType::PointFigure,
];

const PLOT_KINDS: [PlotKind; 7] = [
    PlotKind::Line,
    PlotKind::StepLine,
    PlotKind::Histogram,
    PlotKind::Columns,
    PlotKind::Dots,
    PlotKind::Level,
    PlotKind::Hidden,
];

/// A source id that is valid on the wire: neither 0 nor `0xFFFFFFFF`.
/// Valid parameters for `chart_type`: the defaults or random ones.
fn random_chart_params(rng: &mut Rng, chart_type: ChartType) -> ChartParams {
    let count = |rng: &mut Rng, max: usize| 1 + rng.below(max) as u32;
    let params = match chart_type {
        ChartType::Renko if rng.below(2) == 0 => ChartParams {
            mode: 0,
            value: 0.01 + rng.f32().abs() as f64,
            count: 0,
            flags: rng.below(2) as u32,
        },
        ChartType::Kagi if rng.below(2) == 0 => ChartParams {
            mode: 2,
            value: 0.5 + rng.below(10) as f64,
            ..ChartParams::NONE
        },
        ChartType::Renko | ChartType::Kagi => ChartParams {
            mode: 1,
            count: count(rng, 500),
            ..ChartParams::NONE
        },
        ChartType::LineBreak => ChartParams {
            count: count(rng, 10),
            ..ChartParams::NONE
        },
        ChartType::PointFigure => ChartParams {
            value: 0.5 + rng.below(4) as f64,
            count: count(rng, 10),
            ..ChartParams::NONE
        },
        _ => ChartParams::NONE,
    };
    assert!(params.valid_for(chart_type));
    params
}

fn source_id(rng: &mut Rng) -> u32 {
    1 + rng.below(1000) as u32
}

/// A command as owned values, so that what was encoded can be compared with what a decoder
/// returns from a buffer that no longer exists.
#[derive(Debug, Clone, PartialEq)]
enum Owned {
    Resize(f32, f32, f32),
    SetBars(u32, i64, Vec<Bar>),
    Pointer(Pointer),
    Wheel(f32, f32, f32, f32, u32),
    SetTheme(Theme),
    Fit,
    TextMetrics(u32, f32, f32, String),
    Invalidate(bool),
    UpdateBars(Vec<Bar>),
    PrependBars(bool, Vec<Bar>),
    Tick(i64, f64, f64),
    SetInterval(Interval),
    SetTimeZone(Vec<ZoneEntry>),
    SetFeedState(FeedState),
    SetSymbol(u32, u32, String, String),
    SetChartType(ChartType, ChartParams),
    AddPane(u32, f32),
    RemovePane(u32),
    SetPaneWeights(Vec<(u32, f32)>),
    SetScaleMode(u32, Side, ScaleMode),
    AddIndicator(u32, u32, u32, Side, Vec<u64>),
    SetIndicatorParams(u32, Vec<u64>),
    RemoveSource(u32),
    SetPlotStyle(u32, u32, PlotStyle),
    AddCustomSource(u32, u32, Side, Vec<(PlotKind, u32)>, String),
    SetPlotData(u32, u32, i32, Vec<u64>),
    AddCompare(u32, u32, i64, Vec<Bar>, String),
    SetStyle(StyleKey, u32),
    SetTool(u32, bool),
    AddDrawing(DrawingHeader, Vec<Anchor>, Vec<(PropKey, OwnedValue)>),
    UpdateDrawing(u32, u32, Vec<Anchor>, Vec<(PropKey, OwnedValue)>),
    RemoveDrawing(u32),
    SetDrawingFlags(u32, u32, u32),
    ReorderDrawing(u32, Reorder),
    Key(Key, u32),
    SetMagnet(Magnet),
    Undo,
    Redo,
    ImportDrawings(bool, String),
    ExportDrawings(u32),
    SetToolDefaults(u32, Vec<(PropKey, OwnedValue)>),
    SetSignalMap(String, Vec<OwnedTemplate>),
    SetSignals(bool, Vec<OwnedSignal>),
    ClearSignals(OwnedScope),
    SetAlert(u32, u32, u32, AlertCondition, AlertRepeat, String),
    RemoveAlert(u32),
    Detect(u32, u32, i64, i64, f64),
    QueryValues(u32, u32, i32, u32),
    ReplayStart(i64, i64),
    ReplayStop,
    ReplayPlay(f64),
    ReplayPause,
    ReplayStep(i32),
    ReplaySeek(i64),
    Advance(f64),
    SetSubBars(i64, Vec<Bar>),
    ReplayPick(bool),
    SetOrderLine(OwnedOrderLine),
    RemoveOrderLine(u32),
    SetPositionLine(OwnedPositionLine),
    RemovePositionLine(u32),
    SetTrades(bool, Vec<OwnedTrade>),
    ClearTrading(u32),
    SetVisibleRange(i64, i64),
    SetPriceRange(u32, Side, Option<(f64, f64)>),
    SetPricePrecision(u32),
    SetCalendar(Calendar),
    SetPriceAxisSide(Side),
    SetCrosshair(Option<(i64, f64)>),
    SetCrosshairMode(CrosshairMode),
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedOrderLine {
    id: u32,
    side: TradeSide,
    kind: OrderKind,
    flags: u32,
    price: f64,
    price2: Option<f64>,
    since_ms: i64,
    qty: String,
    label: String,
    style: Option<OrderStyle>,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedPositionLine {
    id: u32,
    side: TradeSide,
    flags: u32,
    pnl_sign: i32,
    price: f64,
    stop: Option<f64>,
    target: Option<f64>,
    since_ms: i64,
    qty: String,
    pnl: String,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedTrade {
    entry_ms: i64,
    entry_price: f64,
    exit: Option<(i64, f64)>,
    side: TradeSide,
    result: i32,
    label: String,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedTemplate {
    tool: u32,
    flags: u32,
    direction: DirectionFilter,
    anchors: Vec<AnchorRef>,
    properties: Vec<(PropKey, OwnedValue)>,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedSignal {
    id: u32,
    kind: String,
    direction: Direction,
    points: Vec<Anchor>,
    entry: Option<f64>,
    stop: Option<f64>,
    targets: Vec<f64>,
    label: String,
}

#[derive(Debug, Clone, PartialEq)]
enum OwnedScope {
    All,
    Id(u32),
    Kind(String),
}

/// A signal type: 1 to 64 bytes.
fn signal_kind(rng: &mut Rng) -> String {
    let mut kind = rng.string();
    while kind.len() > 64 {
        kind.pop();
    }
    if kind.is_empty() {
        kind.push('t');
    }
    kind
}

/// A label: at most 256 bytes.
fn signal_label(rng: &mut Rng) -> String {
    let mut label = rng.string();
    while label.len() > 256 {
        label.pop();
    }
    label
}

/// A quantity, label or result text: at most 64 bytes, cut at a character boundary.
fn trading_text(rng: &mut Rng) -> String {
    let mut text = rng.string();
    while text.len() > 64 {
        text.pop();
    }
    text
}

fn random_template(rng: &mut Rng) -> OwnedTemplate {
    OwnedTemplate {
        tool: rng.next_u32(),
        flags: rng.below(2) as u32,
        direction: rng.pick(&[
            DirectionFilter::Any,
            DirectionFilter::Long,
            DirectionFilter::Short,
        ]),
        anchors: (0..rng.below(5))
            .map(|_| AnchorRef {
                time_point: rng.below(16) as u32,
                price_source: rng.pick(&[0, 3, 15, 0x100, 0x101, 0x200, 0x207]),
                offset: rng.next_u32() as i32,
            })
            .collect(),
        properties: random_properties(rng),
    }
}

fn random_signal(rng: &mut Rng) -> OwnedSignal {
    let finite = |rng: &mut Rng| loop {
        let value = rng.f64();
        if value.is_finite() {
            break value;
        }
    };
    OwnedSignal {
        id: 1 + rng.below(1000) as u32,
        kind: signal_kind(rng),
        direction: rng.pick(&[Direction::None, Direction::Long, Direction::Short]),
        points: random_anchors(rng),
        entry: rng.chance(2).then(|| finite(rng)),
        stop: rng.chance(2).then(|| finite(rng)),
        targets: (0..rng.below(9)).map(|_| finite(rng)).collect(),
        label: signal_label(rng),
    }
}

/// Calls `body` with `properties` as the encoders take them.
fn with_properties<R>(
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
    let values: Vec<(PropKey, PropertyValue<'_>)> = properties
        .iter()
        .zip(&levels)
        .map(|((key, value), levels)| {
            let value = match value {
                OwnedValue::Color(rgba) => PropertyValue::Color(*rgba),
                OwnedValue::Number(number) => PropertyValue::Number(*number),
                OwnedValue::Integer(integer) => PropertyValue::Integer(*integer),
                OwnedValue::Boolean(flag) => PropertyValue::Boolean(*flag),
                OwnedValue::Text(text) => PropertyValue::Text(text),
                OwnedValue::Levels(_) => PropertyValue::Levels(levels),
            };
            (*key, value)
        })
        .collect();
    body(&values)
}

/// Up to six distinct properties with valid values.
fn random_properties(rng: &mut Rng) -> Vec<(PropKey, OwnedValue)> {
    let mut out: Vec<(PropKey, OwnedValue)> = Vec::new();
    for _ in 0..rng.below(7) {
        let key = rng.pick(&PropKey::ALL);
        if out.iter().any(|(k, _)| *k == key) {
            continue;
        }
        let value = match key.kind() {
            ValueKind::Color => OwnedValue::Color(rng.next_u32()),
            ValueKind::Number => OwnedValue::Number(match key {
                PropKey::LineWidth => 0.5 + rng.below(31) as f64 / 2.0,
                PropKey::FontSize => 4.0 + rng.below(93) as f64,
                PropKey::StopRatio => 0.25 + rng.below(100) as f64 / 4.0,
                PropKey::ScaleRatio => 0.5 + rng.below(100) as f64,
                _ => rng.f64(),
            }),
            ValueKind::Integer => OwnedValue::Integer(match key {
                PropKey::Icon => rng.below(256) as i64,
                _ => rng.below(3) as i64,
            }),
            ValueKind::Boolean => OwnedValue::Boolean(rng.chance(2)),
            ValueKind::String => OwnedValue::Text(rng.string()),
            ValueKind::Levels => OwnedValue::Levels(
                (0..rng.below(6))
                    .map(|_| {
                        let label = rng.chance(2).then(|| rng.string());
                        (rng.f64(), rng.next_u32(), rng.chance(2), label)
                    })
                    .collect(),
            ),
        };
        out.push((key, value));
    }
    out
}

fn random_anchors(rng: &mut Rng) -> Vec<Anchor> {
    (0..rng.below(6))
        .map(|_| Anchor {
            time_ms: rng.next_u64() as i64,
            price: rng.f64(),
        })
        .collect()
}

/// A drawing id that is valid on the wire.
fn drawing_id(rng: &mut Rng) -> u32 {
    1 + rng.below(1000) as u32
}

/// Up to five bars with increasing times and any finite values.
fn random_bars(rng: &mut Rng) -> Vec<Bar> {
    let mut time = rng.next_u64() as i64 >> 8;
    (0..rng.below(6))
        .map(|_| {
            time += 1 + rng.below(1_000_000) as i64;
            Bar {
                time_ms: time,
                open: rng.f64(),
                high: rng.f64(),
                low: rng.f64(),
                close: rng.f64(),
                volume: rng.f64(),
            }
        })
        .collect()
}

impl Owned {
    fn of(command: Command<'_>) -> Self {
        match command {
            Command::Resize { width, height, dpr } => Self::Resize(width, height, dpr),
            Command::SetBars {
                price_precision,
                interval_ms,
                bars,
            } => Self::SetBars(price_precision, interval_ms, bars.iter().collect()),
            Command::Pointer(pointer) => Self::Pointer(pointer),
            Command::Wheel {
                x,
                y,
                dx,
                dy,
                modifiers,
            } => Self::Wheel(x, y, dx, dy, modifiers),
            Command::SetTheme { theme } => Self::SetTheme(theme),
            Command::Fit => Self::Fit,
            Command::TextMetrics {
                font,
                size,
                width,
                text,
            } => Self::TextMetrics(font, size, width, text.to_owned()),
            Command::Invalidate {
                text_metrics_changed,
            } => Self::Invalidate(text_metrics_changed),
            Command::UpdateBars { bars } => Self::UpdateBars(bars.iter().collect()),
            Command::PrependBars { no_more, bars } => {
                Self::PrependBars(no_more, bars.iter().collect())
            }
            Command::Tick {
                time_ms,
                price,
                size,
            } => Self::Tick(time_ms, price, size),
            Command::SetInterval { interval } => Self::SetInterval(interval),
            Command::SetTimeZone { entries } => Self::SetTimeZone(entries.iter().collect()),
            Command::SetFeedState { state } => Self::SetFeedState(state),
            Command::SetSymbol {
                price_precision,
                session_start_seconds,
                name,
                description,
            } => Self::SetSymbol(
                price_precision,
                session_start_seconds,
                name.to_owned(),
                description.to_owned(),
            ),
            Command::SetChartType { chart_type, params } => Self::SetChartType(chart_type, params),
            Command::AddPane { pane_id, weight } => Self::AddPane(pane_id, weight),
            Command::RemovePane { pane_id } => Self::RemovePane(pane_id),
            Command::SetPaneWeights { weights } => Self::SetPaneWeights(weights.iter().collect()),
            Command::SetScaleMode {
                pane_id,
                side,
                mode,
            } => Self::SetScaleMode(pane_id, side, mode),
            Command::AddIndicator {
                id,
                kind,
                pane_id,
                side,
                params,
            } => Self::AddIndicator(id, kind, pane_id, side, bits(params.iter())),
            Command::SetIndicatorParams { id, params } => {
                Self::SetIndicatorParams(id, bits(params.iter()))
            }
            Command::RemoveSource { id } => Self::RemoveSource(id),
            Command::SetPlotStyle { id, plot, style } => Self::SetPlotStyle(id, plot, style),
            Command::AddCustomSource {
                id,
                pane_id,
                side,
                plots,
                name,
            } => Self::AddCustomSource(id, pane_id, side, plots.iter().collect(), name.to_owned()),
            Command::SetPlotData {
                id,
                plot,
                start_index,
                values,
            } => Self::SetPlotData(id, plot, start_index, bits(values.iter())),
            Command::AddCompare {
                id,
                rgba,
                interval_ms,
                bars,
                name,
            } => Self::AddCompare(
                id,
                rgba,
                interval_ms,
                bars.iter().collect(),
                name.to_owned(),
            ),
            Command::SetStyle { key, rgba } => Self::SetStyle(key, rgba),
            Command::SetTool { tool, stays } => Self::SetTool(tool, stays),
            Command::AddDrawing {
                header,
                anchors,
                properties,
            } => Self::AddDrawing(
                header,
                anchors.iter().collect(),
                properties.iter().map(|(k, v)| (k, v.into())).collect(),
            ),
            Command::UpdateDrawing {
                id,
                pane,
                anchors,
                properties,
            } => Self::UpdateDrawing(
                id,
                pane,
                anchors.iter().collect(),
                properties.iter().map(|(k, v)| (k, v.into())).collect(),
            ),
            Command::RemoveDrawing { id } => Self::RemoveDrawing(id),
            Command::SetDrawingFlags { id, mask, values } => {
                Self::SetDrawingFlags(id, mask, values)
            }
            Command::ReorderDrawing { id, op } => Self::ReorderDrawing(id, op),
            Command::Key { key, modifiers } => Self::Key(key, modifiers),
            Command::SetMagnet { mode } => Self::SetMagnet(mode),
            Command::Undo => Self::Undo,
            Command::Redo => Self::Redo,
            Command::ImportDrawings { replace, json } => Self::ImportDrawings(replace, json.into()),
            Command::ExportDrawings { request_id } => Self::ExportDrawings(request_id),
            Command::SetToolDefaults { tool, properties } => Self::SetToolDefaults(
                tool,
                properties.iter().map(|(k, v)| (k, v.into())).collect(),
            ),
            Command::SetSignalMap { kind, templates } => Self::SetSignalMap(
                kind.into(),
                templates
                    .iter()
                    .map(|t| OwnedTemplate {
                        tool: t.tool,
                        flags: t.flags,
                        direction: t.direction,
                        anchors: t.anchors().collect(),
                        properties: t.properties.iter().map(|(k, v)| (k, v.into())).collect(),
                    })
                    .collect(),
            ),
            Command::SetSignals { merge, signals } => Self::SetSignals(
                merge,
                signals
                    .iter()
                    .map(|s| OwnedSignal {
                        id: s.id,
                        kind: s.kind.into(),
                        direction: s.direction,
                        points: s.points().collect(),
                        entry: s.entry,
                        stop: s.stop,
                        targets: s.targets().collect(),
                        label: s.label.into(),
                    })
                    .collect(),
            ),
            Command::ClearSignals { scope } => Self::ClearSignals(match scope {
                SignalScope::All => OwnedScope::All,
                SignalScope::Id(id) => OwnedScope::Id(id),
                SignalScope::Kind(kind) => OwnedScope::Kind(kind.into()),
            }),
            Command::SetAlert {
                alert_id,
                drawing_id,
                edge,
                condition,
                repeat,
                label,
            } => Self::SetAlert(alert_id, drawing_id, edge, condition, repeat, label.into()),
            Command::RemoveAlert { alert_id } => Self::RemoveAlert(alert_id),
            Command::Detect {
                request_id,
                kinds,
                from_ms,
                to_ms,
                sensitivity,
            } => Self::Detect(request_id, kinds, from_ms, to_ms, sensitivity),
            Command::QueryValues {
                request_id,
                source_id,
                from_index,
                count,
            } => Self::QueryValues(request_id, source_id, from_index, count),
            Command::ReplayStart {
                at_ms,
                sub_interval_ms,
            } => Self::ReplayStart(at_ms, sub_interval_ms),
            Command::ReplayStop => Self::ReplayStop,
            Command::ReplayPlay { speed } => Self::ReplayPlay(speed),
            Command::ReplayPause => Self::ReplayPause,
            Command::ReplayStep { steps } => Self::ReplayStep(steps),
            Command::ReplaySeek { at_ms } => Self::ReplaySeek(at_ms),
            Command::Advance { elapsed_ms } => Self::Advance(elapsed_ms),
            Command::SetSubBars { interval_ms, bars } => {
                Self::SetSubBars(interval_ms, bars.iter().collect())
            }
            Command::ReplayPick { on } => Self::ReplayPick(on),
            Command::SetOrderLine(l) => Self::SetOrderLine(OwnedOrderLine {
                id: l.id,
                side: l.side,
                kind: l.kind,
                flags: l.flags,
                price: l.price,
                price2: l.price2,
                since_ms: l.since_ms,
                qty: l.qty.into(),
                label: l.label.into(),
                style: l.style,
            }),
            Command::RemoveOrderLine { id } => Self::RemoveOrderLine(id),
            Command::SetPositionLine(l) => Self::SetPositionLine(OwnedPositionLine {
                id: l.id,
                side: l.side,
                flags: l.flags,
                pnl_sign: l.pnl_sign,
                price: l.price,
                stop: l.stop,
                target: l.target,
                since_ms: l.since_ms,
                qty: l.qty.into(),
                pnl: l.pnl.into(),
            }),
            Command::RemovePositionLine { id } => Self::RemovePositionLine(id),
            Command::SetTrades { append, trades } => Self::SetTrades(
                append,
                trades
                    .iter()
                    .map(|t| OwnedTrade {
                        entry_ms: t.entry_ms,
                        entry_price: t.entry_price,
                        exit: t.exit,
                        side: t.side,
                        result: t.result,
                        label: t.label.into(),
                    })
                    .collect(),
            ),
            Command::ClearTrading { scope } => Self::ClearTrading(scope),
            Command::SetVisibleRange { from_ms, to_ms } => Self::SetVisibleRange(from_ms, to_ms),
            Command::SetPriceRange {
                pane_id,
                side,
                range,
            } => Self::SetPriceRange(pane_id, side, range),
            Command::SetPricePrecision { precision } => Self::SetPricePrecision(precision),
            Command::SetCalendar { calendar } => Self::SetCalendar(calendar),
            Command::SetPriceAxisSide { side } => Self::SetPriceAxisSide(side),
            Command::SetCrosshair { at } => Self::SetCrosshair(at),
            Command::SetCrosshairMode { mode } => Self::SetCrosshairMode(mode),
        }
    }

    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Self::Resize(width, height, dpr) => encode_resize(out, *width, *height, *dpr),
            Self::SetBars(precision, interval, bars) => {
                encode_set_bars(out, *precision, *interval, bars);
            }
            Self::Pointer(pointer) => encode_pointer(out, pointer),
            Self::Wheel(x, y, dx, dy, modifiers) => encode_wheel(out, *x, *y, *dx, *dy, *modifiers),
            Self::SetTheme(theme) => encode_set_theme(out, *theme),
            Self::Fit => encode_fit(out),
            Self::TextMetrics(font, size, width, text) => {
                encode_text_metrics(out, *font, *size, *width, text);
            }
            Self::Invalidate(false) => encode_invalidate(out),
            Self::Invalidate(true) => encode_invalidate_text_metrics(out),
            Self::UpdateBars(bars) => encode_update_bars(out, bars),
            Self::PrependBars(no_more, bars) => encode_prepend_bars(out, *no_more, bars),
            Self::Tick(time, price, size) => encode_tick(out, *time, *price, *size),
            Self::SetInterval(interval) => encode_set_interval(out, *interval),
            Self::SetTimeZone(entries) => encode_set_time_zone(out, entries),
            Self::SetFeedState(state) => encode_set_feed_state(out, *state),
            Self::SetSymbol(precision, session, name, description) => {
                encode_set_symbol(out, *precision, *session, name, description);
            }
            Self::SetChartType(chart_type, params) => {
                encode_set_chart_type_params(out, *chart_type, *params)
            }
            Self::AddPane(pane_id, weight) => encode_add_pane(out, *pane_id, *weight),
            Self::RemovePane(pane_id) => encode_remove_pane(out, *pane_id),
            Self::SetPaneWeights(weights) => encode_set_pane_weights(out, weights),
            Self::SetScaleMode(pane_id, side, mode) => {
                encode_set_scale_mode(out, *pane_id, *side, *mode);
            }
            Self::AddIndicator(id, kind, pane_id, side, params) => {
                encode_add_indicator(out, *id, *kind, *pane_id, *side, &floats(params));
            }
            Self::SetIndicatorParams(id, params) => {
                encode_set_indicator_params(out, *id, &floats(params));
            }
            Self::RemoveSource(id) => encode_remove_source(out, *id),
            Self::SetPlotStyle(id, plot, style) => encode_set_plot_style(out, *id, *plot, style),
            Self::AddCustomSource(id, pane_id, side, plots, name) => {
                encode_add_custom_source(out, *id, *pane_id, *side, plots, name);
            }
            Self::SetPlotData(id, plot, start, values) => {
                encode_set_plot_data(out, *id, *plot, *start, &floats(values));
            }
            Self::AddCompare(id, rgba, interval, bars, name) => {
                encode_add_compare(out, *id, *rgba, *interval, bars, name);
            }
            Self::SetStyle(key, rgba) => encode_set_style(out, *key, *rgba),
            Self::SetTool(tool, stays) => encode_set_tool(out, *tool, *stays),
            Self::AddDrawing(header, anchors, properties) => {
                with_properties(properties, |p| encode_add_drawing(out, header, anchors, p))
            }
            Self::UpdateDrawing(id, pane, anchors, properties) => {
                with_properties(properties, |p| {
                    encode_update_drawing(out, *id, *pane, anchors, p)
                })
            }
            Self::RemoveDrawing(id) => encode_remove_drawing(out, *id),
            Self::SetDrawingFlags(id, mask, values) => {
                encode_set_drawing_flags(out, *id, *mask, *values)
            }
            Self::ReorderDrawing(id, op) => encode_reorder_drawing(out, *id, *op),
            Self::Key(key, modifiers) => encode_key(out, *key, *modifiers),
            Self::SetMagnet(mode) => encode_set_magnet(out, *mode),
            Self::Undo => encode_undo(out),
            Self::Redo => encode_redo(out),
            Self::ImportDrawings(replace, json) => encode_import_drawings(out, *replace, json),
            Self::ExportDrawings(request_id) => encode_export_drawings(out, *request_id),
            Self::SetToolDefaults(tool, properties) => {
                with_properties(properties, |p| encode_set_tool_defaults(out, *tool, p))
            }
            Self::SetSignalMap(kind, templates) => {
                // Nested closures: each template's properties live while the encoder runs.
                fn go(
                    out: &mut Vec<u8>,
                    kind: &str,
                    rest: &[OwnedTemplate],
                    done: &mut Vec<TemplateSpec<'_>>,
                ) {
                    let Some((first, rest)) = rest.split_first() else {
                        encode_set_signal_map(out, kind, done);
                        return;
                    };
                    with_properties(&first.properties, |p| {
                        let mut specs: Vec<TemplateSpec<'_>> = done.clone();
                        specs.push(TemplateSpec {
                            tool: first.tool,
                            flags: first.flags,
                            direction: first.direction,
                            anchors: &first.anchors,
                            properties: p,
                        });
                        go(out, kind, rest, &mut specs);
                    })
                }
                go(out, kind, templates, &mut Vec::new());
            }
            Self::SetSignals(merge, signals) => {
                let specs: Vec<SignalSpec<'_>> = signals
                    .iter()
                    .map(|s| SignalSpec {
                        id: s.id,
                        kind: &s.kind,
                        direction: s.direction,
                        points: &s.points,
                        entry: s.entry,
                        stop: s.stop,
                        targets: &s.targets,
                        label: &s.label,
                    })
                    .collect();
                encode_set_signals(out, *merge, &specs);
            }
            Self::ClearSignals(scope) => encode_clear_signals(
                out,
                match scope {
                    OwnedScope::All => SignalScope::All,
                    OwnedScope::Id(id) => SignalScope::Id(*id),
                    OwnedScope::Kind(kind) => SignalScope::Kind(kind),
                },
            ),
            Self::SetAlert(alert, drawing, edge, condition, repeat, label) => {
                encode_set_alert(out, *alert, *drawing, *edge, *condition, *repeat, label)
            }
            Self::RemoveAlert(alert) => encode_remove_alert(out, *alert),
            Self::Detect(request, kinds, from, to, sensitivity) => {
                encode_detect(out, *request, *kinds, *from, *to, *sensitivity)
            }
            Self::QueryValues(request, source, from, count) => {
                encode_query_values(out, *request, *source, *from, *count)
            }
            Self::ReplayStart(at, sub) => encode_replay_start(out, *at, *sub),
            Self::ReplayStop => encode_replay_stop(out),
            Self::ReplayPlay(speed) => encode_replay_play(out, *speed),
            Self::ReplayPause => encode_replay_pause(out),
            Self::ReplayStep(steps) => encode_replay_step(out, *steps),
            Self::ReplaySeek(at) => encode_replay_seek(out, *at),
            Self::Advance(elapsed) => encode_advance(out, *elapsed),
            Self::SetSubBars(interval, bars) => encode_set_sub_bars(out, *interval, bars),
            Self::ReplayPick(on) => encode_replay_pick(out, *on),
            Self::SetOrderLine(l) => encode_set_order_line(
                out,
                &OrderLine {
                    id: l.id,
                    side: l.side,
                    kind: l.kind,
                    flags: l.flags,
                    price: l.price,
                    price2: l.price2,
                    since_ms: l.since_ms,
                    qty: &l.qty,
                    label: &l.label,
                    style: l.style,
                },
            ),
            Self::RemoveOrderLine(id) => encode_remove_order_line(out, *id),
            Self::SetPositionLine(l) => encode_set_position_line(
                out,
                &PositionLine {
                    id: l.id,
                    side: l.side,
                    flags: l.flags,
                    pnl_sign: l.pnl_sign,
                    price: l.price,
                    stop: l.stop,
                    target: l.target,
                    since_ms: l.since_ms,
                    qty: &l.qty,
                    pnl: &l.pnl,
                },
            ),
            Self::RemovePositionLine(id) => encode_remove_position_line(out, *id),
            Self::SetTrades(append, trades) => {
                let marks: Vec<TradeMark<'_>> = trades
                    .iter()
                    .map(|t| TradeMark {
                        entry_ms: t.entry_ms,
                        entry_price: t.entry_price,
                        exit: t.exit,
                        side: t.side,
                        result: t.result,
                        label: &t.label,
                    })
                    .collect();
                encode_set_trades(out, *append, &marks);
            }
            Self::ClearTrading(scope) => encode_clear_trading(out, *scope),
            Self::SetVisibleRange(from, to) => encode_set_visible_range(out, *from, *to),
            Self::SetPriceRange(pane, side, range) => {
                encode_set_price_range(out, *pane, *side, *range)
            }
            Self::SetPricePrecision(precision) => encode_set_price_precision(out, *precision),
            Self::SetCalendar(calendar) => encode_set_calendar(out, *calendar),
            Self::SetPriceAxisSide(side) => encode_set_price_axis_side(out, *side),
            Self::SetCrosshair(at) => encode_set_crosshair(out, *at),
            Self::SetCrosshairMode(mode) => encode_set_crosshair_mode(out, *mode),
        }
    }

    /// A valid trading overlay command, with any valid values.
    fn random_trading(rng: &mut Rng) -> Self {
        let id = 1 + rng.below(1000) as u32;
        let side = rng.pick(&[TradeSide::Buy, TradeSide::Sell]);
        match rng.below(6) {
            0 => {
                let price2 = rng.chance(2).then(|| rng.f64());
                let flags = rng.below(4) as u32 | if price2.is_some() { 4 } else { 0 };
                Self::SetOrderLine(OwnedOrderLine {
                    id,
                    side,
                    kind: rng.pick(&[
                        OrderKind::Limit,
                        OrderKind::Stop,
                        OrderKind::StopLimit,
                        OrderKind::MarketPending,
                        OrderKind::TakeProfit,
                    ]),
                    flags,
                    price: rng.f64(),
                    price2,
                    since_ms: rng.next_u64() as i64,
                    qty: trading_text(rng),
                    label: trading_text(rng),
                    style: rng.chance(2).then(|| OrderStyle {
                        line_rgba: rng.next_u64() as u32,
                        body_rgba: rng.next_u64() as u32,
                        text_rgba: rng.next_u64() as u32,
                        dash: rng.below(4) as u32,
                        line_width: rng.below(17) as f32,
                        flags: rng.below(2) as u32,
                    }),
                })
            }
            1 => Self::RemoveOrderLine(id),
            2 => {
                let stop = rng.chance(2).then(|| rng.f64());
                let target = rng.chance(2).then(|| rng.f64());
                let mut flags = rng.below(2) as u32 * 16;
                if stop.is_some() {
                    flags |= 1 | (rng.below(2) as u32 * 4);
                }
                if target.is_some() {
                    flags |= 2 | (rng.below(2) as u32 * 8);
                }
                Self::SetPositionLine(OwnedPositionLine {
                    id,
                    side,
                    flags,
                    pnl_sign: rng.below(3) as i32 - 1,
                    price: rng.f64(),
                    stop,
                    target,
                    since_ms: rng.next_u64() as i64,
                    qty: trading_text(rng),
                    pnl: trading_text(rng),
                })
            }
            3 => Self::RemovePositionLine(id),
            4 => Self::SetTrades(
                rng.chance(2),
                (0..rng.below(5))
                    .map(|_| {
                        let entry_ms = (rng.next_u64() >> 2) as i64;
                        OwnedTrade {
                            entry_ms,
                            entry_price: rng.f64(),
                            exit: rng
                                .chance(2)
                                .then(|| (entry_ms + rng.below(1 << 40) as i64, rng.f64())),
                            side: rng.pick(&[TradeSide::Buy, TradeSide::Sell]),
                            result: rng.below(3) as i32 - 1,
                            label: trading_text(rng),
                        }
                    })
                    .collect(),
            ),
            _ => Self::ClearTrading(1 + rng.below(7) as u32),
        }
    }

    /// A valid replay command or QueryValues, with any valid values.
    fn random_replay(rng: &mut Rng) -> Self {
        match rng.below(10) {
            0 => Self::QueryValues(
                rng.next_u32(),
                rng.next_u32(),
                rng.next_u32() as i32,
                rng.below(MAX_QUERY_BARS as usize + 1) as u32,
            ),
            1 => Self::ReplayStart(rng.next_u64() as i64, rng.below(1 << 40) as i64),
            2 => Self::ReplayStop,
            3 => Self::ReplayPlay(if rng.chance(4) {
                0.0
            } else {
                MIN_REPLAY_SPEED
                    + rng.below(1_000_001) as f64 / 1e6 * (MAX_REPLAY_SPEED - MIN_REPLAY_SPEED)
            }),
            4 => Self::ReplayPause,
            5 => Self::ReplayStep(rng.next_u32() as i32),
            6 => Self::ReplaySeek(rng.next_u64() as i64),
            7 => Self::Advance(rng.f64().abs()),
            8 => Self::SetSubBars(1 + rng.below(1 << 40) as i64, random_bars(rng)),
            _ => Self::ReplayPick(rng.chance(2)),
        }
    }

    /// A valid command of signals, alerts and detection, with any valid values.
    fn random_signal(rng: &mut Rng) -> Self {
        match rng.below(6) {
            0 => Self::SetSignalMap(
                signal_kind(rng),
                (0..rng.below(4)).map(|_| random_template(rng)).collect(),
            ),
            1 => Self::SetSignals(
                rng.chance(2),
                (0..rng.below(4)).map(|_| random_signal(rng)).collect(),
            ),
            2 => Self::ClearSignals(match rng.below(3) {
                0 => OwnedScope::All,
                1 => OwnedScope::Id(1 + rng.below(1000) as u32),
                _ => OwnedScope::Kind(signal_kind(rng)),
            }),
            3 => Self::SetAlert(
                1 + rng.below(1000) as u32,
                drawing_id(rng),
                rng.below(3) as u32,
                rng.pick(&[
                    AlertCondition::CrossingUp,
                    AlertCondition::CrossingDown,
                    AlertCondition::Crossing,
                ]),
                rng.pick(&[
                    AlertRepeat::Once,
                    AlertRepeat::OncePerBar,
                    AlertRepeat::EveryTime,
                ]),
                signal_label(rng),
            ),
            4 => Self::RemoveAlert(rng.pick(&[1, 77, 0xFFFF_FFFF])),
            _ => {
                let from = rng.next_u64() as i64 >> 2;
                Self::Detect(
                    rng.next_u32(),
                    1 + rng.below(31) as u32,
                    from,
                    from + rng.below(1 << 40) as i64,
                    rng.below(1001) as f64 / 1000.0,
                )
            }
        }
    }

    /// A valid command of the chart model, with any valid values.
    fn random_chart(rng: &mut Rng) -> Self {
        let side = |rng: &mut Rng| rng.pick(&[Side::Right, Side::Left]);
        // Any bits, NaN and infinities included: the core, not the decoder, judges them.
        let any_values = |rng: &mut Rng| {
            (0..rng.below(5))
                .map(|_| rng.next_u64())
                .collect::<Vec<_>>()
        };
        match rng.below(13) {
            0 => {
                let chart_type = rng.pick(&CHART_TYPES);
                Self::SetChartType(chart_type, random_chart_params(rng, chart_type))
            }
            1 => Self::AddPane(source_id(rng), rng.f32().abs().max(1e-3)),
            2 => Self::RemovePane(source_id(rng)),
            3 => Self::SetPaneWeights(
                (0..rng.below(4))
                    .map(|_| (rng.below(5) as u32, rng.f32().abs().max(1e-3)))
                    .collect(),
            ),
            4 => Self::SetScaleMode(
                rng.below(5) as u32,
                side(rng),
                rng.pick(&[
                    ScaleMode::Normal,
                    ScaleMode::Log,
                    ScaleMode::Percent,
                    ScaleMode::Indexed,
                ]),
            ),
            5 => Self::AddIndicator(
                source_id(rng),
                rng.next_u32(),
                rng.next_u32(),
                side(rng),
                any_values(rng),
            ),
            6 => Self::SetIndicatorParams(source_id(rng), any_values(rng)),
            7 => Self::RemoveSource(source_id(rng)),
            8 => Self::SetPlotStyle(
                source_id(rng),
                rng.next_u32(),
                PlotStyle {
                    rgba: rng.next_u32(),
                    width: 0.25 + rng.below(63) as f32 / 4.0,
                    dash: rng.pick(&[Dash::Solid, Dash::Dashed, Dash::Dotted]),
                    hidden: rng.chance(2),
                },
            ),
            9 => Self::AddCustomSource(
                source_id(rng),
                rng.next_u32(),
                side(rng),
                (0..1 + rng.below(4))
                    .map(|_| (rng.pick(&PLOT_KINDS), rng.next_u32()))
                    .collect(),
                rng.string(),
            ),
            10 => Self::SetPlotData(
                source_id(rng),
                rng.next_u32(),
                rng.next_u32() as i32,
                (0..rng.below(5))
                    .map(|_| {
                        if rng.chance(4) {
                            f64::NAN.to_bits()
                        } else {
                            rng.f64().to_bits()
                        }
                    })
                    .collect(),
            ),
            11 => Self::AddCompare(
                source_id(rng),
                rng.next_u32(),
                1 + (rng.next_u64() >> 2) as i64,
                random_bars(rng),
                rng.string(),
            ),
            _ => Self::SetStyle(
                rng.pick(&[StyleKey::Background, StyleKey::Plot7, StyleKey::Line]),
                rng.next_u32(),
            ),
        }
    }

    /// A valid drawing command, with any valid values.
    fn random_drawing(rng: &mut Rng) -> Self {
        match rng.below(13) {
            0 => Self::SetTool(rng.next_u32(), rng.chance(2)),
            1 => Self::AddDrawing(
                DrawingHeader {
                    id: drawing_id(rng),
                    tool: rng.next_u32(),
                    pane: rng.below(5) as u32,
                    flags: rng.below(8) as u32,
                    z: rng.next_u32() as i32,
                },
                random_anchors(rng),
                random_properties(rng),
            ),
            2 => Self::UpdateDrawing(
                drawing_id(rng),
                rng.pick(&[0, 3, DEFAULT_PANE]),
                random_anchors(rng),
                random_properties(rng),
            ),
            3 => Self::RemoveDrawing(rng.pick(&[1, 77, 0xFFFF_FFFF])),
            4 => {
                let mask = rng.below(8) as u32;
                Self::SetDrawingFlags(drawing_id(rng), mask, mask & rng.below(8) as u32)
            }
            5 => Self::ReorderDrawing(
                drawing_id(rng),
                rng.pick(&[
                    Reorder::Front,
                    Reorder::Back,
                    Reorder::Forward,
                    Reorder::Backward,
                ]),
            ),
            6 => Self::Key(
                rng.pick(&[
                    Key::None,
                    Key::Delete,
                    Key::Escape,
                    Key::Enter,
                    Key::Undo,
                    Key::Redo,
                    Key::Clone,
                ]),
                rng.below(16) as u32,
            ),
            7 => Self::SetMagnet(rng.pick(&[Magnet::Off, Magnet::Weak, Magnet::Strong])),
            8 => Self::Undo,
            9 => Self::Redo,
            10 => Self::ImportDrawings(rng.chance(2), rng.string()),
            11 => Self::ExportDrawings(rng.next_u32()),
            _ => Self::SetToolDefaults(rng.next_u32(), random_properties(rng)),
        }
    }

    /// A valid command of any kind, with any valid values.
    /// A valid command of the view, with any valid values.
    fn random_view(rng: &mut Rng) -> Self {
        let side = rng.pick(&[Side::Right, Side::Left]);
        match rng.below(7) {
            6 => Self::SetCrosshairMode(rng.pick(&[
                CrosshairMode::Normal,
                CrosshairMode::Magnet,
                CrosshairMode::Hidden,
            ])),
            5 => Self::SetCrosshair(rng.chance(2).then(|| (rng.next_u64() as i64, rng.f64()))),
            0 => {
                let from = rng.next_u64() as i64 >> 1;
                Self::SetVisibleRange(from, from + (rng.below(1 << 40) as i64))
            }
            1 => Self::SetPriceRange(
                rng.below(4) as u32,
                side,
                rng.chance(2).then(|| {
                    let from = rng.below(1_000_000) as f64 / 8.0 - 60_000.0;
                    (from, from + 1.0 + rng.below(1_000) as f64)
                }),
            ),
            2 => Self::SetPricePrecision(if rng.chance(4) {
                PRICE_PRECISION_AUTO
            } else {
                rng.below(13) as u32
            }),
            3 => Self::SetCalendar(rng.pick(&[Calendar::Gregorian, Calendar::Jalali])),
            _ => Self::SetPriceAxisSide(side),
        }
    }

    fn random(rng: &mut Rng) -> Self {
        if rng.chance(10) {
            return Self::random_view(rng);
        }
        if rng.chance(8) {
            return Self::random_trading(rng);
        }
        if rng.chance(7) {
            return Self::random_replay(rng);
        }
        if rng.chance(6) {
            return Self::random_signal(rng);
        }
        if rng.chance(4) {
            return Self::random_drawing(rng);
        }
        if rng.chance(3) {
            return Self::random_chart(rng);
        }
        match rng.below(15) {
            8 => return Self::UpdateBars(random_bars(rng)),
            9 => return Self::PrependBars(rng.chance(2), random_bars(rng)),
            10 => return Self::Tick(rng.next_u64() as i64, rng.f64(), rng.f64().abs()),
            11 => {
                let unit = rng.pick(&[
                    IntervalUnit::Second,
                    IntervalUnit::Minute,
                    IntervalUnit::Hour,
                    IntervalUnit::Day,
                    IntervalUnit::Week,
                    IntervalUnit::Month,
                ]);
                let count = 1 + rng.below(24) as u32;
                return Self::SetInterval(Interval { unit, count });
            }
            12 => {
                let mut from = rng.next_u64() as i64 >> 4;
                let entries = (0..rng.below(4))
                    .map(|_| {
                        from += 1 + rng.below(1 << 40) as i64;
                        ZoneEntry {
                            from_ms: from,
                            offset_seconds: rng.below(129_601) as i32 - 64_800,
                        }
                    })
                    .collect();
                return Self::SetTimeZone(entries);
            }
            13 => {
                return Self::SetFeedState(rng.pick(&[
                    FeedState::Live,
                    FeedState::Stale,
                    FeedState::Reconnecting,
                    FeedState::Ended,
                ]))
            }
            14 => {
                let precision = if rng.chance(4) {
                    PRICE_PRECISION_AUTO
                } else {
                    rng.below(13) as u32
                };
                return Self::SetSymbol(
                    precision,
                    rng.below(86_400) as u32,
                    rng.string(),
                    rng.string(),
                );
            }
            _ => {}
        }
        match rng.below(8) {
            0 => Self::Resize(rng.f32().abs(), rng.f32().abs(), rng.f32().abs().max(0.25)),
            1 => {
                let precision = if rng.chance(4) {
                    PRICE_PRECISION_AUTO
                } else {
                    rng.below(13) as u32
                };
                let interval = 1 + (rng.next_u64() >> 2) as i64;
                let mut time = rng.next_u64() as i64 >> 8;
                let bars = (0..rng.below(6))
                    .map(|_| {
                        time += 1 + rng.below(1_000_000) as i64;
                        Bar {
                            time_ms: time,
                            open: rng.f64(),
                            high: rng.f64(),
                            low: rng.f64(),
                            close: rng.f64(),
                            volume: rng.f64(),
                        }
                    })
                    .collect();
                Self::SetBars(precision, interval, bars)
            }
            2 => Self::Pointer(Pointer {
                kind: rng.pick(&[
                    PointerKind::Down,
                    PointerKind::Move,
                    PointerKind::Up,
                    PointerKind::Cancel,
                    PointerKind::Leave,
                    PointerKind::DoubleClick,
                ]),
                pointer_id: rng.next_u32(),
                x: rng.f32(),
                y: rng.f32(),
                buttons: rng.next_u32(),
                modifiers: rng.below(16) as u32,
                pointer_type: rng.pick(&[PointerType::Mouse, PointerType::Touch, PointerType::Pen]),
            }),
            3 => Self::Wheel(
                rng.f32(),
                rng.f32(),
                rng.f32(),
                rng.f32(),
                rng.below(16) as u32,
            ),
            4 => Self::SetTheme(rng.pick(&[Theme::Dark, Theme::Light])),
            5 => Self::Fit,
            6 => Self::TextMetrics(
                rng.next_u32(),
                rng.f32().abs(),
                rng.f32().abs(),
                rng.string(),
            ),
            _ => Self::Invalidate(rng.chance(2)),
        }
    }
}

fn random_style(rng: &mut Rng) -> TextStyle {
    TextStyle {
        rgba: rng.next_u32(),
        font: rng.below(256) as u8,
        size: rng.f32(),
        align: rng.pick(&[Align::Left, Align::Center, Align::Right]),
        baseline: rng.pick(&[
            Baseline::Alphabetic,
            Baseline::Middle,
            Baseline::Top,
            Baseline::Bottom,
        ]),
    }
}

fn random_quads(rng: &mut Rng) -> Vec<[f32; 4]> {
    (0..rng.below(5))
        .map(|_| [rng.f32(), rng.f32(), rng.f32(), rng.f32()])
        .collect()
}

fn random_points(rng: &mut Rng) -> Vec<[f32; 2]> {
    (0..rng.below(5)).map(|_| [rng.f32(), rng.f32()]).collect()
}

/// A valid path: a move, then any verbs, with the points they take.
fn random_path(rng: &mut Rng) -> DrawOp {
    let mut verbs = Vec::new();
    let mut points = Vec::new();
    if !rng.chance(5) {
        verbs.push(PathVerb::Move);
        points.push([rng.f32(), rng.f32()]);
        for _ in 0..rng.below(12) {
            let verb = rng.pick(&[
                PathVerb::Move,
                PathVerb::Line,
                PathVerb::Quad,
                PathVerb::Cubic,
                PathVerb::Close,
            ]);
            verbs.push(verb);
            for _ in 0..verb.points() {
                points.push([rng.f32(), rng.f32()]);
            }
        }
    }
    DrawOp::Path {
        fill: rng.next_u32(),
        stroke: rng.next_u32(),
        width: rng.f32(),
        dash: rng.pick(&[Dash::Solid, Dash::Dashed, Dash::Dotted]),
        verbs,
        points,
    }
}

/// A valid draw operation of any kind.
fn random_op(rng: &mut Rng) -> DrawOp {
    if rng.chance(9) {
        return random_path(rng);
    }
    match rng.below(8) {
        0 => DrawOp::RectBatch {
            rgba: rng.next_u32(),
            rects: random_quads(rng),
        },
        1 => DrawOp::Lines {
            rgba: rng.next_u32(),
            width: rng.f32(),
            dash: rng.pick(&[Dash::Solid, Dash::Dashed, Dash::Dotted]),
            lines: random_quads(rng),
        },
        2 => DrawOp::Layer {
            layer: rng.next_u32() % nxt_protocol::LAYER_COUNT,
            repaint: rng.chance(2),
        },
        3 => DrawOp::Text {
            style: random_style(rng),
            x: rng.f32(),
            y: rng.f32(),
            text: rng.string(),
        },
        4 => DrawOp::ClipSet {
            x: rng.f32(),
            y: rng.f32(),
            width: rng.f32(),
            height: rng.f32(),
        },
        5 => DrawOp::Polyline {
            rgba: rng.next_u32(),
            width: rng.f32(),
            dash: rng.pick(&[Dash::Solid, Dash::Dashed, Dash::Dotted]),
            points: random_points(rng),
        },
        6 => DrawOp::Polygon {
            rgba: rng.next_u32(),
            points: random_points(rng),
        },
        _ => DrawOp::ClipClear,
    }
}

fn push_op(list: &mut DisplayList, op: &DrawOp) {
    match op {
        DrawOp::RectBatch { rgba, rects } => list.rect_batch(*rgba, rects),
        DrawOp::Lines {
            rgba,
            width,
            dash,
            lines,
        } => list.lines(*rgba, *width, *dash, lines),
        DrawOp::Layer { layer, repaint } => list.layer(*layer, *repaint),
        DrawOp::Text { style, x, y, text } => list.text(*style, *x, *y, text),
        DrawOp::ClipSet {
            x,
            y,
            width,
            height,
        } => list.clip_set(*x, *y, *width, *height),
        DrawOp::ClipClear => list.clip_clear(),
        DrawOp::Polyline {
            rgba,
            width,
            dash,
            points,
        } => list.polyline(*rgba, *width, *dash, points),
        DrawOp::Polygon { rgba, points } => list.polygon(*rgba, points),
        DrawOp::Path {
            fill,
            stroke,
            width,
            dash,
            verbs,
            points,
        } => list.path(*fill, *stroke, *width, *dash, verbs, points),
    }
}

/// A valid drawing event of any kind.
fn random_drawing_event(rng: &mut Rng) -> Event {
    match rng.below(7) {
        0 | 1 => {
            let record = DrawingRecord {
                header: DrawingHeader {
                    id: drawing_id(rng),
                    tool: rng.next_u32(),
                    pane: rng.below(5) as u32,
                    flags: rng.below(8) as u32,
                    z: rng.next_u32() as i32,
                },
                anchors: random_anchors(rng),
                properties: random_properties(rng),
            };
            if rng.chance(2) {
                Event::DrawingCreated(record)
            } else {
                Event::DrawingChanged(record)
            }
        }
        2 => Event::DrawingRemoved {
            id: drawing_id(rng),
        },
        3 => Event::SelectionChanged {
            id: rng.below(3) as u32,
        },
        4 => Event::ToolChanged {
            tool: rng.next_u32(),
            stays: rng.chance(2),
        },
        5 => Event::Exported {
            request_id: rng.next_u32(),
            json: rng.string(),
        },
        _ => Event::DrawingRejected {
            id: rng.next_u32(),
            code: rng.pick(&[
                RejectCode::UnknownTool,
                RejectCode::AnchorCount,
                RejectCode::BadProperty,
                RejectCode::UnknownPane,
                RejectCode::UnknownDrawing,
                RejectCode::IdInUse,
                RejectCode::BadJson,
                RejectCode::TooMany,
            ]),
        },
    }
}

/// A valid event of any kind.
fn random_event(rng: &mut Rng) -> Event {
    if rng.chance(9) {
        return random_trading_event(rng);
    }
    if rng.chance(4) {
        return random_drawing_event(rng);
    }
    if rng.chance(8) {
        return if rng.chance(2) {
            Event::SignalClicked {
                id: 1 + rng.below(1000) as u32,
            }
        } else {
            Event::AlertFired(nxt_protocol::AlertFired {
                alert_id: rng.next_u32(),
                drawing_id: rng.next_u32(),
                time_ms: rng.next_u64() as i64,
                price: rng.f64(),
                line_price: rng.f64(),
                direction: rng.pick(&[AlertCondition::CrossingUp, AlertCondition::CrossingDown]),
                label: signal_label(rng),
                replayed: rng.chance(2),
            })
        };
    }
    if rng.chance(6) {
        return random_replay_event(rng);
    }
    if rng.chance(5) {
        return Event::SourceError {
            id: rng.next_u32(),
            code: rng.next_u32(),
            message: rng.string(),
        };
    }
    if rng.chance(4) {
        let first = rng.below(1 << 20) as i32;
        let from = rng.next_u64() as i64 >> 2;
        return if rng.chance(2) {
            Event::NeedHistory {
                before_ms: rng.next_u64() as i64,
                count: rng.next_u32(),
            }
        } else {
            Event::RangeChanged {
                from_ms: from,
                to_ms: from + rng.below(1 << 40) as i64,
                first_index: first,
                last_index: first + rng.below(1 << 20) as i32,
            }
        };
    }
    if rng.chance(2) {
        Event::MeasureText {
            font: rng.next_u32(),
            size: rng.f32(),
            text: rng.string(),
        }
    } else {
        Event::Cursor {
            cursor: rng.pick(&[
                Cursor::Default,
                Cursor::Crosshair,
                Cursor::Grab,
                Cursor::Grabbing,
                Cursor::ResizeVertical,
                Cursor::ResizeHorizontal,
                Cursor::Pointer,
                Cursor::ZoomIn,
                Cursor::None,
            ]),
        }
    }
}

/// A valid Crosshair, Values, ReplayState or NeedSubBars.
fn random_replay_event(rng: &mut Rng) -> Event {
    let index = rng.below(1 << 20) as i32 - 1;
    match rng.below(4) {
        0 => Event::Crosshair {
            time_ms: rng.next_u64() as i64,
            index,
            pane: rng.next_u32(),
        },
        1 => {
            let plot_count = rng.below(6) as u32;
            let count = rng.below(8) as u32;
            Event::Values {
                request_id: rng.next_u32(),
                source_id: rng.next_u32(),
                from_index: rng.next_u32() as i32,
                plot_count,
                count,
                values: (0..plot_count * count).map(|_| rng.f64()).collect(),
            }
        }
        2 => Event::ReplayState {
            mode: rng.pick(&[
                ReplayMode::Off,
                ReplayMode::Paused,
                ReplayMode::Playing,
                ReplayMode::Ended,
            ]),
            flags: rng.below(4) as u32,
            cursor_ms: rng.next_u64() as i64,
            speed: rng.f64(),
            index,
        },
        _ => {
            let from_ms = rng.next_u64() as i64 >> 2;
            Event::NeedSubBars {
                from_ms,
                to_ms: from_ms + 1 + rng.below(1 << 40) as i64,
                interval_ms: 1 + rng.below(1 << 30) as i64,
            }
        }
    }
}

fn push_event(list: &mut EventList, event: &Event) {
    match event {
        Event::MeasureText { font, size, text } => list.measure_text(*font, *size, text),
        Event::Cursor { cursor } => list.cursor(*cursor),
        Event::NeedHistory { before_ms, count } => list.need_history(*before_ms, *count),
        Event::RangeChanged {
            from_ms,
            to_ms,
            first_index,
            last_index,
        } => list.range_changed(*from_ms, *to_ms, *first_index, *last_index),
        Event::SourceError { id, code, message } => list.source_error(*id, *code, message),
        Event::DrawingCreated(record) | Event::DrawingChanged(record) => {
            let changed = matches!(event, Event::DrawingChanged(_));
            with_properties(&record.properties, |p| {
                list.drawing(changed, &record.header, &record.anchors, p)
            })
        }
        Event::DrawingRemoved { id } => list.drawing_removed(*id),
        Event::SelectionChanged { id } => list.selection_changed(*id),
        Event::ToolChanged { tool, stays } => list.tool_changed(*tool, *stays),
        Event::Exported { request_id, json } => list.exported(*request_id, json),
        Event::DrawingRejected { id, code } => list.drawing_rejected(*id, *code),
        Event::AlertFired(a) => list.alert_fired(&AlertFiredRef {
            alert_id: a.alert_id,
            drawing_id: a.drawing_id,
            time_ms: a.time_ms,
            price: a.price,
            line_price: a.line_price,
            direction: a.direction,
            label: &a.label,
            replayed: a.replayed,
        }),
        Event::Detected { .. } => {
            // Detected carries finished records; `random_event` makes them with
            // `detected_event` instead.
            unreachable!("random events have no Detected")
        }
        Event::SignalClicked { id } => list.signal_clicked(*id),
        Event::Crosshair {
            time_ms,
            index,
            pane,
        } => list.crosshair(*time_ms, *index, *pane),
        Event::Values {
            request_id,
            source_id,
            from_index,
            plot_count,
            count,
            values,
        } => list.values(
            *request_id,
            *source_id,
            *from_index,
            *plot_count,
            *count,
            values.iter().copied(),
        ),
        Event::ReplayState {
            mode,
            flags,
            cursor_ms,
            speed,
            index,
        } => list.replay_state(*mode, *flags, *cursor_ms, *speed, *index),
        Event::NeedSubBars {
            from_ms,
            to_ms,
            interval_ms,
        } => list.need_sub_bars(*from_ms, *to_ms, *interval_ms),
        Event::OrderLineDragged {
            id,
            which,
            price,
            phase,
        } => list.order_line_dragged(*id, *which, *price, *phase),
        Event::OrderCancelClicked { id } => list.order_cancel_clicked(*id),
        Event::PositionCloseClicked { id } => list.position_close_clicked(*id),
        Event::PositionLevelDragged {
            id,
            which,
            price,
            phase,
        } => list.position_level_dragged(*id, *which, *price, *phase),
        Event::TradeClicked { index } => list.trade_clicked(*index),
        Event::PanesChanged { panes } => list.panes_changed(panes),
    }
}

/// A valid trading overlay event.
fn random_trading_event(rng: &mut Rng) -> Event {
    let id = 1 + rng.below(1000) as u32;
    let phase = rng.pick(&[DragPhase::Moving, DragPhase::Done, DragPhase::Cancelled]);
    match rng.below(6) {
        0 => Event::OrderLineDragged {
            id,
            which: rng.below(2) as u32,
            price: rng.f64(),
            phase,
        },
        1 => Event::OrderCancelClicked { id },
        2 => Event::PositionCloseClicked { id },
        3 => Event::PositionLevelDragged {
            id,
            which: rng.below(2) as u32,
            price: rng.f64(),
            phase,
        },
        4 => Event::TradeClicked {
            index: rng.next_u32(),
        },
        _ => Event::PanesChanged {
            panes: (0..rng.below(4))
                .map(|k| {
                    let scale = |rng: &mut Rng| {
                        let auto = rng.chance(2);
                        ScaleState {
                            mode: rng.pick(&[
                                ScaleMode::Normal,
                                ScaleMode::Log,
                                ScaleMode::Percent,
                                ScaleMode::Indexed,
                            ]),
                            auto,
                            from: if auto { 0.0 } else { rng.f64() },
                            to: if auto { 0.0 } else { rng.f64() },
                        }
                    };
                    PaneState {
                        pane_id: k as u32,
                        weight: 0.5 + rng.below(10) as f32,
                        scales: [scale(rng), scale(rng)],
                    }
                })
                .collect(),
        },
    }
}

/// A valid buffer of one of the three kinds.
fn random_valid_buffer(rng: &mut Rng) -> Vec<u8> {
    let count = rng.below(6);
    match rng.below(3) {
        0 => {
            let mut out = Vec::new();
            for _ in 0..count {
                Owned::random(rng).encode(&mut out);
            }
            out
        }
        1 => {
            let mut list = DisplayList::new();
            for _ in 0..count {
                push_op(&mut list, &random_op(rng));
            }
            list.as_bytes().to_vec()
        }
        _ => {
            let mut list = EventList::new();
            for _ in 0..count {
                push_event(&mut list, &random_event(rng));
            }
            list.as_bytes().to_vec()
        }
    }
}

/// Bytes that hit the interesting cases more often than uniform noise does.
const SPICE: [u8; 12] = [
    0x00, 0x01, 0x02, 0x04, 0x07, 0x08, 0x10, 0x7F, 0x80, 0xC3, 0xFE, 0xFF,
];

/// Damages `buf` in one to four places: a changed byte, a flipped bit, a cut, an insertion or
/// a repeated stretch.
fn mutate(rng: &mut Rng, buf: &mut Vec<u8>) {
    for _ in 0..1 + rng.below(4) {
        match rng.below(6) {
            0 if !buf.is_empty() => {
                let at = rng.below(buf.len());
                buf[at] = rng.next_u32() as u8;
            }
            1 if !buf.is_empty() => {
                let at = rng.below(buf.len());
                buf[at] = rng.pick(&SPICE);
            }
            2 if !buf.is_empty() => {
                let at = rng.below(buf.len());
                buf[at] ^= 1 << rng.below(8);
            }
            3 if !buf.is_empty() => {
                let len = rng.below(buf.len());
                buf.truncate(len);
            }
            4 => {
                let at = rng.below(buf.len() + 1);
                let byte = rng.pick(&SPICE);
                for _ in 0..1 + rng.below(8) {
                    buf.insert(at, byte);
                }
            }
            _ if !buf.is_empty() => {
                let from = rng.below(buf.len());
                let to = from + rng.below(buf.len() - from + 1);
                let stretch = buf[from..to].to_vec();
                buf.extend_from_slice(&stretch);
            }
            _ => {}
        }
    }
}

/// The messages of a buffer by its framing alone: how many there are, or the framing error.
fn count_messages(buf: &[u8]) -> Result<usize, DecodeError> {
    let mut at = 0;
    let mut count = 0;
    while at < buf.len() {
        if buf.len() - at < 8 {
            return Err(DecodeError::Truncated);
        }
        let payload_len =
            u32::from_le_bytes([buf[at + 4], buf[at + 5], buf[at + 6], buf[at + 7]]) as usize;
        if !payload_len.is_multiple_of(8) {
            return Err(DecodeError::BadPayload);
        }
        if payload_len > buf.len() - at - 8 {
            return Err(DecodeError::Truncated);
        }
        at += 8 + payload_len;
        count += 1;
    }
    Ok(count)
}

/// Which decoders accepted a buffer: commands, display list, events.
type Accepted = [bool; 3];

/// Adds what one buffer did to a tally of how many buffers each decoder accepted.
fn tally(total: &mut [u32; 3], accepted: Accepted) {
    for (count, ok) in total.iter_mut().zip(accepted) {
        *count += u32::from(ok);
    }
}

/// Runs every decoder and every dump on `buf` and checks what must hold for any bytes.
/// Returns which decoders accepted it.
fn exercise(buf: &[u8]) -> Accepted {
    let framing = count_messages(buf);

    // Commands: all or nothing, and the iterator yields one command for each message.
    let commands = decode_commands(buf);
    let commands_ok = commands.is_ok();
    match commands {
        Ok(commands) => {
            let clone = commands.clone();
            let mut count = 0;
            for command in commands {
                count += 1;
                if let Command::SetBars { bars, .. } = command {
                    let mut previous = None;
                    for bar in bars {
                        assert!(previous.is_none_or(|time| bar.time_ms > time));
                        assert!(bar.open.is_finite() && bar.volume.is_finite());
                        previous = Some(bar.time_ms);
                    }
                }
                let _ = format!("{command:?}");
            }
            assert_eq!(Ok(count), framing);
            assert_eq!(clone.count(), count);
        }
        Err(error) => {
            // A framing error is reported as it is, unless an earlier message was already
            // invalid for another reason.
            if framing.is_ok() {
                assert_ne!(error, DecodeError::Truncated);
            }
        }
    }

    // The display list and its dump agree on whether the list is valid.
    let ops = decode_display_list(buf);
    let text = dump_display_list(buf);
    let last = text.lines().last().unwrap_or("");
    match &ops {
        Ok(ops) => {
            assert!(!last.starts_with("error "), "{text}");
            assert_eq!(Ok(text.lines().count()), framing);
            let skipped = text
                .lines()
                .filter(|line| line.starts_with("skip "))
                .count();
            assert_eq!(ops.len() + skipped, text.lines().count());
        }
        Err(error) => {
            assert!(last.starts_with(&format!("error {error:?} at ")), "{text}");
            assert_ne!(*error, DecodeError::UnknownTag);
        }
    }
    assert!(text.is_empty() || text.ends_with('\n'));

    // The same for events.
    let events = decode_events(buf);
    let text = dump_events(buf);
    let last = text.lines().last().unwrap_or("");
    match &events {
        Ok(events) => {
            assert!(!last.starts_with("error "), "{text}");
            assert_eq!(Ok(text.lines().count()), framing);
            let skipped = text
                .lines()
                .filter(|line| line.starts_with("skip "))
                .count();
            assert_eq!(events.len() + skipped, text.lines().count());
        }
        Err(error) => {
            assert!(last.starts_with(&format!("error {error:?} at ")), "{text}");
            assert_ne!(*error, DecodeError::UnknownTag);
        }
    }
    assert!(text.is_empty() || text.ends_with('\n'));

    // A framing error is the same for every decoder that gets as far as it.
    if let Err(error) = framing {
        assert!(ops.is_err() && events.is_err());
        if ops == Err(DecodeError::Truncated) {
            assert_eq!(error, DecodeError::Truncated);
        }
    }

    [commands_ok, ops.is_ok(), events.is_ok()]
}

#[test]
fn random_bytes_never_panic_a_decoder_or_a_dump() {
    let mut rng = Rng::new(0x5EED_0001);
    for _ in 0..20_000 {
        let len = rng.below(200);
        let buf: Vec<u8> = (0..len)
            .map(|_| {
                if rng.chance(3) {
                    rng.pick(&SPICE)
                } else {
                    rng.next_u32() as u8
                }
            })
            .collect();
        exercise(&buf);
    }
}

/// Random bytes rarely get past the header. These have a known tag and a `payload_len` that
/// fits, so the checks of each payload are reached.
#[test]
fn random_payloads_under_known_tags_never_panic() {
    const TAGS: [u16; 42] = [
        0x0001, 0x0002, 0x0003, 0x0004, 0x0005, 0x0006, 0x0007, 0x0008, 0x0009, 0x000A, 0x000B,
        0x000C, 0x000D, 0x000E, 0x000F, 0x0010, 0x0011, 0x0012, 0x0013, 0x0014, 0x0015, 0x0016,
        0x0017, 0x0018, 0x0019, 0x001A, 0x001B, 0x001C, 0x0101, 0x0102, 0x0103, 0x0104, 0x0105,
        0x0106, 0x0107, 0x0108, 0x0201, 0x0202, 0x0203, 0x0204, 0x0205, 0x0000,
    ];
    let mut rng = Rng::new(0x5EED_0002);
    let mut accepted = [0u32; 3];
    let mut rejected = 0u32;
    for _ in 0..20_000 {
        let mut buf = Vec::new();
        for _ in 0..1 + rng.below(3) {
            // Mostly a length some message really has.
            let payload_len = if rng.chance(4) {
                8 * rng.below(16)
            } else {
                rng.pick(&[0, 8, 16, 24, 32, 48, 64])
            };
            buf.extend_from_slice(&rng.pick(&TAGS).to_le_bytes());
            buf.extend_from_slice(&if rng.chance(8) { 1u16 } else { 0 }.to_le_bytes());
            buf.extend_from_slice(&(payload_len as u32).to_le_bytes());
            for _ in 0..payload_len / 4 {
                // Mostly zeros, small numbers and ordinary floats, so that counts, lengths,
                // enums and sizes are often plausible.
                let word = match rng.below(8) {
                    0 => rng.next_u32(),
                    1 => u32::from_le_bytes([rng.pick(&SPICE); 4]),
                    2 | 3 => rng.below(8) as u32,
                    4 => rng.f32().to_bits(),
                    _ => 0,
                };
                buf.extend_from_slice(&word.to_le_bytes());
            }
        }
        let result = exercise(&buf);
        tally(&mut accepted, result);
        rejected += u32::from(result == [false; 3]);
    }
    // The generator reaches both sides of every decoder, not only the first check.
    assert!(accepted.iter().all(|&count| count > 100), "{accepted:?}");
    assert!(rejected > 100, "{rejected}");
}

#[test]
fn damaged_valid_buffers_never_panic_a_decoder_or_a_dump() {
    let mut rng = Rng::new(0x5EED_0003);
    let mut intact = [0u32; 3];
    let mut survived = [0u32; 3];
    let mut broken = 0u32;
    for _ in 0..20_000 {
        let mut buf = random_valid_buffer(&mut rng);
        tally(&mut intact, exercise(&buf));
        mutate(&mut rng, &mut buf);
        let result = exercise(&buf);
        tally(&mut survived, result);
        broken += u32::from(result == [false; 3]);
    }
    // Every valid buffer is accepted by the decoder of its kind (and an empty one by all),
    // and the damage is neither always fatal nor always harmless.
    assert!(intact.iter().all(|&count| count > 5_000), "{intact:?}");
    assert!(survived.iter().all(|&count| count > 100), "{survived:?}");
    assert!(broken > 1_000, "{broken}");
}

#[test]
fn every_prefix_of_a_valid_buffer_is_handled() {
    let mut rng = Rng::new(0x5EED_0004);
    for _ in 0..300 {
        let buf = random_valid_buffer(&mut rng);
        for len in 0..=buf.len() {
            let accepted = exercise(&buf[..len]);
            if len % 8 != 0 {
                assert_eq!(
                    accepted, [false; 3],
                    "a cut inside a message is never valid"
                );
            }
        }
    }
}

#[test]
fn commands_round_trip_through_their_encoders() {
    let mut rng = Rng::new(0x5EED_0005);
    let mut seen = [false; 71];
    for _ in 0..5_000 {
        let commands: Vec<Owned> = (0..rng.below(6)).map(|_| Owned::random(&mut rng)).collect();
        let mut buf = Vec::new();
        for command in &commands {
            command.encode(&mut buf);
            let kind = match command {
                Owned::Resize(..) => 0,
                Owned::SetBars(..) => 1,
                Owned::Pointer(..) => 2,
                Owned::Wheel(..) => 3,
                Owned::SetTheme(..) => 4,
                Owned::Fit => 5,
                Owned::TextMetrics(..) => 6,
                Owned::Invalidate(false) => 7,
                Owned::Invalidate(true) => 8,
                Owned::UpdateBars(..) => 9,
                Owned::PrependBars(..) => 10,
                Owned::Tick(..) => 11,
                Owned::SetInterval(..) => 12,
                Owned::SetTimeZone(..) => 13,
                Owned::SetFeedState(..) => 14,
                Owned::SetSymbol(..) => 15,
                Owned::SetChartType(..) => 16,
                Owned::AddPane(..) => 17,
                Owned::RemovePane(..) => 18,
                Owned::SetPaneWeights(..) => 19,
                Owned::SetScaleMode(..) => 20,
                Owned::AddIndicator(..) => 21,
                Owned::SetIndicatorParams(..) => 22,
                Owned::RemoveSource(..) => 23,
                Owned::SetPlotStyle(..) => 24,
                Owned::AddCustomSource(..) => 25,
                Owned::SetPlotData(..) => 26,
                Owned::AddCompare(..) => 27,
                Owned::SetStyle(..) => 28,
                Owned::SetTool(..) => 29,
                Owned::AddDrawing(..) => 30,
                Owned::UpdateDrawing(..) => 31,
                Owned::RemoveDrawing(..) => 32,
                Owned::SetDrawingFlags(..) => 33,
                Owned::ReorderDrawing(..) => 34,
                Owned::Key(..) => 35,
                Owned::SetMagnet(..) => 36,
                Owned::Undo | Owned::Redo => 37,
                Owned::ImportDrawings(..) => 38,
                Owned::ExportDrawings(..) => 39,
                Owned::SetToolDefaults(..) => 40,
                Owned::SetSignalMap(..) => 42,
                Owned::SetSignals(..) => 43,
                Owned::ClearSignals(..) => 44,
                Owned::SetAlert(..) => 45,
                Owned::RemoveAlert(..) => 46,
                Owned::Detect(..) => 47,
                Owned::QueryValues(..) => 48,
                Owned::ReplayStart(..) => 49,
                Owned::ReplayStop => 50,
                Owned::ReplayPlay(..) => 51,
                Owned::ReplayPause => 52,
                Owned::ReplayStep(..) => 53,
                Owned::ReplaySeek(..) => 54,
                Owned::Advance(..) => 55,
                Owned::SetSubBars(..) => 56,
                Owned::ReplayPick(..) => 57,
                Owned::SetOrderLine(..) => 58,
                Owned::RemoveOrderLine(..) => 59,
                Owned::SetPositionLine(..) => 60,
                Owned::RemovePositionLine(..) => 61,
                Owned::SetTrades(..) => 62,
                Owned::ClearTrading(..) => 63,
                Owned::SetVisibleRange(..) => 64,
                Owned::SetPriceRange(..) => 65,
                Owned::SetPricePrecision(..) => 66,
                Owned::SetCalendar(..) => 67,
                Owned::SetPriceAxisSide(..) => 68,
                Owned::SetCrosshair(..) => 69,
                Owned::SetCrosshairMode(..) => 70,
            };
            if let Owned::AddDrawing(_, _, p) | Owned::UpdateDrawing(_, _, _, p) = command {
                if p.iter().any(|(k, _)| *k == PropKey::Levels) {
                    seen[41] = true;
                }
            }
            seen[kind] = true;
        }
        assert_eq!(buf.len() % 8, 0);
        let decoded: Vec<Owned> = decode_commands(&buf)
            .unwrap_or_else(|error| panic!("{error:?} for {commands:?}"))
            .map(Owned::of)
            .collect();
        assert_eq!(decoded, commands);
    }
    assert_eq!(seen, [true; 71], "every kind of command was tried");
}

#[test]
fn draw_operations_round_trip_through_the_builder() {
    let mut rng = Rng::new(0x5EED_0006);
    for _ in 0..5_000 {
        let ops: Vec<DrawOp> = (0..rng.below(6)).map(|_| random_op(&mut rng)).collect();
        let mut list = DisplayList::new();
        for op in &ops {
            push_op(&mut list, op);
        }
        assert_eq!(list.as_bytes().len() % 8, 0);
        assert_eq!(decode_display_list(list.as_bytes()), Ok(ops));
    }
}

#[test]
fn events_round_trip_through_the_builder() {
    let mut rng = Rng::new(0x5EED_0007);
    for _ in 0..5_000 {
        let events: Vec<Event> = (0..rng.below(6)).map(|_| random_event(&mut rng)).collect();
        let mut list = EventList::new();
        for event in &events {
            push_event(&mut list, event);
        }
        assert_eq!(list.as_bytes().len() % 8, 0);
        assert_eq!(decode_events(list.as_bytes()), Ok(events));
    }
}

/// Whatever the strings and the numbers are, an operation takes exactly one line and the line
/// starts with the word for its kind.
#[test]
fn the_dump_of_a_valid_list_has_one_line_per_operation() {
    let mut rng = Rng::new(0x5EED_0008);
    for _ in 0..2_000 {
        let ops: Vec<DrawOp> = (0..rng.below(8)).map(|_| random_op(&mut rng)).collect();
        let mut list = DisplayList::new();
        for op in &ops {
            push_op(&mut list, op);
        }
        let text = dump_display_list(list.as_bytes());
        assert_eq!(text.lines().count(), ops.len(), "{text}");
        for (line, op) in text.lines().zip(&ops) {
            let word = match op {
                DrawOp::RectBatch { .. } => "rects ",
                DrawOp::Lines { .. } => "lines ",
                DrawOp::Layer { .. } => "layer ",
                DrawOp::Text { .. } => "text ",
                DrawOp::ClipSet { .. } | DrawOp::ClipClear => "clip ",
                DrawOp::Polyline { .. } => "polyline ",
                DrawOp::Polygon { .. } => "polygon ",
                DrawOp::Path { .. } => "path ",
            };
            assert!(line.starts_with(word), "{line}");
        }
    }
}
