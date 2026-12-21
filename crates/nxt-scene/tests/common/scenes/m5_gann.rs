//! Anchors of the M5 tool scenes that mean more than places.

use nxt_protocol::{Anchor, Bar};

/// The anchors of the scene of tool `name`, or `None` for the spread every tool gets.
/// `at(index, price)` is the anchor at bar `index` of `bars`.
pub fn anchors(name: &str, at: &dyn Fn(usize, f64) -> Anchor, bars: &[Bar]) -> Option<Vec<Anchor>> {
    let _ = bars;
    Some(match name {
        // A low as the handle, then a high and the next low: a rising fork.
        "pitchfork"
        | "schiff_pitchfork"
        | "schiff_pitchfork_modified"
        | "inside_pitchfork"
        | "pitchfan" => vec![at(8, 96.3), at(22, 99.8), at(34, 97.2)],
        // Corners of a box, and B the point where the box is measured toward.
        "gannbox" => vec![at(10, 95.8), at(36, 100.6)],
        "gannbox_square" => vec![at(10, 95.8), at(32, 100.0)],
        // A quarter of a price unit a bar: twenty bars make a box five prices high.
        "gannbox_fixed" => vec![at(14, 95.5), at(34, 100.0)],
        // A low, and B on the 1x1 line.
        "gannbox_fan" => vec![at(8, 96.0), at(24, 98.4)],
        _ => return None,
    })
}
