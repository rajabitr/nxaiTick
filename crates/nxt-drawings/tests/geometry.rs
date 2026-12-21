//! The geometry pieces: shapes they make, and hit-tests that agree with a brute-force
//! distance.

use nxt_drawings::geom::{
    self, cubic_at, distance, distance_to_segment, extend, flatten_parts, quad_at, Geometry, Piece,
    Rect, Stroke, KAPPA, P,
};
use nxt_protocol::PathVerb;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next() >> 40) as f32 / (1u64 << 24) as f32 * (hi - lo)
    }
    fn p(&mut self) -> P {
        [self.f(0.0, 400.0), self.f(0.0, 300.0)]
    }
}

/// The distance from `p` to the drawn edges of a path, found by sampling each flattened
/// edge at 200 points: slow and obviously right.
fn brute_distance(g: &Geometry, piece: &Piece, p: P) -> f32 {
    let Piece::Path { verbs, points, .. } = piece else {
        unreachable!()
    };
    let mut best = f32::INFINITY;
    flatten_parts(
        &g.verbs[verbs.start as usize..verbs.end as usize],
        &g.points[points.start as usize..points.end as usize],
        |a, b, closing| {
            if closing {
                return;
            }
            for i in 0..=200 {
                let t = i as f32 / 200.0;
                let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                best = best.min(distance(p, q));
            }
        },
    );
    best
}

/// Whether `p` is inside the outline of a path, by the even-odd count of crossings of a
/// ray going up: a different method from the engine's winding number, which agrees with
/// it for the simple shapes made here.
fn brute_inside(g: &Geometry, piece: &Piece, p: P) -> bool {
    let Piece::Path { verbs, points, .. } = piece else {
        unreachable!()
    };
    let mut crossings = 0;
    flatten_parts(
        &g.verbs[verbs.start as usize..verbs.end as usize],
        &g.points[points.start as usize..points.end as usize],
        |a, b, _| {
            if (a[0] <= p[0]) != (b[0] <= p[0]) {
                let t = (p[0] - a[0]) / (b[0] - a[0]);
                if a[1] + t * (b[1] - a[1]) < p[1] {
                    crossings += 1;
                }
            }
        },
    );
    crossings % 2 == 1
}

fn random_piece(rng: &mut Rng, g: &mut Geometry) {
    let stroke = Stroke::solid(0xFF, rng.f(1.0, 6.0));
    let fill = if rng.next().is_multiple_of(2) {
        0x3355_77FF
    } else {
        0
    };
    match rng.next() % 6 {
        0 => g.segment(rng.p(), rng.p(), stroke),
        1 => {
            let pts: Vec<P> = (0..2 + rng.next() % 5).map(|_| rng.p()).collect();
            g.polyline(&pts, false, 0, stroke);
        }
        2 => {
            let c = rng.p();
            let r = rng.f(5.0, 80.0);
            g.ellipse(c, [r, 0.0], [0.0, r * rng.f(0.3, 1.0)], fill, stroke);
        }
        3 => g.rect(Rect::spanning(rng.p(), rng.p()), fill, stroke),
        4 => {
            g.begin();
            g.move_to(rng.p());
            g.quad_to(rng.p(), rng.p());
            g.end(0, stroke);
        }
        _ => {
            g.begin();
            g.move_to(rng.p());
            g.cubic_to(rng.p(), rng.p(), rng.p());
            g.end(0, stroke);
        }
    }
}

#[test]
fn hit_tests_agree_with_a_brute_force_distance() {
    let mut rng = Rng(0x5EED_D0D0);
    let mut checked = 0;
    for _ in 0..400 {
        let mut g = Geometry::new();
        random_piece(&mut rng, &mut g);
        let Some(piece) = g.pieces.first().cloned() else {
            continue;
        };
        let Piece::Path { fill, stroke, .. } = &piece else {
            unreachable!()
        };
        let reach = 4.0 + stroke.width / 2.0;
        for _ in 0..50 {
            let p = rng.p();
            let d = brute_distance(&g, &piece, p);
            // Points right at the edge of reach are left out: sampling is not exact there.
            if (d - reach).abs() < 0.05 {
                continue;
            }
            let inside = geom::shows(*fill) && brute_inside(&g, &piece, p);
            let expected = d <= reach || inside;
            assert_eq!(
                g.hit_piece(&piece, p, 4.0),
                expected,
                "{piece:?} at {p:?}, d {d}"
            );
            checked += 1;
        }
    }
    assert!(checked > 15_000);
}

#[test]
fn an_open_path_is_not_hit_on_the_edge_that_would_close_it() {
    let mut g = Geometry::new();
    g.polyline(
        &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]],
        false,
        0,
        Stroke::solid(0xFF, 1.0),
    );
    assert!(g.hit(0..1, [50.0, 2.0], 4.0));
    assert!(!g.hit(0..1, [50.0, 50.0], 4.0), "on the closing diagonal");
    // With a fill, the inside hits.
    let mut g = Geometry::new();
    g.polyline(
        &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]],
        false,
        0x01,
        Stroke::solid(0xFF, 1.0),
    );
    assert!(g.hit(0..1, [70.0, 30.0], 4.0));
}

#[test]
fn a_fill_with_no_alpha_is_not_hit_inside() {
    let mut g = Geometry::new();
    g.rect(
        Rect::spanning([0.0, 0.0], [100.0, 100.0]),
        0x1122_3300,
        Stroke::solid(0xFF, 1.0),
    );
    assert!(!g.hit(0..1, [50.0, 50.0], 4.0));
    assert!(g.hit(0..1, [50.0, 2.0], 4.0));
}

#[test]
fn an_ellipse_is_four_cubics_within_a_tenth_of_a_pixel_of_the_circle() {
    let mut g = Geometry::new();
    let r = 100.0;
    g.ellipse(
        [200.0, 200.0],
        [r, 0.0],
        [0.0, r],
        0,
        Stroke::solid(0xFF, 1.0),
    );
    assert_eq!(
        g.verbs,
        [
            PathVerb::Move,
            PathVerb::Cubic,
            PathVerb::Cubic,
            PathVerb::Cubic,
            PathVerb::Cubic,
            PathVerb::Close
        ]
    );
    let p = &g.points;
    for k in 0..4 {
        let (a, c1, c2, b) = (p[3 * k], p[3 * k + 1], p[3 * k + 2], p[3 * k + 3]);
        for i in 0..=20 {
            let q = cubic_at(a, c1, c2, b, i as f32 / 20.0);
            assert!((distance(q, [200.0, 200.0]) - r).abs() < 0.03 * r / 100.0 * 4.0);
        }
    }
    assert!((KAPPA - 0.552_284_8).abs() < 1e-6);
}

#[test]
fn a_curve_passes_through_its_middle_anchor() {
    let (a, b, through) = ([0.0, 0.0], [100.0, 0.0], [40.0, 60.0]);
    let c = geom::quad_control_through(a, b, through);
    assert!(distance(quad_at(a, c, b, 0.5), through) < 1e-3);
    let (c, d) = ([30.0, 50.0], [70.0, -40.0]);
    let (c1, c2) = geom::cubic_controls_through(a, b, c, d);
    assert!(distance(cubic_at(a, c1, c2, b, 1.0 / 3.0), c) < 1e-3);
    assert!(distance(cubic_at(a, c1, c2, b, 2.0 / 3.0), d) < 1e-3);
}

#[test]
fn an_arc_through_three_points_stays_on_their_circle() {
    let (a, through, b) = ([100.0, 200.0], [200.0, 100.0], [300.0, 200.0]);
    let mut g = Geometry::new();
    g.begin();
    g.move_to(a);
    geom::arc_through(&mut g, a, through, b);
    g.end(0, Stroke::solid(0xFF, 1.0));
    let mut on_circle = true;
    let mut passes = false;
    flatten_parts(&g.verbs, &g.points, |p, _, closing| {
        if !closing {
            on_circle &= (distance(p, [200.0, 200.0]) - 100.0).abs() < 0.1;
            passes |= distance(p, through) < 7.0;
        }
    });
    assert!(on_circle && passes);
    assert_eq!(*g.points.last().unwrap(), b);
    // Three points on one line make a straight line.
    let mut g = Geometry::new();
    g.begin();
    g.move_to(a);
    geom::arc_through(&mut g, a, [200.0, 200.0], b);
    assert_eq!(g.verbs, [PathVerb::Move, PathVerb::Line]);
}

#[test]
fn extending_a_line_reaches_the_edges_of_the_plot() {
    let r = Rect {
        x0: 0.0,
        y0: 0.0,
        x1: 400.0,
        y1: 300.0,
    };
    let (a, b) = ([100.0, 100.0], [200.0, 150.0]);
    assert_eq!(extend(a, b, false, false, r), (a, b));
    let (s, e) = extend(a, b, true, true, r);
    assert!(s[0] < 0.0 && e[0] > 400.0);
    assert!(distance_to_segment(s, a, [a[0] - 1000.0, a[1] - 500.0]) < 0.01);
    let (s, e) = extend(a, b, false, true, r);
    assert_eq!(s, a);
    assert!(e[0] >= 400.0);
    // A line that misses the plot is not extended.
    assert_eq!(
        extend([-50.0, -50.0], [-40.0, -60.0], true, true, r).0,
        [-50.0, -50.0]
    );
}

#[test]
fn text_has_the_box_its_alignment_gives_it() {
    use nxt_protocol::{Align, Baseline};
    let mut g = Geometry::new();
    g.text(
        [100.0, 50.0],
        "abc",
        30.0,
        0xFF,
        12.0,
        Align::Right,
        Baseline::Middle,
    );
    let Piece::Text { bounds, .. } = &g.pieces[0] else {
        panic!()
    };
    assert_eq!(
        (bounds.x0, bounds.x1, bounds.y0, bounds.y1),
        (70.0, 100.0, 44.0, 56.0)
    );
    assert!(g.hit(0..1, [80.0, 50.0], 4.0));
    assert!(!g.hit(0..1, [110.0, 50.0], 4.0));
    // Empty text and transparent text add nothing.
    g.text([0.0, 0.0], "", 0.0, 0xFF, 12.0, Align::Left, Baseline::Top);
    g.text(
        [0.0, 0.0],
        "x",
        7.0,
        0xFFFF_FF00,
        12.0,
        Align::Left,
        Baseline::Top,
    );
    assert_eq!(g.pieces.len(), 1);
}

#[test]
fn a_path_with_nothing_visible_is_dropped() {
    let mut g = Geometry::new();
    g.segment([0.0, 0.0], [1.0, 1.0], Stroke::NONE);
    assert!(g.pieces.is_empty() && g.points.is_empty() && g.verbs.is_empty());
}

#[test]
fn a_fill_hits_inside_whichever_way_it_is_wound() {
    for points in [
        [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
        [[0.0, 0.0], [0.0, 100.0], [100.0, 100.0], [100.0, 0.0]],
    ] {
        let mut g = Geometry::new();
        g.polyline(&points, true, 0x0000_00FF, Stroke::solid(0xFF, 1.0));
        assert!(g.hit(0..1, [50.0, 50.0], 1.0), "{points:?}");
        assert!(!g.hit(0..1, [150.0, 50.0], 1.0), "{points:?}");
    }
}

#[test]
fn the_box_of_a_stroke_holds_half_its_width() {
    let mut g = Geometry::new();
    g.polyline(
        &[[10.0, 10.0], [50.0, 10.0]],
        false,
        0,
        Stroke::solid(0xFF, 6.0),
    );
    let piece = g.pieces[0].clone();
    let b = g.piece_bounds(&piece);
    assert_eq!((b.x0, b.y0, b.x1, b.y1), (7.0, 7.0, 53.0, 13.0));
}
