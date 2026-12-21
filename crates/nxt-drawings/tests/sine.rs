//! The sine piece: where the wave is, what it hits and that it is deterministic.

use nxt_drawings::geom::{self, Geometry, Piece, Stroke, P};

fn wave(crest: P, trough: P, x0: f32, x1: f32) -> Geometry {
    let mut g = Geometry::new();
    g.begin();
    geom::sine(&mut g, crest, trough, x0, x1);
    g.end(0, Stroke::solid(0xFF00_00FF, 1.0));
    g
}

/// The height of the wave at x, from the definition.
fn height(crest: P, trough: P, x: f32) -> f32 {
    let mid = (crest[1] + trough[1]) / 2.0;
    let half = (trough[0] - crest[0]).abs();
    mid + (crest[1] - mid) * libm::cosf(core::f32::consts::PI * (x - crest[0]) / half)
}

#[test]
fn points_on_the_wave_are_hit_and_points_far_from_it_are_not() {
    let (crest, trough) = ([100.0, 80.0], [160.0, 180.0]);
    let g = wave(crest, trough, 0.0, 400.0);
    let all = 0..g.pieces.len();
    for i in 0..=400 {
        let x = i as f32;
        let p = [x, height(crest, trough, x)];
        assert!(g.hit(all.clone(), p, 2.0), "on the wave at x={x}");
    }
    // Between crest and trough, 15 px above and below the curve.
    for x in [120.0f32, 130.0, 140.0] {
        let y = height(crest, trough, x);
        assert!(!g.hit(all.clone(), [x, y - 25.0], 2.0), "above at x={x}");
        assert!(!g.hit(all.clone(), [x, y + 25.0], 2.0), "below at x={x}");
    }
}

#[test]
fn crest_and_trough_are_where_the_definition_says() {
    let (crest, trough) = ([100.0, 80.0], [160.0, 180.0]);
    let g = wave(crest, trough, 40.0, 400.0);
    let all = 0..g.pieces.len();
    assert!(g.hit(all.clone(), crest, 0.5));
    assert!(g.hit(all.clone(), trough, 0.5));
    // The next crest is a whole period (120 px) after the first, the one before it too.
    assert!(g.hit(all.clone(), [220.0, 80.0], 0.5));
    assert!(g.hit(all.clone(), [280.0, 180.0], 0.5));
    // The highest and lowest points of the path are the crest and trough heights.
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    let Piece::Path { points, .. } = &g.pieces[0] else {
        unreachable!()
    };
    let pts = &g.points[points.start as usize..points.end as usize];
    for p in pts {
        lo = lo.min(p[1]);
        hi = hi.max(p[1]);
    }
    assert!(
        (lo - 80.0).abs() < 0.01 && (hi - 180.0).abs() < 0.01,
        "{lo} {hi}"
    );
}

#[test]
fn it_is_the_same_every_time_and_a_trough_may_come_first() {
    let a = wave([100.0, 80.0], [160.0, 180.0], 0.0, 300.0);
    let b = wave([100.0, 80.0], [160.0, 180.0], 0.0, 300.0);
    assert_eq!(a.points, b.points);
    assert_eq!(a.verbs, b.verbs);
    // Starting at the low point and going to the next high one, to the left of it.
    let g = wave([160.0, 180.0], [100.0, 80.0], 0.0, 300.0);
    assert!(g.hit(0..g.pieces.len(), [100.0, 80.0], 0.5));
    assert!(g.hit(0..g.pieces.len(), [160.0, 180.0], 0.5));
}

#[test]
fn a_wave_too_fine_to_draw_is_its_centre_line_and_bad_input_draws_nothing() {
    let g = wave([100.0, 80.0], [100.5, 180.0], 0.0, 300.0);
    assert!(g.hit(0..g.pieces.len(), [200.0, 130.0], 0.5));
    assert!(wave([100.0, 80.0], [160.0, 180.0], 300.0, 0.0)
        .pieces
        .is_empty());
    assert!(wave([f32::NAN, 80.0], [160.0, 180.0], 0.0, 300.0)
        .pieces
        .is_empty());
}
