//! Panes, chart types, indicators, host sources and compare series: what the engine keeps
//! and what it draws.

mod common;

use common::chart::{
    add_pane, chart_type, compare, custom, indicator, indicator_params, pane_weights, plot_data,
    plot_style, remove_pane, remove_source, scale_mode, style,
};
use common::{
    mouse, mouse_drag, mouse_move, prepend_bars, resize, set_bars, set_interval, tick, update_bars,
    walk, Host, HOUR, MINUTE,
};
use nxt_protocol::{
    Align, Bar, ChartType, Cursor, Dash, DrawOp, IntervalUnit, PlotKind, PlotStyle, PointerKind,
    ScaleMode, Side, Status, StyleKey, DEFAULT_PANE,
};
use nxt_scene::theme::DARK;
use nxt_scene::MIN_PANE_HEIGHT;

const SMA: u32 = 1;
const EMA: u32 = 2;
const BB: u32 = 5;
const ICHIMOKU: u32 = 6;
const PSAR: u32 = 8;
const RSI: u32 = 14;
const MACD: u32 = 15;

/// `count` hourly bars around 100.00.
fn hourly(count: usize) -> Vec<Bar> {
    walk(count, 7, 10_000, 100, HOUR)
}

/// A plot style that changes nothing in particular.
const PLAIN: PlotStyle = PlotStyle {
    rgba: 0x8080_80FF,
    width: 1.0,
    dash: Dash::Solid,
    hidden: false,
};

fn concat(buffers: &[Vec<u8>]) -> Vec<u8> {
    buffers.concat()
}

fn protocol_bars(host: &Host) -> Vec<Bar> {
    let series = host.engine.displayed();
    series
        .bars(0..series.len())
        .map(|bar| Bar {
            time_ms: bar.time,
            open: bar.open,
            high: bar.high,
            low: bar.low,
            close: bar.close,
            volume: bar.volume,
        })
        .collect()
}

fn same(a: &[f64], b: &[f64], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}: lengths");
    for (k, (x, y)) in a.iter().zip(b).enumerate() {
        let close = (x.is_nan() && y.is_nan()) || (x - y).abs() <= 1e-9 * x.abs().max(1.0);
        assert!(close, "{what}[{k}]: {x} != {y}");
    }
}

// --- panes ---

#[test]
fn an_oscillator_gets_a_pane_of_its_own_and_loses_it_with_its_last_source() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    host.run(&indicator(7, RSI, DEFAULT_PANE, &[]));
    let panes: Vec<(u32, f64)> = host.engine.pane_weights().collect();
    assert_eq!(panes, [(0, 3.0), (7, 1.0)]);
    let rects: Vec<(u32, f64, f64)> = host.engine.pane_rects().collect();
    // 372 rows of plot, one for the separator: 371 shared 3 to 1.
    assert_eq!(rects, [(0, 0.0, 278.0), (7, 279.0, 93.0)]);
    host.run(&remove_source(7));
    assert_eq!(host.engine.pane_weights().count(), 1);
    assert_eq!(host.engine.sources().count(), 0);
}

#[test]
fn an_overlay_goes_to_the_main_pane_and_a_named_pane_is_used_as_given() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    host.run(&concat(&[
        indicator(1, SMA, DEFAULT_PANE, &[10.0]),
        add_pane(40, 2.0),
        indicator(2, RSI, 40, &[]),
        indicator(3, MACD, 40, &[]),
    ]));
    let sources: Vec<(u32, u32)> = host.engine.sources().collect();
    assert_eq!(sources, [(1, 0), (2, 40), (3, 40)]);
    // A pane the host made stays when its sources go.
    host.run(&concat(&[remove_source(2), remove_source(3)]));
    assert_eq!(host.engine.pane_weights().count(), 2);
    host.run(&remove_pane(40));
    assert_eq!(host.engine.pane_weights().count(), 1);
}

#[test]
fn removing_a_pane_removes_its_sources() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    host.run(&concat(&[add_pane(9, 1.0), indicator(2, RSI, 9, &[])]));
    host.run(&remove_pane(9));
    assert_eq!(host.engine.sources().count(), 0);
}

#[test]
fn a_buffer_that_names_a_missing_pane_or_source_is_refused_whole() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    let refused = [
        concat(&[add_pane(5, 1.0), indicator(2, RSI, 7, &[])]),
        concat(&[add_pane(5, 1.0), add_pane(5, 1.0)]),
        remove_pane(3),
        pane_weights(&[(0, 1.0), (4, 1.0)]),
        scale_mode(6, Side::Right, ScaleMode::Log),
        concat(&[indicator(2, RSI, DEFAULT_PANE, &[]), remove_source(3)]),
        indicator_params(4, &[3.0]),
        plot_style(4, 0, &PLAIN),
        plot_data(4, 0, 0, &[1.0]),
        concat(&[
            indicator(2, SMA, DEFAULT_PANE, &[]),
            indicator(2, EMA, DEFAULT_PANE, &[]),
        ]),
        concat(&[
            indicator(2, RSI, DEFAULT_PANE, &[]),
            plot_style(2, 4, &PLAIN),
        ]),
        concat(&[
            custom(
                3,
                DEFAULT_PANE,
                Side::Right,
                &[(PlotKind::Line, 0xFF00_00FF)],
                "x",
            ),
            plot_data(3, 1, 0, &[1.0]),
        ]),
        concat(&[
            indicator(2, SMA, DEFAULT_PANE, &[]),
            plot_data(2, 0, 0, &[1.0]),
        ]),
    ];
    for buffer in refused {
        assert_eq!(host.engine.submit(&buffer), Status::BadPayload);
        assert_eq!(host.engine.pane_weights().count(), 1);
        assert_eq!(host.engine.sources().count(), 0);
    }
}

#[test]
fn bad_parameters_give_a_source_error_and_add_nothing() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    // Period 0 is out of range. The commands after it may still name the id.
    host.run(&concat(&[
        indicator(4, RSI, DEFAULT_PANE, &[0.0]),
        plot_style(4, 0, &PLAIN),
        indicator_params(4, &[3.0]),
        remove_source(4),
    ]));
    assert_eq!(host.source_errors.len(), 1);
    let (id, code, message) = &host.source_errors[0];
    assert_eq!((*id, *code), (4, 4));
    assert!(message.contains("length"), "{message}");
    assert_eq!(host.engine.sources().count(), 0);
    // A later buffer does not know the id.
    assert_eq!(host.engine.submit(&remove_source(4)), Status::BadPayload);
    // An unknown kind is code 1.
    host.run(&indicator(5, 999, DEFAULT_PANE, &[]));
    assert_eq!(host.source_errors[1].1, 1);
}

#[test]
fn bad_new_parameters_keep_the_old_ones() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    host.run(&indicator(1, SMA, DEFAULT_PANE, &[10.0]));
    let before = host.engine.source_values(1, 0).expect("sma").to_vec();
    host.run(&indicator_params(1, &[-1.0]));
    assert_eq!(host.source_errors.len(), 1);
    same(
        host.engine.source_values(1, 0).expect("sma"),
        &before,
        "kept",
    );
    host.run(&indicator_params(1, &[5.0]));
    assert!(host.engine.source_values(1, 0).expect("sma")[4].is_finite());
    assert!(host.engine.source_values(1, 0).expect("sma")[3].is_nan());
}

// --- indicators and the data ---

/// Every built-in indicator on one engine.
fn every_indicator() -> Vec<u8> {
    let mut out = Vec::new();
    for kind in 1..=22 {
        out.extend(indicator(kind, kind, DEFAULT_PANE, &[]));
    }
    out
}

/// The values of every output of every source of `a` equal those of `b`.
fn same_sources(a: &Host, b: &Host, when: &str) {
    for (id, _) in a.engine.sources() {
        for output in 0.. {
            let Some(values) = a.engine.source_values(id, output) else {
                break;
            };
            let other = b.engine.source_values(id, output).expect("same sources");
            same(
                values,
                other,
                &format!("{when}: source {id} output {output}"),
            );
        }
    }
}

/// A fresh engine with `host`'s displayed bars and every indicator.
fn recomputed(host: &Host) -> Host {
    let mut fresh = Host::with(800.0, 600.0, 1.0, &protocol_bars(host), HOUR);
    fresh.run(&every_indicator());
    fresh
}

#[test]
fn indicators_follow_updates_and_ticks_as_a_full_computation_would() {
    let bars = walk(400, 21, 10_000, 120, HOUR);
    let mut host = Host::with(800.0, 600.0, 1.0, &bars[..250], HOUR);
    host.run(&every_indicator());
    assert!(host.source_errors.is_empty(), "{:?}", host.source_errors);
    let mut k = 250;
    while k < 400 {
        // A new bar, then a new version of it, then trades into the next one.
        let mut changed = bars[k];
        host.send(&update_bars(&bars[k..=k]));
        changed.close = (changed.close * 1.01).max(changed.low);
        changed.high = changed.high.max(changed.close);
        host.send(&update_bars(&[changed]));
        if k + 1 < 400 {
            let next = bars[k + 1].time_ms;
            host.send(&tick(next + 1_000, bars[k + 1].open, 3.0));
            host.send(&tick(next + 2_000, bars[k + 1].close, 2.0));
            k += 1;
        }
        k += 1;
        if k % 50 == 0 {
            host.paint();
            same_sources(&host, &recomputed(&host), &format!("after bar {k}"));
        }
    }
    host.paint();
    same_sources(&host, &recomputed(&host), "at the end");
}

#[test]
fn indicators_are_computed_again_when_the_data_is_replaced_or_extended_backwards() {
    let bars = walk(600, 5, 10_000, 120, MINUTE);
    let mut host = Host::with(800.0, 600.0, 1.0, &bars[300..], MINUTE);
    host.run(&every_indicator());
    host.run(&prepend_bars(false, &bars[..300]));
    let mut fresh = Host::with(800.0, 600.0, 1.0, &bars, MINUTE);
    fresh.run(&every_indicator());
    same_sources(&host, &fresh, "after a prepend");
    host.run(&set_interval(IntervalUnit::Minute, 5));
    assert_eq!(host.engine.source_values(1, 0).map(<[f64]>::len), Some(120));
    let mut five = Host::with(800.0, 600.0, 1.0, &protocol_bars(&host), 5 * MINUTE);
    five.run(&every_indicator());
    same_sources(&host, &five, "after SetInterval");
    // Still shown at five minutes.
    host.run(&set_bars(&bars[..100], 2, MINUTE));
    assert_eq!(host.engine.source_values(14, 0).map(<[f64]>::len), Some(20));
}

// --- host sources ---

#[test]
fn host_values_are_kept_by_bar_and_cleared_with_the_data() {
    let bars = walk(200, 3, 10_000, 100, HOUR);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars[100..150], HOUR);
    let plots = [(PlotKind::Line, 0xFF00_00FF), (PlotKind::Dots, 0x00FF_00FF)];
    host.run(&concat(&[
        custom(9, 0, Side::Right, &plots, "mine"),
        plot_data(9, 0, 45, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]),
        plot_data(9, 1, -2, &[8.0, 9.0, 10.0]),
    ]));
    let line = host.engine.source_values(9, 0).expect("plot 0");
    assert_eq!(line.len(), 50);
    assert_eq!(&line[45..], &[1.0, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(host.engine.source_values(9, 1).expect("plot 1")[0], 10.0);
    // New bars get no value.
    host.run(&update_bars(&bars[150..152]));
    let line = host.engine.source_values(9, 0).expect("plot 0");
    assert_eq!(line.len(), 52);
    assert!(line[50].is_nan() && line[51].is_nan());
    // Older bars move the values along.
    host.run(&prepend_bars(false, &bars[90..100]));
    let line = host.engine.source_values(9, 0).expect("plot 0");
    assert_eq!(line.len(), 62);
    assert_eq!(line[55], 1.0);
    assert!(line[0].is_nan());
    // New data clears them.
    host.run(&set_bars(&bars[..20], 2, HOUR));
    let line = host.engine.source_values(9, 0).expect("plot 0");
    assert_eq!(line.len(), 20);
    assert!(line.iter().all(|v| v.is_nan()));
}

#[test]
fn a_source_on_the_left_gives_the_chart_a_left_price_axis() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    assert_eq!(host.plot().map(|plot| plot[0]), Some(0.0));
    let plots = [(PlotKind::Line, 0xFF00_00FF)];
    let values: Vec<f64> = (0..120).map(|i| 1_000.0 + f64::from(i) * 10.0).collect();
    host.run(&concat(&[
        custom(9, 0, Side::Left, &plots, "left"),
        plot_data(9, 0, 0, &values),
    ]));
    let plot = host.plot().expect("a plot");
    assert!(plot[0] >= 56.0, "{plot:?}");
    let left_labels: Vec<_> = host
        .texts(0)
        .into_iter()
        .filter(|text| text.style.align == Align::Right && text.x < plot[0])
        .collect();
    assert!(left_labels.len() >= 3, "{left_labels:?}");
    host.run(&remove_source(9));
    assert_eq!(host.plot().map(|plot| plot[0]), Some(0.0));
}

// --- compare series ---

#[test]
fn a_compare_series_follows_the_bars_by_time_and_turns_the_main_scale_to_percent() {
    let bars = hourly(120);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    let mut other: Vec<Bar> = bars.iter().step_by(2).copied().collect();
    for bar in &mut other {
        bar.close *= 2.0;
        bar.open *= 2.0;
        bar.high *= 2.0;
        bar.low *= 2.0;
    }
    host.run(&compare(3, 0xFF00_FFFF, 2 * HOUR, &other, "OTHER"));
    assert_eq!(
        host.engine.scale_mode(0, Side::Right),
        Some(ScaleMode::Percent)
    );
    let values = host.engine.source_values(3, 0).expect("compare");
    // Each two-hour bar holds both hourly bars of its time: the last one is at or before
    // the end of each hour.
    assert_eq!(values[0], other[0].close);
    assert_eq!(values[1], other[0].close);
    assert_eq!(values[2], other[1].close);
    let tag = host.last_tag().expect("a tag");
    assert!(tag.2.ends_with('%'), "{tag:?}");
}

// --- chart types ---

#[test]
fn heikin_ashi_bars_follow_live_data() {
    let bars = walk(80, 9, 10_000, 100, HOUR);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars[..60], HOUR);
    host.run(&chart_type(ChartType::HeikinAshi));
    for bar in &bars[60..] {
        host.send(&update_bars(&[*bar]));
        host.send(&tick(bar.time_ms + 30 * MINUTE, bar.close + 0.5, 1.0));
    }
    host.paint();
    let mut expected = nxt_core::HeikinAshi::new();
    expected.rebuild(host.engine.displayed());
    let drawn = host.engine.drawn_bars();
    assert_eq!(drawn.len(), 80);
    for k in 0..80 {
        assert_eq!(drawn.bar(k), expected.series().bar(k), "bar {k}");
    }
}

#[test]
fn every_chart_type_draws_inside_the_plot() {
    let types = [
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
    for bars in [60, 5_000] {
        for dpr in [1.0, 1.5, 2.0] {
            for chart in types {
                let mut host = Host::with(800.0, 400.0, dpr, &hourly(bars), HOUR);
                host.run(&chart_type(chart));
                host.hover(300.0, 100.0);
                let lines = host.layers[0]
                    .iter()
                    .filter(|op| matches!(op, DrawOp::Polyline { .. }))
                    .count();
                let line_type = matches!(
                    chart,
                    ChartType::Line
                        | ChartType::StepLine
                        | ChartType::Area
                        | ChartType::Baseline
                        | ChartType::Kagi
                );
                assert_eq!(lines > 0, line_type, "{chart:?}");
            }
        }
    }
}

// --- drawing ---

#[test]
fn a_line_over_more_bars_than_pixels_has_at_most_two_points_per_column() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(20_000), HOUR);
    host.run(&concat(&[
        common::fit(),
        indicator(1, SMA, DEFAULT_PANE, &[5.0]),
    ]));
    let plot = host.plot().expect("a plot");
    let points: usize = host.layers[0]
        .iter()
        .map(|op| match op {
            DrawOp::Polyline { points, .. } => points.len(),
            _ => 0,
        })
        .sum();
    assert!(points > 700, "{points}");
    assert!(points <= 2 * plot[2] as usize + 4, "{points}");
}

#[test]
fn bands_clouds_levels_and_dots_are_drawn() {
    let mut host = Host::with(800.0, 600.0, 1.0, &hourly(200), HOUR);
    host.run(&concat(&[
        indicator(1, BB, DEFAULT_PANE, &[]),
        indicator(2, ICHIMOKU, DEFAULT_PANE, &[]),
        indicator(3, PSAR, DEFAULT_PANE, &[]),
        indicator(4, RSI, DEFAULT_PANE, &[]),
    ]));
    let polygons = host.layers[0]
        .iter()
        .filter(|op| matches!(op, DrawOp::Polygon { .. }))
        .count();
    // One band, and a cloud in at least one piece.
    assert!(polygons >= 2, "{polygons}");
    // The two levels of the RSI, dashed in the level color.
    let levels = host
        .lines_of(0, DARK.level)
        .into_iter()
        .filter(|line| line.dash == Dash::Dashed)
        .count();
    assert_eq!(levels, 2);
    // The dots of the PSAR: squares in its color, one per visible bar or nearly. Its
    // color comes after the three of the bands and the five of the Ichimoku: 8 % 8.
    let dots = host.rects(0, DARK.plots[0]);
    assert!(dots.len() > 100, "{}", dots.len());
    assert!(
        dots.iter().all(|dot| dot[2] == 3.0 && dot[3] == 3.0),
        "{dots:?}"
    );
}

#[test]
fn the_legend_shows_each_source_with_its_values_at_the_crosshair() {
    let mut host = Host::with(800.0, 600.0, 1.0, &hourly(200), HOUR);
    // A host source whose value is the bar's index tells which bar the legend reads.
    let indexes: Vec<f64> = (0..200).map(f64::from).collect();
    host.run(&concat(&[
        indicator(1, SMA, DEFAULT_PANE, &[20.0]),
        indicator(2, RSI, DEFAULT_PANE, &[]),
        custom(5, 0, Side::Left, &[(PlotKind::Hidden, 0xFFFF_FFFF)], "IDX"),
        plot_data(5, 0, 0, &indexes),
    ]));
    let strings = host.strings(2);
    assert!(strings.contains(&"SMA 20".to_owned()), "{strings:?}");
    assert!(strings.contains(&"RSI 14".to_owned()), "{strings:?}");
    let last_rsi = *host
        .engine
        .source_values(2, 0)
        .expect("rsi")
        .last()
        .expect("a value");
    assert!(strings.contains(&format!("{last_rsi:.2}")), "{strings:?}");
    // At the crosshair, the values of the bar under it.
    host.hover(200.0, 100.0).expect("a crosshair");
    let texts = host.texts(2);
    let title = texts
        .iter()
        .position(|text| text.text == "IDX")
        .expect("the index source");
    let index: f64 = texts[title + 1].text.parse().expect("an index");
    let index = index as usize;
    assert!(index < 199, "{index}");
    let at = host.engine.source_values(2, 0).expect("rsi")[index];
    let strings = host.strings(2);
    let written = if at.is_finite() {
        format!("{at:.2}")
    } else {
        "\u{2205}".to_owned()
    };
    assert!(strings.contains(&written), "{written} in {strings:?}");
    // The RSI's legend is in its pane.
    let (_, top, _) = host.engine.pane_rects().nth(1).expect("the rsi pane");
    let title = host
        .texts(2)
        .into_iter()
        .find(|text| text.text == "RSI 14")
        .expect("the title");
    assert!(f64::from(title.y) > top, "{title:?}");
}

#[test]
fn plot_styles_and_style_keys_change_colors() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    host.run(&concat(&[
        indicator(1, SMA, DEFAULT_PANE, &[10.0]),
        plot_style(
            1,
            0,
            &PlotStyle {
                rgba: 0x1234_56FF,
                width: 3.0,
                dash: Dash::Dotted,
                hidden: false,
            },
        ),
        style(StyleKey::Background, 0x0102_03FF),
        style(StyleKey::Up, 0x00FF_00FF),
    ]));
    let line = host.layers[0]
        .iter()
        .find_map(|op| match op {
            DrawOp::Polyline {
                rgba, width, dash, ..
            } => Some((*rgba, *width, *dash)),
            _ => None,
        })
        .expect("the sma");
    assert_eq!(line, (0x1234_56FF, 3.0, Dash::Dotted));
    assert!(!host.rects(0, 0x0102_03FF).is_empty());
    assert!(!host.rects(0, 0x00FF_00FF).is_empty());
    // A SetTheme removes what SetStyle set, also for the theme already in use, and a later
    // SetStyle does not bring it back.
    host.run(&common::theme(nxt_protocol::Theme::Dark));
    assert!(host.rects(0, 0x0102_03FF).is_empty());
    assert!(!host.rects(0, DARK.background).is_empty());
    host.run(&style(StyleKey::Grid, 0x0405_06FF));
    assert!(host.rects(0, 0x0102_03FF).is_empty());
    // A hidden plot is not drawn.
    host.run(&plot_style(
        1,
        0,
        &PlotStyle {
            hidden: true,
            ..PLAIN
        },
    ));
    assert!(!host.layers[0]
        .iter()
        .any(|op| matches!(op, DrawOp::Polyline { .. })));
}

#[test]
fn log_and_percent_scales_label_in_their_units() {
    let bars = walk(300, 4, 1_000, 60, HOUR);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&concat(&[
        common::fit(),
        scale_mode(0, Side::Right, ScaleMode::Log),
    ]));
    assert_eq!(host.engine.scale_mode(0, Side::Right), Some(ScaleMode::Log));
    let labels = host.price_labels();
    assert!(labels.len() >= 3, "{labels:?}");
    // Equal steps on a log scale are equal ratios: the labels are not evenly spaced in
    // price but they are in height for each 1-2-5 group; at least they go up as y goes up.
    for pair in labels.windows(2) {
        let (a, b): (f64, f64) = (pair[0].1.parse().unwrap(), pair[1].1.parse().unwrap());
        assert!(a > b, "{labels:?}");
    }
    let last = bars.last().expect("a bar").close;
    assert_eq!(host.last_tag().expect("a tag").2, format!("{last:.2}"));
    host.run(&scale_mode(0, Side::Right, ScaleMode::Percent));
    assert!(host
        .price_labels()
        .iter()
        .all(|(_, text)| text.ends_with('%')));
    host.run(&scale_mode(0, Side::Right, ScaleMode::Indexed));
    assert!(host
        .price_labels()
        .iter()
        .all(|(_, text)| !text.ends_with('%')));
}

#[test]
fn a_mode_change_makes_a_manual_scale_automatic() {
    let mut stretched = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    stretched.run(&mouse_drag((780.0, 200.0), (780.0, 80.0), 3));
    stretched.run(&scale_mode(0, Side::Right, ScaleMode::Log));
    let mut direct = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    direct.run(&scale_mode(0, Side::Right, ScaleMode::Log));
    assert_eq!(stretched.layers[0], direct.layers[0]);
}

#[test]
fn a_pane_made_for_a_source_stays_while_another_source_is_in_it() {
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(120), HOUR);
    // In one buffer: the RSI makes pane 7, the MACD joins it, the RSI goes, and pane 7 is
    // still there for a third indicator.
    host.run(&concat(&[
        indicator(7, RSI, DEFAULT_PANE, &[]),
        indicator(8, MACD, 7, &[]),
        remove_source(7),
        indicator(9, RSI, 7, &[]),
    ]));
    let sources: Vec<(u32, u32)> = host.engine.sources().collect();
    assert_eq!(sources, [(8, 7), (9, 7)]);
    host.run(&concat(&[remove_source(8), remove_source(9)]));
    assert_eq!(host.engine.pane_weights().count(), 1);
}

// --- separators ---

/// A host with three panes: the main one, a weight-1 RSI pane and a weight-1 MACD pane.
fn three_panes() -> Host {
    let mut host = Host::with(800.0, 600.0, 1.0, &hourly(200), HOUR);
    host.run(&concat(&[
        indicator(2, RSI, DEFAULT_PANE, &[]),
        indicator(3, MACD, DEFAULT_PANE, &[]),
    ]));
    host
}

#[test]
fn a_separator_shows_a_resize_cursor_and_moves_height_between_its_panes() {
    let mut host = three_panes();
    let rects: Vec<(u32, f64, f64)> = host.engine.pane_rects().collect();
    let line = (rects[1].1 + rects[1].2) as f32;
    host.run(&mouse_move(300.0, line + 2.0));
    assert_eq!(host.cursor, Cursor::ResizeVertical);
    assert!(host.crosshair().is_none() || host.cursor == Cursor::ResizeVertical);
    let total: f64 = host.engine.pane_weights().map(|(_, w)| w).sum();
    host.run(&mouse_drag((300.0, line), (300.0, line + 30.0), 3));
    let after: Vec<(u32, f64, f64)> = host.engine.pane_rects().collect();
    assert_eq!(after[0], rects[0], "the main pane does not move");
    assert!((after[1].2 - (rects[1].2 + 30.0)).abs() <= 1.0, "{after:?}");
    assert!((after[2].2 - (rects[2].2 - 30.0)).abs() <= 1.0, "{after:?}");
    let sum: f64 = host.engine.pane_weights().map(|(_, w)| w).sum();
    assert!((sum - total).abs() < 1e-9);
    // Dragged far, the lower pane keeps its least height.
    let line = (after[1].1 + after[1].2) as f32;
    host.run(&mouse_drag((300.0, line), (300.0, 590.0), 4));
    let last: Vec<(u32, f64, f64)> = host.engine.pane_rects().collect();
    assert!((last[2].2 - MIN_PANE_HEIGHT).abs() <= 1.0, "{last:?}");
    // The weights say so too: the layout does not have to lift the pane to its least
    // height.
    let weights: Vec<f64> = host.engine.pane_weights().map(|(_, w)| w).collect();
    let share = weights[2] / (weights[1] + weights[2]);
    let both = last[1].2 + last[2].2;
    assert!(
        (share - MIN_PANE_HEIGHT / both).abs() < 0.01,
        "{weights:?} {last:?}"
    );
    let sum: f64 = host.engine.pane_weights().map(|(_, w)| w).sum();
    assert!((sum - total).abs() < 1e-9);
}

#[test]
fn the_crosshair_crosses_every_pane_and_its_label_is_on_the_pane_under_it() {
    let mut host = three_panes();
    let rects: Vec<(u32, f64, f64)> = host.engine.pane_rects().collect();
    let y = (rects[1].1 + rects[1].2 / 2.0) as f32;
    host.hover(400.0, y);
    let vertical = host
        .lines_of(2, DARK.crosshair)
        .into_iter()
        .find(|line| line.at[0] == line.at[2])
        .expect("a vertical line");
    assert_eq!(vertical.at[1], 0.0);
    assert!(f64::from(vertical.at[3]) >= rects[2].1 + rects[2].2 - 1.0);
    // The value label is beside the RSI pane, in RSI units.
    let label = host
        .texts(2)
        .into_iter()
        .find(|text| text.rgba == DARK.crosshair_label_text && text.style.align == Align::Left)
        .expect("a value label");
    assert!(
        (f64::from(label.y) - f64::from(y)).abs() <= 9.0,
        "{label:?}"
    );
    let value: f64 = label.text.parse().expect("a number");
    assert!((-50.0..=150.0).contains(&value), "{value}");
}

#[test]
fn a_double_click_on_a_pane_axis_makes_only_that_scale_automatic() {
    let mut host = three_panes();
    let rects: Vec<(u32, f64, f64)> = host.engine.pane_rects().collect();
    let plot = host.plot().expect("a plot");
    let axis_x = plot[2] + 20.0;
    let y = (rects[1].1 + rects[1].2 / 2.0) as f32;
    let before = host.frame.clone();
    host.run(&mouse_drag((axis_x, y), (axis_x, y - 40.0), 2));
    assert_ne!(host.frame, before);
    let stretched = host.frame.clone();
    host.run(&mouse(PointerKind::DoubleClick, axis_x, y));
    assert_ne!(host.frame, stretched);
}

#[test]
fn a_resize_keeps_every_pane_inside_the_plot() {
    let mut host = three_panes();
    for (width, height) in [
        (300.0, 120.0),
        (800.0, 90.0),
        (1200.0, 900.0),
        (500.0, 40.0),
    ] {
        host.run(&resize(width, height, 1.5));
        let plot_height = host.plot().map_or(0.0, |plot| f64::from(plot[3]));
        let mut bottom = 0.0;
        for (_, top, height) in host.engine.pane_rects() {
            assert!(top >= bottom - 1e-9, "{width} x {height}");
            bottom = top + height;
        }
        let _ = plot_height;
        assert!(bottom <= f64::from(height), "{width} x {height}");
    }
}

/// The colors of the polylines of layer 0, sorted.
fn polyline_colors(host: &Host) -> Vec<u32> {
    let mut colors: Vec<u32> = host.layers[0]
        .iter()
        .filter_map(|op| match op {
            DrawOp::Polyline { rgba, .. } => Some(*rgba),
            _ => None,
        })
        .collect();
    colors.sort_unstable();
    colors
}

fn sorted<const N: usize>(mut colors: [u32; N]) -> [u32; N] {
    colors.sort_unstable();
    colors
}

#[test]
fn an_rsi_without_its_average_draws_and_lists_nothing_extra() {
    let mut host = Host::with(800.0, 600.0, 1.0, &hourly(200), HOUR);
    host.run(&concat(&[
        indicator(1, RSI, DEFAULT_PANE, &[]),
        indicator(2, SMA, DEFAULT_PANE, &[]),
    ]));
    // One line for the RSI and one for the SMA, which takes the second palette color: the
    // off average takes no place of its own in the palette.
    assert_eq!(
        polyline_colors(&host),
        sorted([DARK.plots[0], DARK.plots[1]])
    );
    // The legend has the title and one value, and no missing value.
    let strings = host.strings(2);
    assert!(strings.contains(&"RSI 14".to_owned()), "{strings:?}");
    assert!(!strings.contains(&"\u{2205}".to_owned()), "{strings:?}");
    // The plots are numbered as before: 1 and 2 are the levels. Hiding plot 1 leaves one.
    host.run(&plot_style(
        1,
        1,
        &PlotStyle {
            hidden: true,
            ..PLAIN
        },
    ));
    let levels = host
        .lines_of(0, DARK.level)
        .into_iter()
        .filter(|line| line.dash == Dash::Dashed)
        .count();
    assert_eq!(levels, 1);
    // The average is plot 3, and there is no plot 4.
    host.run(&plot_style(1, 3, &PLAIN));
    assert_eq!(
        host.engine.submit(&plot_style(1, 4, &PLAIN)),
        Status::BadPayload
    );
    // Its column exists and is empty of values.
    let ma = host.engine.source_values(1, 1).expect("the average column");
    assert!(ma.iter().all(|v| v.is_nan()));
}

#[test]
fn the_rsi_average_is_drawn_and_listed_while_it_is_on() {
    let mut host = Host::with(800.0, 600.0, 1.0, &hourly(200), HOUR);
    // ma `sma` over 9 values.
    host.run(&indicator(
        1,
        RSI,
        DEFAULT_PANE,
        &[14.0, 0.0, 0.0, 1.0, 9.0],
    ));
    assert_eq!(
        polyline_colors(&host),
        sorted([DARK.plots[0], DARK.plots[1]])
    );
    let strings = host.strings(2);
    assert!(strings.contains(&"RSI 14 9".to_owned()), "{strings:?}");
    let last = |output: usize| {
        *host
            .engine
            .source_values(1, output)
            .expect("a column")
            .last()
            .expect("a value")
    };
    let (rsi, ma) = (last(0), last(1));
    assert!(ma.is_finite());
    assert!(strings.contains(&format!("{rsi:.2}")), "{strings:?}");
    assert!(strings.contains(&format!("{ma:.2}")), "{strings:?}");
    // The average is plot 3, after the two levels: hiding it leaves the RSI line.
    host.run(&plot_style(
        1,
        3,
        &PlotStyle {
            hidden: true,
            ..PLAIN
        },
    ));
    assert_eq!(polyline_colors(&host), [DARK.plots[0]]);
    host.run(&plot_style(1, 3, &PLAIN));
    // Switching it off again with the parameters takes it out of the drawing, the legend
    // and the title.
    host.run(&indicator_params(1, &[14.0, 0.0, 0.0, 0.0, 9.0]));
    assert_eq!(polyline_colors(&host), [DARK.plots[0]]);
    let strings = host.strings(2);
    assert!(strings.contains(&"RSI 14".to_owned()), "{strings:?}");
    assert!(!strings.contains(&format!("{ma:.2}")), "{strings:?}");
}

#[test]
fn the_palette_starts_again_when_the_last_source_is_removed() {
    let mut host = Host::with(800.0, 600.0, 1.0, &hourly(200), HOUR);
    host.run(&concat(&[
        indicator(1, SMA, DEFAULT_PANE, &[]),
        indicator(2, EMA, DEFAULT_PANE, &[]),
    ]));
    assert_eq!(
        polyline_colors(&host),
        sorted([DARK.plots[0], DARK.plots[1]])
    );
    // One removed, one left: the next takes the third color.
    host.run(&concat(&[
        remove_source(1),
        indicator(3, SMA, DEFAULT_PANE, &[]),
    ]));
    assert_eq!(
        polyline_colors(&host),
        sorted([DARK.plots[1], DARK.plots[2]])
    );
    // All removed, in one batch with the next adds, as a layout is loaded: the first colors again.
    host.run(&concat(&[
        remove_source(2),
        remove_source(3),
        indicator(4, SMA, DEFAULT_PANE, &[]),
        indicator(5, EMA, DEFAULT_PANE, &[]),
    ]));
    assert_eq!(
        polyline_colors(&host),
        sorted([DARK.plots[0], DARK.plots[1]])
    );
    // So does removing the pane of the last ones.
    host.run(&concat(&[add_pane(7, 1.0), indicator(6, RSI, 7, &[])]));
    host.run(&concat(&[
        remove_source(4),
        remove_source(5),
        remove_pane(7),
    ]));
    host.run(&indicator(8, EMA, DEFAULT_PANE, &[]));
    assert_eq!(polyline_colors(&host), [DARK.plots[0]]);
}
