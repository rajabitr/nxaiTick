//! The bar-indexed horizontal axis.

mod common;

use common::Rng;
use nxt_core::time_scale::{
    DEFAULT_BAR_SPACING, DEFAULT_VISIBLE_BARS, MAX_BAR_SPACING, MAX_WIDTH, MIN_BARS_IN_VIEW,
    MIN_BAR_SPACING,
};
use nxt_core::TimeScale;

fn scale(width: f64, bars: usize, spacing: f64, right_offset: f64) -> TimeScale {
    let mut scale = TimeScale::new();
    scale.set_width(width);
    scale.set_bar_count(bars);
    scale.set_bar_spacing(spacing);
    scale.set_right_offset(right_offset);
    scale
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

/// The scroll limits, written out independently of the implementation.
fn offset_limits(scale: &TimeScale) -> (f64, f64) {
    let count = scale.bar_count() as f64;
    let kept = scale.bar_count().min(MIN_BARS_IN_VIEW) as f64;
    let lowest = kept - count;
    let highest = scale.width() / scale.bar_spacing() - kept + 1.0;
    (lowest, highest.max(lowest))
}

/// Checks everything that must hold after any sequence of operations.
fn assert_invariants(scale: &TimeScale) {
    let spacing = scale.bar_spacing();
    let offset = scale.right_offset();
    let width = scale.width();
    assert!(spacing.is_finite() && offset.is_finite() && width.is_finite());
    assert!(
        (MIN_BAR_SPACING..=MAX_BAR_SPACING).contains(&spacing),
        "{spacing}"
    );
    assert!((0.0..=MAX_WIDTH).contains(&width));
    let (lowest, highest) = offset_limits(scale);
    assert!(
        offset >= lowest && offset <= highest,
        "{offset} outside {lowest}..{highest}"
    );

    let visible = scale.visible_range();
    assert!(visible.start <= visible.end && visible.end <= scale.bar_count());
    for x in [0.0, width / 2.0, width, -1.0e9, 1.0e9] {
        assert!(scale.x_to_index(x).is_finite());
    }
    for index in [0.0, -1.0e9, 1.0e9, scale.bar_count() as f64] {
        assert!(scale.index_to_x(index).is_finite());
    }
    if scale.bar_count() > 0 && width > 0.0 {
        assert!(!visible.is_empty(), "no bar in view: {scale:?}");
        // When the plot is wide enough to always hold them, the centers of at least two
        // bars (or of the only bar) are inside it.
        let kept = scale.bar_count().min(MIN_BARS_IN_VIEW);
        if width >= spacing * kept as f64 {
            let inside = visible
                .clone()
                .filter(|&i| {
                    let x = scale.index_to_x(i as f64);
                    x >= -1.0e-6 && x <= width + 1.0e-6
                })
                .count();
            assert!(inside >= kept, "{inside} centers inside: {scale:?}");
        }
    } else {
        assert!(visible.is_empty());
    }
}

#[test]
fn a_new_scale_has_defaults_and_shows_nothing() {
    let scale = TimeScale::new();
    assert_eq!(scale.bar_spacing(), DEFAULT_BAR_SPACING);
    assert_eq!(scale.right_offset(), 0.0);
    assert_eq!(scale.width(), 0.0);
    assert_eq!(scale.bar_count(), 0);
    assert_eq!(scale.visible_range(), 0..0);
    assert_eq!(scale.visible_logical_range(), None);
    assert_eq!(scale.nearest_index(10.0), None);
    assert_eq!(scale, TimeScale::default());
    assert_invariants(&scale);
}

#[test]
fn with_no_right_offset_the_last_bar_is_centered_on_the_right_edge() {
    let s = scale(1000.0, 100, 10.0, 0.0);
    assert_eq!(s.index_to_x(99.0), 1000.0);
    assert_eq!(s.index_to_x(98.0), 990.0);
    assert_eq!(s.index_to_x(0.0), 10.0);
    assert_eq!(s.index_to_x(98.5), 995.0);
    assert_eq!(s.x_to_index(1000.0), 99.0);
    assert_eq!(s.x_to_index(0.0), -1.0);
}

#[test]
fn a_positive_right_offset_leaves_that_many_bars_of_space() {
    let s = scale(1000.0, 100, 10.0, 5.0);
    assert_eq!(s.right_offset(), 5.0);
    assert_eq!(s.index_to_x(99.0), 950.0);
    assert_eq!(s.x_to_index(1000.0), 104.0);
    let s = scale(1000.0, 100, 10.0, -20.0);
    assert_eq!(s.index_to_x(99.0), 1200.0);
    assert_eq!(s.index_to_x(79.0), 1000.0);
}

#[test]
fn index_and_x_round_trip() {
    let mut rng = Rng::new(21);
    for _ in 0..5_000 {
        let bars = rng.below(200_000) as usize;
        let spacing = if rng.chance(0.5) {
            rng.float(MIN_BAR_SPACING, 2.0)
        } else {
            rng.float(2.0, MAX_BAR_SPACING)
        };
        let mut s = scale(rng.float(1.0, 4000.0), bars, spacing, 0.0);
        s.set_right_offset(rng.float(-(bars as f64), 500.0));
        assert_invariants(&s);
        let index = rng.float(-1000.0, bars as f64 + 1000.0);
        let x = s.index_to_x(index);
        assert!(close(s.x_to_index(x), index, 1.0e-6), "{index} -> {x}");
        let x = rng.float(-500.0, 5000.0);
        let index = s.x_to_index(x);
        assert!(close(s.index_to_x(index), x, 1.0e-6), "{x} -> {index}");
    }
}

#[test]
fn visible_range_lists_the_bars_that_intersect_the_plot() {
    // Bar 89 is centered on the left edge, bar 99 on the right edge; both are half in view.
    let s = scale(100.0, 100, 10.0, 0.0);
    assert_eq!(s.visible_range(), 89..100);
    assert_eq!(s.visible_logical_range(), Some((89, 99)));
    // Half a bar further, bar 89 ends exactly at the left edge and is out.
    let s = scale(100.0, 100, 10.0, 0.5);
    assert_eq!(s.visible_range(), 90..100);
    assert_eq!(s.visible_logical_range(), Some((90, 99)));
    // Empty space on the right is part of the logical range only.
    let s = scale(100.0, 100, 10.0, 4.0);
    assert_eq!(s.visible_range(), 93..100);
    assert_eq!(s.visible_logical_range(), Some((93, 103)));
    // Scrolled back so the newest bars are out of view.
    let s = scale(100.0, 100, 10.0, -50.25);
    assert_eq!(s.visible_range(), 39..50);
    assert_eq!(s.visible_logical_range(), Some((39, 49)));
    // A plot wider than the series: the logical range starts before bar 0.
    let s = scale(100.0, 4, 10.0, 0.5);
    assert_eq!(s.visible_range(), 0..4);
    assert_eq!(s.visible_logical_range(), Some((-6, 3)));
}

#[test]
fn a_bar_that_only_touches_an_edge_is_not_visible() {
    // The last bar's slot starts exactly at the right edge.
    let s = scale(100.0, 100, 10.0, -0.5);
    assert_eq!(s.visible_range(), 89..99);
    // A hair inside still does not count; a thousandth of a bar does.
    let s = scale(100.0, 100, 10.0, -0.5 + 1.0e-9);
    assert_eq!(s.visible_range(), 89..99);
    assert_eq!(s.visible_logical_range(), Some((89, 98)));
    let s = scale(100.0, 100, 10.0, -0.5 + 1.0e-3);
    assert_eq!(s.visible_range(), 89..100);
    // The same on the left: bar 89 ends exactly at, or a hair inside, the left edge.
    let s = scale(100.0, 100, 10.0, 0.5 - 1.0e-9);
    assert_eq!(s.visible_range(), 90..100);
    assert_eq!(s.visible_logical_range(), Some((90, 99)));
    let s = scale(100.0, 100, 10.0, 0.5 - 1.0e-3);
    assert_eq!(s.visible_range(), 89..100);
}

#[test]
fn visible_range_matches_a_scan_over_every_bar() {
    let mut rng = Rng::new(22);
    for _ in 0..2_000 {
        let bars = rng.below(3_000) as usize;
        let mut s = scale(rng.float(0.0, 2_000.0), bars, rng.float(0.05, 60.0), 0.0);
        s.set_right_offset(rng.float(-(bars as f64) - 10.0, 100.0));
        let (width, half) = (s.width(), s.bar_spacing() / 2.0);
        let mut expected: Option<(usize, usize)> = None;
        let mut on_an_edge = false;
        for i in 0..bars {
            let center = s.index_to_x(i as f64);
            let (left, right) = (center - half, center + half);
            if close(right, 0.0, 1.0e-3) || close(left, width, 1.0e-3) {
                on_an_edge = true;
            }
            if width > 0.0 && right > 0.0 && left < width {
                expected = Some((expected.map_or(i, |(first, _)| first), i + 1));
            }
        }
        if on_an_edge {
            continue; // Rounding decides; either answer is right.
        }
        let expected = expected.map_or(0..0, |(first, end)| first..end);
        assert_eq!(s.visible_range(), expected, "{s:?}");
    }
}

#[test]
fn the_logical_range_covers_the_whole_plot_and_no_more() {
    let mut rng = Rng::new(23);
    for _ in 0..2_000 {
        let bars = rng.below(500) as usize;
        let mut s = scale(rng.float(1.0, 2_000.0), bars, rng.float(0.05, 60.0), 0.0);
        s.set_right_offset(rng.float(-(bars as f64), 100.0));
        let (first, last) = s.visible_logical_range().unwrap();
        let half = s.bar_spacing() / 2.0;
        let eps = 1.0e-3;
        // The first and last slots touch the plot; the ones beyond them do not.
        assert!(s.index_to_x(first as f64) + half > -eps);
        assert!(s.index_to_x(first as f64 - 1.0) + half < eps);
        assert!(s.index_to_x(last as f64) - half < s.width() + eps);
        assert!(s.index_to_x(last as f64 + 1.0) - half > s.width() - eps);
    }
}

#[test]
fn nearest_index_rounds_to_a_bar_center_and_stays_in_the_series() {
    let s = scale(1000.0, 100, 10.0, 0.0);
    assert_eq!(s.nearest_index(1000.0), Some(99));
    assert_eq!(s.nearest_index(994.0), Some(98));
    assert_eq!(s.nearest_index(996.0), Some(99));
    assert_eq!(s.nearest_index(504.0), Some(49));
    assert_eq!(s.nearest_index(5_000.0), Some(99));
    assert_eq!(s.nearest_index(-5_000.0), Some(0));
    assert_eq!(s.nearest_index(f64::INFINITY), Some(99));
    assert_eq!(s.nearest_index(f64::NEG_INFINITY), Some(0));
    assert_eq!(s.nearest_index(f64::NAN), None);
    assert_eq!(scale(1000.0, 0, 10.0, 0.0).nearest_index(500.0), None);
    assert_eq!(scale(1000.0, 1, 10.0, 0.0).nearest_index(-3.0), Some(0));
}

#[test]
fn panning_moves_every_bar_by_the_same_pixels() {
    let mut s = scale(1000.0, 500, 10.0, 0.0);
    let before = s.index_to_x(400.0);
    s.pan_by_pixels(120.0);
    assert!(close(s.index_to_x(400.0), before + 120.0, 1.0e-9));
    assert!(close(s.right_offset(), -12.0, 1.0e-12));
    s.pan_by_pixels(-200.0);
    assert!(close(s.index_to_x(400.0), before - 80.0, 1.0e-9));
    assert!(close(s.right_offset(), 8.0, 1.0e-12));
    let snapshot = s.clone();
    s.pan_by_pixels(0.0);
    s.pan_by_pixels(f64::NAN);
    s.pan_by_pixels(f64::INFINITY);
    s.pan_by_pixels(f64::NEG_INFINITY);
    assert_eq!(s, snapshot);
}

#[test]
fn panning_stops_at_the_scroll_limits() {
    let mut s = scale(1000.0, 500, 10.0, 0.0);
    // Far into the past: the centers of bars 0 and 1 stay in the plot.
    s.pan_by_pixels(1.0e9);
    assert_eq!(s.right_offset(), -498.0);
    assert_eq!(s.index_to_x(1.0), 1000.0);
    assert_eq!(s.visible_range(), 0..2);
    // Far into the future: the centers of the last two bars stay in the plot.
    s.pan_by_pixels(-1.0e9);
    assert_eq!(s.right_offset(), 99.0);
    assert_eq!(s.index_to_x(498.0), 0.0);
    assert_eq!(s.visible_range(), 498..500);
    s.pan_by_pixels(f64::MAX);
    assert_eq!(s.right_offset(), -498.0);
    s.pan_by_pixels(-f64::MAX);
    assert_eq!(s.right_offset(), 99.0);
    // A single bar can be pushed to either edge but not out.
    let mut s = scale(1000.0, 1, 10.0, 0.0);
    s.pan_by_pixels(1.0e9);
    assert_eq!(s.index_to_x(0.0), 1000.0);
    s.pan_by_pixels(-1.0e9);
    assert_eq!(s.index_to_x(0.0), 0.0);
    assert_eq!(s.visible_range(), 0..1);
}

#[test]
fn zooming_keeps_the_index_under_the_anchor() {
    let mut s = scale(1000.0, 5_000, 10.0, 3.0);
    let anchor = s.x_to_index(300.0);
    s.zoom_at(300.0, 1.5);
    assert_eq!(s.bar_spacing(), 15.0);
    assert!(close(s.x_to_index(300.0), anchor, 1.0e-9));
    s.zoom_at(300.0, 0.25);
    assert_eq!(s.bar_spacing(), 3.75);
    assert!(close(s.x_to_index(300.0), anchor, 1.0e-9));
    assert!(close(s.index_to_x(anchor), 300.0, 1.0e-9));

    let mut rng = Rng::new(24);
    let mut held = 0;
    for _ in 0..3_000 {
        let bars = 1_000 + rng.below(100_000) as usize;
        let mut s = scale(rng.float(200.0, 3_000.0), bars, rng.float(0.5, 50.0), 0.0);
        s.set_right_offset(rng.float(-(bars as f64) / 2.0, 20.0));
        let x = rng.float(0.0, s.width());
        let anchor = s.x_to_index(x);
        let spacing = s.bar_spacing();
        let factor = rng.float(0.5, 2.0);
        s.zoom_at(x, factor);
        assert_invariants(&s);
        assert!(close(s.bar_spacing(), spacing * factor, 1.0e-12));
        let (lowest, highest) = offset_limits(&s);
        if s.right_offset() > lowest && s.right_offset() < highest {
            held += 1;
            assert!(close(s.x_to_index(x), anchor, 1.0e-6), "{x}: {anchor}");
        }
    }
    assert!(held > 2_500, "the anchor was free in only {held} cases");
}

#[test]
fn zooming_stops_at_the_spacing_limits_without_moving_the_view() {
    let mut s = scale(1000.0, 5_000, 10.0, 3.0);
    s.zoom_at(400.0, 1.0e9);
    assert_eq!(s.bar_spacing(), MAX_BAR_SPACING);
    let offset = s.right_offset();
    s.zoom_at(400.0, 3.0);
    assert_eq!(s.bar_spacing(), MAX_BAR_SPACING);
    assert!(close(s.right_offset(), offset, 1.0e-9));
    s.zoom_at(400.0, 1.0e-12);
    assert_eq!(s.bar_spacing(), MIN_BAR_SPACING);
    s.zoom_at(400.0, f64::MIN_POSITIVE);
    assert_eq!(s.bar_spacing(), MIN_BAR_SPACING);
    s.zoom_from_right(f64::MAX);
    assert_eq!(s.bar_spacing(), MAX_BAR_SPACING);
    s.zoom_from_right(f64::MIN_POSITIVE);
    assert_eq!(s.bar_spacing(), MIN_BAR_SPACING);
    assert_invariants(&s);
}

#[test]
fn zooming_at_a_spacing_limit_changes_nothing_at_all() {
    // Away from the newest bar, with the anchor off the middle, so that keeping the bar
    // under the anchor would be real arithmetic with rounding.
    let mut rng = Rng::new(31);
    for _ in 0..500 {
        let mut s = scale(rng.float(200.0, 3_000.0), 100_000, 10.0, 0.0);
        s.set_right_offset(rng.float(-40_000.0, -100.0));
        let wide = rng.chance(0.5);
        s.zoom_at(rng.float(0.0, s.width()), if wide { 1.0e9 } else { 1.0e-9 });
        let at_the_limit = s.clone();
        for _ in 0..20 {
            let x = rng.float(0.0, s.width());
            let factor = if wide {
                rng.float(1.0, 3.0)
            } else {
                rng.float(0.3, 1.0)
            };
            s.zoom_at(x, factor);
            assert_eq!(s, at_the_limit, "x {x}, factor {factor}");
        }
    }
}

#[test]
fn bad_zoom_arguments_are_ignored() {
    let mut s = scale(1000.0, 5_000, 10.0, 3.0);
    let snapshot = s.clone();
    for factor in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        s.zoom_at(300.0, factor);
        s.zoom_from_right(factor);
        assert_eq!(s, snapshot, "factor {factor}");
    }
    for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        s.zoom_at(x, 2.0);
        assert_eq!(s, snapshot, "x {x}");
    }
    // An anchor absurdly far away still gives a finite, valid state.
    for x in [f64::MAX, -f64::MAX, 1.0e300, -1.0e300] {
        let mut s = snapshot.clone();
        s.zoom_at(x, 2.0);
        assert_eq!(s.bar_spacing(), 20.0);
        assert_invariants(&s);
        s.zoom_at(x, 0.01);
        assert_invariants(&s);
        // At a small spacing the anchor's index overflows; the state must stay finite.
        let mut fine = scale(1000.0, 5_000, 0.05, 3.0);
        fine.zoom_at(x, 2.0);
        assert_eq!(fine.bar_spacing(), 0.1);
        assert_invariants(&fine);
        assert!(fine.x_to_index(x).is_finite() && fine.index_to_x(x).is_finite());
    }
}

#[test]
fn zooming_from_the_right_keeps_the_right_edge() {
    let mut s = scale(1000.0, 5_000, 10.0, 7.5);
    let right = s.x_to_index(1000.0);
    let last_x = s.index_to_x(4_999.0);
    s.zoom_from_right(2.0);
    assert_eq!(s.bar_spacing(), 20.0);
    assert_eq!(s.right_offset(), 7.5);
    assert_eq!(s.x_to_index(1000.0), right);
    assert_eq!(s.index_to_x(4_999.0), 1000.0 - 2.0 * (1000.0 - last_x));
    s.zoom_from_right(0.1);
    assert_eq!(s.bar_spacing(), 2.0);
    assert_eq!(s.right_offset(), 7.5);
    // The same as zooming at the right edge.
    let mut a = scale(800.0, 300, 4.0, 2.0);
    let mut b = a.clone();
    a.zoom_from_right(1.7);
    b.zoom_at(800.0, 1.7);
    assert!(close(a.right_offset(), b.right_offset(), 1.0e-9));
    assert_eq!(a.bar_spacing(), b.bar_spacing());
}

#[test]
fn setters_reject_nan_and_clamp_the_rest() {
    let mut s = scale(1000.0, 500, 10.0, 3.0);
    let snapshot = s.clone();
    s.set_width(f64::NAN);
    s.set_width(f64::INFINITY);
    s.set_width(f64::NEG_INFINITY);
    s.set_bar_spacing(f64::NAN);
    s.set_right_offset(f64::NAN);
    assert_eq!(s, snapshot);

    s.set_bar_spacing(0.0);
    assert_eq!(s.bar_spacing(), MIN_BAR_SPACING);
    s.set_bar_spacing(-5.0);
    assert_eq!(s.bar_spacing(), MIN_BAR_SPACING);
    s.set_bar_spacing(f64::INFINITY);
    assert_eq!(s.bar_spacing(), MAX_BAR_SPACING);
    s.set_bar_spacing(1.0e9);
    assert_eq!(s.bar_spacing(), MAX_BAR_SPACING);
    s.set_bar_spacing(10.0);
    s.set_right_offset(f64::INFINITY);
    assert_eq!(s.right_offset(), 99.0);
    s.set_right_offset(f64::NEG_INFINITY);
    assert_eq!(s.right_offset(), -498.0);
    s.set_width(-40.0);
    assert_eq!(s.width(), 0.0);
    s.set_width(1.0e300);
    assert_eq!(s.width(), MAX_WIDTH);
    assert_invariants(&s);
}

#[test]
fn positions_far_outside_the_plot_stay_finite() {
    let s = scale(1000.0, 100, 200.0, 0.0);
    assert_eq!(s.index_to_x(1.0e308), f64::MAX);
    assert_eq!(s.index_to_x(-1.0e308), -f64::MAX);
    let s = scale(1000.0, 100, 0.02, 0.0);
    assert_eq!(s.x_to_index(1.0e308), f64::MAX);
    assert_eq!(s.x_to_index(-1.0e308), -f64::MAX);
}

#[test]
fn a_plot_without_width_never_produces_nan() {
    for width in [0.0, -10.0] {
        let mut s = scale(width, 300, 10.0, 0.0);
        assert_eq!(s.width(), 0.0);
        assert_eq!(s.visible_range(), 0..0);
        assert_eq!(s.visible_logical_range(), None);
        s.pan_by_pixels(50.0);
        s.zoom_at(10.0, 2.0);
        s.zoom_from_right(0.5);
        s.bars_appended(3);
        s.set_right_offset(1.0e12);
        s.pan_by_pixels(-1.0e12);
        assert_invariants(&s);
        assert!(s.x_to_index(5.0).is_finite());
        assert!(s.index_to_x(5.0).is_finite());
        assert_eq!(s.nearest_index(0.0).map(|i| i < 303), Some(true));
    }
}

#[test]
fn resizing_keeps_the_distance_of_the_last_bar_from_the_right_edge() {
    let mut s = scale(1000.0, 500, 10.0, 4.0);
    s.set_width(600.0);
    assert_eq!(s.right_offset(), 4.0);
    assert_eq!(s.index_to_x(499.0), 560.0);
    s.set_width(1500.0);
    assert_eq!(s.right_offset(), 4.0);
    assert_eq!(s.index_to_x(499.0), 1460.0);
    // A plot too narrow for the offset pulls the last bars back in.
    let mut s = scale(1000.0, 500, 10.0, 90.0);
    s.set_width(200.0);
    assert_eq!(s.right_offset(), 19.0);
    assert_invariants(&s);
}

#[test]
fn fit_all_shows_every_bar_with_a_margin_on_the_right() {
    for bars in [1_usize, 2, 3, 10, 100, 1_000, 5_000] {
        let mut s = scale(1000.0, bars, 3.0, -1.0);
        s.fit_all();
        assert_invariants(&s);
        assert_eq!(s.visible_range(), 0..bars, "{bars} bars");
        let half = s.bar_spacing() / 2.0;
        let left_edge = s.index_to_x(0.0) - half;
        let right_edge = s.index_to_x(bars as f64 - 1.0) + half;
        let margin = 1000.0 - right_edge;
        assert!(left_edge >= -1.0e-9, "{bars} bars: left edge {left_edge}");
        assert!(
            margin > 0.0 && margin <= 1000.0 * 0.5,
            "{bars} bars: margin {margin}"
        );
        if s.bar_spacing() < MAX_BAR_SPACING {
            // Nothing is wasted on the left when the spacing was free to choose.
            assert!(left_edge < 1.0e-6, "{bars} bars: left edge {left_edge}");
            assert!(margin <= 5.0 * s.bar_spacing() + 1.0e-9);
        }
    }
}

#[test]
fn fit_all_on_a_series_too_long_to_fit_shows_the_newest_bars() {
    let mut s = scale(1600.0, 100_000, 6.0, 0.0);
    s.fit_all();
    assert_eq!(s.bar_spacing(), MIN_BAR_SPACING);
    let visible = s.visible_range();
    assert_eq!(visible.end, 100_000);
    assert!(
        visible.len() > 79_000 && visible.len() <= 80_001,
        "{visible:?}"
    );
    assert_invariants(&s);
}

#[test]
fn fit_last_shows_exactly_the_requested_bars() {
    let mut s = scale(900.0, 300, 6.0, 0.0);
    s.fit_last(100);
    assert_eq!(s.visible_range(), 200..300);
    // One bar would need more than the largest spacing, so its neighbours show too.
    s.fit_last(1);
    assert_eq!(s.bar_spacing(), MAX_BAR_SPACING);
    assert_eq!(s.visible_range(), 296..300);
    assert_eq!(s.right_offset(), 1.0);
    // Zero bars means one bar.
    let mut narrow = scale(150.0, 300, 6.0, 0.0);
    narrow.fit_last(1);
    assert_eq!(narrow.bar_spacing(), 100.0);
    let one = narrow.clone();
    narrow.fit_last(0);
    assert_eq!(narrow, one);
    s.fit_last(300);
    assert_eq!(s.visible_range(), 0..300);
    s.fit_last(301);
    assert_eq!(s.visible_range(), 0..300);
    s.fit_last(usize::MAX);
    assert_eq!(s.visible_range(), 0..300);
    assert_invariants(&s);

    let mut rng = Rng::new(25);
    for _ in 0..500 {
        let bars = 1 + rng.below(20_000) as usize;
        let width = rng.float(300.0, 3_000.0);
        let mut s = scale(width, bars, 6.0, 0.0);
        let wanted = 1 + rng.below(bars as u64) as usize;
        s.fit_last(wanted);
        assert_invariants(&s);
        if s.bar_spacing() > MIN_BAR_SPACING && s.bar_spacing() < MAX_BAR_SPACING {
            assert_eq!(
                s.visible_range(),
                bars - wanted..bars,
                "{wanted} of {bars} on {width}"
            );
        }
    }
}

#[test]
fn the_default_view_is_the_last_150_bars_or_all_of_them() {
    assert_eq!(DEFAULT_VISIBLE_BARS, 150);
    let mut s = scale(900.0, 300, 6.0, 0.0);
    s.fit_default();
    assert_eq!(s.visible_range(), 150..300);
    // 150 bars and a 4.5-bar margin share the width.
    assert!(close(s.bar_spacing(), 900.0 / 154.5, 1.0e-12));
    assert_eq!(s.right_offset(), 5.0);

    let mut s = scale(900.0, 40, 6.0, 0.0);
    s.fit_default();
    assert_eq!(s.visible_range(), 0..40);

    let mut s = scale(900.0, 100_000, 6.0, 0.0);
    s.fit_default();
    assert_eq!(s.visible_range(), 99_850..100_000);
}

#[test]
fn fitting_an_empty_series_resets_the_view() {
    let mut s = scale(900.0, 0, 37.0, 12.0);
    s.fit_all();
    assert_eq!(s.bar_spacing(), DEFAULT_BAR_SPACING);
    assert_eq!(s.right_offset(), 0.0);
    assert_eq!(s.visible_range(), 0..0);
    s.fit_default();
    s.fit_last(10);
    assert_invariants(&s);
}

#[test]
fn a_fit_asked_for_before_the_plot_has_a_width_is_applied_when_it_gets_one() {
    let mut early = TimeScale::new();
    early.set_bar_count(300);
    early.fit_default();
    assert_eq!(early.visible_range(), 0..0);
    early.set_width(900.0);

    let mut late = TimeScale::new();
    late.set_width(900.0);
    late.set_bar_count(300);
    late.fit_default();
    assert_eq!(early, late);
    assert_eq!(early.visible_range(), 150..300);

    // The fit is applied once; later resizes keep the view.
    early.set_width(450.0);
    assert!(close(early.bar_spacing(), 900.0 / 154.5, 1.0e-12));
    // A resize to zero and back does not fit again either.
    early.pan_by_pixels(100.0);
    let offset = early.right_offset();
    early.set_width(0.0);
    early.set_width(450.0);
    assert_eq!(early.right_offset(), offset);
    assert!(close(early.bar_spacing(), 900.0 / 154.5, 1.0e-12));

    // Bars that arrive while the fit is pending are part of it.
    let mut s = TimeScale::new();
    s.fit_all();
    s.set_bar_count(10);
    s.bars_appended(10);
    s.set_width(1000.0);
    assert_eq!(s.visible_range(), 0..20);
}

#[test]
fn appended_bars_are_followed_while_the_last_bar_is_in_view() {
    let mut s = scale(1000.0, 500, 10.0, 3.0);
    let last_x = s.index_to_x(499.0);
    s.bars_appended(1);
    assert_eq!(s.bar_count(), 501);
    assert_eq!(s.right_offset(), 3.0);
    assert_eq!(s.index_to_x(500.0), last_x);
    assert_eq!(s.index_to_x(499.0), last_x - 10.0);
    s.bars_appended(4);
    assert_eq!(s.index_to_x(504.0), last_x);

    // The last bar counts as in view while any part of its slot is.
    let mut s = scale(1000.0, 500, 10.0, -0.4);
    s.bars_appended(1);
    assert_eq!(s.right_offset(), -0.4);
    let mut s = scale(1000.0, 500, 10.0, 99.0);
    s.bars_appended(1);
    assert_eq!(s.right_offset(), 99.0);
}

#[test]
fn appended_bars_do_not_move_a_view_that_was_scrolled_back() {
    let mut s = scale(1000.0, 500, 10.0, -40.0);
    let x = s.index_to_x(420.0);
    let visible = s.visible_range();
    s.bars_appended(1);
    assert_eq!(s.bar_count(), 501);
    assert_eq!(s.right_offset(), -41.0);
    assert_eq!(s.index_to_x(420.0), x);
    assert_eq!(s.visible_range(), visible);
    s.bars_appended(25);
    assert_eq!(s.right_offset(), -66.0);
    assert_eq!(s.index_to_x(420.0), x);

    // Half a bar out of view is still out of view.
    let mut s = scale(1000.0, 500, 10.0, -0.5);
    s.bars_appended(1);
    assert_eq!(s.right_offset(), -1.5);
    // Appending nothing changes nothing.
    let snapshot = s.clone();
    s.bars_appended(0);
    assert_eq!(s, snapshot);
}

#[test]
fn the_first_bars_of_an_empty_series_appear_at_the_right_offset() {
    let mut s = scale(1000.0, 0, 10.0, 5.0);
    s.bars_appended(3);
    assert_eq!(s.bar_count(), 3);
    assert_eq!(s.right_offset(), 5.0);
    assert_eq!(s.index_to_x(2.0), 950.0);
    assert_invariants(&s);
}

#[test]
fn replacing_the_data_keeps_the_offset_inside_the_new_limits() {
    let mut s = scale(1000.0, 500, 10.0, -300.0);
    s.set_bar_count(100);
    assert_eq!(s.right_offset(), -98.0);
    s.set_bar_count(0);
    assert_eq!(s.right_offset(), 0.0);
    assert_eq!(s.visible_range(), 0..0);
    // Absurd counts are beyond exact positions but still give a finite, bounded state.
    s.set_bar_count(usize::MAX);
    s.bars_appended(usize::MAX);
    assert_eq!(s.bar_count(), usize::MAX);
    s.pan_by_pixels(1.0e6);
    s.zoom_at(500.0, 3.0);
    s.fit_all();
    assert!(s.right_offset().is_finite() && s.bar_spacing().is_finite());
    assert!(s.visible_range().start <= s.visible_range().end);
    assert!(s.index_to_x(1.0e18).is_finite() && s.x_to_index(0.0).is_finite());
    assert!(s.nearest_index(0.0).is_some());
}

#[test]
fn limits_hold_after_long_random_sequences() {
    let mut rng = Rng::new(26);
    for round in 0..40 {
        let mut s = TimeScale::new();
        if round % 2 == 0 {
            s.set_width(rng.float(1.0, 2_500.0));
        }
        s.set_bar_count(rng.below(5) as usize * rng.below(50_000) as usize);
        s.fit_default();
        for _ in 0..600 {
            match rng.below(15) {
                0 => s.pan_by_pixels(rng.float(-3_000.0, 3_000.0)),
                1 => s.pan_by_pixels(rng.float(-1.0e7, 1.0e7)),
                2 => s.zoom_at(rng.float(-100.0, 2_600.0), rng.float(0.3, 3.0)),
                3 => s.zoom_at(rng.float(0.0, 2_000.0), rng.float(0.0, 100.0)),
                4 => s.zoom_from_right(rng.float(0.5, 2.0)),
                5 => s.set_width(rng.float(-50.0, 2_500.0)),
                6 => s.bars_appended(rng.below(4) as usize),
                7 => s.bars_appended(rng.below(3_000) as usize),
                8 => s.fit_all(),
                9 => s.fit_last(rng.below(2_000) as usize),
                10 => s.set_bar_count(rng.below(3) as usize * rng.below(100_000) as usize),
                11 => s.set_bar_spacing(rng.float(-1.0, 250.0)),
                12 => s.set_right_offset(rng.float(-200_000.0, 200_000.0)),
                13 => {
                    let bad = [
                        f64::NAN,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::MAX,
                        -f64::MAX,
                    ];
                    let value = bad[rng.below(5) as usize];
                    match rng.below(6) {
                        0 => s.pan_by_pixels(value),
                        1 => s.zoom_at(value, 1.5),
                        2 => s.zoom_at(100.0, value),
                        3 => s.zoom_from_right(value),
                        4 => s.set_width(value),
                        _ => s.set_right_offset(value),
                    }
                }
                _ => s.fit_default(),
            }
            assert_invariants(&s);
        }
    }
}
