//! The logarithmic spiral, as cubic curves.

use super::{Geometry, P};

/// The golden ratio: the spiral grows by this factor every quarter turn.
pub const GOLDEN: f64 = 1.618_033_988_749_895;

/// How far, in quarter turns, one cubic curve of the spiral reaches: an eighth of a turn.
const STEP: f64 = 0.5;

/// Adds a golden logarithmic spiral around `center` to the open path: it passes through
/// `start`, grows by [`GOLDEN`] every quarter turn and turns counterclockwise on screen
/// (y grows downwards) as it grows. It begins `quarters_in` quarter turns before `start`
/// (inside, closer to the center) and ends `quarters_out` quarter turns after it. Each
/// curve covers an eighth of a turn, with controls taken from the spiral's derivative.
///
/// Nothing is added when `start` is the center, or when no turn is asked for.
pub fn spiral(g: &mut Geometry, center: P, start: P, quarters_in: u32, quarters_out: u32) {
    let (cx, cy) = (f64::from(center[0]), f64::from(center[1]));
    let (dx, dy) = (f64::from(start[0]) - cx, f64::from(start[1]) - cy);
    let r0 = libm::sqrt(dx * dx + dy * dy);
    let pieces = (quarters_in + quarters_out) * 2;
    if !(r0 > 1e-6 && r0.is_finite()) || pieces == 0 {
        return;
    }
    let angle0 = libm::atan2(dy, dx);
    let ln_golden = libm::log(GOLDEN);
    let quarter = core::f64::consts::FRAC_PI_2;
    // The point at `s` quarter turns from `start`, and its derivative by `s`. Counterclockwise
    // on screen is a falling angle when y grows downwards.
    let at = |s: f64| {
        let r = r0 * libm::exp(ln_golden * s);
        let a = angle0 - quarter * s;
        let (sin, cos) = (libm::sin(a), libm::cos(a));
        let point = [cx + r * cos, cy + r * sin];
        let slope = [
            r * (ln_golden * cos + quarter * sin),
            r * (ln_golden * sin - quarter * cos),
        ];
        (point, slope)
    };
    let pt = |p: [f64; 2]| [p[0] as f32, p[1] as f32];
    let mut s = -f64::from(quarters_in);
    let (mut from, mut from_slope) = at(s);
    g.move_to(pt(from));
    for _ in 0..pieces {
        s += STEP;
        let (to, to_slope) = at(s);
        let k = STEP / 3.0;
        g.cubic_to(
            pt([from[0] + k * from_slope[0], from[1] + k * from_slope[1]]),
            pt([to[0] - k * to_slope[0], to[1] - k * to_slope[1]]),
            pt(to),
        );
        (from, from_slope) = (to, to_slope);
    }
}
