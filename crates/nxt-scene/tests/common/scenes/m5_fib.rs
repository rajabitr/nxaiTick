//! Anchors of the M5 tool scenes that mean more than places.

use nxt_protocol::{Anchor, Bar};

/// The anchors of the scene of tool `name`, or `None` for the spread every tool gets.
/// `at(index, price)` is the anchor at bar `index` of `bars`.
pub fn anchors(name: &str, at: &dyn Fn(usize, f64) -> Anchor, bars: &[Bar]) -> Option<Vec<Anchor>> {
    let _ = bars;
    let list = match name {
        // A move up, then a pullback the levels are measured from.
        "fib_trend_ext" => vec![at(8, 98.5), at(20, 101.0), at(28, 99.5)],
        // The base line rises; the third point sits above it.
        "fib_channel" => vec![at(8, 96.0), at(30, 98.5), at(20, 99.5)],
        "fib_timezone" => vec![at(6, 97.5), at(8, 97.5)],
        "fib_trend_time" => vec![at(4, 97.0), at(22, 100.0), at(10, 100.0)],
        // The box falls to the right: rays from the top left corner.
        "fib_speed_resist_fan" => vec![at(12, 101.5), at(42, 95.5)],
        "fib_speed_resist_arcs" => vec![at(20, 100.5), at(30, 98.5)],
        "fib_circles" => vec![at(30, 99.0), at(36, 98.2)],
        "fib_spiral" => vec![at(30, 99.0), at(34, 99.6)],
        "fib_wedge" => vec![at(10, 99.0), at(35, 101.0), at(35, 96.5)],
        _ => return None,
    };
    Some(list)
}
