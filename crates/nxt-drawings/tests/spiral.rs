//! The logarithmic spiral piece: where it starts and ends, how it turns, what it hits.

use nxt_drawings::geom::{distance, spiral, Geometry, Piece, Stroke, GOLDEN, P};

const CENTER: P = [300.0, 200.0];
const START: P = [364.0, 200.0];

fn build(quarters_in: u32, quarters_out: u32, width: f32) -> Geometry {
    let mut g = Geometry::new();
    g.begin();
    spiral(&mut g, CENTER, START, quarters_in, quarters_out);
    g.end(0, Stroke::solid(0xFFFF_FFFF, width));
    g
}

/// The point of the exact spiral `s` quarter turns after `START`.
fn exact(s: f64) -> P {
    let r = 64.0 * libm::pow(GOLDEN, s);
    let a = -core::f64::consts::FRAC_PI_2 * s;
    [
        (300.0 + r * libm::cos(a)) as f32,
        (200.0 + r * libm::sin(a)) as f32,
    ]
}

fn whole(g: &Geometry) -> core::ops::Range<usize> {
    0..g.pieces.len()
}

#[test]
fn it_starts_and_ends_where_asked() {
    let g = build(9, 6, 1.0);
    let first = g.points.first().copied().unwrap();
    let last = g.points.last().copied().unwrap();
    assert!(distance(first, exact(-9.0)) < 1e-3, "{first:?}");
    assert!(distance(last, exact(6.0)) < 1e-3, "{last:?}");
    // 15 quarter turns, two curves each, and the move.
    assert_eq!(g.verbs.len(), 1 + 30);
}

#[test]
fn it_passes_through_the_start_and_stays_on_the_exact_spiral() {
    let g = build(9, 6, 1.0);
    assert!(g.hit(whole(&g), START, 0.1));
    // Hit-testing cuts each curve into 16 chords, which sag by up to a third of a pixel
    // at the outer end: the tolerance allows for that.
    for i in 0..60 {
        let s = -9.0 + f64::from(i) * 0.25;
        assert!(g.hit(whole(&g), exact(s), 0.4), "s = {s}");
    }
}

#[test]
fn it_turns_counterclockwise_on_screen_and_grows() {
    // A quarter turn after the start is above it on screen (smaller y), farther out.
    let g = build(0, 4, 1.0);
    let q = exact(1.0);
    assert!(q[1] < START[1] - 40.0, "{q:?}");
    assert!(g.hit(whole(&g), q, 0.05));
    let r = distance(q, CENTER);
    assert!((f64::from(r) / 64.0 - GOLDEN).abs() < 1e-3);
}

#[test]
fn the_center_and_the_gap_between_turns_are_missed() {
    let g = build(9, 6, 1.0);
    // Drawn inward to under a pixel, the center is clear of the stroke.
    assert!(!g.hit(whole(&g), CENTER, 0.0));
    // On the ray through the start, between two turns: halfway in the logarithm.
    let between = [CENTER[0] + 64.0 * (GOLDEN * GOLDEN) as f32, CENTER[1]];
    assert!(!g.hit(whole(&g), between, 3.0));
    // Far outside.
    assert!(!g.hit(whole(&g), [CENTER[0] + 4000.0, CENTER[1]], 3.0));
}

#[test]
fn it_is_deterministic_and_bounded_in_size() {
    let a = build(12, 12, 2.0);
    let b = build(12, 12, 2.0);
    assert_eq!(a.points, b.points);
    assert_eq!(a.verbs, b.verbs);
    assert_eq!(a.pieces.len(), 1);
    let Piece::Path { .. } = &a.pieces[0] else {
        panic!("a path")
    };
    assert_eq!(a.points.len(), 1 + 3 * 48);
}

#[test]
fn nothing_is_made_without_a_radius_or_a_turn() {
    let mut g = Geometry::new();
    g.begin();
    spiral(&mut g, CENTER, CENTER, 3, 3);
    g.end(0, Stroke::solid(0xFFFF_FFFF, 1.0));
    assert!(g.pieces.is_empty());
    g.begin();
    spiral(&mut g, CENTER, START, 0, 0);
    g.end(0, Stroke::solid(0xFFFF_FFFF, 1.0));
    assert!(g.pieces.is_empty());
    g.begin();
    spiral(&mut g, CENTER, [f32::NAN, 0.0], 2, 2);
    g.end(0, Stroke::solid(0xFFFF_FFFF, 1.0));
    assert!(g.pieces.is_empty());
}
