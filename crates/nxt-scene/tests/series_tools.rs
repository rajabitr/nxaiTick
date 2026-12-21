//! The tools that read bars read them from the displayed series through the chart's
//! series interface, and read no more of it than they need.

mod common;

use common::{bar, draw, Host, MINUTE, START};
use nxt_protocol::{Anchor, Bar};

const GHOST_FEED: u32 = 119;

/// 400 bars at 100 with a range of 1, except bar 398 (range 20) and bar `wide` (range 10).
fn bars(wide: Option<i64>) -> Vec<Bar> {
    (0..400)
        .map(|i| {
            let half = match i {
                398 => 10.0,
                _ if Some(i) == wide => 5.0,
                _ => 0.5,
            };
            bar(i, MINUTE, [100.0, 100.0 + half, 100.0 - half, 100.0], 1.0)
        })
        .collect()
}

/// The drawings layer of a chart with a ghost feed from the last bar into the future.
fn ghost_layer(wide: Option<i64>) -> String {
    let mut host = Host::with(800.0, 400.0, 1.0, &bars(wide), MINUTE);
    let at = |i: i64, price: f64| Anchor {
        time_ms: START + i * MINUTE,
        price,
    };
    host.run(&draw::add(
        1,
        GHOST_FEED,
        0,
        0,
        &[at(399, 100.0), at(410, 104.0), at(420, 98.0)],
        &[],
    ));
    format!("{:?}", host.layers[1])
}

#[test]
fn the_ghost_feed_sizes_its_wicks_from_the_50_bars_before_it_and_no_others() {
    let plain = ghost_layer(None);
    assert!(plain.len() > 100, "the ghost feed is drawn");
    // A wide bar among the 50 before the first anchor changes the wicks.
    assert_ne!(ghost_layer(Some(349)), plain);
    // The bar just before those 50 does not.
    assert_eq!(ghost_layer(Some(348)), plain);
}
