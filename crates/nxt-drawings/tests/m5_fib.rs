//! The M5 Fibonacci tools: levels land where their definitions say.

mod common;

use common::{Rig, TestMeasure};
use nxt_drawings::geom::{Geometry, Piece, P};
use nxt_drawings::tools::{self, to_anchor};
use nxt_drawings::Chart;
use nxt_protocol::{encode_add_drawing, DrawingHeader};

/// A rig with drawing 5 of tool `name` at the pixels `px`.
fn rig_with(name: &str, px: &[P]) -> Rig {
    let tool = tools::by_name(name).expect("tool");
    let mut rig = Rig::new();
    let plot = rig.chart.plot(0).unwrap();
    let anchors: Vec<_> = px
        .iter()
        .map(|p| to_anchor(&rig.chart, 0, false, plot, *p))
        .collect();
    rig.with(|b| {
        encode_add_drawing(
            b,
            &DrawingHeader {
                id: 5,
                tool: tool.id,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &anchors,
            &[],
        )
    });
    // Building the geometry is done lazily, by the first hit test.
    rig.engine
        .hit_test(&rig.chart, &mut TestMeasure, [-50.0, -50.0]);
    rig
}

fn lines(g: &Geometry) -> Vec<[P; 2]> {
    g.pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Path { points, .. } if points.end - points.start == 2 => {
                let p = &g.points[points.start as usize..points.end as usize];
                Some([p[0], p[1]])
            }
            _ => None,
        })
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

fn hits(name: &str, px: &[P], at: P) -> bool {
    let rig = rig_with(name, px);
    let (g, pieces) = rig.engine.geometry(5).unwrap();
    g.hit(pieces, at, 1.5)
}

#[test]
fn trend_extension_levels_are_measured_from_the_third_point() {
    // The move is 5 up (100 pixels), the third point is at price 98 (y 240).
    let rig = rig_with(
        "fib_trend_ext",
        &[[150.0, 300.0], [250.0, 200.0], [350.0, 240.0]],
    );
    let (g, _) = rig.engine.geometry(5).unwrap();
    let lines = lines(g);
    // Ratio 0 at the price of C, 0.5 and 1 above it, from C's x for the move's width.
    for y in [240.0, 190.0, 140.0] {
        assert!(
            lines.iter().any(|l| near(l[0][1], y)
                && near(l[1][1], y)
                && near(l[0][0], 350.0)
                && near(l[1][0], 450.0)),
            "level at y {y} in {lines:?}"
        );
    }
    // Ratio 1.618 is hidden by default: 98 + 5 * 1.618 is y -6.2 pixels... no line there.
    assert!(!lines.iter().any(|l| near(l[0][1], 240.0 - 161.8)));
}

#[test]
fn channel_level_one_passes_through_the_third_point() {
    let px = [[100.0, 300.0], [400.0, 250.0], [250.0, 150.0]];
    assert!(hits("fib_channel", &px, px[2]));
    assert!(hits("fib_channel", &px, [250.0, 275.0]));
    assert!(!hits("fib_channel", &px, [250.0, 300.0]));
}

#[test]
fn time_zones_fall_at_the_fibonacci_numbers_of_the_span() {
    let rig = rig_with("fib_timezone", &[[100.0, 200.0], [120.0, 200.0]]);
    let (g, _) = rig.engine.geometry(5).unwrap();
    let lines = lines(g);
    for n in [0.0, 1.0, 2.0, 3.0, 5.0, 8.0, 13.0, 21.0] {
        let x = 100.0 + 20.0 * n;
        assert!(
            lines.iter().any(|l| near(l[0][0], x)
                && near(l[1][0], x)
                && near(l[0][1], 0.0)
                && near(l[1][1], 400.0)),
            "zone at x {x}"
        );
    }
    // 34, 55 and 89 spans fall outside the 700 pixel plot.
    assert!(!lines.iter().any(|l| near(l[0][0], 100.0 + 20.0 * 34.0)));
}

#[test]
fn trend_time_starts_at_the_third_point() {
    let rig = rig_with(
        "fib_trend_time",
        &[[100.0, 300.0], [160.0, 200.0], [300.0, 200.0]],
    );
    let (g, _) = rig.engine.geometry(5).unwrap();
    let lines = lines(g);
    for ratio in [0.0, 0.618, 1.0, 2.0] {
        let x = 300.0 + 60.0 * ratio;
        assert!(
            lines.iter().any(|l| near(l[0][0], x) && near(l[1][0], x)),
            "x {x}"
        );
    }
}

#[test]
fn circles_and_arcs_are_measured_from_the_center() {
    let px = [[300.0, 200.0], [400.0, 200.0]];
    // Ratio 1 passes through B, 0.5 at half the distance, 1.618 is hidden.
    assert!(hits("fib_circles", &px, px[1]));
    assert!(hits("fib_circles", &px, [300.0, 150.0]));
    assert!(!hits("fib_circles", &px, [300.0, 200.0 - 161.8]));
    // The arcs are half circles on B's side: B is level with the center, which is "below".
    assert!(hits("fib_speed_resist_arcs", &px, [300.0, 250.0]));
    assert!(hits("fib_speed_resist_arcs", &px, [300.0, 300.0]));
    assert!(!hits("fib_speed_resist_arcs", &px, [300.0, 150.0]));
    // Above when B is above.
    let up = [[300.0, 200.0], [400.0, 190.0]];
    assert!(hits("fib_speed_resist_arcs", &up, [300.0, 100.0]));
    assert!(!hits("fib_speed_resist_arcs", &up, [300.0, 300.0]));
}

#[test]
fn the_spiral_passes_through_its_second_point_and_turns_out_of_it() {
    let px = [[300.0, 200.0], [364.0, 200.0]];
    assert!(hits("fib_spiral", &px, px[1]));
    // A quarter turn on, counterclockwise on screen (up), 64 * 1.618 from the center.
    assert!(hits("fib_spiral", &px, [300.0, 200.0 - 103.55]));
}

#[test]
fn the_wedge_arcs_run_between_its_sides() {
    // Sides along +x and +y (down); the ratio 1 arc passes through B and the 45 degree point.
    let px = [[300.0, 100.0], [400.0, 100.0], [300.0, 250.0]];
    assert!(hits("fib_wedge", &px, px[1]));
    let k = 100.0 * core::f32::consts::FRAC_1_SQRT_2;
    assert!(hits("fib_wedge", &px, [300.0 + k, 100.0 + k]));
    // Not on the far side of the apex.
    assert!(!hits("fib_wedge", &px, [300.0 - k, 100.0 - k]));
}

#[test]
fn the_fan_rays_leave_the_origin_through_the_box_edges() {
    let px = [[100.0, 100.0], [300.0, 300.0]];
    // Price fan 0.5 goes through (300, 200); time fan 0.5 through (200, 300).
    assert!(hits("fib_speed_resist_fan", &px, [200.0, 150.0]));
    assert!(hits("fib_speed_resist_fan", &px, [150.0, 200.0]));
    // And on to the plot edge.
    assert!(hits("fib_speed_resist_fan", &px, [500.0, 300.0]));
}
