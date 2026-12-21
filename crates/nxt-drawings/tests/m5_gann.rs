//! Geometry checks of the pitchforks and Gann tools: the lines pass where their
//! definitions say.

mod common;

use common::{Rig, TestMeasure};
use nxt_drawings::geom::{distance, length, mid, Geometry, Piece, P};
use nxt_drawings::tools::{self, to_anchor};
use nxt_drawings::Chart;
use nxt_protocol::{encode_add_drawing, DrawingHeader};

const ID: u32 = 5;

/// A rig with a drawing of `name` at the pixels `px`, and the straight two-point strokes
/// it builds.
fn lines(name: &str, px: &[P]) -> (Rig, Vec<(P, P)>) {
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
                id: ID,
                tool: tool.id,
                pane: 0,
                flags: 0,
                z: 0,
            },
            &anchors,
            &[],
        )
    });
    rig.engine
        .hit_test(&rig.chart, &mut TestMeasure, [-50.0, -50.0]);
    let (g, pieces) = rig.engine.geometry(ID).expect("built");
    let out = segments(g, &g.pieces[pieces]);
    (rig, out)
}

fn segments(g: &Geometry, pieces: &[Piece]) -> Vec<(P, P)> {
    let mut out = Vec::new();
    for piece in pieces {
        if let Piece::Path { points, stroke, .. } = piece {
            let pts = &g.points[points.start as usize..points.end as usize];
            if stroke.visible() && pts.len() == 2 {
                out.push((pts[0], pts[1]));
            }
        }
    }
    out
}

/// Distance of `p` from the infinite line through `a` and `b`.
fn off_line(p: P, (a, b): (P, P)) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let n = length(d);
    ((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]).abs() / n
}

const P0: P = [150.0, 300.0];
const P1: P = [300.0, 150.0];
const P2: P = [400.0, 280.0];

#[test]
fn the_andrews_fork_passes_through_both_pivots_and_its_median_through_the_midpoint() {
    let (_, segs) = lines("pitchfork", &[P0, P1, P2]);
    let m = mid(P1, P2);
    let median = segs[0];
    assert!(distance(median.0, P0) < 0.5);
    assert!(off_line(m, median) < 0.5);
    // The tines of ratio 1 start at the pivots and run parallel to the median.
    let md = [median.1[0] - median.0[0], median.1[1] - median.0[1]];
    for pivot in [P1, P2] {
        let tine = segs
            .iter()
            .find(|s| distance(s.0, pivot) < 0.5 && **s != (P1, P2))
            .expect("a tine from the pivot");
        let td = [tine.1[0] - tine.0[0], tine.1[1] - tine.0[1]];
        let cross = (md[0] * td[1] - md[1] * td[0]).abs();
        assert!(cross < 0.01 * (length(md) * length(td)));
    }
}

#[test]
fn the_schiff_forks_start_where_they_say() {
    let (_, schiff) = lines("schiff_pitchfork", &[P0, P1, P2]);
    assert!(distance(schiff[0].0, [P0[0], (P0[1] + P1[1]) / 2.0]) < 0.5);
    assert!(off_line(mid(P1, P2), schiff[0]) < 0.5);
    let (_, modified) = lines("schiff_pitchfork_modified", &[P0, P1, P2]);
    assert!(distance(modified[0].0, mid(P0, P1)) < 0.5);
    assert!(off_line(mid(P1, P2), modified[0]) < 0.5);
}

#[test]
fn the_inside_fork_has_tines_at_half_the_spacing() {
    let (_, segs) = lines("inside_pitchfork", &[P0, P1, P2]);
    let m = mid(P1, P2);
    let near = |p: P| segs.iter().any(|s| distance(s.0, p) < 0.5);
    // Level 1 is at half way from M to the pivots; level 0.5 at a quarter of the way.
    assert!(near([(m[0] + P1[0]) / 2.0, (m[1] + P1[1]) / 2.0]));
    assert!(near([(m[0] + P2[0]) / 2.0, (m[1] + P2[1]) / 2.0]));
    // The Andrews tines through the pivots are there too (dashed).
    assert!(near(P1) && near(P2));
}

#[test]
fn the_one_by_one_gann_ray_passes_through_b() {
    let a: P = [200.0, 300.0];
    let b: P = [300.0, 250.0];
    let (rig, segs) = lines("gannbox_fan", &[a, b]);
    let plot = rig.chart.plot(0).unwrap();
    let ray = segs
        .iter()
        .find(|s| distance(s.0, a) < 0.5 && off_line(b, **s) < 0.5)
        .expect("a ray through B");
    // It goes on to the edge of the plot.
    assert!(ray.1[0] >= plot.x1 - 6.0 || ray.1[1] <= plot.y0 + 6.0);
    // The 2x1 ray passes through (x_B, y_A + 2*dy).
    let two = [b[0], a[1] + 2.0 * (b[1] - a[1])];
    assert!(segs
        .iter()
        .any(|s| distance(s.0, a) < 0.5 && off_line(two, *s) < 0.5));
}

#[test]
fn the_fixed_box_is_scale_ratio_prices_high_per_bar() {
    // 20 bars from A to B, at the default of 0.25 price units a bar: 5 units, 100 pixels, up.
    let a: P = [100.0, 300.0];
    let b: P = [300.0, 200.0];
    let (rig, segs) = lines("gannbox_fixed", &[a, b]);
    let top = rig.chart.y(0, rig.chart.price(0, a[1]) + 5.0);
    let highest = segs
        .iter()
        .flat_map(|s| [s.0[1], s.1[1]])
        .fold(f32::MAX, f32::min);
    assert!((highest - top).abs() < 1.0, "{highest} {top}");
    // Every stroke stays inside the box in x.
    assert!(segs
        .iter()
        .all(|s| s.0[0] >= a[0] - 1.0 && s.1[0] <= b[0] + 1.0));
}

#[test]
fn the_square_box_is_square() {
    let a: P = [100.0, 100.0];
    let b: P = [250.0, 140.0];
    let (_, segs) = lines("gannbox_square", &[a, b]);
    // Levels 0 and 1 are the sides: the far side is 150 pixels from A both ways.
    assert!(segs
        .iter()
        .any(|s| s.0[0] == 250.0 && s.1[0] == 250.0 && (s.1[1] - s.0[1]).abs() == 150.0));
    assert!(segs
        .iter()
        .any(|s| s.0[1] == 250.0 && s.1[1] == 250.0 && (s.1[0] - s.0[0]).abs() == 150.0));
}
