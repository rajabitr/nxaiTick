//! The `detect` feature: the detector's candidates as drawing records.
#![cfg(feature = "detect")]

use nxt_drawings::detect::{detect, tool_of, window, MAX_DETECT_BARS};
use nxt_drawings::tools;
use nxt_patterns::{Bar, Kind, ALL};

fn bars(count: i64) -> Vec<Bar> {
    (0..count)
        .map(|i| {
            let wave = [0.0, 1.0, 2.0, 3.0, 2.0, 1.0][(i % 6) as usize] * 2.0;
            let c = 100.0 + i as f64 * 0.05 + wave;
            Bar {
                time: 1_767_225_600_000 + i * 60_000,
                open: c - 0.2,
                high: c + 0.3,
                low: c - 0.3,
                close: c,
                volume: 10.0,
            }
        })
        .collect()
}

#[test]
fn the_tool_table_is_the_tools_own() {
    for kind in Kind::ALL {
        let tool = tools::by_name(kind.tool()).expect("a tool of the detector");
        assert_eq!(tool_of(kind), tool.id, "{}", kind.name());
    }
}

#[test]
fn candidates_carry_the_detectors_fields_and_the_pivot_times() {
    let bars = bars(200);
    let want = nxt_patterns::detect(&bars, 0..bars.len(), ALL, 0.5);
    let found = detect(&bars, ALL, 0.5);
    assert!(!found.is_empty());
    assert_eq!(found.len(), want.len());
    for (f, w) in found.iter().zip(&want) {
        assert_eq!(f.score.to_bits(), w.score.to_bits());
        assert_eq!(f.kind, w.kind.bit());
        assert_eq!(f.label, w.label);
        assert_eq!(f.tool, tools::by_name(w.tool).unwrap().id);
        let anchors: Vec<_> = f
            .anchors
            .iter()
            .map(|a| (a.time_ms, a.price.to_bits()))
            .collect();
        let expected: Vec<_> = w
            .anchors
            .iter()
            .map(|p| (p.time, p.price.to_bits()))
            .collect();
        assert_eq!(anchors, expected);
        let pivots: Vec<_> = w.pivots.iter().map(|&k| bars[k].time).collect();
        assert_eq!(f.pivots, pivots);
        let spec = f.spec();
        assert_eq!(
            (spec.pane, spec.properties.len()),
            (nxt_protocol::MAIN_PANE, 0)
        );
    }
}

#[test]
fn the_window_is_the_range_cut_to_the_newest_bars() {
    let all = bars(10);
    let t = |i: i64| 1_767_225_600_000 + i * 60_000;
    assert_eq!(window(&all, t(2), t(5)).len(), 4);
    assert_eq!(window(&all, t(2), t(5))[0].time, t(2));
    assert_eq!(window(&all, t(2) - 1, t(5) + 1).len(), 4);
    assert_eq!(window(&all, i64::MIN, i64::MAX).len(), 10);
    assert!(window(&all, t(20), t(30)).is_empty());
    assert!(window(&all, t(5), t(2)).is_empty());
    let many = bars(MAX_DETECT_BARS as i64 + 7);
    let cut = window(&many, i64::MIN, i64::MAX);
    assert_eq!(cut.len(), MAX_DETECT_BARS);
    assert_eq!(cut.last().unwrap().time, many.last().unwrap().time);
}
