//! The measuring tools that read bars: the volume profile, forecast, bars pattern and
//! ghost feed, and that they draw on a chart without bars.

mod common;

use common::{bar, volume, Rig, TestMeasure, MINUTE, T0};
use nxt_drawings::geom::{Geometry, Piece, Rect};
use nxt_drawings::tools::by_name;
use nxt_drawings::Chart as _;
use nxt_protocol::{encode_add_drawing, Anchor, DrawingHeader};

const ID: u32 = 7;

fn at(bar_index: i64, price: f64) -> Anchor {
    Anchor {
        time_ms: T0 + bar_index * MINUTE,
        price,
    }
}

/// A rig with one drawing of tool `name` at `anchors`, its geometry built.
fn rig_with(name: &str, anchors: &[Anchor], bars: bool) -> Rig {
    let mut rig = Rig::new();
    rig.chart.bars = bars;
    let tool = by_name(name).expect("tool");
    rig.with(|b| {
        encode_add_drawing(
            b,
            &DrawingHeader {
                id: ID,
                tool: tool.id,
                pane: 0,
                flags: 0,
                z: 0,
            },
            anchors,
            &[],
        )
    });
    rig.engine
        .hit_test(&rig.chart, &mut TestMeasure, [-50.0, -50.0]);
    rig
}

fn geometry(rig: &Rig) -> (&Geometry, Vec<Piece>) {
    let (g, range) = rig.engine.geometry(ID).expect("built");
    (g, g.pieces[range].to_vec())
}

/// Every line of text of the drawing.
fn texts(rig: &Rig) -> Vec<String> {
    let (g, pieces) = geometry(rig);
    pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Text { text, .. } => Some(g.text_of(text).to_string()),
            Piece::Path { .. } => None,
        })
        .collect()
}

/// The bounds of every filled path with alpha, in order.
fn filled(rig: &Rig) -> Vec<(Rect, u32)> {
    let (g, pieces) = geometry(rig);
    pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Path { fill, stroke, .. } if fill & 0xFF != 0 => {
                // The box of a piece includes half its stroke: take it off.
                let b = g.piece_bounds(p);
                let pad = stroke.width / 2.0;
                let rect = Rect {
                    x0: b.x0 + pad,
                    y0: b.y0 + pad,
                    x1: b.x1 - pad,
                    y1: b.y1 - pad,
                };
                Some((rect, *fill))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_volume_profile_rows_sum_to_the_volume_and_find_the_point_of_control() {
    // Bars 10 to 19 of the test chart, in a box 90 pixels wide: the longest row is 27.
    let rig = rig_with(
        "fixed_range_volume_profile",
        &[at(10, 100.0), at(19, 100.0)],
        true,
    );
    let range = 10..=19;
    let low = range.clone().map(|i| bar(i)[2]).fold(f64::MAX, f64::min);
    let high = range.clone().map(|i| bar(i)[1]).fold(f64::MIN, f64::max);
    let step = (high - low) / 24.0;
    // Brute force: every bar's volume spread over the rows its range covers.
    let mut expected = [0.0f64; 24];
    for i in range.clone() {
        let [_, h, l, _] = bar(i);
        for (r, row) in expected.iter_mut().enumerate() {
            let (r0, r1) = (low + step * r as f64, low + step * (r + 1) as f64);
            *row += volume(i) * (h.min(r1) - l.max(r0)).max(0.0) / (h - l);
        }
    }
    let total: f64 = range.map(volume).sum();
    assert!((expected.iter().sum::<f64>() - total).abs() < 1e-6);
    let best = (0..24)
        .max_by(|a, b| expected[*a].total_cmp(&expected[*b]).then(b.cmp(a)))
        .unwrap();
    // The drawn rows: widths are the volumes scaled so that the fullest is 27 pixels.
    let rows = filled(&rig);
    assert!(rows.len() <= 24);
    let scale = 27.0 / expected[best];
    let mut drawn = 0.0;
    for (rect, _) in &rows {
        // The row this rectangle is: its bottom edge is the row's lower price.
        let price = rig.chart.price(0, rect.y1);
        let r = (((price - low) / step) + 0.5) as usize;
        let want = expected[r] * scale;
        assert!(
            (f64::from(rect.width()) - want).abs() < 0.01,
            "row {r}: {} vs {want}",
            rect.width()
        );
        drawn += f64::from(rect.width()) / scale;
    }
    assert!((drawn - total).abs() < 1e-3, "{drawn} vs {total}");
    // The point of control line is at the middle of the fullest row.
    let (g, pieces) = geometry(&rig);
    let y_poc = rig.chart.y(0, low + step * (best as f64 + 0.5));
    assert!(
        pieces.iter().any(|p| match p {
            Piece::Path { stroke, .. } if stroke.rgba == 0xFF98_00FF => {
                let b = g.piece_bounds(p);
                ((b.y0 + b.y1) / 2.0 - y_poc).abs() < 0.01
            }
            _ => false,
        }),
        "no point of control line at {y_poc}"
    );
    // The value area (the second color) is a run of rows around it that holds 70%.
    let in_area: Vec<usize> = rows
        .iter()
        .filter(|(_, c)| *c == 0x2962_FFB3)
        .map(|(r, _)| (((rig.chart.price(0, r.y1) - low) / step) + 0.5) as usize)
        .collect();
    assert!(in_area.contains(&best));
    let held: f64 = in_area.iter().map(|r| expected[*r]).sum();
    assert!(held >= total * 0.7 - 1e-6, "{held} of {total}");
    let (lo, hi) = (in_area.iter().min().unwrap(), in_area.iter().max().unwrap());
    assert_eq!(in_area.len(), hi - lo + 1);
}

#[test]
fn the_volume_profile_is_empty_of_rows_without_volume_range() {
    // Bars all at one price would have no rows; a range with no bars draws the box only.
    let rig = rig_with(
        "fixed_range_volume_profile",
        &[at(100, 100.0), at(110, 100.0)],
        true,
    );
    assert!(filled(&rig).is_empty());
    assert!(!geometry(&rig).1.is_empty());
}

#[test]
fn forecast_shows_hit_missed_and_pending() {
    // Bar i spans bar(i)[2]..bar(i)[1]; the series ends at bar 59.
    let outcome = |a: Anchor, b: Anchor| {
        let rig = rig_with("forecast", &[a, b], true);
        let t = texts(&rig);
        ["Hit", "Missed", "Pending"]
            .into_iter()
            .filter(|w| t.iter().any(|x| x == w))
            .collect::<Vec<_>>()
    };
    // Target far above everything in the bars: missed once its time has passed.
    assert_eq!(outcome(at(10, 100.0), at(30, 130.0)), ["Missed"]);
    // A target price within the range of the bars: hit.
    assert_eq!(outcome(at(10, 100.0), at(30, 104.0)), ["Hit"]);
    // A target below: hit by a low.
    assert_eq!(outcome(at(10, 100.0), at(30, 96.0)), ["Hit"]);
    // A target in the future, beyond the last bar, never reached: pending.
    assert_eq!(outcome(at(40, 100.0), at(90, 140.0)), ["Pending"]);
    // A hit counts only up to the target's time: bar 10 reaches 97 (low), but the
    // target's time is bar 11 and the price 90 is never reached.
    assert_eq!(outcome(at(9, 100.0), at(11, 90.0)), ["Missed"]);
    // With no bars: pending.
    let rig = rig_with("forecast", &[at(10, 100.0), at(30, 104.0)], false);
    assert!(texts(&rig).iter().any(|t| t == "Pending"));
}

#[test]
fn bars_pattern_draws_one_candle_per_copied_bar_at_the_right_x() {
    let (a, b) = (at(10, 100.0), at(30, 101.0));
    let rig = rig_with("bars_pattern", &[a, b], true);
    // Bodies are the filled paths: bars 10 to 30 make 21.
    let bodies = filled(&rig);
    assert_eq!(bodies.len(), 21);
    // x(t) = 50 + 10 * bar, so bar 10 is at 150 and B at 350: bar i is at 350 + 10 (i - 10).
    for (k, (rect, _)) in bodies.iter().enumerate() {
        let x = (rect.x0 + rect.x1) / 2.0;
        let want = 350.0 + 10.0 * k as f32;
        assert!((x - want).abs() < 0.01, "{k}: {x} vs {want}");
    }
    // The first body opens at B's price: y(101).
    let first = &bodies[0].0;
    let y_open = rig.chart.y(0, 101.0);
    assert!(
        (first.y0 - y_open).abs() < 0.01 || (first.y1 - y_open).abs() < 0.01,
        "{first:?} vs {y_open}"
    );
    // Every bar of the test chart closes above its open: all bodies are target colored.
    assert!(bodies.iter().all(|(_, c)| *c == 0x0898_81B3));
    // No bars between A and B: only the dashed line.
    let rig = rig_with("bars_pattern", &[at(100, 100.0), at(110, 101.0)], true);
    assert!(filled(&rig).is_empty());
    assert!(!geometry(&rig).1.is_empty());
}

#[test]
fn ghost_feed_makes_one_candle_per_bar_position_and_the_same_twice() {
    // Bars 10 to 30 along a rising and falling path.
    let path = [at(10, 98.0), at(20, 103.0), at(30, 99.0)];
    let rig = rig_with("ghost_feed", &path, true);
    let bodies = filled(&rig);
    assert_eq!(bodies.len(), 21);
    for (k, (rect, _)) in bodies.iter().enumerate() {
        let x = (rect.x0 + rect.x1) / 2.0;
        let want = 150.0 + 10.0 * k as f32;
        assert!((x - want).abs() < 0.01, "{k}: {x} vs {want}");
    }
    // Each body closes on the path: the last one at 99, the one at bar 20 at 103.
    let y = |p: f64| rig.chart.y(0, p);
    let at20 = &bodies[10].0;
    assert!((at20.y0 - y(103.0)).abs() < 0.01 || (at20.y1 - y(103.0)).abs() < 0.01);
    // The same twice.
    let again = rig_with("ghost_feed", &path, true);
    assert_eq!(filled(&rig), filled(&again));
    assert_eq!(geometry(&rig).1, geometry(&again).1);
    // Without bars before the path the wicks come from the path's span, still the same.
    let early = [at(0, 98.0), at(5, 103.0)];
    let rig = rig_with("ghost_feed", &early, true);
    assert_eq!(filled(&rig).len(), 6);
}

#[test]
fn a_chart_without_bars_draws_all_three_without_panicking() {
    for name in ["fixed_range_volume_profile", "bars_pattern", "ghost_feed"] {
        let rig = rig_with(name, &[at(10, 100.0), at(30, 102.0)], false);
        assert!(!geometry(&rig).1.is_empty(), "{name}");
    }
}
