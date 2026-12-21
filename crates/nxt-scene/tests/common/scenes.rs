//! The scenes of the golden frames. Each returns the transcript of its last frame: the
//! events of every render the host needed, then the frame it painted.
//!
//! The same scenes run natively in `tests/golden.rs` and, for WebAssembly, in a harness
//! that includes this file, so they use nothing but the engine and the protocol.

use super::chart::{
    add_pane, chart_type, compare, custom, indicator, plot_data, plot_style, scale_mode, style,
};
use super::{
    bar, draw, feed_state, fit, mouse, mouse_drag, mouse_move, resize, set_bars, set_interval,
    set_symbol, set_time_zone, theme, update_bars, walk, Host, DAY, HOUR, MINUTE,
};
use nxt_protocol::{
    drawing_flag, Anchor, Bar, ChartType, Dash, DrawOp, FeedState, IntervalUnit, PlotKind,
    PlotStyle, PointerKind, PropKey, PropertyValue, ScaleMode, Side, StyleKey, Theme, DEFAULT_PANE,
    PRICE_PRECISION_AUTO,
};

mod m5_fib;
mod m5_gann;
mod m5_measuring;
mod m5_patterns;
mod signals;
pub mod trading;

/// A golden scene: the name of its file and the function that plays it.
pub struct Scene {
    pub name: &'static str,
    pub play: fn() -> String,
}

pub const SCENES: &[Scene] = &[
    Scene {
        name: "no_data",
        play: no_data,
    },
    Scene {
        name: "bars_60_dark",
        play: bars_60_dark,
    },
    Scene {
        name: "bars_60_ratio_2",
        play: bars_60_ratio_2,
    },
    Scene {
        name: "bars_60_light",
        play: bars_60_light,
    },
    Scene {
        name: "crosshair",
        play: crosshair,
    },
    Scene {
        name: "replay_paused",
        play: replay_paused,
    },
    Scene {
        name: "replay_pick",
        play: replay_pick,
    },
    Scene {
        name: "bars_20000_fitted",
        play: bars_20000_fitted,
    },
    Scene {
        name: "tiny",
        play: tiny,
    },
    Scene {
        name: "manual_price_scale",
        play: manual_price_scale,
    },
    Scene {
        name: "flat_price",
        play: flat_price,
    },
    Scene {
        name: "auto_precision",
        play: auto_precision,
    },
    Scene {
        name: "symbol_15m_reconnecting",
        play: symbol_15m_reconnecting,
    },
    Scene {
        name: "time_zone_india",
        play: time_zone_india,
    },
    Scene {
        name: "chart_hollow_candles",
        play: chart_hollow_candles,
    },
    Scene {
        name: "chart_bars",
        play: chart_bars,
    },
    Scene {
        name: "chart_line",
        play: chart_line,
    },
    Scene {
        name: "chart_step_line",
        play: chart_step_line,
    },
    Scene {
        name: "chart_area",
        play: chart_area,
    },
    Scene {
        name: "chart_baseline",
        play: chart_baseline,
    },
    Scene {
        name: "chart_high_low",
        play: chart_high_low,
    },
    Scene {
        name: "chart_columns",
        play: chart_columns,
    },
    Scene {
        name: "chart_heikin_ashi",
        play: chart_heikin_ashi,
    },
    Scene {
        name: "chart_renko",
        play: chart_renko,
    },
    Scene {
        name: "chart_kagi",
        play: chart_kagi,
    },
    Scene {
        name: "chart_line_break",
        play: chart_line_break,
    },
    Scene {
        name: "chart_point_figure",
        play: chart_point_figure,
    },
    Scene {
        name: "plot_lines_and_dots",
        play: plot_lines_and_dots,
    },
    Scene {
        name: "plot_band_and_cloud",
        play: plot_band_and_cloud,
    },
    Scene {
        name: "plot_panes_and_levels",
        play: plot_panes_and_levels,
    },
    Scene {
        name: "plot_steps_and_profile",
        play: plot_steps_and_profile,
    },
    Scene {
        name: "plot_host_source_left",
        play: plot_host_source_left,
    },
    Scene {
        name: "plot_dense_line",
        play: plot_dense_line,
    },
    Scene {
        name: "scale_log",
        play: scale_log,
    },
    Scene {
        name: "scale_percent_compare",
        play: scale_percent_compare,
    },
    Scene {
        name: "scale_indexed",
        play: scale_indexed,
    },
    Scene {
        name: "styled",
        play: styled,
    },
    Scene {
        name: "panes_dragged",
        play: panes_dragged,
    },
    Scene {
        name: "tool_trend_line",
        play: tool_trend_line,
    },
    Scene {
        name: "tool_ray",
        play: tool_ray,
    },
    Scene {
        name: "tool_extended",
        play: tool_extended,
    },
    Scene {
        name: "tool_horizontal_line",
        play: tool_horizontal_line,
    },
    Scene {
        name: "tool_horizontal_ray",
        play: tool_horizontal_ray,
    },
    Scene {
        name: "tool_vertical_line",
        play: tool_vertical_line,
    },
    Scene {
        name: "tool_cross_line",
        play: tool_cross_line,
    },
    Scene {
        name: "tool_info_line",
        play: tool_info_line,
    },
    Scene {
        name: "tool_trend_angle",
        play: tool_trend_angle,
    },
    Scene {
        name: "tool_arrow",
        play: tool_arrow,
    },
    Scene {
        name: "tool_parallel_channel",
        play: tool_parallel_channel,
    },
    Scene {
        name: "tool_disjoint_angle",
        play: tool_disjoint_angle,
    },
    Scene {
        name: "tool_flat_bottom",
        play: tool_flat_bottom,
    },
    Scene {
        name: "tool_regression_trend",
        play: tool_regression_trend,
    },
    Scene {
        name: "tool_rectangle",
        play: tool_rectangle,
    },
    Scene {
        name: "tool_rotated_rectangle",
        play: tool_rotated_rectangle,
    },
    Scene {
        name: "tool_circle",
        play: tool_circle,
    },
    Scene {
        name: "tool_ellipse",
        play: tool_ellipse,
    },
    Scene {
        name: "tool_triangle",
        play: tool_triangle,
    },
    Scene {
        name: "tool_polyline",
        play: tool_polyline,
    },
    Scene {
        name: "tool_path",
        play: tool_path,
    },
    Scene {
        name: "tool_curve",
        play: tool_curve,
    },
    Scene {
        name: "tool_double_curve",
        play: tool_double_curve,
    },
    Scene {
        name: "tool_arc",
        play: tool_arc,
    },
    Scene {
        name: "tool_brush",
        play: tool_brush,
    },
    Scene {
        name: "tool_highlighter",
        play: tool_highlighter,
    },
    Scene {
        name: "tool_text",
        play: tool_text,
    },
    Scene {
        name: "tool_anchored_text",
        play: tool_anchored_text,
    },
    Scene {
        name: "tool_note",
        play: tool_note,
    },
    Scene {
        name: "tool_anchored_note",
        play: tool_anchored_note,
    },
    Scene {
        name: "tool_signpost",
        play: tool_signpost,
    },
    Scene {
        name: "tool_callout",
        play: tool_callout,
    },
    Scene {
        name: "tool_balloon",
        play: tool_balloon,
    },
    Scene {
        name: "tool_price_label",
        play: tool_price_label,
    },
    Scene {
        name: "tool_price_note",
        play: tool_price_note,
    },
    Scene {
        name: "tool_arrow_marker",
        play: tool_arrow_marker,
    },
    Scene {
        name: "tool_arrow_up",
        play: tool_arrow_up,
    },
    Scene {
        name: "tool_arrow_down",
        play: tool_arrow_down,
    },
    Scene {
        name: "tool_arrow_left",
        play: tool_arrow_left,
    },
    Scene {
        name: "tool_arrow_right",
        play: tool_arrow_right,
    },
    Scene {
        name: "tool_flag",
        play: tool_flag,
    },
    Scene {
        name: "tool_icon",
        play: tool_icon,
    },
    Scene {
        name: "tool_fib_retracement",
        play: tool_fib_retracement,
    },
    Scene {
        name: "tool_triangle_pattern",
        play: tool_triangle_pattern,
    },
    Scene {
        name: "tool_long_position",
        play: tool_long_position,
    },
    Scene {
        name: "tool_short_position",
        play: tool_short_position,
    },
    Scene {
        name: "tool_measure",
        play: tool_measure,
    },
    Scene {
        name: "tool_fib_trend_ext",
        play: tool_fib_trend_ext,
    },
    Scene {
        name: "tool_fib_channel",
        play: tool_fib_channel,
    },
    Scene {
        name: "tool_fib_timezone",
        play: tool_fib_timezone,
    },
    Scene {
        name: "tool_fib_trend_time",
        play: tool_fib_trend_time,
    },
    Scene {
        name: "tool_fib_speed_resist_fan",
        play: tool_fib_speed_resist_fan,
    },
    Scene {
        name: "tool_fib_speed_resist_arcs",
        play: tool_fib_speed_resist_arcs,
    },
    Scene {
        name: "tool_fib_circles",
        play: tool_fib_circles,
    },
    Scene {
        name: "tool_fib_spiral",
        play: tool_fib_spiral,
    },
    Scene {
        name: "tool_fib_wedge",
        play: tool_fib_wedge,
    },
    Scene {
        name: "tool_pitchfork",
        play: tool_pitchfork,
    },
    Scene {
        name: "tool_schiff_pitchfork",
        play: tool_schiff_pitchfork,
    },
    Scene {
        name: "tool_schiff_pitchfork_modified",
        play: tool_schiff_pitchfork_modified,
    },
    Scene {
        name: "tool_inside_pitchfork",
        play: tool_inside_pitchfork,
    },
    Scene {
        name: "tool_pitchfan",
        play: tool_pitchfan,
    },
    Scene {
        name: "tool_gannbox",
        play: tool_gannbox,
    },
    Scene {
        name: "tool_gannbox_square",
        play: tool_gannbox_square,
    },
    Scene {
        name: "tool_gannbox_fixed",
        play: tool_gannbox_fixed,
    },
    Scene {
        name: "tool_gannbox_fan",
        play: tool_gannbox_fan,
    },
    Scene {
        name: "tool_abcd_pattern",
        play: tool_abcd_pattern,
    },
    Scene {
        name: "tool_xabcd_pattern",
        play: tool_xabcd_pattern,
    },
    Scene {
        name: "tool_cypher_pattern",
        play: tool_cypher_pattern,
    },
    Scene {
        name: "tool_three_drives_pattern",
        play: tool_three_drives_pattern,
    },
    Scene {
        name: "tool_head_and_shoulders",
        play: tool_head_and_shoulders,
    },
    Scene {
        name: "tool_elliott_impulse_wave",
        play: tool_elliott_impulse_wave,
    },
    Scene {
        name: "tool_elliott_correction",
        play: tool_elliott_correction,
    },
    Scene {
        name: "tool_elliott_triangle_wave",
        play: tool_elliott_triangle_wave,
    },
    Scene {
        name: "tool_elliott_double_combo",
        play: tool_elliott_double_combo,
    },
    Scene {
        name: "tool_elliott_triple_combo",
        play: tool_elliott_triple_combo,
    },
    Scene {
        name: "tool_cyclic_lines",
        play: tool_cyclic_lines,
    },
    Scene {
        name: "tool_time_cycles",
        play: tool_time_cycles,
    },
    Scene {
        name: "tool_sine_line",
        play: tool_sine_line,
    },
    Scene {
        name: "tool_price_range",
        play: tool_price_range,
    },
    Scene {
        name: "tool_date_range",
        play: tool_date_range,
    },
    Scene {
        name: "tool_date_and_price_range",
        play: tool_date_and_price_range,
    },
    Scene {
        name: "tool_forecast",
        play: tool_forecast,
    },
    Scene {
        name: "tool_projection",
        play: tool_projection,
    },
    Scene {
        name: "tool_bars_pattern",
        play: tool_bars_pattern,
    },
    Scene {
        name: "tool_ghost_feed",
        play: tool_ghost_feed,
    },
    Scene {
        name: "tool_fixed_range_volume_profile",
        play: tool_fixed_range_volume_profile,
    },
    Scene {
        name: "drawings_log_scale",
        play: drawings_log_scale,
    },
    Scene {
        name: "drawings_percent_scale",
        play: drawings_percent_scale,
    },
    Scene {
        name: "drawings_in_a_pane",
        play: drawings_in_a_pane,
    },
    Scene {
        name: "drawing_dragged",
        play: drawing_dragged,
    },
    Scene {
        name: "drawing_tool_placing",
        play: drawing_tool_placing,
    },
    Scene {
        name: "drawings_after_new_bars",
        play: drawings_after_new_bars,
    },
    Scene {
        name: "signals_levels",
        play: signals::signals_levels,
    },
    Scene {
        name: "trading_overlay",
        play: trading::trading_overlay,
    },
    Scene {
        name: "trading_line_dragged",
        play: trading::trading_line_dragged,
    },
];

/// Sixty hourly bars around 100.00.
pub fn sixty_bars() -> Vec<Bar> {
    walk(60, 7, 10_000, 100, HOUR)
}

/// An 800 × 400 area at ratio 1 and no bars: background and separators.
fn no_data() -> String {
    let mut host = Host::new();
    host.run(&resize(800.0, 400.0, 1.0));
    host.transcript.clone()
}

/// The first frame of a chart: sixty bars, dark theme, 800 × 400 at ratio 1. The first
/// render asks for the widths, the second lays out with them.
fn bars_60_dark() -> String {
    Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR)
        .transcript
        .clone()
}

/// The same at ratio 2: twice the device pixels, so wider odd bodies and half-pixel edges.
fn bars_60_ratio_2() -> String {
    Host::with(800.0, 400.0, 2.0, &sixty_bars(), HOUR)
        .transcript
        .clone()
}

/// The same in the light theme.
fn bars_60_light() -> String {
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(theme(Theme::Light));
    commands.extend(set_bars(&sixty_bars(), 2, HOUR));
    host.run(&commands);
    host.transcript.clone()
}

/// The mouse moves over a bar of the painted chart: the base layer is kept and the overlay
/// gets the crosshair, its two labels and the readout of the hovered bar.
fn crosshair() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    host.run(&mouse_move(400.3, 150.6));
    host.transcript.clone()
}

/// Two hundred bars with RSI and MACD in a replay at bar 120, three steps on, the pointer
/// over bar 100: nothing after the cursor is drawn, the readout reads bar 100 and the time
/// axis carries the replay's mark.
fn replay_paused() -> String {
    let bars = two_hundred_bars();
    let mut host = Host::with(800.0, 600.0, 1.0, &bars, HOUR);
    let mut commands = indicator(1, 14, DEFAULT_PANE, &[]);
    commands.extend(indicator(2, 15, DEFAULT_PANE, &[]));
    nxt_protocol::encode_replay_start(&mut commands, bars[120].time_ms, 0);
    nxt_protocol::encode_replay_step(&mut commands, 3);
    commands.extend(mouse_move(500.3, 200.6));
    host.run(&commands);
    host.transcript.clone()
}

/// Sixty bars waiting for the bar a replay starts from, the pointer over one of them.
fn replay_pick() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    let mut commands = Vec::new();
    nxt_protocol::encode_replay_pick(&mut commands, true);
    commands.extend(mouse_move(400.3, 150.6));
    host.run(&commands);
    host.transcript.clone()
}

/// Twenty thousand one-minute bars fitted into 480 × 240: fifty bars share a pixel column.
fn bars_20000_fitted() -> String {
    let bars = walk(20_000, 11, 5_000_000, 2_000, MINUTE);
    let mut host = Host::with(480.0, 240.0, 1.0, &bars, MINUTE);
    host.run(&fit());
    host.transcript.clone()
}

/// A chart of 120 × 80: a narrow plot, a readout cut short, few labels.
fn tiny() -> String {
    Host::with(120.0, 80.0, 1.0, &sixty_bars(), HOUR)
        .transcript
        .clone()
}

/// A drag up the price axis stretches the prices and leaves the scale under manual
/// control: some bars now reach beyond the plot and are cut at its edge.
fn manual_price_scale() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    host.run(&mouse_drag((760.0, 200.0), (760.0, 80.0), 4));
    host.transcript.clone()
}

/// Thirty daily bars that never move from 250, with automatic precision: every candle is
/// a line one device pixel high.
fn flat_price() -> String {
    let bars: Vec<Bar> = (0..30).map(|i| bar(i, DAY, [250.0; 4], 1_000.0)).collect();
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&bars, PRICE_PRECISION_AUTO, DAY));
    host.run(&commands);
    host.transcript.clone()
}

/// Sixty hourly bars with two decimals and no precision given: the core finds the two
/// decimals itself, for the axis, the tag and the readout.
fn auto_precision() -> String {
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_bars(&sixty_bars(), PRICE_PRECISION_AUTO, HOUR));
    commands.extend(mouse_move(400.3, 150.6));
    host.run(&commands);
    host.transcript.clone()
}

/// Nine hundred one-minute bars shown as 15-minute bars, with the symbol's name and the
/// interval at the start of the readout and the feed reconnecting at the top right.
fn symbol_15m_reconnecting() -> String {
    let bars = walk(900, 23, 4_692_565, 1_500, MINUTE);
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_symbol(2, 0, "BTCUSDT"));
    commands.extend(set_bars(&bars, PRICE_PRECISION_AUTO, MINUTE));
    commands.extend(set_interval(IntervalUnit::Minute, 15));
    commands.extend(feed_state(FeedState::Reconnecting));
    host.run(&commands);
    host.transcript.clone()
}

/// Sixty hourly bars in India (+5:30): the time axis and the crosshair's label in local
/// time, the bars where they are.
fn time_zone_india() -> String {
    let mut host = Host::new();
    let mut commands = resize(800.0, 400.0, 1.0);
    commands.extend(set_time_zone(&[(i64::MIN, 5 * 3600 + 1800)]));
    commands.extend(set_bars(&sixty_bars(), 2, HOUR));
    commands.extend(mouse_move(400.3, 150.6));
    host.run(&commands);
    host.transcript.clone()
}

// --- M3: chart types ---

/// Sixty hourly bars in a chart type, with the crosshair on a bar.
fn chart_of(chart: ChartType) -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    let mut commands = chart_type(chart);
    commands.extend(mouse_move(400.3, 150.6));
    host.run(&commands);
    host.transcript.clone()
}

/// Up bars hollow, down bars filled.
fn chart_hollow_candles() -> String {
    chart_of(ChartType::HollowCandles)
}

/// OHLC bars: open to the left, close to the right.
fn chart_bars() -> String {
    chart_of(ChartType::Bars)
}

/// A line through the closes; the scale fits the closes.
fn chart_line() -> String {
    chart_of(ChartType::Line)
}

/// Each close held across its bar.
fn chart_step_line() -> String {
    chart_of(ChartType::StepLine)
}

/// The line with the area under it filled.
fn chart_area() -> String {
    chart_of(ChartType::Area)
}

/// The line in two colors about the middle of the pane, each side filled to it.
fn chart_baseline() -> String {
    chart_of(ChartType::Baseline)
}

/// A line from each bar's high to its low, in one color.
fn chart_high_low() -> String {
    chart_of(ChartType::HighLow)
}

/// A column from the bottom of the pane to each close, colored by the change of close.
fn chart_columns() -> String {
    chart_of(ChartType::Columns)
}

/// Candles of the Heikin Ashi bars.
fn chart_heikin_ashi() -> String {
    chart_of(ChartType::HeikinAshi)
}

// --- M9: chart types with their own elements ---

/// Two hundred hourly bars in a derived chart type, with the crosshair on an element.
fn derived_of(chart: ChartType, params: nxt_protocol::ChartParams) -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &two_hundred_bars(), HOUR);
    let mut commands = super::chart::chart_type_with(chart, params);
    commands.extend(mouse_move(400.3, 150.6));
    host.run(&commands);
    host.transcript.clone()
}

/// Bricks of 1.00 with wicks.
fn chart_renko() -> String {
    derived_of(
        ChartType::Renko,
        nxt_protocol::ChartParams {
            value: 1.0,
            flags: nxt_protocol::RENKO_WICKS,
            ..nxt_protocol::ChartParams::NONE
        },
    )
}

/// Kagi with a reversal of ATR(14): thick yang and thin yin lines.
fn chart_kagi() -> String {
    derived_of(
        ChartType::Kagi,
        nxt_protocol::ChartParams::default_for(ChartType::Kagi),
    )
}

/// Three-line break.
fn chart_line_break() -> String {
    derived_of(
        ChartType::LineBreak,
        nxt_protocol::ChartParams::default_for(ChartType::LineBreak),
    )
}

/// Point & Figure, boxes of 0.50 and a reversal of three: X and O marks.
fn chart_point_figure() -> String {
    derived_of(
        ChartType::PointFigure,
        nxt_protocol::ChartParams {
            value: 0.5,
            count: 3,
            ..nxt_protocol::ChartParams::NONE
        },
    )
}

// --- M3: plots ---

/// Two hundred hourly bars around 100.00.
fn two_hundred_bars() -> Vec<Bar> {
    walk(200, 31, 10_000, 120, HOUR)
}

/// An SMA, an EMA (lines) and a parabolic SAR (dots) over the candles.
fn plot_lines_and_dots() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &two_hundred_bars(), HOUR);
    let mut commands = indicator(1, 1, DEFAULT_PANE, &[20.0]);
    commands.extend(indicator(2, 2, DEFAULT_PANE, &[50.0]));
    commands.extend(indicator(3, 8, DEFAULT_PANE, &[]));
    host.run(&commands);
    host.transcript.clone()
}

/// Bollinger bands (a band fill) and an Ichimoku cloud, whose spans are shifted ahead of
/// the bars and whose lagging line is shifted back.
fn plot_band_and_cloud() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &two_hundred_bars(), HOUR);
    let mut commands = indicator(1, 5, DEFAULT_PANE, &[]);
    commands.extend(indicator(2, 6, DEFAULT_PANE, &[]));
    host.run(&commands);
    host.transcript.clone()
}

/// An RSI with its levels, a MACD with its histogram and a volume pane of columns, each
/// in a pane of its own, with the crosshair in the RSI pane and the legends.
fn plot_panes_and_levels() -> String {
    let mut host = Host::with(800.0, 600.0, 1.0, &two_hundred_bars(), HOUR);
    let mut commands = indicator(1, 14, DEFAULT_PANE, &[]);
    commands.extend(indicator(2, 15, DEFAULT_PANE, &[]));
    commands.extend(indicator(3, 13, DEFAULT_PANE, &[]));
    commands.extend(mouse_move(500.3, 340.6));
    host.run(&commands);
    host.transcript.clone()
}

/// Pivot points (step lines) and a volume profile with its value area.
fn plot_steps_and_profile() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &two_hundred_bars(), HOUR);
    let mut commands = indicator(1, 11, DEFAULT_PANE, &[]);
    commands.extend(indicator(2, 12, DEFAULT_PANE, &[]));
    host.run(&commands);
    host.transcript.clone()
}

/// A host source on the left scale of the main pane with a line, a level, dots and a
/// hidden plot; some values missing.
fn plot_host_source_left() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &two_hundred_bars(), HOUR);
    let plots = [
        (PlotKind::Line, 0xE0_40_40_FF),
        (PlotKind::Level, 0x40_E0_40_FF),
        (PlotKind::Dots, 0x40_40_E0_FF),
        (PlotKind::Hidden, 0xFF_FF_FF_FF),
    ];
    let line: Vec<f64> = (0..200)
        .map(|i| {
            if (120..130).contains(&i) {
                f64::NAN
            } else {
                5_000.0 + f64::from(i % 37) * 25.0
            }
        })
        .collect();
    let dots: Vec<f64> = (0..200).map(|i| 4_000.0 + f64::from(i) * 10.0).collect();
    let mut commands = custom(9, 0, Side::Left, &plots, "Mine");
    commands.extend(plot_data(9, 0, 0, &line));
    commands.extend(plot_data(9, 1, 199, &[5_500.0]));
    commands.extend(plot_data(9, 2, 0, &dots));
    commands.extend(plot_data(9, 3, 0, &dots));
    host.run(&commands);
    host.transcript.clone()
}

/// An SMA over twenty thousand fitted bars: the line keeps a low and a high per column.
fn plot_dense_line() -> String {
    let bars = walk(20_000, 11, 5_000_000, 2_000, MINUTE);
    let mut host = Host::with(480.0, 240.0, 1.0, &bars, MINUTE);
    let mut commands = fit();
    commands.extend(indicator(1, 1, DEFAULT_PANE, &[50.0]));
    host.run(&commands);
    host.transcript.clone()
}

// --- M3: scales ---

/// Three hundred bars that grow tenfold, fitted, on a log scale.
fn scale_log() -> String {
    let bars: Vec<Bar> = (0..300)
        .map(|i| {
            let close = 10.0 * (1.0 + f64::from(i) * 0.03);
            bar(
                i64::from(i),
                HOUR,
                [close * 0.99, close * 1.01, close * 0.98, close],
                1_000.0,
            )
        })
        .collect();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let mut commands = fit();
    commands.extend(scale_mode(0, Side::Right, ScaleMode::Log));
    host.run(&commands);
    host.transcript.clone()
}

/// A compare series of two-hour bars: the main scale turns to percent and both series
/// start at 0%.
fn scale_percent_compare() -> String {
    let bars = two_hundred_bars();
    let other: Vec<Bar> = walk(100, 5, 25_000, 400, 2 * HOUR);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let mut commands = compare(4, 0xF0_80_3C_FF, 2 * HOUR, &other, "OTHER");
    commands.extend(mouse_move(500.3, 200.6));
    host.run(&commands);
    host.transcript.clone()
}

/// Sixty bars on an indexed-to-100 scale.
fn scale_indexed() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    host.run(&scale_mode(0, Side::Right, ScaleMode::Indexed));
    host.transcript.clone()
}

// --- M3: styles and panes ---

/// SetStyle overrides some theme colors and SetPlotStyle restyles an SMA.
fn styled() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    let mut commands = style(StyleKey::Background, 0x10_14_20_FF);
    commands.extend(style(StyleKey::Up, 0x00_C0_FF_FF));
    commands.extend(style(StyleKey::Grid, 0x22_28_34_FF));
    commands.extend(indicator(1, 1, DEFAULT_PANE, &[10.0]));
    commands.extend(plot_style(
        1,
        0,
        &PlotStyle {
            rgba: 0xFF_D0_00_FF,
            width: 2.0,
            dash: Dash::Dashed,
            hidden: false,
        },
    ));
    host.run(&commands);
    host.transcript.clone()
}

/// A pane the host added for an RSI, its separator dragged up by 60 pixels.
fn panes_dragged() -> String {
    let mut host = Host::with(800.0, 500.0, 1.0, &two_hundred_bars(), HOUR);
    let mut commands = add_pane(7, 1.0);
    commands.extend(indicator(2, 14, 7, &[]));
    host.run(&commands);
    let line = host
        .engine
        .pane_rects()
        .next()
        .map_or(0.0, |(_, top, height)| (top + height) as f32);
    let mut commands = mouse_drag((300.0, line), (300.0, line - 60.0), 3);
    commands.extend(mouse_move(300.0, line - 100.0));
    host.run(&commands);
    host.transcript.clone()
}

// --- drawings (M4) ---

/// The main pane's id, which drawings name.
const MAIN_PANE: u32 = 0;

/// The anchors of a tool in the drawing scenes: spread over the sixty bars, at prices of
/// those bars, so no three lie on one line. Screen tools get the same places as fractions
/// of the plot.
fn tool_anchors(tool: &nxt_scene::drawings::tools::Tool) -> Vec<Anchor> {
    use nxt_scene::drawings::tools::Count;
    let bars = sixty_bars();
    let at = |index: usize, price: f64| Anchor {
        time_ms: bars[index].time_ms,
        price,
    };
    let spread = [
        at(20, bars[20].high + 0.5),
        at(40, bars[40].low - 0.5),
        at(30, bars[30].low - 1.5),
        at(50, bars[50].high + 1.0),
        at(55, bars[55].low - 1.0),
        at(12, bars[12].low - 1.0),
        at(35, bars[35].high + 1.5),
    ];
    for family in [
        m5_fib::anchors,
        m5_gann::anchors,
        m5_patterns::anchors,
        m5_measuring::anchors,
    ] {
        if let Some(anchors) = family(tool.name, &at, &bars) {
            return anchors;
        }
    }
    // Tools whose anchors mean more than places get anchors that make sense for them.
    match tool.name {
        // Start, end, then the points it passes at a third and two thirds: an S.
        "double_curve" => {
            return vec![
                at(20, bars[20].high),
                at(50, bars[50].high),
                at(30, bars[30].low - 1.5),
                at(40, bars[40].high + 1.5),
            ]
        }
        // Four touches in time order, narrowing: A and C on the upper line, B and D on
        // the lower one.
        "triangle_pattern" => return vec![at(20, 98.6), at(26, 95.6), at(32, 98.0), at(38, 96.4)],
        // Entry, then a target above it.
        "long_position" => return vec![at(20, 97.0), at(40, 99.0)],
        _ => {}
    }
    let mut anchors: Vec<Anchor> = match tool.count {
        Count::Exactly(n) => spread[..n].to_vec(),
        Count::AtLeast(_) => spread[..3].to_vec(),
        // A stroke: a wave through twelve bars.
        Count::Stroke => (0..12)
            .map(|i| {
                let wave = [
                    0.0, 0.8, 1.4, 1.6, 1.2, 0.4, -0.4, -1.2, -1.6, -1.4, -0.8, 0.0,
                ][i];
                at(22 + 2 * i, bars[30].close + 2.0 * wave)
            })
            .collect(),
    };
    if tool.screen {
        // x in millionths of the plot's width, y as a fraction of its height.
        for (k, anchor) in anchors.iter_mut().enumerate() {
            let (x, y) = [
                (250_000, 0.3),
                (600_000, 0.6),
                (400_000, 0.8),
                (800_000, 0.2),
            ][k];
            *anchor = Anchor {
                time_ms: x,
                price: y,
            };
        }
    }
    anchors
}

/// A chart of sixty bars with one drawing of `name`, made by code and selected, so the
/// overlay shows its handles.
fn tool_scene(name: &str) -> String {
    let tool = nxt_scene::drawings::tools::by_name(name).expect("a tool");
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    host.run(&draw::add(
        1,
        tool.id,
        MAIN_PANE,
        drawing_flag::SELECTED,
        &tool_anchors(tool),
        &[],
    ));
    host.transcript.clone()
}

macro_rules! tool_scenes {
    ($($scene:ident = $name:literal,)+) => {
        $(
            fn $scene() -> String {
                tool_scene($name)
            }
        )+
    };
}

tool_scenes!(
    tool_trend_line = "trend_line",
    tool_ray = "ray",
    tool_extended = "extended",
    tool_horizontal_line = "horizontal_line",
    tool_horizontal_ray = "horizontal_ray",
    tool_vertical_line = "vertical_line",
    tool_cross_line = "cross_line",
    tool_info_line = "info_line",
    tool_trend_angle = "trend_angle",
    tool_arrow = "arrow",
    tool_parallel_channel = "parallel_channel",
    tool_disjoint_angle = "disjoint_angle",
    tool_flat_bottom = "flat_bottom",
    tool_regression_trend = "regression_trend",
    tool_rectangle = "rectangle",
    tool_rotated_rectangle = "rotated_rectangle",
    tool_circle = "circle",
    tool_ellipse = "ellipse",
    tool_triangle = "triangle",
    tool_polyline = "polyline",
    tool_path = "path",
    tool_curve = "curve",
    tool_double_curve = "double_curve",
    tool_arc = "arc",
    tool_brush = "brush",
    tool_highlighter = "highlighter",
    tool_text = "text",
    tool_anchored_text = "anchored_text",
    tool_note = "note",
    tool_anchored_note = "anchored_note",
    tool_signpost = "signpost",
    tool_callout = "callout",
    tool_balloon = "balloon",
    tool_price_label = "price_label",
    tool_price_note = "price_note",
    tool_arrow_marker = "arrow_marker",
    tool_arrow_up = "arrow_up",
    tool_arrow_down = "arrow_down",
    tool_arrow_left = "arrow_left",
    tool_arrow_right = "arrow_right",
    tool_flag = "flag",
    tool_icon = "icon",
    tool_fib_retracement = "fib_retracement",
    tool_triangle_pattern = "triangle_pattern",
    tool_long_position = "long_position",
    tool_short_position = "short_position",
    tool_measure = "measure",
    tool_fib_trend_ext = "fib_trend_ext",
    tool_fib_channel = "fib_channel",
    tool_fib_timezone = "fib_timezone",
    tool_fib_trend_time = "fib_trend_time",
    tool_fib_speed_resist_fan = "fib_speed_resist_fan",
    tool_fib_speed_resist_arcs = "fib_speed_resist_arcs",
    tool_fib_circles = "fib_circles",
    tool_fib_spiral = "fib_spiral",
    tool_fib_wedge = "fib_wedge",
    tool_pitchfork = "pitchfork",
    tool_schiff_pitchfork = "schiff_pitchfork",
    tool_schiff_pitchfork_modified = "schiff_pitchfork_modified",
    tool_inside_pitchfork = "inside_pitchfork",
    tool_pitchfan = "pitchfan",
    tool_gannbox = "gannbox",
    tool_gannbox_square = "gannbox_square",
    tool_gannbox_fixed = "gannbox_fixed",
    tool_gannbox_fan = "gannbox_fan",
    tool_abcd_pattern = "abcd_pattern",
    tool_xabcd_pattern = "xabcd_pattern",
    tool_cypher_pattern = "cypher_pattern",
    tool_three_drives_pattern = "3divers_pattern",
    tool_head_and_shoulders = "head_and_shoulders",
    tool_elliott_impulse_wave = "elliott_impulse_wave",
    tool_elliott_correction = "elliott_correction",
    tool_elliott_triangle_wave = "elliott_triangle_wave",
    tool_elliott_double_combo = "elliott_double_combo",
    tool_elliott_triple_combo = "elliott_triple_combo",
    tool_cyclic_lines = "cyclic_lines",
    tool_time_cycles = "time_cycles",
    tool_sine_line = "sine_line",
    tool_price_range = "price_range",
    tool_date_range = "date_range",
    tool_date_and_price_range = "date_and_price_range",
    tool_forecast = "forecast",
    tool_projection = "projection",
    tool_bars_pattern = "bars_pattern",
    tool_ghost_feed = "ghost_feed",
    tool_fixed_range_volume_profile = "fixed_range_volume_profile",
);

/// Bars that grow by 3% an hour on a log scale: a trend line, a horizontal line and a
/// Fibonacci retracement stay on the prices they were given.
fn log_bars() -> Vec<Bar> {
    (0..120)
        .map(|i| {
            let close = 10.0 * (1.0 + f64::from(i) * 0.03);
            bar(
                i64::from(i),
                HOUR,
                [close * 0.99, close * 1.01, close * 0.98, close],
                1_000.0,
            )
        })
        .collect()
}

/// Three drawings over the whole of `bars`.
fn three_drawings(bars: &[Bar]) -> Vec<u8> {
    let at = |index: usize, price: f64| Anchor {
        time_ms: bars[index].time_ms,
        price,
    };
    let (first, last) = (bars[10].close, bars[bars.len() - 10].close);
    let mut commands = draw::add(
        1,
        tool_id("trend_line"),
        MAIN_PANE,
        0,
        &[at(10, first), at(bars.len() - 10, last)],
        &[],
    );
    commands.extend(draw::add(
        2,
        tool_id("horizontal_line"),
        MAIN_PANE,
        0,
        &[at(bars.len() / 2, (first + last) / 2.0)],
        &[],
    ));
    commands.extend(draw::add(
        3,
        tool_id("fib_retracement"),
        MAIN_PANE,
        0,
        &[at(bars.len() / 3, first), at(bars.len() * 2 / 3, last)],
        &[],
    ));
    commands
}

fn tool_id(name: &str) -> u32 {
    nxt_scene::drawings::tools::by_name(name)
        .expect("a tool")
        .id
}

fn drawings_log_scale() -> String {
    let bars = log_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let mut commands = fit();
    commands.extend(scale_mode(0, Side::Right, ScaleMode::Log));
    commands.extend(three_drawings(&bars));
    host.run(&commands);
    host.transcript.clone()
}

fn drawings_percent_scale() -> String {
    let bars = log_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let mut commands = fit();
    commands.extend(scale_mode(0, Side::Right, ScaleMode::Percent));
    commands.extend(three_drawings(&bars));
    host.run(&commands);
    host.transcript.clone()
}

/// An indicator in a pane of its own, with a horizontal line at 70 and a rectangle in
/// that pane, and a trend line in the main pane.
fn drawings_in_a_pane() -> String {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 500.0, 1.0, &bars, HOUR);
    host.run(&indicator(1, 14, DEFAULT_PANE, &[]));
    let at = |index: usize, price: f64| Anchor {
        time_ms: bars[index].time_ms,
        price,
    };
    let mut commands = draw::add(2, tool_id("horizontal_line"), 1, 0, &[at(30, 70.0)], &[]);
    commands.extend(draw::add(
        3,
        tool_id("rectangle"),
        1,
        drawing_flag::SELECTED,
        &[at(25, 60.0), at(45, 35.0)],
        &[],
    ));
    commands.extend(draw::add(
        4,
        tool_id("trend_line"),
        MAIN_PANE,
        0,
        &[at(15, bars[15].low), at(55, bars[55].high)],
        &[],
    ));
    host.run(&commands);
    host.transcript.clone()
}

/// A rectangle in the middle of a drag by its body: it is painted on the overlay, and
/// the drawings layer is kept.
fn drawing_dragged() -> String {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let at = |index: usize, price: f64| Anchor {
        time_ms: bars[index].time_ms,
        price,
    };
    let top = bars[20..40].iter().map(|b| b.high).fold(f64::MIN, f64::max);
    let bottom = bars[20..40].iter().map(|b| b.low).fold(f64::MAX, f64::min);
    host.run(&draw::add(
        1,
        tool_id("rectangle"),
        MAIN_PANE,
        0,
        &[at(20, top), at(40, bottom)],
        &[(PropKey::FillColor, PropertyValue::Color(0x2962_FF33))],
    ));
    let plot = host.plot().expect("a plot");
    let middle = host.layers[1]
        .iter()
        .find_map(|op| match op {
            DrawOp::Path { points, .. } => Some(points.clone()),
            _ => None,
        })
        .expect("the rectangle");
    let (mut x, mut y) = (0.0, 0.0);
    for [px, py] in &middle {
        x += px / middle.len() as f32;
        y += py / middle.len() as f32;
    }
    assert!(x > plot[0] && y > plot[1]);
    let mut commands = mouse(PointerKind::Down, x, y);
    commands.extend(mouse(PointerKind::Move, x + 30.0, y + 20.0));
    commands.extend(mouse(PointerKind::Move, x + 60.0, y + 40.0));
    host.run(&commands);
    host.transcript.clone()
}

/// A trend line being placed: the first click is down, the pointer is elsewhere.
fn drawing_tool_placing() -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &sixty_bars(), HOUR);
    let mut commands = draw::tool(tool_id("trend_line"), false);
    commands.extend(mouse(PointerKind::Down, 200.3, 150.6));
    commands.extend(mouse(PointerKind::Up, 200.3, 150.6));
    commands.extend(mouse_move(420.3, 250.6));
    host.run(&commands);
    host.transcript.clone()
}

/// A trend line between two bars keeps its times when new bars arrive and the view
/// follows them.
fn drawings_after_new_bars() -> String {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let at = |index: usize, price: f64| Anchor {
        time_ms: bars[index].time_ms,
        price,
    };
    host.run(&draw::add(
        1,
        tool_id("trend_line"),
        MAIN_PANE,
        0,
        &[at(20, bars[20].low), at(50, bars[50].high)],
        &[],
    ));
    let more: Vec<Bar> = walk(70, 7, 10_000, 100, HOUR).split_off(60);
    host.run(&update_bars(&more));
    host.transcript.clone()
}
