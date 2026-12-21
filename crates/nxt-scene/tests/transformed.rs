//! Renko, Kagi, Line Break and Point & Figure through the whole engine: the elements the
//! chart shows are those `nxt_core::Derived` builds from the bars, whatever way the bars
//! came, and everything that counts bars counts elements.

mod common;

use common::chart::{chart_type, chart_type_with, indicator};
use common::{set_bars, set_interval, tick, update_bars, walk, Host, Rng, HOUR, MINUTE};
use nxt_core::{Derived, Series};
use nxt_protocol::{
    encode_replay_seek, encode_replay_start, encode_replay_step, encode_replay_stop, Bar,
    ChartParams, ChartType, DrawOp, IntervalUnit, CHART_MODE_ATR, CHART_MODE_PERCENT, DEFAULT_PANE,
    RENKO_WICKS,
};

const SMA: u32 = 1;

const DERIVED: [ChartType; 4] = [
    ChartType::Renko,
    ChartType::Kagi,
    ChartType::LineBreak,
    ChartType::PointFigure,
];

fn buf(f: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut out = Vec::new();
    f(&mut out);
    out
}

fn hourly(count: usize, seed: u64) -> Vec<Bar> {
    walk(count, seed, 10_000, 100, HOUR)
}

/// Every parameter set the tests here use, for each type.
fn parameter_sets(chart: ChartType) -> Vec<ChartParams> {
    let none = ChartParams::NONE;
    match chart {
        ChartType::Renko => vec![
            ChartParams::default_for(chart),
            ChartParams {
                value: 0.5,
                flags: RENKO_WICKS,
                ..none
            },
        ],
        ChartType::Kagi => vec![
            ChartParams::default_for(chart),
            ChartParams { value: 1.5, ..none },
            ChartParams {
                mode: CHART_MODE_PERCENT,
                value: 1.0,
                ..none
            },
        ],
        ChartType::LineBreak => vec![
            ChartParams::default_for(chart),
            ChartParams { count: 1, ..none },
        ],
        ChartType::PointFigure => vec![
            ChartParams::default_for(chart),
            ChartParams {
                value: 0.25,
                count: 1,
                ..none
            },
        ],
        _ => vec![none],
    }
}

/// The elements a fresh build from the bars of the displayed interval gives.
fn rebuilt(host: &Host) -> Derived {
    let derived = host.engine.derived().expect("a derived chart type");
    let mut fresh = Derived::new(derived.transform());
    fresh.rebuild(host.engine.interval_series());
    fresh
}

fn bars_of(series: &Series) -> Vec<Bar> {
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

/// The chart shows what a fresh build gives, and counts it.
fn assert_shows_rebuilt(host: &Host, context: &str) {
    let fresh = rebuilt(host);
    let shown = host.engine.displayed();
    assert_eq!(bars_of(shown), bars_of(fresh.series()), "{context}");
    let derived = host.engine.derived().expect("a derived chart type");
    for k in 0..shown.len() {
        // Through Debug, so that a NaN switch equals itself.
        assert_eq!(
            format!("{:?}", derived.kagi(k)),
            format!("{:?}", fresh.kagi(k)),
            "{context}: piece {k}"
        );
    }
}

#[test]
fn a_derived_type_shows_its_elements_and_counts_them() {
    for chart in DERIVED {
        let bars = hourly(400, 3);
        let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
        host.run(&chart_type(chart));
        let shown = host.engine.displayed().len();
        assert!(shown > 5, "{chart:?}: {shown} elements");
        assert_ne!(shown, bars.len(), "{chart:?}");
        assert_shows_rebuilt(&host, &format!("{chart:?}"));
        // The view shows the last elements.
        let (_, last) = host.engine.visible_bars().expect("a view");
        assert_eq!(last, shown - 1, "{chart:?}");
        // Back to candles: the bars again.
        host.run(&chart_type(ChartType::Candles));
        assert_eq!(host.engine.displayed().len(), bars.len());
        assert!(host.engine.derived().is_none());
    }
}

#[test]
fn new_parameters_build_the_elements_again() {
    let bars = hourly(400, 4);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    for chart in DERIVED {
        for params in parameter_sets(chart) {
            host.run(&chart_type_with(chart, params));
            assert_shows_rebuilt(&host, &format!("{chart:?} {params:?}"));
        }
    }
}

#[test]
fn live_bars_and_ticks_give_the_elements_of_a_fresh_build() {
    for chart in DERIVED {
        for params in parameter_sets(chart) {
            let bars = hourly(300, 5);
            let mut host = Host::with(800.0, 400.0, 1.0, &bars[..100], HOUR);
            host.run(&chart_type_with(chart, params));
            let mut rng = Rng::new(chart as u64);
            for bar in &bars[100..] {
                host.send(&update_bars(&[*bar]));
                for k in 1..=rng.below(4) {
                    let price = bar.close + rng.between(-1.5, 1.5);
                    host.send(&tick(bar.time_ms + k as i64 * 5 * MINUTE, price, 1.0));
                }
                if rng.chance(7) {
                    host.paint();
                    assert_shows_rebuilt(&host, &format!("{chart:?} {params:?} live"));
                }
            }
            host.paint();
            assert_shows_rebuilt(&host, &format!("{chart:?} {params:?} end"));
        }
    }
}

#[test]
fn an_indicator_computes_on_the_elements() {
    for chart in DERIVED {
        let bars = hourly(500, 6);
        let mut host = Host::with(800.0, 400.0, 1.0, &bars[..300], HOUR);
        host.run(&chart_type(chart));
        host.run(&indicator(1, SMA, DEFAULT_PANE, &[5.0]));
        for bar in &bars[300..] {
            host.send(&update_bars(&[*bar]));
        }
        host.paint();
        let shown = host.engine.displayed();
        let values = host.engine.source_values(1, 0).expect("SMA values");
        assert_eq!(values.len(), shown.len(), "{chart:?}");
        for (k, value) in values.iter().enumerate().skip(4) {
            let mean = (k - 4..=k)
                .map(|i| shown.close(i).expect("a close"))
                .sum::<f64>()
                / 5.0;
            assert!(
                (value - mean).abs() < 1e-9,
                "{chart:?} {k}: {value} against {mean}"
            );
        }
    }
}

#[test]
fn replay_gives_the_elements_of_the_bars_shown() {
    for chart in DERIVED {
        let bars = hourly(600, 8);
        let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
        host.run(&chart_type(chart));
        let whole = bars_of(host.engine.displayed());
        host.run(&buf(|o| encode_replay_start(o, bars[200].time_ms, 0)));
        assert_shows_rebuilt(&host, &format!("{chart:?} start"));
        let mut rng = Rng::new(11);
        for round in 0..60 {
            let step = match rng.below(4) {
                0 => buf(|o| encode_replay_step(o, -(1 + rng.below(40) as i32))),
                1 => {
                    let at = bars[100 + rng.below(450) as usize].time_ms;
                    buf(|o| encode_replay_seek(o, at))
                }
                _ => buf(|o| encode_replay_step(o, 1 + rng.below(5) as i32)),
            };
            host.run(&step);
            assert_shows_rebuilt(&host, &format!("{chart:?} round {round}"));
        }
        host.run(&buf(encode_replay_stop));
        assert_eq!(bars_of(host.engine.displayed()), whole, "{chart:?} stop");
    }
}

#[test]
fn a_longer_interval_builds_from_its_bars() {
    for chart in DERIVED {
        let bars = walk(2_000, 9, 10_000, 40, MINUTE);
        let mut host = Host::with(800.0, 400.0, 1.0, &bars[..1_500], MINUTE);
        host.run(&chart_type(chart));
        host.run(&set_interval(IntervalUnit::Minute, 15));
        assert_eq!(host.engine.interval_series().len(), 100);
        assert_shows_rebuilt(&host, &format!("{chart:?} 15m"));
        for bar in &bars[1_500..] {
            host.send(&update_bars(&[*bar]));
        }
        host.paint();
        assert_shows_rebuilt(&host, &format!("{chart:?} 15m live"));
    }
}

#[test]
fn time_labels_and_the_crosshair_read_element_times() {
    let bars = hourly(400, 10);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&chart_type(ChartType::Renko));
    let crosshair = host.hover(400.0, 150.0).expect("a crosshair");
    let (first, last) = host.engine.visible_bars().expect("a view");
    let times: Vec<i64> = (first..=last)
        .map(|k| host.engine.displayed().time(k).expect("a time"))
        .collect();
    assert!(!crosshair.time.is_empty());
    assert!(!host.time_labels().is_empty());
    // Every element's time is the time of a bar, or a millisecond after the one before.
    let shown = host.engine.displayed();
    for k in 1..shown.len() {
        let (a, b) = (shown.time(k - 1).unwrap(), shown.time(k).unwrap());
        assert!(b > a);
        assert!(b - a == 1 || bars.iter().any(|bar| bar.time_ms == b), "{k}");
    }
    assert!(times.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn each_type_draws_its_own_way() {
    let bars = hourly(400, 12);
    for dpr in [1.0, 2.0] {
        // Kagi: polylines; no rectangles for prices other than volume.
        let mut host = Host::with(800.0, 400.0, dpr, &bars, HOUR);
        host.run(&chart_type(ChartType::Kagi));
        let polylines = host.layers[0]
            .iter()
            .filter(|op| matches!(op, DrawOp::Polyline { .. }))
            .count();
        assert!(polylines >= 2, "kagi at {dpr}: {polylines}");
        // Point & Figure with big boxes: X as lines, O as paths.
        let mut host = Host::with(800.0, 400.0, dpr, &bars, HOUR);
        host.run(&chart_type_with(
            ChartType::PointFigure,
            ChartParams {
                value: 2.0,
                count: 3,
                ..ChartParams::NONE
            },
        ));
        let paths = host.layers[0]
            .iter()
            .filter(|op| matches!(op, DrawOp::Path { .. }))
            .count();
        assert!(paths >= 1, "marks at {dpr}");
    }
}

#[test]
fn flat_bars_and_a_huge_box_show_nothing_and_paint() {
    let flat: Vec<Bar> = (0..50)
        .map(|i| common::bar(i, HOUR, [100.0, 100.0, 100.0, 100.0], 1.0))
        .collect();
    for chart in DERIVED {
        let mut host = Host::with(800.0, 400.0, 1.0, &flat, HOUR);
        host.run(&chart_type(chart));
        host.hover(300.0, 100.0);
        assert!(host.engine.displayed().len() <= 1, "{chart:?}");
    }
    let mut host = Host::with(800.0, 400.0, 1.0, &hourly(100, 13), HOUR);
    host.run(&chart_type_with(
        ChartType::Renko,
        ChartParams {
            value: 1.0e12,
            ..ChartParams::NONE
        },
    ));
    host.hover(300.0, 100.0);
    assert_eq!(host.engine.displayed().len(), 0);
    // New bars set after a type was chosen are built too.
    host.run(&set_bars(&hourly(200, 14), 2, HOUR));
    host.run(&chart_type_with(
        ChartType::Renko,
        ChartParams {
            mode: CHART_MODE_ATR,
            count: 5,
            ..ChartParams::NONE
        },
    ));
    assert_shows_rebuilt(&host, "after set bars");
}

#[test]
fn a_host_column_follows_when_live_data_takes_elements_back() {
    let bars = hourly(200, 15);
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&chart_type_with(
        ChartType::Renko,
        ChartParams {
            value: 0.5,
            ..ChartParams::NONE
        },
    ));
    host.run(&common::chart::custom(
        9,
        DEFAULT_PANE,
        nxt_protocol::Side::Right,
        &[(nxt_protocol::PlotKind::Line, 0x00BC_D4FF)],
        "host",
    ));
    let last = *bars.last().expect("bars");
    let before = host.engine.displayed().len();
    // A trade far up makes bricks; one back down takes them back and makes others.
    host.run(&tick(last.time_ms + 10 * MINUTE, last.close + 6.0, 1.0));
    let up = host.engine.displayed().len();
    assert!(up > before + 5, "{before} -> {up}");
    host.run(&tick(last.time_ms + 20 * MINUTE, last.close, 1.0));
    let shown = host.engine.displayed().len();
    assert!(shown < up, "{up} -> {shown}");
    assert_shows_rebuilt(&host, "taken back");
    let column = host.engine.source_values(9, 0).expect("the host column");
    assert_eq!(column.len(), shown);
}
