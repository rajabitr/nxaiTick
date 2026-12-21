//! Anchors of the M5 tool scenes that mean more than places.

use nxt_protocol::{Anchor, Bar};

/// The anchors of the scene of tool `name`, or `None` for the spread every tool gets.
/// `at(index, price)` is the anchor at bar `index` of `bars`.
pub fn anchors(name: &str, at: &dyn Fn(usize, f64) -> Anchor, bars: &[Bar]) -> Option<Vec<Anchor>> {
    let _ = bars;
    match name {
        "price_range" => Some(vec![at(18, 97.0), at(36, 101.0)]),
        "date_range" | "date_and_price_range" => Some(vec![at(15, 97.5), at(38, 100.5)]),
        "forecast" => Some(vec![at(20, 98.0), at(46, 100.5)]),
        "projection" => Some(vec![at(8, 97.0), at(20, 101.0), at(26, 98.0)]),
        "bars_pattern" => Some(vec![at(8, 98.0), at(22, 98.0)]),
        "ghost_feed" => Some(vec![
            at(40, 99.0),
            at(46, 102.0),
            at(52, 100.0),
            at(58, 103.0),
        ]),
        "fixed_range_volume_profile" => Some(vec![at(14, 99.0), at(44, 99.0)]),
        _ => None,
    }
}
