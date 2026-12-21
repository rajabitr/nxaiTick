//! The cases of the suite: command scripts, one or more for each command family. Each case
//! starts from a new engine. Recording a case (see `runner::record`) adds what the core
//! did at each step.

use crate::runner::Action;
use nxt_protocol::*;

/// A case before it is recorded.
pub struct Case {
    /// File name without its extension; unique.
    pub name: &'static str,
    /// The command family it covers.
    pub family: &'static str,
    pub description: &'static str,
    /// Cargo features of the core the case needs: a core built without one of them skips
    /// the case.
    pub features: &'static [&'static str],
    pub script: fn() -> Vec<Action>,
}

/// Every case, in the order of the index.
pub fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "data-bars",
            family: "data",
            description: "SetSymbol, SetBars, UpdateBars, Tick, PrependBars, SetFeedState; NeedHistory and RangeChanged",
            features: &[],
            script: data_bars,
        },
        Case {
            name: "data-interval-zone",
            family: "data",
            description: "SetInterval to 5 minutes and back, SetTimeZone, a session start, live data on the resampled bars",
            features: &[],
            script: data_interval_zone,
        },
        Case {
            name: "scales",
            family: "scales",
            description: "Every scale mode on both sides, wheel zoom and pan, Fit, Resize at ratio 2, SetTheme, Invalidate",
            features: &[],
            script: scales,
        },
        Case {
            name: "panes",
            family: "panes",
            description: "AddPane, an indicator in it, SetPaneWeights, a separator dragged by pointer, RemovePane",
            features: &[],
            script: panes,
        },
        Case {
            name: "chart-types",
            family: "chart types",
            description: "Every chart type 0 to 13, the derived ones with each parameter mode, with the crosshair",
            features: &[],
            script: chart_types,
        },
        Case {
            name: "indicators",
            family: "indicators",
            description: "AddIndicator, SetIndicatorParams, SetPlotStyle, AddCustomSource and SetPlotData, AddCompare, SetStyle, RemoveSource",
            features: &[],
            script: indicators,
        },
        Case {
            name: "drawings-commands",
            family: "drawings",
            description: "AddDrawing, UpdateDrawing, SetDrawingFlags, ReorderDrawing, RemoveDrawing, SetToolDefaults, ExportDrawings, ImportDrawings, Undo, Redo",
            features: &[],
            script: drawings_commands,
        },
        Case {
            name: "drawings-pointer",
            family: "drawings",
            description: "SetTool and drawings placed by pointer, a handle drag, SetMagnet, Key",
            features: &[],
            script: drawings_pointer,
        },
        Case {
            name: "signals",
            family: "signals",
            description: "SetSignalMap, SetSignals, a click on a signal, merge, ClearSignals",
            features: &[],
            script: signals,
        },
        Case {
            name: "alerts",
            family: "alerts",
            description: "SetAlert on lines, ticks that cross them (AlertFired), RemoveAlert",
            features: &[],
            script: alerts,
        },
        Case {
            name: "detect",
            family: "alerts",
            description: "Detect over a range of bars (Detected)",
            features: &["detect"],
            script: detect,
        },
        Case {
            name: "replay",
            family: "replay",
            description: "ReplayStart, ReplayStep, ReplaySeek, ReplayPlay with Advance, ReplayPause, SetSubBars, ReplayPick, ReplayStop",
            features: &["replay"],
            script: replay,
        },
        Case {
            name: "trading",
            family: "trading overlay",
            description: "SetOrderLine, SetPositionLine, SetTrades, a level dragged, ClearTrading, removals",
            features: &[],
            script: trading,
        },
        Case {
            name: "values",
            family: "values",
            description: "QueryValues on the main series and an indicator (Values), the crosshair by pointer (Crosshair)",
            features: &[],
            script: values,
        },
        Case {
            name: "crosshair-mode",
            family: "values",
            description: "SetCrosshairMode: the magnet and the hidden crosshair with a pointer over the chart",
            features: &[],
            script: crosshair_mode,
        },
        Case {
            name: "refused",
            family: "errors",
            description: "Whole-buffer validation: a buffer with a bad message changes nothing; Truncated, UnknownTag, BadPayload",
            features: &[],
            script: refused,
        },
    ]
}

/// 2027-01-01 00:00 UTC.
const START: i64 = 1_798_761_600_000;
const MINUTE: i64 = 60_000;

/// Builds the actions of a case.
#[derive(Default)]
struct Script {
    actions: Vec<Action>,
}

impl Script {
    /// Commands that must be accepted, written by `write`.
    fn send(&mut self, write: impl FnOnce(&mut Vec<u8>)) -> &mut Self {
        let mut commands = Vec::new();
        write(&mut commands);
        self.actions.push(Action::Submit(commands));
        self
    }

    /// Commands that must be refused with `status`.
    fn refuse(&mut self, status: Status, write: impl FnOnce(&mut Vec<u8>)) -> &mut Self {
        let mut commands = Vec::new();
        write(&mut commands);
        self.actions.push(Action::Refused(commands, status as u32));
        self
    }

    fn frame(&mut self) -> &mut Self {
        self.actions.push(Action::Frame);
        self
    }

    /// Commands and then a frame.
    fn step(&mut self, write: impl FnOnce(&mut Vec<u8>)) -> &mut Self {
        self.send(write).frame()
    }

    fn pointer(&mut self, kind: PointerKind, x: f32, y: f32) -> &mut Self {
        self.send(|b| pointer(b, kind, x, y))
    }

    fn done(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }
}

/// What is on screen after `actions`, played on the engine of this process: the draw
/// operations of each layer as last painted, with their layer. For a script that needs to
/// know where something is drawn.
fn last_frame(actions: &[Action]) -> Vec<(u32, DrawOp)> {
    let mut core = crate::runner::InProcess::new();
    let steps = crate::runner::record(&mut core, actions).expect("the script so far records");
    let mut layers: [Vec<DrawOp>; 3] = Default::default();
    for step in &steps {
        let crate::format::Step::Render { display, .. } = step else {
            continue;
        };
        let mut current: Option<usize> = None;
        for op in decode_display_list(display).expect("a frame decodes") {
            match op {
                DrawOp::Layer { layer, repaint } => {
                    current = repaint.then_some(layer as usize);
                    if let Some(layer) = current {
                        layers[layer].clear();
                    }
                }
                op => {
                    if let Some(layer) = current {
                        layers[layer].push(op);
                    }
                }
            }
        }
    }
    layers
        .into_iter()
        .enumerate()
        .flat_map(|(layer, ops)| ops.into_iter().map(move |op| (layer as u32, op)))
        .collect()
}

fn pointer(out: &mut Vec<u8>, kind: PointerKind, x: f32, y: f32) {
    let buttons = u32::from(matches!(kind, PointerKind::Down | PointerKind::Move));
    encode_pointer(
        out,
        &Pointer {
            kind,
            pointer_id: 1,
            x,
            y,
            buttons,
            modifiers: 0,
            pointer_type: PointerType::Mouse,
        },
    );
}

/// A hover: the pointer moves with no button down.
fn hover(out: &mut Vec<u8>, x: f32, y: f32) {
    encode_pointer(
        out,
        &Pointer {
            kind: PointerKind::Move,
            pointer_id: 1,
            x,
            y,
            buttons: 0,
            modifiers: 0,
            pointer_type: PointerType::Mouse,
        },
    );
}

/// A small generator (SplitMix64), the same everywhere.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> i64 {
        (self.next() % n) as i64
    }
}

/// `count` bars of a random walk from `first`, `interval` apart, around 250.00 with two
/// decimals. Computed in integer cents.
fn walk(seed: u64, first: i64, count: usize, interval: i64) -> Vec<Bar> {
    let mut rng = Rng(seed);
    let mut close: i64 = 25_000;
    (0..count)
        .map(|i| {
            let open = close;
            close = (open + rng.below(161) - 80).max(1_000);
            let high = open.max(close) + rng.below(40);
            let low = open.min(close) - rng.below(40);
            Bar {
                time_ms: first + i as i64 * interval,
                open: open as f64 / 100.0,
                high: high as f64 / 100.0,
                low: low as f64 / 100.0,
                close: close as f64 / 100.0,
                volume: (100 + rng.below(900)) as f64,
            }
        })
        .collect()
}

/// The bars most cases use: 160 one-minute bars.
fn minute_bars() -> Vec<Bar> {
    walk(7, START, 160, MINUTE)
}

/// A new chart of 640 × 360 at ratio 1 with `bars`, painted once.
fn chart(script: &mut Script, bars: &[Bar]) {
    script.step(|b| {
        encode_resize(b, 640.0, 360.0, 1.0);
        encode_set_symbol(b, 2, 0, "TEST", "Conformance");
        encode_set_bars(b, 2, MINUTE, bars);
    });
}

fn data_bars() -> Vec<Action> {
    let mut s = Script::default();
    let bars = walk(11, START + 200 * MINUTE, 160, MINUTE);
    chart(&mut s, &bars);
    let last = *bars.last().expect("bars");
    s.step(|b| {
        let mut changed = last;
        changed.close += 0.5;
        changed.high = changed.high.max(changed.close);
        let next = Bar {
            time_ms: last.time_ms + MINUTE,
            open: changed.close,
            high: changed.close + 0.4,
            low: changed.close - 0.3,
            close: changed.close + 0.1,
            volume: 321.0,
        };
        encode_update_bars(b, &[changed, next]);
    });
    s.step(|b| {
        encode_tick(b, last.time_ms + MINUTE + 20_000, last.close + 0.9, 2.0);
        encode_tick(b, last.time_ms + 2 * MINUTE + 1_000, last.close - 0.7, 1.5);
    });
    // Panned to the oldest bars: the core asks for history.
    s.step(|b| encode_wheel(b, 320.0, 180.0, -2_000.0, 0.0, 0));
    let older = walk(12, START, 200, MINUTE);
    s.step(|b| encode_prepend_bars(b, true, &older));
    s.step(|b| encode_set_feed_state(b, FeedState::Reconnecting));
    s.step(|b| {
        encode_set_feed_state(b, FeedState::Live);
        encode_set_symbol(b, PRICE_PRECISION_AUTO, 0, "OTHER", "");
        encode_set_bars(
            b,
            PRICE_PRECISION_AUTO,
            MINUTE,
            &walk(13, START, 90, MINUTE),
        );
    });
    s.done()
}

fn data_interval_zone() -> Vec<Action> {
    let mut s = Script::default();
    let bars = walk(21, START, 600, MINUTE);
    chart(&mut s, &bars);
    s.step(|b| {
        encode_set_interval(
            b,
            Interval {
                unit: IntervalUnit::Minute,
                count: 5,
            },
        )
    });
    s.step(|b| {
        encode_set_time_zone(
            b,
            &[ZoneEntry {
                from_ms: 0,
                offset_seconds: 12_600,
            }],
        )
    });
    s.step(|b| encode_set_symbol(b, 2, 9 * 3_600, "TEST", ""));
    let last = bars.last().expect("bars").time_ms;
    s.step(|b| {
        for k in 1..=12 {
            encode_tick(b, last + k * 50_000, 250.0 + k as f64 * 0.25, 1.0);
        }
    });
    s.step(|b| {
        encode_set_interval(
            b,
            Interval {
                unit: IntervalUnit::Minute,
                count: 1,
            },
        )
    });
    s.done()
}

fn scales() -> Vec<Action> {
    let mut s = Script::default();
    let bars = minute_bars();
    chart(&mut s, &bars);
    for mode in [
        ScaleMode::Log,
        ScaleMode::Percent,
        ScaleMode::Indexed,
        ScaleMode::Normal,
    ] {
        s.step(|b| encode_set_scale_mode(b, MAIN_PANE, Side::Right, mode));
    }
    s.step(|b| {
        encode_add_indicator(b, 1, 1, DEFAULT_PANE, Side::Left, &[10.0]);
        encode_set_scale_mode(b, MAIN_PANE, Side::Left, ScaleMode::Percent);
    });
    s.step(|b| encode_wheel(b, 400.0, 180.0, 0.0, 240.0, 0));
    s.step(|b| encode_wheel(b, 400.0, 180.0, 0.0, -480.0, 0));
    s.step(|b| encode_wheel(b, 400.0, 180.0, 90.0, 0.0, 0));
    // A drag on the price axis scales it.
    s.pointer(PointerKind::Down, 620.0, 150.0)
        .pointer(PointerKind::Move, 620.0, 120.0)
        .pointer(PointerKind::Up, 620.0, 120.0)
        .frame();
    // The view and the writing set by the host.
    let last = bars[bars.len() - 1];
    s.step(|b| encode_set_visible_range(b, bars[20].time_ms, last.time_ms));
    s.step(|b| {
        encode_set_price_range(
            b,
            MAIN_PANE,
            Side::Right,
            Some((last.close - 5.0, last.close + 5.0)),
        )
    });
    s.step(|b| encode_set_price_precision(b, 4));
    s.step(|b| encode_set_calendar(b, Calendar::Jalali));
    s.step(|b| encode_set_price_axis_side(b, Side::Left));
    s.step(|b| encode_set_crosshair(b, Some((bars[40].time_ms, last.close))));
    s.step(|b| {
        encode_set_crosshair(b, None);
        encode_set_price_axis_side(b, Side::Right);
        encode_set_calendar(b, Calendar::Gregorian);
        encode_set_price_precision(b, PRICE_PRECISION_AUTO);
        encode_set_price_range(b, MAIN_PANE, Side::Right, None);
    });
    s.step(encode_fit);
    s.step(|b| encode_resize(b, 400.0, 240.0, 2.0));
    s.step(|b| encode_set_theme(b, Theme::Light));
    s.step(encode_invalidate);
    s.done()
}

fn panes() -> Vec<Action> {
    let mut s = Script::default();
    chart(&mut s, &minute_bars());
    s.step(|b| {
        encode_add_pane(b, 1, 1.0);
        encode_add_indicator(b, 1, 14, 1, Side::Right, &[]);
    });
    s.step(|b| encode_add_indicator(b, 2, 15, DEFAULT_PANE, Side::Right, &[]));
    s.step(|b| encode_set_pane_weights(b, &[(0, 3.0), (1, 1.0)]));
    // The separator between the main pane and pane 1 moved by pointer.
    s.send(|b| hover(b, 300.0, 168.0)).frame();
    s.pointer(PointerKind::Down, 300.0, 168.0)
        .pointer(PointerKind::Move, 300.0, 140.0)
        .pointer(PointerKind::Up, 300.0, 140.0)
        .frame();
    s.step(|b| encode_remove_pane(b, 1));
    s.done()
}

fn chart_types() -> Vec<Action> {
    let mut s = Script::default();
    chart(&mut s, &walk(31, START, 400, MINUTE));
    s.send(|b| hover(b, 300.5, 120.5));
    for number in 0..=9 {
        let chart_type = ChartType::from_wire(number).expect("a chart type");
        s.step(|b| encode_set_chart_type(b, chart_type));
    }
    let none = ChartParams::NONE;
    let derived = [
        (ChartType::Renko, ChartParams::default_for(ChartType::Renko)),
        (
            ChartType::Renko,
            ChartParams {
                value: 0.5,
                flags: RENKO_WICKS,
                ..none
            },
        ),
        (ChartType::Kagi, ChartParams::default_for(ChartType::Kagi)),
        (
            ChartType::Kagi,
            ChartParams {
                value: 1.25,
                ..none
            },
        ),
        (
            ChartType::Kagi,
            ChartParams {
                mode: CHART_MODE_PERCENT,
                value: 0.4,
                ..none
            },
        ),
        (
            ChartType::LineBreak,
            ChartParams::default_for(ChartType::LineBreak),
        ),
        (ChartType::LineBreak, ChartParams { count: 2, ..none }),
        (
            ChartType::PointFigure,
            ChartParams {
                value: 0.5,
                count: 3,
                ..none
            },
        ),
        (
            ChartType::PointFigure,
            ChartParams::default_for(ChartType::PointFigure),
        ),
    ];
    let last = START + 399 * MINUTE;
    for (k, (chart_type, params)) in derived.into_iter().enumerate() {
        s.step(|b| encode_set_chart_type_params(b, chart_type, params));
        // Live data moves the last element.
        s.step(|b| {
            encode_tick(b, last + 1_000 + k as i64, 252.0 + k as f64 * 0.75, 1.0);
        });
    }
    s.step(|b| encode_set_chart_type(b, ChartType::Candles));
    s.done()
}

fn indicators() -> Vec<Action> {
    let mut s = Script::default();
    let bars = minute_bars();
    chart(&mut s, &bars);
    s.step(|b| {
        encode_add_indicator(b, 1, 1, DEFAULT_PANE, Side::Right, &[20.0]);
        encode_add_indicator(b, 2, 2, DEFAULT_PANE, Side::Right, &[50.0]);
        encode_add_indicator(b, 3, 5, DEFAULT_PANE, Side::Right, &[]);
        encode_add_indicator(b, 4, 14, DEFAULT_PANE, Side::Right, &[]);
        encode_add_indicator(b, 5, 8, DEFAULT_PANE, Side::Right, &[]);
    });
    s.step(|b| encode_set_indicator_params(b, 1, &[9.0]));
    s.step(|b| {
        encode_set_plot_style(
            b,
            2,
            0,
            &PlotStyle {
                rgba: 0xFF98_00FF,
                width: 2.0,
                dash: Dash::Dashed,
                hidden: false,
            },
        )
    });
    s.step(|b| {
        encode_add_custom_source(
            b,
            6,
            DEFAULT_PANE,
            Side::Right,
            &[
                (PlotKind::Line, 0x00BC_D4FF),
                (PlotKind::Histogram, 0x8BC3_4AFF),
            ],
            "host",
        );
        let line: Vec<f64> = bars.iter().map(|bar| bar.close - 1.0).collect();
        encode_set_plot_data(b, 6, 0, 0, &line);
        let bars_of: Vec<f64> = (0..bars.len()).map(|i| (i % 7) as f64 - 3.0).collect();
        encode_set_plot_data(b, 6, 1, 0, &bars_of);
    });
    s.step(|b| {
        encode_add_compare(
            b,
            7,
            0xE91E_63FF,
            MINUTE,
            &walk(41, START, 160, MINUTE),
            "OTHER",
        )
    });
    s.step(|b| {
        encode_set_style(b, StyleKey::Up, 0x2196_F3FF);
        encode_set_style(b, StyleKey::Down, 0xFF57_22FF);
    });
    s.step(|b| {
        encode_remove_source(b, 3);
        encode_remove_source(b, 7);
    });
    s.done()
}

fn anchor(bars: &[Bar], back: usize, price: f64) -> Anchor {
    Anchor {
        time_ms: bars[bars.len() - 1 - back].time_ms,
        price,
    }
}

fn drawings_commands() -> Vec<Action> {
    let mut s = Script::default();
    let bars = minute_bars();
    chart(&mut s, &bars);
    let mid = bars[bars.len() - 40].close;
    let header = |id: u32, tool: u32| DrawingHeader {
        id,
        tool,
        pane: 0,
        flags: 0,
        z: 0,
    };
    s.step(|b| {
        let line = [anchor(&bars, 60, mid - 1.0), anchor(&bars, 10, mid + 1.0)];
        encode_add_drawing(b, &header(1, 10), &line, &[]);
        encode_add_drawing(b, &header(2, 13), &[anchor(&bars, 30, mid)], &[]);
        encode_add_drawing(
            b,
            &header(3, 30),
            &[anchor(&bars, 70, mid - 2.0), anchor(&bars, 20, mid + 2.0)],
            &[(PropKey::LineColor, PropertyValue::Color(0x4CAF_50FF))],
        );
        encode_add_drawing(
            b,
            &header(4, 50),
            &[anchor(&bars, 45, mid + 1.5)],
            &[(PropKey::Text, PropertyValue::Text("note"))],
        );
    });
    s.step(|b| {
        encode_update_drawing(
            b,
            1,
            0,
            &[anchor(&bars, 80, mid - 1.5), anchor(&bars, 5, mid + 0.5)],
            &[(PropKey::LineWidth, PropertyValue::Number(3.0))],
        )
    });
    s.step(|b| encode_set_drawing_flags(b, 2, drawing_flag::SELECTED, drawing_flag::SELECTED));
    s.step(|b| encode_set_drawing_flags(b, 3, drawing_flag::HIDDEN, drawing_flag::HIDDEN));
    s.step(|b| encode_reorder_drawing(b, 1, Reorder::Back));
    s.step(|b| encode_remove_drawing(b, 4));
    s.step(|b| {
        encode_set_tool_defaults(
            b,
            10,
            &[(PropKey::LineColor, PropertyValue::Color(0xFFEB_3BFF))],
        )
    });
    s.step(|b| encode_export_drawings(b, 9));
    s.step(encode_undo);
    s.step(encode_redo);
    let json = format!(
        "{{\"version\":1,\"drawings\":[{{\"id\":20,\"tool\":\"fib_retracement\",\"anchors\":[{{\"time\":{},\"price\":{}}},{{\"time\":{},\"price\":{}}}]}}]}}",
        bars[50].time_ms,
        mid - 3.0,
        bars[140].time_ms,
        mid + 3.0
    );
    s.step(|b| encode_import_drawings(b, true, &json));
    s.done()
}

fn drawings_pointer() -> Vec<Action> {
    let mut s = Script::default();
    chart(&mut s, &minute_bars());
    // A trend line by two clicks, a rectangle, and a horizontal line with the magnet on.
    for (tool, points) in [
        (10u32, &[(150.5f32, 200.25f32), (420.0, 120.0)][..]),
        (30, &[(200.0, 100.0), (330.0, 220.0)][..]),
    ] {
        s.send(|b| encode_set_tool(b, tool, false));
        for &(x, y) in points {
            s.send(|b| hover(b, x, y)).frame();
            s.pointer(PointerKind::Down, x, y)
                .pointer(PointerKind::Up, x, y)
                .frame();
        }
    }
    s.send(|b| {
        encode_set_magnet(b, Magnet::Strong);
        encode_set_tool(b, 13, false);
    });
    s.pointer(PointerKind::Down, 250.0, 150.0)
        .pointer(PointerKind::Up, 250.0, 150.0)
        .frame();
    // The trend line's end handle dragged, then keys.
    s.send(|b| encode_set_magnet(b, Magnet::Off));
    s.send(|b| hover(b, 420.0, 120.0)).frame();
    s.pointer(PointerKind::Down, 420.0, 120.0);
    for k in 1..4 {
        s.pointer(
            PointerKind::Move,
            420.0 + 10.0 * k as f32,
            120.0 + 6.0 * k as f32,
        )
        .frame();
    }
    s.pointer(PointerKind::Up, 450.0, 138.0).frame();
    for key in [Key::Delete, Key::Undo, Key::Redo, Key::Escape] {
        s.step(|b| encode_key(b, key, 0));
    }
    s.pointer(PointerKind::Leave, 0.0, 0.0).frame();
    s.done()
}

fn signals() -> Vec<Action> {
    let mut s = Script::default();
    let bars = minute_bars();
    chart(&mut s, &bars);
    let n = bars.len();
    let r = |time_point, price_source, offset| AnchorRef {
        time_point,
        price_source,
        offset,
    };
    let point = |i: usize, high: bool| Anchor {
        time_ms: bars[i].time_ms,
        price: if high { bars[i].high } else { bars[i].low },
    };
    let points: Vec<[Anchor; 2]> = (0..6)
        .map(|k| [point(n - 90 + k * 12, false), point(n - 84 + k * 12, true)])
        .collect();
    let mid = bars[n - 50].close;
    let targets = [mid + 1.0, mid + 2.0];
    s.step(|b| {
        encode_set_signal_map(
            b,
            "swing",
            &[
                TemplateSpec {
                    tool: 10,
                    flags: 0,
                    direction: DirectionFilter::Any,
                    anchors: &[r(0, 0, 0), r(1, 1, 0)],
                    properties: &[(PropKey::LineColor, PropertyValue::Color(0x2962_FFFF))],
                },
                TemplateSpec {
                    tool: 60,
                    flags: 0,
                    direction: DirectionFilter::Long,
                    anchors: &[r(0, 0, -2)],
                    properties: &[],
                },
                TemplateSpec {
                    tool: 50,
                    flags: TEMPLATE_LABEL_TEXT,
                    direction: DirectionFilter::Any,
                    anchors: &[r(1, 1, 1)],
                    properties: &[],
                },
            ],
        );
        encode_set_signal_map(
            b,
            "trade",
            &[TemplateSpec {
                tool: PRESET_LEVELS,
                flags: 0,
                direction: DirectionFilter::Any,
                anchors: &[r(0, 0, 0), r(0, 0, 20)],
                properties: &[],
            }],
        );
        let signals: Vec<SignalSpec<'_>> = (0..6)
            .map(|k| SignalSpec {
                id: k as u32 + 1,
                kind: if k % 3 == 0 { "trade" } else { "swing" },
                direction: [Direction::Long, Direction::Short, Direction::None][k % 3],
                points: &points[k],
                entry: Some(mid),
                stop: Some(mid - 1.5),
                targets: &targets,
                label: "sig",
            })
            .collect();
        encode_set_signals(b, false, &signals);
    });
    // A click on the middle of a signal's trend line: a sloped segment in its color.
    let [x, y] = last_frame(&s.actions)
        .into_iter()
        .find_map(|(_, op)| match op {
            DrawOp::Path { stroke, points, .. }
                if stroke == 0x2962_FFFF && points.len() == 2 && points[0][1] != points[1][1] =>
            {
                let ([x0, y0], [x1, y1]) = (points[0], points[1]);
                Some([(x0 + x1) / 2.0, (y0 + y1) / 2.0])
            }
            _ => None,
        })
        .expect("a signal's line");
    s.send(|b| hover(b, x, y)).frame();
    s.pointer(PointerKind::Down, x, y)
        .pointer(PointerKind::Up, x, y)
        .frame();
    s.step(|b| encode_clear_signals(b, SignalScope::Id(2)));
    s.step(|b| encode_clear_signals(b, SignalScope::Kind("trade")));
    s.step(|b| encode_clear_signals(b, SignalScope::All));
    s.done()
}

fn alerts() -> Vec<Action> {
    let mut s = Script::default();
    let bars = minute_bars();
    chart(&mut s, &bars);
    let last = *bars.last().expect("bars");
    let header = |id: u32, tool: u32| DrawingHeader {
        id,
        tool,
        pane: 0,
        flags: 0,
        z: 0,
    };
    s.step(|b| {
        for (k, tool) in [13u32, 10, 13].into_iter().enumerate() {
            let level = last.close + (k as f64 - 1.0) * 0.5;
            let anchors = [
                Anchor {
                    time_ms: bars[100].time_ms,
                    price: level,
                },
                Anchor {
                    time_ms: last.time_ms,
                    price: level,
                },
            ];
            let count = if tool == 10 { 2 } else { 1 };
            encode_add_drawing(b, &header(10 + k as u32, tool), &anchors[..count], &[]);
        }
        encode_set_alert(
            b,
            1,
            10,
            0,
            AlertCondition::CrossingUp,
            AlertRepeat::Once,
            "up",
        );
        encode_set_alert(
            b,
            2,
            11,
            0,
            AlertCondition::Crossing,
            AlertRepeat::EveryTime,
            "line",
        );
        encode_set_alert(
            b,
            3,
            12,
            0,
            AlertCondition::CrossingDown,
            AlertRepeat::OncePerBar,
            "down",
        );
    });
    let mut rng = Rng(5);
    let mut time = last.time_ms;
    for _ in 0..8 {
        s.step(|b| {
            for _ in 0..3 {
                time += 7_000 + rng.below(20_000);
                let price = last.close + (rng.below(300) - 150) as f64 / 100.0;
                encode_tick(b, time, price, 0.5);
            }
        });
    }
    s.step(|b| encode_remove_alert(b, 2));
    s.step(|b| encode_remove_alert(b, ALL_ALERTS));
    s.done()
}

fn detect() -> Vec<Action> {
    let mut s = Script::default();
    let bars = walk(51, START, 1_000, MINUTE);
    chart(&mut s, &bars);
    s.step(|b| {
        encode_detect(b, 1, DETECT_ALL, bars[0].time_ms, bars[999].time_ms, 0.5);
        encode_detect(b, 2, 0x5, bars[200].time_ms, bars[700].time_ms, 0.9);
    });
    s.done()
}

fn replay() -> Vec<Action> {
    let mut s = Script::default();
    let bars = walk(61, START, 300, 5 * MINUTE);
    s.step(|b| {
        encode_resize(b, 640.0, 360.0, 1.0);
        encode_set_bars(b, 2, 5 * MINUTE, &bars);
        encode_add_indicator(b, 1, 1, DEFAULT_PANE, Side::Right, &[10.0]);
    });
    s.step(|b| encode_replay_start(b, bars[150].time_ms, MINUTE));
    s.step(|b| encode_replay_step(b, 3));
    s.step(|b| encode_replay_step(b, -2));
    s.step(|b| encode_replay_seek(b, bars[200].time_ms));
    let sub = walk(62, bars[201].time_ms, 50, MINUTE);
    s.step(|b| encode_set_sub_bars(b, MINUTE, &sub));
    s.step(|b| encode_replay_step(b, 1));
    s.step(|b| {
        encode_replay_play(b, 60.0);
        encode_advance(b, 16.0);
        encode_advance(b, 250.0);
    });
    s.step(encode_replay_pause);
    s.step(|b| {
        encode_replay_pick(b, true);
        hover(b, 300.0, 150.0);
    });
    s.pointer(PointerKind::Down, 300.0, 150.0)
        .pointer(PointerKind::Up, 300.0, 150.0)
        .frame();
    s.step(encode_replay_stop);
    s.done()
}

fn trading() -> Vec<Action> {
    let mut s = Script::default();
    let bars = minute_bars();
    chart(&mut s, &bars);
    let mid = bars[bars.len() - 1].close;
    s.step(|b| {
        for i in 0..5u32 {
            let price = mid + (f64::from(i) - 1.5) * 1.2;
            encode_set_order_line(
                b,
                &OrderLine {
                    id: i + 1,
                    side: if i % 2 == 0 {
                        TradeSide::Buy
                    } else {
                        TradeSide::Sell
                    },
                    kind: [
                        OrderKind::Limit,
                        OrderKind::Stop,
                        OrderKind::StopLimit,
                        OrderKind::MarketPending,
                        OrderKind::TakeProfit,
                    ][i as usize],
                    flags: 3,
                    price,
                    price2: (i == 2).then_some(price + 0.4),
                    since_ms: if i == 4 { bars[50].time_ms } else { i64::MIN },
                    qty: "1",
                    label: "order",
                    // The take-profit line has its own colors, a dotted line two pixels
                    // wide, and starts at its time.
                    style: (i == 4).then_some(OrderStyle {
                        line_rgba: 0x26a6_9aff,
                        body_rgba: 0x1e22_2dff,
                        text_rgba: 0xffff_ffff,
                        dash: 2,
                        line_width: 2.0,
                        flags: ORDER_FROM_SINCE,
                    }),
                },
            );
        }
        encode_set_position_line(
            b,
            &PositionLine {
                id: 1,
                side: TradeSide::Buy,
                flags: 4 | 8 | 16,
                pnl_sign: 1,
                price: mid - 3.0,
                stop: Some(mid - 4.0),
                target: Some(mid + 3.5),
                since_ms: bars[40].time_ms,
                qty: "2",
                pnl: "+6.00",
            },
        );
        let trades: Vec<TradeMark<'_>> = (0..8)
            .map(|i| TradeMark {
                entry_ms: bars[20 + i * 15].time_ms,
                entry_price: bars[20 + i * 15].close,
                exit: (i % 3 != 0).then(|| (bars[27 + i * 15].time_ms, bars[27 + i * 15].close)),
                side: if i % 2 == 0 {
                    TradeSide::Buy
                } else {
                    TradeSide::Sell
                },
                result: (i % 3) as i32 - 1,
                label: "t",
            })
            .collect();
        encode_set_trades(b, false, &trades);
    });
    // The levels: the full-width horizontal lines of the trading layer.
    let levels: Vec<f32> = last_frame(&s.actions)
        .into_iter()
        .filter_map(|(layer, op)| match op {
            DrawOp::Lines { lines, .. }
                if layer == 1 && lines[0][0] == 0.0 && lines[0][1] == lines[0][3] =>
            {
                Some(lines[0][1])
            }
            _ => None,
        })
        .collect();
    assert!(levels.len() >= 3, "levels: {levels:?}");
    // A press on three levels and a drag of each.
    for (y, end) in [
        (levels[0], levels[0] - 20.0),
        (levels[1], levels[1] + 15.0),
        (levels[levels.len() - 1], levels[levels.len() - 1] + 25.0),
    ] {
        s.send(|b| hover(b, 200.0, y)).frame();
        s.pointer(PointerKind::Down, 200.0, y)
            .pointer(PointerKind::Move, 200.0, (y + end) / 2.0)
            .frame()
            .pointer(PointerKind::Up, 200.0, end)
            .frame();
    }
    s.step(|b| encode_remove_order_line(b, 2));
    s.step(|b| encode_remove_position_line(b, 1));
    s.step(|b| encode_clear_trading(b, trading_scope::ALL));
    s.done()
}

fn values() -> Vec<Action> {
    let mut s = Script::default();
    chart(&mut s, &minute_bars());
    s.step(|b| encode_add_indicator(b, 1, 2, DEFAULT_PANE, Side::Right, &[12.0]));
    s.step(|b| {
        encode_query_values(b, 1, MAIN_SOURCE, 0, 20);
        encode_query_values(b, 2, 1, -10, 10);
        encode_query_values(b, 3, 1, 150, 40);
        encode_query_values(b, 4, 99, 0, 5);
    });
    for (x, y) in [(100.5f32, 80.5f32), (320.25, 200.75), (630.0, 350.0)] {
        s.step(|b| hover(b, x, y));
    }
    s.pointer(PointerKind::Leave, 0.0, 0.0).frame();
    s.done()
}

fn crosshair_mode() -> Vec<Action> {
    let mut s = Script::default();
    chart(&mut s, &minute_bars());
    for mode in [
        CrosshairMode::Normal,
        CrosshairMode::Magnet,
        CrosshairMode::Hidden,
        CrosshairMode::Normal,
    ] {
        s.step(|b| encode_set_crosshair_mode(b, mode));
        for (x, y) in [(100.5f32, 80.5f32), (320.25, 200.75)] {
            s.step(|b| hover(b, x, y));
        }
    }
    s.pointer(PointerKind::Leave, 0.0, 0.0).frame();
    s.done()
}

fn refused() -> Vec<Action> {
    let mut s = Script::default();
    chart(&mut s, &minute_bars());
    // A good command and a truncated one: neither is applied.
    s.refuse(Status::Truncated, |b| {
        encode_set_chart_type(b, ChartType::Line);
        let mut theme = Vec::new();
        encode_set_theme(&mut theme, Theme::Light);
        b.extend_from_slice(&theme[..theme.len() - 4]);
    });
    s.frame();
    // An unknown command tag after a good command.
    s.refuse(Status::UnknownTag, |b| {
        encode_set_chart_type(b, ChartType::Line);
        b.extend_from_slice(&[0xEE, 0x0E, 0, 0, 8, 0, 0, 0]);
        b.extend_from_slice(&[0; 8]);
    });
    // A Renko box of zero.
    s.refuse(Status::BadPayload, |b| {
        encode_set_chart_type_params(
            b,
            ChartType::Renko,
            ChartParams {
                value: 0.0,
                ..ChartParams::NONE
            },
        )
    });
    // Bars out of order in an UpdateBars.
    s.refuse(Status::BadPayload, |b| {
        let bars = minute_bars();
        encode_update_bars(b, &[bars[10]]);
    });
    // A pane that does not exist.
    s.refuse(Status::BadPayload, |b| encode_remove_pane(b, 7));
    s.refuse(Status::BadPayload, |b| {
        encode_set_price_range(b, 7, Side::Right, Some((1.0, 2.0)))
    });
    s.frame();
    s.step(|b| encode_set_chart_type(b, ChartType::Line));
    s.done()
}
