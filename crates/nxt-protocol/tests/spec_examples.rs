//! The byte examples of docs/reference/protocol.md, read from the document itself and
//! compared with what the encoders write. An example that drifts from the code, or code that
//! drifts from the specification, fails here.

use nxt_protocol::{
    decode_commands, decode_display_list, decode_events, encode_invalidate_text_metrics,
    encode_pointer, encode_prepend_bars, encode_resize, encode_set_bars, encode_set_feed_state,
    encode_set_interval, encode_set_symbol, encode_set_time_zone, encode_text_metrics, encode_tick,
    encode_update_bars, modifier, Align, Bar, Baseline, Cursor, Dash, DisplayList, EventList,
    FeedState, Interval, IntervalUnit, Pointer, PointerKind, PointerType, TextStyle, ZoneEntry,
};
use nxt_protocol::{
    encode_add_compare, encode_add_custom_source, encode_add_indicator, encode_add_pane,
    encode_set_chart_type, encode_set_indicator_params, encode_set_pane_weights,
    encode_set_plot_data, encode_set_plot_style, encode_set_scale_mode, encode_set_style,
    ChartType, PlotKind, PlotStyle, ScaleMode, Side, StyleKey, DEFAULT_PANE,
};
use nxt_protocol::{
    encode_set_calendar, encode_set_crosshair, encode_set_crosshair_mode,
    encode_set_price_axis_side, encode_set_price_precision, encode_set_price_range,
    encode_set_visible_range, Calendar, CrosshairMode, OrderStyle, PaneState, ScaleState,
    ORDER_FROM_SINCE,
};

use nxt_protocol::{
    drawing_flag, encode_add_drawing, encode_export_drawings, encode_import_drawings, encode_key,
    encode_redo, encode_remove_drawing, encode_reorder_drawing, encode_set_drawing_flags,
    encode_set_magnet, encode_set_tool, encode_set_tool_defaults, encode_undo,
    encode_update_drawing, Anchor, DrawingHeader, Key, Level, Magnet, PathVerb, PropKey,
    PropertyValue, RejectCode, Reorder,
};
use nxt_protocol::{
    encode_advance, encode_query_values, encode_replay_pause, encode_replay_pick,
    encode_replay_play, encode_replay_seek, encode_replay_start, encode_replay_step,
    encode_replay_stop, encode_set_sub_bars, replay_flag, ReplayMode,
};
use nxt_protocol::{
    encode_clear_signals, encode_detect, encode_remove_alert, encode_set_alert,
    encode_set_signal_map, encode_set_signals, AlertCondition, AlertFiredRef, AlertRepeat,
    AnchorRef, CandidateSpec, Direction, DirectionFilter, SignalScope, SignalSpec, TemplateSpec,
    DETECT_ALL,
};
use nxt_protocol::{
    encode_clear_trading, encode_remove_order_line, encode_remove_position_line,
    encode_set_order_line, encode_set_position_line, encode_set_trades, order_flag, position_flag,
    trading_scope, DragPhase, OrderKind, OrderLine, PositionLine, TradeMark, TradeSide,
};

const SPEC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../docs/reference/protocol.md"
));

/// The bytes of one example line: two-digit hex numbers, up to a comment that starts after
/// three or more spaces.
fn line_bytes(line: &str) -> Vec<u8> {
    let bytes = line.split("   ").next().unwrap_or("");
    bytes
        .split_whitespace()
        .map(|token| {
            assert_eq!(token.len(), 2, "not a byte: {token:?} in {line:?}");
            u8::from_str_radix(token, 16)
                .unwrap_or_else(|_| panic!("not a byte: {token:?} in {line:?}"))
        })
        .collect()
}

/// Every byte example of the specification, in document order, with the nearest heading
/// above it. A byte example is a fenced block with no language; the C declarations are
/// fenced as `c`.
fn examples() -> Vec<(String, Vec<u8>)> {
    enum At {
        Prose,
        /// Inside a byte example, with the bytes read so far.
        Bytes(Vec<u8>),
        /// Inside a fenced block of another kind.
        Other,
    }
    let mut out = Vec::new();
    let mut heading = String::new();
    let mut at = At::Prose;
    for line in SPEC.lines() {
        at = match at {
            At::Prose if line == "```" => At::Bytes(Vec::new()),
            At::Prose if line.starts_with("```") => At::Other,
            At::Prose => {
                if line.starts_with('#') {
                    heading = line.trim_start_matches('#').trim().to_owned();
                }
                At::Prose
            }
            At::Bytes(bytes) if line == "```" => {
                out.push((heading.clone(), bytes));
                At::Prose
            }
            At::Bytes(mut bytes) => {
                bytes.extend(line_bytes(line));
                At::Bytes(bytes)
            }
            At::Other if line == "```" => At::Prose,
            At::Other => At::Other,
        };
    }
    assert!(matches!(at, At::Prose), "a fenced block is not closed");
    out
}

/// The JSON of a drawing document that holds no drawing, used by the Import and Export examples.
const EMPTY_DOCUMENT: &str = r#"{"version":1,"drawings":[]}"#;

/// What the encoders write for each example, under the heading the example stands under.
fn encoded() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = Vec::new();

    let mut resize = Vec::new();
    encode_resize(&mut resize, 800.0, 400.0, 2.0);
    out.push(("`0x0001` Resize", resize));

    let bars = [
        Bar {
            time_ms: 1_767_225_600_000,
            open: 100.0,
            high: 110.5,
            low: 99.5,
            close: 105.25,
            volume: 1200.0,
        },
        Bar {
            time_ms: 1_767_225_660_000,
            open: 105.25,
            high: 106.0,
            low: 104.0,
            close: 104.5,
            volume: 800.0,
        },
    ];
    let mut set_bars = Vec::new();
    encode_set_bars(&mut set_bars, 2, 60_000, &bars);
    out.push(("`0x0002` SetBars", set_bars));

    let mut update = Vec::new();
    encode_update_bars(
        &mut update,
        &[Bar {
            close: 104.75,
            volume: 950.0,
            ..bars[1]
        }],
    );
    out.push(("`0x0003` UpdateBars", update));

    let mut pointer = Vec::new();
    encode_pointer(
        &mut pointer,
        &Pointer {
            kind: PointerKind::Up,
            pointer_id: 7,
            x: 120.5,
            y: 80.0,
            buttons: 4,
            modifiers: modifier::SHIFT | modifier::META,
            pointer_type: PointerType::Pen,
        },
    );
    out.push(("`0x0004` Pointer", pointer));

    let mut metrics = Vec::new();
    encode_text_metrics(&mut metrics, 0, 11.0, 52.5, "46925.65");
    out.push(("`0x0008` TextMetrics", metrics));

    let mut invalidate = Vec::new();
    encode_invalidate_text_metrics(&mut invalidate);
    out.push(("`0x0009` Invalidate", invalidate));

    let mut prepend = Vec::new();
    encode_prepend_bars(
        &mut prepend,
        true,
        &[Bar {
            time_ms: 1_767_225_540_000,
            open: 99.0,
            high: 100.5,
            low: 98.5,
            close: 100.0,
            volume: 640.0,
        }],
    );
    out.push(("`0x000A` PrependBars", prepend));

    let mut tick = Vec::new();
    encode_tick(&mut tick, 1_767_225_665_250, 104.8, 0.25);
    out.push(("`0x000B` Tick", tick));

    let mut interval = Vec::new();
    encode_set_interval(
        &mut interval,
        Interval {
            unit: IntervalUnit::Minute,
            count: 15,
        },
    );
    out.push(("`0x000C` SetInterval", interval));

    let mut zone = Vec::new();
    encode_set_time_zone(
        &mut zone,
        &[
            ZoneEntry {
                from_ms: 1_761_440_400_000,
                offset_seconds: 3600,
            },
            ZoneEntry {
                from_ms: 1_774_746_000_000,
                offset_seconds: 7200,
            },
        ],
    );
    out.push(("`0x000D` SetTimeZone", zone));

    let mut feed = Vec::new();
    encode_set_feed_state(&mut feed, FeedState::Reconnecting);
    out.push(("`0x000E` SetFeedState", feed));

    let mut symbol = Vec::new();
    encode_set_symbol(&mut symbol, 2, 0, "BTCUSDT", "Bitcoin / TetherUS");
    out.push(("`0x000F` SetSymbol", symbol));

    let mut chart_type = Vec::new();
    encode_set_chart_type(&mut chart_type, ChartType::HeikinAshi);
    out.push(("`0x0010` SetChartType", chart_type));

    let mut renko = Vec::new();
    nxt_protocol::encode_set_chart_type_params(
        &mut renko,
        ChartType::Renko,
        nxt_protocol::ChartParams {
            value: 0.5,
            flags: nxt_protocol::RENKO_WICKS,
            ..nxt_protocol::ChartParams::NONE
        },
    );
    out.push(("`0x0010` SetChartType", renko));

    let mut add_pane = Vec::new();
    encode_add_pane(&mut add_pane, 1, 1.0);
    out.push(("`0x0011` AddPane", add_pane));

    let mut weights = Vec::new();
    encode_set_pane_weights(&mut weights, &[(0, 3.0), (1, 1.0)]);
    out.push(("`0x0013` SetPaneWeights", weights));

    let mut scale_mode = Vec::new();
    encode_set_scale_mode(&mut scale_mode, 0, Side::Right, ScaleMode::Log);
    out.push(("`0x0014` SetScaleMode", scale_mode));

    let mut indicator = Vec::new();
    encode_add_indicator(&mut indicator, 7, 14, DEFAULT_PANE, Side::Right, &[14.0]);
    out.push(("`0x0015` AddIndicator", indicator));

    let mut params = Vec::new();
    encode_set_indicator_params(&mut params, 7, &[21.0]);
    out.push(("`0x0016` SetIndicatorParams", params));

    let mut plot_style = Vec::new();
    let style = PlotStyle {
        rgba: 0xF59E_0BFF,
        width: 2.0,
        dash: Dash::Dashed,
        hidden: false,
    };
    encode_set_plot_style(&mut plot_style, 7, 0, &style);
    out.push(("`0x0018` SetPlotStyle", plot_style));

    let mut custom = Vec::new();
    encode_add_custom_source(
        &mut custom,
        8,
        0,
        Side::Right,
        &[(PlotKind::Line, 0x3B82_F6FF)],
        "my-ma",
    );
    out.push(("`0x0019` AddCustomSource", custom));

    let mut plot_data = Vec::new();
    encode_set_plot_data(&mut plot_data, 8, 0, 0, &[105.25, f64::NAN]);
    out.push(("`0x001A` SetPlotData", plot_data));

    let mut compare = Vec::new();
    let eth = Bar {
        time_ms: 1_767_225_600_000,
        open: 2904.0,
        high: 2928.0,
        low: 2896.0,
        close: 2920.0,
        volume: 100.0,
    };
    encode_add_compare(&mut compare, 9, 0xA855_F7FF, 60_000, &[eth], "ETHUSDT");
    out.push(("`0x001B` AddCompare", compare));

    let mut set_style = Vec::new();
    encode_set_style(&mut set_style, StyleKey::Up, 0x22C5_5EFF);
    out.push(("`0x001C` SetStyle", set_style));

    let mut query = Vec::new();
    encode_query_values(&mut query, 4, 2, 100, 50);
    out.push(("`0x001D` QueryValues", query));

    let trend_header = DrawingHeader {
        id: 7,
        tool: 10,
        pane: 0,
        flags: 0,
        z: 0,
    };
    let trend_anchors = [
        Anchor {
            time_ms: 1_767_225_600_000,
            price: 100.0,
        },
        Anchor {
            time_ms: 1_767_229_200_000,
            price: 110.5,
        },
    ];
    let blue = [(PropKey::LineColor, PropertyValue::Color(0x3B82_F6FF))];

    let mut set_tool = Vec::new();
    encode_set_tool(&mut set_tool, 10, true);
    out.push(("`0x0020` SetTool", set_tool));

    let mut add_drawing = Vec::new();
    encode_add_drawing(&mut add_drawing, &trend_header, &trend_anchors, &blue);
    out.push(("`0x0021` AddDrawing", add_drawing));

    let levels = [
        Level {
            ratio: 0.0,
            rgba: 0x787B_86FF,
            visible: true,
            label: None,
        },
        Level {
            ratio: 0.618,
            rgba: 0xF59E_0BFF,
            visible: true,
            label: Some("golden"),
        },
    ];
    let mut add_fib = Vec::new();
    encode_add_drawing(
        &mut add_fib,
        &DrawingHeader {
            id: 8,
            tool: 70,
            ..trend_header
        },
        &trend_anchors,
        &[(PropKey::Levels, PropertyValue::Levels(&levels))],
    );
    out.push(("`0x0021` AddDrawing", add_fib));

    let mut update_drawing = Vec::new();
    encode_update_drawing(
        &mut update_drawing,
        7,
        DEFAULT_PANE,
        &[],
        &[(PropKey::LineWidth, PropertyValue::Number(2.0))],
    );
    out.push(("`0x0022` UpdateDrawing", update_drawing));

    let mut remove_drawing = Vec::new();
    encode_remove_drawing(&mut remove_drawing, 7);
    out.push(("`0x0023` RemoveDrawing", remove_drawing));

    let mut set_flags = Vec::new();
    encode_set_drawing_flags(
        &mut set_flags,
        7,
        drawing_flag::LOCKED | drawing_flag::HIDDEN,
        drawing_flag::LOCKED,
    );
    out.push(("`0x0024` SetDrawingFlags", set_flags));

    let mut reorder = Vec::new();
    encode_reorder_drawing(&mut reorder, 7, Reorder::Front);
    out.push(("`0x0025` ReorderDrawing", reorder));

    let mut key = Vec::new();
    encode_key(&mut key, Key::Delete, 0);
    out.push(("`0x0026` Key", key));

    let mut magnet = Vec::new();
    encode_set_magnet(&mut magnet, Magnet::Weak);
    out.push(("`0x0027` SetMagnet", magnet));

    let mut undo = Vec::new();
    encode_undo(&mut undo);
    out.push(("`0x0028` Undo", undo));

    let mut redo = Vec::new();
    encode_redo(&mut redo);
    out.push(("`0x0029` Redo", redo));

    let mut import = Vec::new();
    encode_import_drawings(&mut import, true, EMPTY_DOCUMENT);
    out.push(("`0x002A` ImportDrawings", import));

    let mut export = Vec::new();
    encode_export_drawings(&mut export, 1);
    out.push(("`0x002B` ExportDrawings", export));

    let mut defaults = Vec::new();
    encode_set_tool_defaults(
        &mut defaults,
        13,
        &[
            (PropKey::LineColor, PropertyValue::Color(0xF59E_0BFF)),
            (PropKey::LineDash, PropertyValue::Integer(1)),
        ],
    );
    out.push(("`0x002C` SetToolDefaults", defaults));

    let mut map = Vec::new();
    let point = |time_point| AnchorRef {
        time_point,
        price_source: time_point,
        offset: 0,
    };
    encode_set_signal_map(
        &mut map,
        "breakout",
        &[TemplateSpec {
            tool: 10,
            flags: 0,
            direction: DirectionFilter::Any,
            anchors: &[point(0), point(1)],
            properties: &[(PropKey::LineColor, PropertyValue::Color(0xF59E_0BFF))],
        }],
    );
    out.push(("`0x0030` SetSignalMap", map));

    let mut signals = Vec::new();
    encode_set_signals(
        &mut signals,
        false,
        &[SignalSpec {
            id: 1,
            kind: "breakout",
            direction: Direction::Long,
            points: &[
                Anchor {
                    time_ms: 1_767_225_600_000,
                    price: 100.0,
                },
                Anchor {
                    time_ms: 1_767_229_200_000,
                    price: 102.0,
                },
            ],
            entry: Some(101.5),
            stop: Some(99.0),
            targets: &[105.0],
            label: "B1",
        }],
    );
    out.push(("`0x0031` SetSignals", signals));

    let mut clear = Vec::new();
    encode_clear_signals(&mut clear, SignalScope::Kind("breakout"));
    out.push(("`0x0032` ClearSignals", clear));

    let mut set_alert = Vec::new();
    encode_set_alert(
        &mut set_alert,
        3,
        9,
        0,
        AlertCondition::CrossingUp,
        AlertRepeat::Once,
        "",
    );
    out.push(("`0x0033` SetAlert", set_alert));

    let mut remove_alert = Vec::new();
    encode_remove_alert(&mut remove_alert, 3);
    out.push(("`0x0034` RemoveAlert", remove_alert));

    let mut detect = Vec::new();
    encode_detect(
        &mut detect,
        5,
        DETECT_ALL,
        1_767_225_600_000,
        1_767_312_000_000,
        0.5,
    );
    out.push(("`0x0035` Detect", detect));

    let mut b = Vec::new();
    encode_replay_start(&mut b, 1_767_225_600_000, 60_000);
    out.push(("`0x0040` ReplayStart", b));
    let mut b = Vec::new();
    encode_replay_stop(&mut b);
    out.push(("`0x0041` ReplayStop", b));
    let mut b = Vec::new();
    encode_replay_play(&mut b, 10.0);
    out.push(("`0x0042` ReplayPlay", b));
    let mut b = Vec::new();
    encode_replay_pause(&mut b);
    out.push(("`0x0043` ReplayPause", b));
    let mut b = Vec::new();
    encode_replay_step(&mut b, -1);
    out.push(("`0x0044` ReplayStep", b));
    let mut b = Vec::new();
    encode_replay_seek(&mut b, 1_767_229_200_000);
    out.push(("`0x0045` ReplaySeek", b));
    let mut b = Vec::new();
    encode_advance(&mut b, 16.5);
    out.push(("`0x0046` Advance", b));
    let mut b = Vec::new();
    encode_set_sub_bars(
        &mut b,
        60_000,
        &[Bar {
            time_ms: 1_767_225_600_000,
            open: 100.0,
            high: 101.0,
            low: 99.5,
            close: 100.5,
            volume: 12.0,
        }],
    );
    out.push(("`0x0047` SetSubBars", b));
    let mut b = Vec::new();
    encode_replay_pick(&mut b, true);
    out.push(("`0x0048` ReplayPick", b));

    let mut b = Vec::new();
    encode_set_order_line(
        &mut b,
        &OrderLine {
            id: 1,
            side: TradeSide::Buy,
            kind: OrderKind::Limit,
            flags: order_flag::DRAGGABLE | order_flag::CANCELLABLE,
            price: 100.5,
            price2: None,
            since_ms: i64::MIN,
            qty: "0.5",
            label: "Buy",
            style: None,
        },
    );
    out.push(("`0x0050` SetOrderLine", b));
    let mut styled = Vec::new();
    encode_set_order_line(
        &mut styled,
        &OrderLine {
            id: 2,
            side: TradeSide::Sell,
            kind: OrderKind::TakeProfit,
            flags: 3,
            price: 105.0,
            price2: None,
            since_ms: 1_767_225_600_000,
            qty: "0.5",
            label: "TP",
            style: Some(OrderStyle {
                line_rgba: 0x26A6_9AFF,
                body_rgba: 0x1E22_2DFF,
                text_rgba: 0xFFFF_FFFF,
                dash: 2,
                line_width: 2.0,
                flags: ORDER_FROM_SINCE,
            }),
        },
    );
    out.push(("`0x0050` SetOrderLine", styled));
    let mut b = Vec::new();
    encode_remove_order_line(&mut b, 1);
    out.push(("`0x0051` RemoveOrderLine", b));
    let mut b = Vec::new();
    encode_set_position_line(
        &mut b,
        &PositionLine {
            id: 1,
            side: TradeSide::Sell,
            flags: position_flag::STOP_DRAGGABLE
                | position_flag::TARGET_DRAGGABLE
                | position_flag::CLOSABLE,
            pnl_sign: -1,
            price: 100.0,
            stop: Some(102.0),
            target: Some(95.0),
            since_ms: 1_767_225_600_000,
            qty: "2",
            pnl: "-1.50",
        },
    );
    out.push(("`0x0052` SetPositionLine", b));
    let mut b = Vec::new();
    encode_remove_position_line(&mut b, 1);
    out.push(("`0x0053` RemovePositionLine", b));
    let mut b = Vec::new();
    encode_set_trades(
        &mut b,
        false,
        &[TradeMark {
            entry_ms: 1_767_225_600_000,
            entry_price: 100.0,
            exit: Some((1_767_229_200_000, 104.5)),
            side: TradeSide::Buy,
            result: 1,
            label: "#1",
        }],
    );
    out.push(("`0x0054` SetTrades", b));
    let mut b = Vec::new();
    encode_clear_trading(&mut b, trading_scope::ALL);
    out.push(("`0x0055` ClearTrading", b));

    let mut view = Vec::new();
    encode_set_visible_range(&mut view, 1_767_225_600_000, 1_767_312_000_000);
    out.push(("`0x0080` SetVisibleRange", view));
    let mut view = Vec::new();
    encode_set_price_range(&mut view, 0, Side::Right, Some((95.0, 110.0)));
    out.push(("`0x0081` SetPriceRange", view));
    let mut view = Vec::new();
    encode_set_price_precision(&mut view, 4);
    out.push(("`0x0082` SetPricePrecision", view));
    let mut view = Vec::new();
    encode_set_calendar(&mut view, Calendar::Jalali);
    out.push(("`0x0083` SetCalendar", view));
    let mut view = Vec::new();
    encode_set_price_axis_side(&mut view, Side::Left);
    out.push(("`0x0084` SetPriceAxisSide", view));
    let mut view = Vec::new();
    encode_set_crosshair(&mut view, Some((1_767_225_600_000, 100.5)));
    out.push(("`0x0085` SetCrosshair", view));
    let mut view = Vec::new();
    encode_set_crosshair_mode(&mut view, CrosshairMode::Magnet);
    out.push(("`0x0086` SetCrosshairMode", view));

    let mut list = DisplayList::new();
    list.rect_batch(0x1122_3344, &[[1.0, 2.0, 3.0, 4.0]]);
    out.push(("`0x0101` RectBatch", list.as_bytes().to_vec()));

    list.clear();
    list.lines(0x3341_55FF, 1.0, Dash::Dashed, &[[0.0, 10.5, 740.0, 10.5]]);
    out.push(("`0x0102` Lines", list.as_bytes().to_vec()));

    list.clear();
    list.layer(0, false);
    list.layer(1, false);
    list.layer(2, true);
    out.push(("`0x0103` Layer", list.as_bytes().to_vec()));

    list.clear();
    let style = TextStyle {
        rgba: 0xE2E8_F0FF,
        font: 0,
        size: 11.0,
        align: Align::Right,
        baseline: Baseline::Middle,
    };
    list.text(style, 792.0, 123.5, "09:30");
    out.push(("`0x0104` Text", list.as_bytes().to_vec()));

    list.clear();
    list.polyline(0xF59E_0BFF, 1.5, Dash::Dotted, &[[0.0, 10.0], [5.0, 12.5]]);
    out.push(("`0x0107` Polyline", list.as_bytes().to_vec()));

    list.clear();
    list.polygon(0x3B82_F633, &[[0.0, 0.0], [5.0, 0.0], [5.0, 5.0]]);
    out.push(("`0x0108` Polygon", list.as_bytes().to_vec()));

    list.clear();
    list.path(
        0x3B82_F633,
        0x3B82_F6FF,
        1.5,
        Dash::Dashed,
        &[PathVerb::Move, PathVerb::Quad, PathVerb::Close],
        &[[0.0, 0.0], [5.0, 10.0], [10.0, 0.0]],
    );
    out.push(("`0x0109` Path", list.as_bytes().to_vec()));

    let mut events = EventList::new();
    events.measure_text(0, 11.0, "46925.65");
    out.push(("`0x0201` MeasureText", events.as_bytes().to_vec()));

    events.clear();
    events.cursor(Cursor::Crosshair);
    out.push(("`0x0202` Cursor", events.as_bytes().to_vec()));

    events.clear();
    events.need_history(1_767_225_600_000, 300);
    out.push(("`0x0203` NeedHistory", events.as_bytes().to_vec()));

    events.clear();
    events.range_changed(1_767_225_600_000, 1_767_231_540_000, 0, 99);
    out.push(("`0x0204` RangeChanged", events.as_bytes().to_vec()));

    events.clear();
    events.source_error(7, 4, "length out of range");
    out.push(("`0x0205` SourceError", events.as_bytes().to_vec()));

    events.clear();
    events.crosshair(1_767_225_660_000, 1, 0);
    out.push(("`0x0206` Crosshair", events.as_bytes().to_vec()));

    events.clear();
    events.values(4, 2, 100, 2, 2, [101.5, 102.25, 99.0, f64::NAN].into_iter());
    out.push(("`0x0207` Values", events.as_bytes().to_vec()));

    let horizontal = DrawingHeader {
        id: 9,
        tool: 13,
        pane: 0,
        flags: 0,
        z: 1,
    };
    let orange = [(PropKey::LineColor, PropertyValue::Color(0xF59E_0BFF))];
    events.clear();
    events.drawing(
        false,
        &horizontal,
        &[Anchor {
            time_ms: 1_767_225_600_000,
            price: 105.25,
        }],
        &orange,
    );
    out.push(("`0x0210` DrawingCreated", events.as_bytes().to_vec()));

    events.clear();
    events.drawing(
        true,
        &DrawingHeader {
            flags: drawing_flag::LOCKED,
            ..horizontal
        },
        &[Anchor {
            time_ms: 1_767_225_600_000,
            price: 106.0,
        }],
        &orange,
    );
    out.push(("`0x0211` DrawingChanged", events.as_bytes().to_vec()));

    events.clear();
    events.drawing_removed(7);
    out.push(("`0x0212` DrawingRemoved", events.as_bytes().to_vec()));

    events.clear();
    events.selection_changed(7);
    out.push(("`0x0213` SelectionChanged", events.as_bytes().to_vec()));

    events.clear();
    events.tool_changed(10, false);
    out.push(("`0x0214` ToolChanged", events.as_bytes().to_vec()));

    events.clear();
    events.exported(1, EMPTY_DOCUMENT);
    out.push(("`0x0215` Exported", events.as_bytes().to_vec()));

    events.clear();
    events.drawing_rejected(12, RejectCode::UnknownTool);
    out.push(("`0x0216` DrawingRejected", events.as_bytes().to_vec()));

    events.clear();
    events.alert_fired(&AlertFiredRef {
        alert_id: 3,
        drawing_id: 9,
        time_ms: 1_767_229_200_000,
        price: 105.5,
        line_price: 105.25,
        direction: AlertCondition::CrossingUp,
        label: "",
        replayed: false,
    });
    out.push(("`0x0220` AlertFired", events.as_bytes().to_vec()));

    events.clear();
    events.detected(
        5,
        &[CandidateSpec {
            score: 0.75,
            kind: 16,
            pivots: &[1_767_225_600_000, 1_767_229_200_000],
            label: "resistance",
            tool: 13,
            pane: 0,
            anchors: &[Anchor {
                time_ms: 1_767_225_600_000,
                price: 105.25,
            }],
            properties: &[],
        }],
    );
    out.push(("`0x0221` Detected", events.as_bytes().to_vec()));

    events.clear();
    events.signal_clicked(1);
    out.push(("`0x0222` SignalClicked", events.as_bytes().to_vec()));

    events.clear();
    events.replay_state(
        ReplayMode::Paused,
        replay_flag::SUB_BARS,
        1_767_225_600_000,
        10.0,
        499,
    );
    out.push(("`0x0230` ReplayState", events.as_bytes().to_vec()));

    events.clear();
    events.need_sub_bars(1_767_225_600_000, 1_767_229_200_000, 60_000);
    out.push(("`0x0231` NeedSubBars", events.as_bytes().to_vec()));

    events.clear();
    events.order_line_dragged(1, 0, 101.25, DragPhase::Done);
    out.push(("`0x0240` OrderLineDragged", events.as_bytes().to_vec()));
    events.clear();
    events.order_cancel_clicked(1);
    out.push(("`0x0241` OrderCancelClicked", events.as_bytes().to_vec()));
    events.clear();
    events.position_close_clicked(1);
    out.push(("`0x0242` PositionCloseClicked", events.as_bytes().to_vec()));
    events.clear();
    events.position_level_dragged(1, 0, 102.5, DragPhase::Moving);
    out.push(("`0x0243` PositionLevelDragged", events.as_bytes().to_vec()));
    events.clear();
    events.trade_clicked(0);
    out.push(("`0x0244` TradeClicked", events.as_bytes().to_vec()));
    events.clear();
    let auto = ScaleState {
        mode: ScaleMode::Normal,
        auto: true,
        from: 0.0,
        to: 0.0,
    };
    events.panes_changed(&[
        PaneState {
            pane_id: 0,
            weight: 3.0,
            scales: [auto, auto],
        },
        PaneState {
            pane_id: 1,
            weight: 1.0,
            scales: [
                ScaleState {
                    auto: false,
                    from: 20.0,
                    to: 80.0,
                    ..auto
                },
                auto,
            ],
        },
    ]);
    out.push(("`0x0250` PanesChanged", events.as_bytes().to_vec()));

    out
}

#[test]
fn every_byte_example_of_the_specification_is_what_the_encoders_write() {
    let examples = examples();
    let encoded = encoded();
    let headings: Vec<&str> = examples
        .iter()
        .map(|(heading, _)| heading.as_str())
        .collect();
    let expected: Vec<&str> = encoded.iter().map(|(heading, _)| *heading).collect();
    assert_eq!(headings, expected, "the examples and their order");
    for ((heading, example), (_, bytes)) in examples.iter().zip(&encoded) {
        assert_eq!(example, bytes, "the example under {heading}");
    }
}

#[test]
fn every_byte_example_of_the_specification_decodes() {
    for (heading, bytes) in examples() {
        assert_eq!(bytes.len() % 8, 0, "{heading}");
        let accepted = match &heading[1..5] {
            "0x00" => decode_commands(&bytes).map(Iterator::count),
            "0x01" => decode_display_list(&bytes).map(|ops| ops.len()),
            "0x02" => decode_events(&bytes).map(|events| events.len()),
            other => panic!("an example under a heading that is no message: {other}"),
        };
        let messages = if heading.ends_with("Layer") { 3 } else { 1 };
        assert_eq!(accepted, Ok(messages), "{heading}");
    }
}

/// The TextMetrics example answers the MeasureText example: same font, size and string.
#[test]
fn the_text_metrics_example_answers_the_measure_text_example() {
    let examples = examples();
    let bytes_of = |name: &str| {
        let found = examples.iter().find(|(heading, _)| heading.ends_with(name));
        &found.unwrap_or_else(|| panic!("no example for {name}")).1
    };
    let metrics = bytes_of("TextMetrics");
    let measure = bytes_of("MeasureText");
    // font and size are the first two fields of both payloads.
    assert_eq!(metrics[8..16], measure[8..16]);
    // The string is the last 8 bytes of both, and byte_len is 8 in both.
    assert_eq!(metrics[24..], measure[24..]);
    assert_eq!(metrics[20..24], measure[16..20]);
}

#[test]
fn the_most_bars_one_set_bars_can_hold_is_what_the_specification_says() {
    let most = (nxt_protocol::MAX_INPUT_LEN as usize - 8 - 16) / 48;
    assert_eq!(most, 349_524);
    assert!(SPEC.contains("at most 349,524 bars"));
}
