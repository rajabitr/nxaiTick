//! Appending bars one at a time does not make the top candidate jump around.
//!
//! The measure: append bars one by one and run the detector after each. A *change* is a step
//! where the top candidate of the kind exists before and after but is not the same drawing
//! (fewer than half of the pivots shared and anchors moved by more than a mean bar range or 10
//! bars). A *toggle* is a step where the top candidate appears or disappears. The test bounds
//! `(changes + toggles) / bars appended`.

mod common;

use nxt_patterns::Kind;

#[test]
fn synthetic_patterns_stay_put() {
    for case in common::cases(1) {
        let start = case.bars.len() - 60;
        let (steps, changes, toggles) = common::stability(&case.bars, start, case.kind, 0.3);
        println!(
            "{:<22} steps {steps} changes {changes} toggles {toggles}",
            case.name
        );
        assert!(
            changes + toggles <= 3,
            "{}: {changes} changes, {toggles} toggles",
            case.name
        );
    }
}

#[test]
fn real_data_top_candidates_stay_put() {
    let bars = common::load_csv("btcusdt_1h.csv");
    let start = bars.len() - 120;
    for kind in [Kind::Compression, Kind::Swing, Kind::Level, Kind::TrendLine] {
        let (steps, changes, toggles) = common::stability(&bars, start, kind, 0.3);
        println!(
            "1h {:<12} steps {steps} changes {changes} toggles {toggles}",
            kind.name()
        );
        assert!(
            changes + toggles <= 12,
            "{}: {changes} changes, {toggles} toggles",
            kind.name()
        );
    }
}
