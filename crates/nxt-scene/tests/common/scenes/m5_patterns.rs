//! Anchors of the M5 tool scenes that mean more than places.

use nxt_protocol::{Anchor, Bar};

/// The anchors of the scene of tool `name`, or `None` for the spread every tool gets.
/// `at(index, price)` is the anchor at bar `index` of `bars`.
pub fn anchors(name: &str, at: &dyn Fn(usize, f64) -> Anchor, bars: &[Bar]) -> Option<Vec<Anchor>> {
    let _ = bars;
    let points: &[(usize, f64)] = match name {
        "abcd_pattern" => &[(8, 101.0), (18, 96.0), (28, 100.0), (42, 95.0)],
        "xabcd_pattern" => &[(6, 96.0), (16, 101.5), (24, 98.0), (32, 100.5), (42, 97.0)],
        "cypher_pattern" => &[(6, 96.0), (16, 99.0), (24, 97.0), (34, 101.5), (46, 97.5)],
        "3divers_pattern" => &[
            (4, 96.0),
            (12, 99.0),
            (18, 97.5),
            (28, 100.0),
            (34, 98.5),
            (46, 101.5),
            (54, 99.5),
        ],
        "head_and_shoulders" => &[
            (4, 97.0),
            (14, 100.0),
            (22, 98.0),
            (32, 102.0),
            (42, 98.5),
            (50, 100.5),
            (58, 98.0),
        ],
        "elliott_impulse_wave" => &[
            (4, 96.0),
            (14, 99.0),
            (20, 97.0),
            (34, 101.5),
            (42, 99.5),
            (54, 102.0),
        ],
        "elliott_correction" => &[(8, 101.5), (20, 98.0), (30, 100.0), (46, 95.5)],
        "elliott_triangle_wave" => &[
            (4, 96.5),
            (12, 101.0),
            (20, 97.0),
            (28, 100.0),
            (36, 98.0),
            (46, 99.3),
        ],
        "elliott_double_combo" => &[(6, 96.5), (18, 100.5), (28, 98.0), (46, 101.5)],
        "elliott_triple_combo" => &[
            (4, 96.0),
            (14, 99.5),
            (22, 97.5),
            (32, 101.0),
            (40, 99.0),
            (54, 102.0),
        ],
        "cyclic_lines" | "time_cycles" => &[(14, 98.0), (24, 100.0)],
        "sine_line" => &[(6, 101.0), (14, 96.0)],
        _ => return None,
    };
    Some(points.iter().map(|(i, p)| at(*i, *p)).collect())
}
