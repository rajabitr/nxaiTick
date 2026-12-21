//! The drawing set the signal overlay uses: painted like the engine's drawings, hit-tested
//! to the owner of the topmost one.

mod common;

use common::{Rig, TestChart, TestMeasure, MINUTE, T0};
use nxt_drawings::set::DrawingSet;
use nxt_drawings::tools::{self, id};
use nxt_drawings::{Anchor, Drawing};
use nxt_protocol::{encode_add_drawing, DisplayList, DrawingHeader};

fn at(minutes: i64, price: f64) -> Anchor {
    Anchor {
        time_ms: T0 + minutes * MINUTE,
        price,
    }
}

fn drawing(index: u32, tool: u32, anchors: Vec<Anchor>) -> Drawing {
    Drawing {
        id: index + 1,
        tool,
        pane: 0,
        locked: false,
        unselectable: false,
        no_export: false,
        no_undo: false,
        hidden: false,
        z: 0,
        seq: u64::from(index),
        anchors,
        style: tools::find(tool).expect("a tool").style(),
        extra: Vec::new(),
    }
}

/// A trend line, a rectangle and a Fibonacci, and a trend line far to the right of the plot.
fn shapes() -> Vec<(u32, Drawing)> {
    vec![
        (
            10,
            drawing(0, id::TREND_LINE, vec![at(10, 100.0), at(30, 105.0)]),
        ),
        (
            20,
            drawing(1, id::RECTANGLE, vec![at(5, 96.0), at(20, 102.0)]),
        ),
        (
            30,
            drawing(2, id::FIB_RETRACEMENT, vec![at(20, 96.0), at(45, 106.0)]),
        ),
        // Wholly outside the plot on the right: not painted.
        (
            40,
            drawing(3, id::TREND_LINE, vec![at(300, 100.0), at(310, 105.0)]),
        ),
    ]
}

#[test]
fn the_set_paints_what_the_engine_paints() {
    let chart = TestChart::default();
    let mut rig = Rig::new();
    let mut set = DrawingSet::new();
    for (owner, d) in shapes() {
        let header = DrawingHeader {
            id: d.id,
            tool: d.tool,
            pane: 0,
            flags: 0,
            z: 0,
        };
        rig.with(|b| encode_add_drawing(b, &header, &d.anchors, &[]));
        set.push(owner, d);
    }
    assert_eq!(set.len(), 4);
    let mut engine_list = DisplayList::new();
    rig.engine
        .paint_drawings(&chart, &mut TestMeasure, &mut engine_list);
    let mut set_list = DisplayList::new();
    set.paint(&chart, &mut TestMeasure, &mut set_list);
    assert!(!set_list.as_bytes().is_empty());
    assert_eq!(set_list.as_bytes(), engine_list.as_bytes());
    // A second paint writes the same again, from the kept buffers.
    let mut again = DisplayList::new();
    set.paint(&chart, &mut TestMeasure, &mut again);
    assert_eq!(again.as_bytes(), set_list.as_bytes());
}

#[test]
fn a_hit_is_the_owner_of_the_topmost_drawing() {
    let chart = TestChart::default();
    let mut set = DrawingSet::new();
    // Two owners draw the same line; the later one is on top. One owns two drawings.
    set.push(
        1,
        drawing(0, id::TREND_LINE, vec![at(10, 100.0), at(30, 105.0)]),
    );
    set.push(
        2,
        drawing(1, id::TREND_LINE, vec![at(10, 100.0), at(30, 105.0)]),
    );
    set.push(
        2,
        drawing(2, id::TREND_LINE, vec![at(10, 90.0), at(30, 95.0)]),
    );
    let m = &mut TestMeasure;
    // The middle of the line (250, 150): owner 2 is on top.
    assert_eq!(set.hit(&chart, m, [250.0, 150.0]), Some(2));
    // Within the reach of a few pixels, and not beyond it.
    assert_eq!(set.hit(&chart, m, [250.0, 153.0]), Some(2));
    assert_eq!(set.hit(&chart, m, [250.0, 165.0]), None);
    // The lower line.
    assert_eq!(set.hit(&chart, m, [250.0, 350.0]), Some(2));
    // Nothing in an empty corner.
    assert_eq!(set.hit(&chart, m, [600.0, 20.0]), None);
    set.clear();
    assert!(set.is_empty());
    assert_eq!(set.hit(&chart, m, [250.0, 150.0]), None);
}
