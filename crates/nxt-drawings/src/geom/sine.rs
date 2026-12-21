//! The sine wave, as cubic curves.

use super::{Geometry, P};

/// The most cubic pieces one wave gets.
const MAX_PIECES: u32 = 4000;

/// Adds a sine wave from `x0` to `x1` to the open path, as cubic curves of at most a
/// quarter period each. `crest` is a top or bottom of the wave and `trough` the next
/// opposite one, half a period away: the wave is centred between their heights, has the
/// amplitude of half their distance and the period of twice their distance in x. It
/// continues on both sides of the two points. The path starts with a move to `x0`.
///
/// A half period under 1.5 px is too fine to draw as a curve: the wave is then its centre
/// line. The controls of every piece come from the wave's slope at its two ends.
pub fn sine(g: &mut Geometry, crest: P, trough: P, x0: f32, x1: f32) {
    if !(x0.is_finite() && x1.is_finite() && x1 > x0) {
        return;
    }
    let (ax, ay) = (f64::from(crest[0]), f64::from(crest[1]));
    let mid = (ay + f64::from(trough[1])) / 2.0;
    let amp = ay - mid;
    let half = (f64::from(trough[0]) - ax).abs();
    if !(mid.is_finite() && amp.is_finite() && half.is_finite() && ax.is_finite()) {
        return;
    }
    if half < 1.5 {
        g.move_to([x0, mid as f32]);
        g.line_to([x1, mid as f32]);
        return;
    }
    let w = core::f64::consts::PI / half;
    let y = |x: f64| mid + amp * libm::cos(w * (x - ax));
    let slope = |x: f64| -amp * w * libm::sin(w * (x - ax));
    let quarter = half / 2.0;
    let mut k = libm::floor((f64::from(x0) - ax) / quarter);
    let mut u = f64::from(x0);
    let end = f64::from(x1);
    g.move_to([x0, y(u) as f32]);
    for _ in 0..MAX_PIECES {
        if u >= end {
            break;
        }
        k += 1.0;
        let v = (ax + k * quarter).min(end);
        if v <= u {
            continue;
        }
        let d = (v - u) / 3.0;
        g.cubic_to(
            [(u + d) as f32, (y(u) + slope(u) * d) as f32],
            [(v - d) as f32, (y(v) - slope(v) * d) as f32],
            [v as f32, y(v) as f32],
        );
        u = v;
    }
}
