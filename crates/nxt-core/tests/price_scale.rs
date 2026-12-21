//! The linear vertical axis.

mod common;

use common::Rng;
use nxt_core::price_scale::{DEFAULT_MARGIN, MAX_HEIGHT};
use nxt_core::PriceScale;

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn manual(min: f64, max: f64, top: f64, height: f64) -> PriceScale {
    let mut scale = PriceScale::new();
    scale.set_pane(top, height);
    scale.set_range(min, max);
    scale
}

fn fitted(low: f64, high: f64, height: f64) -> PriceScale {
    let mut scale = PriceScale::new();
    scale.set_pane(0.0, height);
    scale.fit(Some((low, high)));
    scale
}

/// Checks everything that must hold after any sequence of operations.
fn assert_invariants(scale: &PriceScale) {
    let (min, max) = (scale.min(), scale.max());
    assert!(min.is_finite() && max.is_finite(), "{scale:?}");
    assert!(min < max, "{scale:?}");
    assert!((max - min).is_finite() && max - min > 0.0, "{scale:?}");
    assert!(scale.top().is_finite());
    assert!((0.0..=MAX_HEIGHT).contains(&scale.height()));
    let (top_margin, bottom_margin) = scale.margins();
    assert!(top_margin >= 0.0 && bottom_margin >= 0.0 && top_margin + bottom_margin <= 0.9 + 1e-12);
    for price in [
        min,
        max,
        0.0,
        1.0e300,
        -1.0e300,
        f64::MAX,
        -f64::MAX,
        f64::MIN_POSITIVE,
    ] {
        assert!(scale.price_to_y(price).is_finite(), "{price}: {scale:?}");
    }
    for y in [
        scale.top(),
        scale.top() + scale.height(),
        0.0,
        1.0e300,
        -1.0e300,
        f64::MAX,
    ] {
        assert!(scale.y_to_price(y).is_finite(), "{y}: {scale:?}");
    }
}

#[test]
fn a_new_scale_is_automatic_with_a_unit_range() {
    let scale = PriceScale::new();
    assert!(scale.is_auto());
    assert_eq!((scale.min(), scale.max()), (0.0, 1.0));
    assert_eq!((scale.top(), scale.height()), (0.0, 0.0));
    assert_eq!(scale.margins(), (DEFAULT_MARGIN, DEFAULT_MARGIN));
    assert_eq!(DEFAULT_MARGIN, 0.1);
    assert_eq!(scale, PriceScale::default());
    assert_invariants(&scale);
}

#[test]
fn the_maximum_is_drawn_at_the_top_and_y_grows_downwards() {
    let scale = manual(0.0, 100.0, 10.0, 200.0);
    assert_eq!(scale.price_to_y(100.0), 10.0);
    assert_eq!(scale.price_to_y(0.0), 210.0);
    assert_eq!(scale.price_to_y(50.0), 110.0);
    assert_eq!(scale.price_to_y(75.0), 60.0);
    // Prices outside the range land outside the pane.
    assert_eq!(scale.price_to_y(150.0), -90.0);
    assert_eq!(scale.price_to_y(-25.0), 260.0);
    assert_eq!(scale.y_to_price(10.0), 100.0);
    assert_eq!(scale.y_to_price(210.0), 0.0);
    assert_eq!(scale.y_to_price(110.0), 50.0);
    assert_eq!(scale.y_to_price(-90.0), 150.0);
}

#[test]
fn price_and_y_round_trip() {
    let mut rng = Rng::new(31);
    for _ in 0..5_000 {
        let center = match rng.below(4) {
            0 => rng.float(-1.0, 1.0),
            1 => rng.float(1.0, 100_000.0),
            2 => rng.float(1.0e-8, 1.0e-4),
            _ => rng.float(-1.0e9, 1.0e9),
        };
        let span = center.abs().max(1.0e-9) * rng.float(1.0e-4, 3.0);
        let scale = manual(
            center - span / 2.0,
            center + span / 2.0,
            rng.float(-50.0, 300.0),
            rng.float(1.0, 2_000.0),
        );
        assert_invariants(&scale);
        let span = scale.max() - scale.min();
        let price = rng.float(scale.min() - span, scale.max() + span);
        let y = scale.price_to_y(price);
        assert!(
            close(scale.y_to_price(y), price, span * 1.0e-9),
            "{scale:?} {price}"
        );
        let y = rng.float(scale.top() - 100.0, scale.top() + scale.height() + 100.0);
        let price = scale.y_to_price(y);
        assert!(close(scale.price_to_y(price), y, 1.0e-6), "{scale:?} {y}");
        // Higher prices are higher on screen.
        assert!(scale.price_to_y(scale.max()) < scale.price_to_y(scale.min()));
    }
}

#[test]
fn automatic_fit_leaves_a_tenth_of_the_height_above_and_below() {
    let scale = fitted(100.0, 200.0, 400.0);
    assert!(scale.is_auto());
    assert_eq!(scale.min(), 87.5);
    assert_eq!(scale.max(), 212.5);
    assert!(close(scale.price_to_y(200.0), 40.0, 1.0e-9));
    assert!(close(scale.price_to_y(100.0), 360.0, 1.0e-9));
}

#[test]
fn fit_reports_whether_the_range_changed() {
    let mut scale = PriceScale::new();
    assert!(scale.fit(Some((100.0, 200.0))));
    assert!(!scale.fit(Some((100.0, 200.0))));
    assert!(scale.fit(Some((100.0, 201.0))));
    assert!(!scale.fit(None));
}

#[test]
fn the_bottom_margin_can_be_set_apart_to_leave_room_for_volume() {
    let mut scale = PriceScale::new();
    scale.set_pane(20.0, 500.0);
    scale.set_margins(0.1, 0.3);
    assert_eq!(scale.margins(), (0.1, 0.3));
    scale.fit(Some((50.0, 80.0)));
    assert!(close(scale.price_to_y(80.0), 20.0 + 50.0, 1.0e-9));
    assert!(close(scale.price_to_y(50.0), 20.0 + 350.0, 1.0e-9));
    // No margins at all: the data touches both edges.
    scale.set_margins(0.0, 0.0);
    scale.fit(Some((50.0, 80.0)));
    assert_eq!((scale.min(), scale.max()), (50.0, 80.0));
}

#[test]
fn margins_are_clamped_so_the_data_keeps_a_tenth_of_the_height() {
    let mut scale = PriceScale::new();
    scale.set_margins(0.5, 0.7);
    let (top, bottom) = scale.margins();
    assert_eq!(top, 0.5);
    assert!(close(bottom, 0.4, 1.0e-12));
    scale.set_margins(2.0, 0.5);
    assert_eq!(scale.margins(), (0.9, 0.0));
    scale.set_margins(-1.0, -1.0);
    assert_eq!(scale.margins(), (0.0, 0.0));
    scale.set_margins(f64::INFINITY, f64::INFINITY);
    assert_eq!(scale.margins(), (0.9, 0.0));
    scale.set_margins(0.2, 0.25);
    scale.set_margins(f64::NAN, 0.1);
    scale.set_margins(0.1, f64::NAN);
    assert_eq!(scale.margins(), (0.2, 0.25));

    scale.set_pane(0.0, 100.0);
    scale.set_margins(0.9, 0.9);
    scale.fit(Some((10.0, 20.0)));
    assert_invariants(&scale);
    assert!(close(scale.price_to_y(20.0), 90.0, 1.0e-6));
    assert!(close(scale.price_to_y(10.0), 100.0, 1.0e-6));
}

#[test]
fn a_flat_range_gets_one_percent_of_the_price_on_either_side() {
    // A single bar with low == high.
    let scale = fitted(100.0, 100.0, 400.0);
    assert_eq!((scale.min(), scale.max()), (98.75, 101.25));
    assert_eq!(scale.price_to_y(100.0), 200.0);
    let scale = fitted(-100.0, -100.0, 400.0);
    assert_eq!((scale.min(), scale.max()), (-101.25, -98.75));
    // At zero there is no price to take a percentage of.
    let scale = fitted(0.0, 0.0, 400.0);
    assert_eq!((scale.min(), scale.max()), (-1.25, 1.25));
    // Tiny prices keep a proportionate range.
    let scale = fitted(2.0e-7, 2.0e-7, 400.0);
    assert!(scale.min() > 1.9e-7 && scale.max() < 2.1e-7);
    assert!(close(scale.price_to_y(2.0e-7), 200.0, 1.0e-6));
    // A range that is flat for all practical purposes is treated the same way.
    let scale = fitted(100.0, 100.0 + 1.0e-12, 400.0);
    assert!(close(scale.min(), 98.75, 1.0e-9) && close(scale.max(), 101.25, 1.0e-9));
    // A narrow real range is not widened.
    let scale = fitted(1.0, 1.0001, 400.0);
    assert!(close(scale.max() - scale.min(), 0.0001 / 0.8, 1.0e-12));
}

#[test]
fn an_empty_or_invalid_range_keeps_the_previous_one() {
    let mut scale = fitted(100.0, 200.0, 400.0);
    let before = scale.clone();
    assert!(!scale.fit(None));
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(!scale.fit(Some((bad, 150.0))));
        assert!(!scale.fit(Some((150.0, bad))));
        assert!(!scale.fit(Some((bad, bad))));
    }
    assert_eq!(scale, before);
}

#[test]
fn low_and_high_may_come_in_either_order() {
    assert_eq!(fitted(200.0, 100.0, 400.0), fitted(100.0, 200.0, 400.0));
    let scale = manual(100.0, 0.0, 0.0, 100.0);
    assert_eq!((scale.min(), scale.max()), (0.0, 100.0));
}

#[test]
fn scaling_magnifies_around_the_center_and_switches_to_manual() {
    let mut scale = fitted(100.0, 200.0, 400.0);
    scale.scale_by(2.0);
    assert!(!scale.is_auto());
    assert_eq!((scale.min(), scale.max()), (118.75, 181.25));
    scale.scale_by(0.25);
    assert_eq!((scale.min(), scale.max()), (25.0, 275.0));
    // The price at the center of the pane stays where it was.
    assert_eq!(scale.y_to_price(200.0), 150.0);

    let snapshot = scale.clone();
    for factor in [0.0, -2.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        scale.scale_by(factor);
        assert_eq!(scale, snapshot, "factor {factor}");
    }
    // A bad factor does not switch modes either.
    let mut auto = fitted(100.0, 200.0, 400.0);
    auto.scale_by(f64::NAN);
    auto.scale_by(0.0);
    assert!(auto.is_auto());
}

#[test]
fn manual_mode_freezes_the_range_until_auto_is_set_again() {
    let mut scale = fitted(100.0, 200.0, 400.0);
    scale.set_manual();
    assert!(!scale.is_auto());
    assert_eq!((scale.min(), scale.max()), (87.5, 212.5));
    assert!(!scale.fit(Some((500.0, 900.0))));
    assert!(!scale.fit(Some((100.0, 100.0))));
    assert_eq!((scale.min(), scale.max()), (87.5, 212.5));

    scale.set_auto();
    assert!(scale.is_auto());
    // The range changes at the next fit, not before.
    assert_eq!((scale.min(), scale.max()), (87.5, 212.5));
    assert!(scale.fit(Some((500.0, 900.0))));
    assert_eq!((scale.min(), scale.max()), (450.0, 950.0));
}

#[test]
fn panning_moves_the_prices_with_the_pointer_and_switches_to_manual() {
    let mut scale = fitted(100.0, 200.0, 400.0);
    let under_pointer = scale.y_to_price(120.0);
    scale.pan_by_pixels(40.0);
    assert!(!scale.is_auto());
    // The price that was at y = 120 is now 40 pixels further down.
    assert!(close(scale.y_to_price(160.0), under_pointer, 1.0e-9));
    assert_eq!((scale.min(), scale.max()), (100.0, 225.0));
    scale.pan_by_pixels(-80.0);
    assert_eq!((scale.min(), scale.max()), (75.0, 200.0));
    assert!(close(scale.y_to_price(80.0), under_pointer, 1.0e-9));

    let snapshot = scale.clone();
    for dy in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        scale.pan_by_pixels(dy);
        assert_eq!(scale, snapshot);
    }
    let mut auto = fitted(100.0, 200.0, 400.0);
    auto.pan_by_pixels(f64::NAN);
    assert!(auto.is_auto());
}

#[test]
fn a_pane_without_height_is_handled() {
    let mut scale = PriceScale::new();
    scale.set_pane(30.0, 0.0);
    assert!(scale.fit(Some((100.0, 200.0))));
    assert_eq!(scale.price_to_y(150.0), 30.0);
    assert_eq!(scale.price_to_y(1.0e300), 30.0);
    assert_eq!(scale.y_to_price(30.0), 150.0);
    assert_eq!(scale.y_to_price(999.0), 150.0);
    let before = scale.clone();
    scale.pan_by_pixels(25.0);
    assert_eq!(scale, before);
    assert!(scale.is_auto());
    scale.scale_by(2.0);
    assert_invariants(&scale);

    scale.set_pane(30.0, -50.0);
    assert_eq!(scale.height(), 0.0);
    scale.set_pane(30.0, 1.0e300);
    assert_eq!(scale.height(), MAX_HEIGHT);
    let before = scale.clone();
    scale.set_pane(f64::NAN, 10.0);
    scale.set_pane(10.0, f64::NAN);
    scale.set_pane(f64::INFINITY, 10.0);
    scale.set_pane(10.0, f64::INFINITY);
    assert_eq!(scale, before);
}

#[test]
fn set_range_ignores_nan_and_orders_the_bounds() {
    let mut scale = PriceScale::new();
    scale.set_range(f64::NAN, 5.0);
    scale.set_range(5.0, f64::NAN);
    assert!(scale.is_auto());
    assert_eq!((scale.min(), scale.max()), (0.0, 1.0));
    scale.set_range(7.0, 3.0);
    assert!(!scale.is_auto());
    assert_eq!((scale.min(), scale.max()), (3.0, 7.0));
    // Equal bounds get a small span around the value.
    scale.set_range(5.0, 5.0);
    assert!(scale.min() < 5.0 && scale.max() > 5.0);
    assert!(scale.max() - scale.min() < 1.0e-9);
    assert_invariants(&scale);
    scale.set_range(f64::NEG_INFINITY, f64::INFINITY);
    assert_invariants(&scale);
    scale.set_range(f64::INFINITY, f64::INFINITY);
    assert_invariants(&scale);
}

#[test]
fn huge_tiny_and_extreme_inputs_never_give_nan_or_infinity() {
    let extremes = [
        (1.0e308, 1.7e308),
        (-1.7e308, 1.7e308),
        (f64::MAX, f64::MAX),
        (-f64::MAX, -f64::MAX),
        (5.0e-324, 1.0e-323),
        (5.0e-324, 5.0e-324),
        (-5.0e-324, 5.0e-324),
        (0.0, f64::MIN_POSITIVE),
        (1.0e15, 1.0e15 + 0.125),
        (1.0e300, 1.0e300),
        (-0.0, 0.0),
    ];
    for (low, high) in extremes {
        for height in [0.0, 1.0e-300, 1.0, 400.0, MAX_HEIGHT] {
            let mut scale = PriceScale::new();
            scale.set_pane(0.0, height);
            scale.fit(Some((low, high)));
            assert_invariants(&scale);
            scale.set_margins(0.9, 0.0);
            scale.fit(Some((low, high)));
            assert_invariants(&scale);
            for factor in [1.0e-300, 1.0e300, f64::MIN_POSITIVE, f64::MAX, 0.5, 2.0] {
                scale.scale_by(factor);
                assert_invariants(&scale);
            }
            for dy in [1.0e300, -1.0e300, f64::MAX, -f64::MAX, 5.0e-324, 1.0] {
                scale.pan_by_pixels(dy);
                assert_invariants(&scale);
            }
            scale.set_range(low, high);
            assert_invariants(&scale);
        }
    }
    // Zooming in forever stops at a span that still tells prices apart.
    let mut scale = manual(46_000.0, 47_000.0, 0.0, 400.0);
    for _ in 0..2_000 {
        scale.scale_by(1.5);
    }
    assert_invariants(&scale);
    let span = scale.max() - scale.min();
    assert!((46_500.0 * 1.0e-13..1.0e-6).contains(&span), "{span}");
    // Zooming out forever stops at a finite range.
    for _ in 0..5_000 {
        scale.scale_by(0.5);
    }
    assert_invariants(&scale);
    assert!(scale.max() >= 1.0e300 && scale.min() <= -1.0e300);
}

#[test]
fn invariants_hold_after_long_random_sequences() {
    let mut rng = Rng::new(32);
    for _ in 0..40 {
        let mut scale = PriceScale::new();
        let base = match rng.below(3) {
            0 => rng.float(1.0e-7, 1.0e-3),
            1 => rng.float(1.0, 100_000.0),
            _ => rng.float(-1.0e6, 1.0e6),
        };
        for _ in 0..500 {
            match rng.below(13) {
                0 => scale.set_pane(rng.float(-100.0, 100.0), rng.float(-10.0, 1_500.0)),
                1 => scale.scale_by(rng.float(0.2, 5.0)),
                2 => scale.scale_by(rng.float(0.0, 1.0e6)),
                3 => scale.pan_by_pixels(rng.float(-500.0, 500.0)),
                4 => scale.pan_by_pixels(rng.float(-1.0e9, 1.0e9)),
                5 => scale.set_auto(),
                6 => scale.set_manual(),
                7 => scale.set_margins(rng.float(-0.2, 1.2), rng.float(-0.2, 1.2)),
                8 => scale.set_range(rng.float(-2.0, 2.0) * base, rng.float(-2.0, 2.0) * base),
                9 => {
                    let bad = [
                        f64::NAN,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::MAX,
                        -f64::MAX,
                        0.0,
                    ];
                    let value = bad[rng.below(6) as usize];
                    match rng.below(6) {
                        0 => scale.scale_by(value),
                        1 => scale.pan_by_pixels(value),
                        2 => scale.set_pane(value, 100.0),
                        3 => scale.set_pane(0.0, value),
                        4 => scale.set_range(value, 1.0),
                        _ => {
                            scale.fit(Some((value, 1.0)));
                        }
                    }
                }
                _ => {
                    let low = base * rng.float(0.5, 1.0);
                    let high = if rng.chance(0.1) {
                        low
                    } else {
                        base * rng.float(1.0, 1.5)
                    };
                    let was_auto = scale.is_auto();
                    let before = (scale.min(), scale.max());
                    let (low, high) = (low.min(high), low.max(high));
                    scale.fit(Some((low, high)));
                    if was_auto {
                        // The data lies inside the fitted range.
                        assert!(scale.min() <= low && scale.max() >= high, "{scale:?}");
                    } else {
                        assert_eq!((scale.min(), scale.max()), before);
                    }
                }
            }
            assert_invariants(&scale);
        }
    }
}
