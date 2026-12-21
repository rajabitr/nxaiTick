//! Channels and compressions: pairs of an upper and a lower line.

use crate::lines::{alive, broken, make, recency, span_factor, touches as touch_stats, Fit};
use crate::pivots::{Pivots, P};
use crate::series::{Series, Win};
use crate::{Candidate, Found, Geo, Kind, Point, CHANNEL, COMPRESSION};

/// The two lines' widths at the start and end of a channel differ by at most this share.
const PARALLEL: f64 = 0.25;
/// A compression's width at its end is at most this share of the width at its start.
const CONVERGE: f64 = 0.65;
/// A line is flat when it moves less than this share of the compression's opening width.
const FLAT: f64 = 0.15;
/// Shortest share of the union span the two lines must share.
const OVERLAP: f64 = 0.6;
/// Fewest bars closing between the lines.
const INSIDE: f64 = 0.9;
/// Narrowest channel, in units.
const MIN_CHANNEL_WIDTH: f64 = 3.0;
/// Narrowest opening of a compression, in units.
const MIN_COMPRESSION_WIDTH: f64 = 4.0;

/// Channels and compressions of window `win`. Each upper fit is paired with each lower fit:
/// near parallel lines make a channel, converging ones with the apex ahead a compression.
/// Each fit also makes a channel with the parallel line through the farthest pivot of the
/// other side within its stretch, as a trader draws one.
pub(crate) fn candidates(
    s: &Series,
    win: &Win,
    piv: &Pivots,
    upper: &[Fit],
    lower: &[Fit],
    kinds: u32,
) -> Vec<Found> {
    let mut out = Vec::new();
    for r in upper {
        for q in lower {
            if r.touches.len() + q.touches.len() < s.params.min_shape_touches {
                continue;
            }
            if overlaps(r, q) {
                pair(s, win, piv, r, q, kinds, &mut out);
                continue;
            }
            // A line may reach back (or ahead) to a pivot outside the other line's stretch by
            // chance. Cut it to that stretch, plus a quarter of it on each side, and refit.
            let cut_r = trim(s, win, &piv.highs, true, r, q);
            let cut_q = trim(s, win, &piv.lows, false, q, r);
            if let Some(r2) = cut_r.as_ref().filter(|r2| overlaps(r2, q)) {
                pair(s, win, piv, r2, q, kinds, &mut out);
            } else if let Some(q2) = cut_q.as_ref().filter(|q2| overlaps(r, q2)) {
                pair(s, win, piv, r, q2, kinds, &mut out);
            }
        }
    }
    if kinds & CHANNEL != 0 {
        for (fits, upper) in [(upper, true), (lower, false)] {
            for f in fits {
                out.extend(parallel(s, win, piv, f, upper));
            }
        }
    }
    out
}

/// The channel made by fit `f` and the parallel line through the farthest pivot of the other
/// side between its first and last touch.
fn parallel(s: &Series, win: &Win, piv: &Pivots, f: &Fit, upper: bool) -> Option<Found> {
    if f.last - f.first < 4 * win.w {
        return None;
    }
    let other = if upper { &piv.lows } else { &piv.highs };
    let inside: Vec<usize> = (0..other.len())
        .filter(|&k| other[k].x >= f.first && other[k].x <= f.last)
        .collect();
    // Offset of each pivot of the other side from the line; the farthest sets the edge.
    let off = |k: usize| other[k].y - f.at(other[k].x as f64);
    let edge = if upper {
        inside.iter().map(|&k| off(k)).fold(f64::MAX, f64::min)
    } else {
        inside.iter().map(|&k| off(k)).fold(f64::MIN, f64::max)
    };
    let set: Vec<usize> = inside
        .into_iter()
        .filter(|&k| (off(k) - edge).abs() <= 2.0 * other[k].tol)
        .collect();
    if set.len() < 2 || f.touches.len() + set.len() < s.params.min_shape_touches {
        return None;
    }
    let (us, ue) = (f.first, f.last);
    if upper {
        channel(s, win, piv, &f.touches, &set, us, ue)
    } else {
        channel(s, win, piv, &set, &f.touches, us, ue)
    }
}

/// Whether the two lines share at least [`OVERLAP`] of the stretch they cover together.
fn overlaps(r: &Fit, q: &Fit) -> bool {
    let (us, ue) = (r.first.min(q.first), r.last.max(q.last));
    let (os, oe) = (r.first.max(q.first), r.last.min(q.last));
    oe > os && (oe - os) as f64 >= OVERLAP * (ue - us) as f64
}

/// `f` refitted through its touches within `other`'s stretch widened by a quarter on each
/// side, when at least two remain and some were dropped.
fn trim(s: &Series, win: &Win, piv: &[P], upper: bool, f: &Fit, other: &Fit) -> Option<Fit> {
    let margin = (other.last - other.first) / 4;
    let (lo, hi) = (other.first.saturating_sub(margin), other.last + margin);
    let kept: Vec<usize> = f
        .touches
        .iter()
        .copied()
        .filter(|&k| piv[k].x >= lo && piv[k].x <= hi)
        .collect();
    (kept.len() >= 2 && kept.len() < f.touches.len()).then(|| make(s, win, piv, upper, kept))
}

/// Classifies an upper and a lower line that overlap enough.
fn pair(s: &Series, win: &Win, piv: &Pivots, r: &Fit, q: &Fit, kinds: u32, out: &mut Vec<Found>) {
    let us = r.first.min(q.first);
    let ue = r.last.max(q.last);
    if ue - us < 4 * win.w {
        return;
    }
    let w0 = r.at(us as f64) - q.at(us as f64);
    let w1 = r.at(ue as f64) - q.at(ue as f64);
    if w0 <= 0.0 || w1 <= 0.0 {
        return;
    }
    let ratio = w0.min(w1) / w0.max(w1);
    let found = if kinds & CHANNEL != 0 && ratio >= 1.0 - PARALLEL {
        channel(s, win, piv, &r.touches, &q.touches, us, ue)
    } else if kinds & COMPRESSION != 0 && w1 <= CONVERGE * w0 {
        compression(s, win, piv, r, q, us, ue, w0, w1)
    } else {
        None
    };
    out.extend(found);
}

/// Share of bars `us..=ue` whose close is not through either line, or `None` when a close is
/// through one by `decisive` units or a high or low by `pierce` units: price that broke out
/// of the shape that far is not inside it.
fn contained(
    s: &Series,
    win: &Win,
    up: (f64, f64),
    lo: (f64, f64),
    us: usize,
    ue: usize,
) -> Option<f64> {
    let p = s.params;
    let mut out = 0;
    for x in us..=ue {
        let (u, l) = (up.0 * x as f64 + up.1, lo.0 * x as f64 + lo.1);
        let close = (s.cl[x] - u).max(l - s.cl[x]) / win.unit;
        let wick = (s.hi[x] - u).max(l - s.lo[x]) / win.unit;
        if close > p.decisive || wick > p.pierce {
            return None;
        }
        if close > p.break_margin {
            out += 1;
        }
    }
    Some(1.0 - out as f64 / (ue - us + 1) as f64)
}

/// Score factor for the narrowing of bars over `us..=ue`; see [`compression`].
fn contraction(s: &Series, us: usize, ue: usize) -> f64 {
    let q = ((ue - us) / 4).max(1);
    let mean = |a: usize, b: usize| s.tr[a..b].iter().sum::<f64>() / (b - a) as f64;
    let ratio = mean(ue + 1 - q, ue + 1) / mean(us, us + q);
    let c = ((1.1 - ratio) / 0.5).clamp(0.0, 1.0);
    0.75 + 0.35 * c
}

/// Pivots of `piv` between bars `us` and `ue` that poke through `y = m·x + c` (above it for
/// highs, below for lows) by more than twice their touch tolerance.
fn pokes(piv: &[P], upper: bool, m: f64, c: f64, us: usize, ue: usize) -> usize {
    piv.iter()
        .filter(|p| p.x >= us && p.x <= ue)
        .filter(|p| {
            let line = m * p.x as f64 + c;
            let beyond = if upper { p.y - line } else { line - p.y };
            beyond > 2.0 * p.tol
        })
        .count()
}

/// The score factor for `n` pivots poking through a shape's lines: one false break is
/// allowed and costs a fifth of the score; more end the shape.
fn poke_factor(n: usize) -> Option<f64> {
    (n <= 1).then_some(1.0 - 0.2 * n as f64)
}

/// Bars `a..=b` whose close is through either line.
fn outside(s: &Series, win: &Win, up: (f64, f64), lo: (f64, f64), a: usize, b: usize) -> usize {
    (a..=b.min(s.len - 1))
        .filter(|&x| broken(s, win, true, up.0, up.1, x) || broken(s, win, false, lo.0, lo.1, x))
        .count()
}

/// Pivots of `piv` with `us <= x <= ue` within touch tolerance of `y = m·x + c`, and their
/// root mean square distance in tolerances.
fn touches(piv: &[P], m: f64, c: f64, us: usize, ue: usize) -> (Vec<usize>, f64) {
    let mut xs = Vec::new();
    let mut sq = 0.0;
    for p in piv.iter().filter(|p| p.x >= us && p.x <= ue) {
        let r = (p.y - (m * p.x as f64 + c)) / p.tol;
        if r.abs() <= 1.0 {
            xs.push(p.x);
            sq += r * r;
        }
    }
    let rms = if xs.is_empty() {
        0.0
    } else {
        libm::sqrt(sq / xs.len() as f64)
    };
    (xs, rms)
}

fn sorted_union(a: &[usize], b: &[usize], from: usize) -> Vec<usize> {
    let mut v: Vec<usize> = a.iter().chain(b).map(|&x| from + x).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Common factors of the channel and compression scores.
struct Common {
    touches: f64,
    spread: f64,
    inside: f64,
    span: f64,
    balance: f64,
    fit: f64,
    cover: f64,
}

#[allow(clippy::too_many_arguments)]
fn common(
    s: &Series,
    win: &Win,
    tu: &[usize],
    tl: &[usize],
    inside: f64,
    ulen: usize,
    rms: f64,
    channel: bool,
) -> Common {
    let (nu, nl) = (tu.len(), tl.len());
    let mut all: Vec<usize> = tu.iter().chain(tl).copied().collect();
    all.sort_unstable();
    let counted = touch_stats(tu).count + touch_stats(tl).count;
    // Each line must be touched along the pattern, not only at one end: the stretch from its
    // first to its last touch, as a share of the pattern, for the line with the shorter one.
    // Full credit from 60%, none below 20%.
    let reach = |t: &[usize]| (t[t.len() - 1] - t[0]) as f64 / ulen.max(1) as f64;
    let cover = ((reach(tu).min(reach(tl)) - 0.2) / 0.4).clamp(0.0, 1.0);
    // Price should go from one line to the other and back: the side changes along the touches
    // in time order (a touch of both lines at one bar counts as neither).
    let mut sides: Vec<(usize, bool)> = tu.iter().map(|&x| (x, true)).collect();
    sides.extend(tl.iter().map(|&x| (x, false)));
    sides.sort_unstable();
    let changes = sides
        .windows(2)
        .filter(|w| w[0].1 != w[1].1 && w[0].0 != w[1].0)
        .count();
    let swings = match changes {
        0 | 1 => 0.6,
        2 => 0.9,
        _ => 1.0,
    };
    // A channel needs fewer touches than a compression to be clear, and 3 on one edge and 2
    // on the other is as good as even.
    let (rate, even) = if channel { (0.8, 0.6) } else { (0.6, 1.0) };
    Common {
        touches: 1.0 - libm::exp(-rate * (counted - 2.0)),
        spread: touch_stats(&all).spread,
        inside: ((inside - 0.85) / 0.15).clamp(0.0, 1.0),
        span: span_factor(s, win, ulen),
        balance: libm::pow((nu.min(nl) as f64 / nu.max(nl) as f64 / even).min(1.0), 0.3),
        fit: (1.0 - 0.3 * rms).max(0.0),
        cover: cover * swings,
    }
}

/// A channel through the pivot highs `hs` and lows `ls` over bars `us..=ue`: both edges
/// refitted with one shared slope (least squares over both touch sets, each around its own
/// mean), then checked for touches on each edge, width and bars inside.
///
/// Score: pokes (see [`poke_factor`]) × touches `1 − e^(−0.8·(n−2))` with `n` counted as for a
/// trend line × spread of all touches × cover (each edge touched along at least 60% of the
/// channel, and price crossing from edge to edge) × inside `(share − 0.85)/0.15` × span (see
/// [`span_factor`]) × balance `min(1, (fewer/more touches)/0.6)^0.3` × fit `1 − 0.3·rms` ×
/// recency (see [`recency`]) × life after the end `0.75 + 0.25·e^(−closes outside / 6)`: a
/// channel price has left still shows where it ran.
fn channel(
    s: &Series,
    win: &Win,
    piv: &Pivots,
    hs: &[usize],
    ls: &[usize],
    us: usize,
    ue: usize,
) -> Option<Found> {
    let stats = |p: &[P], set: &[usize]| {
        let n = set.len() as f64;
        let mx = set.iter().map(|&k| p[k].x as f64).sum::<f64>() / n;
        let my = set.iter().map(|&k| p[k].y).sum::<f64>() / n;
        let (mut sxx, mut sxy) = (0.0, 0.0);
        for &k in set {
            let dx = p[k].x as f64 - mx;
            sxx += dx * dx;
            sxy += dx * (p[k].y - my);
        }
        (mx, my, sxx, sxy)
    };
    let (rx, ry, rxx, rxy) = stats(&piv.highs, hs);
    let (qx, qy, qxx, qxy) = stats(&piv.lows, ls);
    let m = if rxx + qxx > 0.0 {
        (rxy + qxy) / (rxx + qxx)
    } else {
        0.0
    };
    let (cu, cl) = (ry - m * rx, qy - m * qx);
    let width = cu - cl;
    if width < MIN_CHANNEL_WIDTH * win.unit {
        return None;
    }
    let (tu, ru) = touches(&piv.highs, m, cu, us, ue);
    let (tl, rl) = touches(&piv.lows, m, cl, us, ue);
    let (nu, nl) = (tu.len(), tl.len());
    if nu < 2 || nl < 2 || nu + nl < s.params.min_shape_touches {
        return None;
    }
    let share = contained(s, win, (m, cu), (m, cl), us, ue)?;
    let poked = poke_factor(
        pokes(&piv.highs, true, m, cu, us, ue) + pokes(&piv.lows, false, m, cl, us, ue),
    )?;
    if share < INSIDE {
        return None;
    }
    let ulen = ue - us;
    let rms = (ru * nu as f64 + rl * nl as f64) / (nu + nl) as f64;
    let k = common(s, win, &tu, &tl, share, ulen, rms, true);
    let after = outside(s, win, (m, cu), (m, cl), ue + 1, s.len - 1);
    let score = poked
        * k.touches
        * k.spread
        * k.cover
        * k.inside
        * k.span
        * k.balance
        * k.fit
        * recency(s, ue)
        * (0.75 + 0.25 * alive(after, 6.0));
    let rise = m * ulen as f64;
    let label = if rise.abs() < 0.25 * width {
        "horizontal channel"
    } else if rise > 0.0 {
        "ascending channel"
    } else {
        "descending channel"
    };
    let at = |c: f64, x: usize| m * x as f64 + c;
    let (a, b) = (s.point(us, at(cu, us)), s.point(ue, at(cu, ue)));
    let (c0, c1) = (s.point(us, at(cl, us)), s.point(ue, at(cl, ue)));
    Some(Found {
        cand: Candidate {
            kind: Kind::Channel,
            label,
            tool: Kind::Channel.tool(),
            anchors: vec![a, b, c0],
            lines: vec![[a, b], [c0, c1]],
            score,
            pivots: sorted_union(&tu, &tl, s.from),
            log_scale: s.log,
        },
        geo: Geo::Lines(vec![
            [us as f64, at(cu, us), ue as f64, at(cu, ue)],
            [us as f64, at(cl, us), ue as f64, at(cl, ue)],
        ]),
    })
}

/// A compression: the two independent fits, converging, with the apex after the last bar of
/// the range by at most twice the pattern's length. Classified by the lines' rises over the
/// pattern relative to its opening width: flat below 0.15 (or below a quarter of the other
/// line's when the two lean opposite ways).
///
/// Score: pokes, touches `1 − e^(−0.6·(n−2))`, spread, cover, inside, span, balance
/// `(fewer/more touches)^0.3` and fit as for a channel × convergence
/// `min(1, (1 − end/start width)/0.5)` × apex `min(1, 1.5 − distance/2·len)` (distance
/// past the range's last bar, in pattern lengths) × recency × life after the end
/// `0.6 + 0.4·e^(−closes outside / 6)` × volatility contraction `0.75 + 0.35·c`, where `c` is
/// `(1.1 − ratio)/0.5` clamped to `0..=1` and `ratio` the mean true range over the pattern's
/// last quarter divided by the mean over its first quarter. Bars narrow inside a real
/// compression, which gains up to a tenth; two lines that only happen to converge keep their
/// bar sizes and lose up to a quarter of the score. The score is capped at 1.
#[allow(clippy::too_many_arguments)]
fn compression(
    s: &Series,
    win: &Win,
    piv: &Pivots,
    r: &Fit,
    q: &Fit,
    us: usize,
    ue: usize,
    w0: f64,
    w1: f64,
) -> Option<Found> {
    if w0 < MIN_COMPRESSION_WIDTH * win.unit {
        return None;
    }
    let ulen = (ue - us) as f64;
    let apex = (q.c - r.c) / (r.m - q.m);
    // The apex must lie after the last bar of the range, at most two pattern lengths away.
    let ahead = (apex - (s.len - 1) as f64) / ulen;
    if !(ahead > 0.0 && ahead <= 2.0) {
        return None;
    }
    let rr = r.m * ulen / w0;
    let rs = q.m * ulen / w0;
    let opposite = (rr < 0.0) != (rs < 0.0);
    let flat_r = rr.abs() <= FLAT || (opposite && rr.abs() < 0.25 * rs.abs());
    let flat_s = rs.abs() <= FLAT || (opposite && rs.abs() < 0.25 * rr.abs());
    let label = match (flat_r, flat_s) {
        (true, true) => return None,
        (true, false) if rs > 0.0 => "ascending triangle",
        (false, true) if rr < 0.0 => "descending triangle",
        (false, false) if rr < 0.0 && rs > 0.0 => "symmetrical triangle",
        (false, false) if rr > 0.0 && rs > 0.0 => "rising wedge",
        (false, false) if rr < 0.0 && rs < 0.0 => "falling wedge",
        _ => return None,
    };
    let share = contained(s, win, (r.m, r.c), (q.m, q.c), us, ue)?;
    let poked = poke_factor(
        pokes(&piv.highs, true, r.m, r.c, us, ue) + pokes(&piv.lows, false, q.m, q.c, us, ue),
    )?;
    if share < INSIDE {
        return None;
    }
    let (tu, ru) = touches(&piv.highs, r.m, r.c, us, ue);
    let (tl, rl) = touches(&piv.lows, q.m, q.c, us, ue);
    let (nu, nl) = (tu.len(), tl.len());
    if nu < 2 || nl < 2 || nu + nl < s.params.min_shape_touches {
        return None;
    }
    let rms = (ru * nu as f64 + rl * nl as f64) / (nu + nl) as f64;
    let k = common(s, win, &tu, &tl, share, ue - us, rms, false);
    let converge = ((1.0 - w1 / w0) / 0.5).min(1.0);
    let apex_f = (1.5 - ahead / 2.0).min(1.0);
    let after = outside(s, win, (r.m, r.c), (q.m, q.c), ue + 1, s.len - 1);
    let score = poked
        * k.touches
        * k.spread
        * k.cover
        * k.inside
        * k.span
        * k.balance
        * k.fit
        * converge
        * apex_f
        * recency(s, ue)
        * (0.6 + 0.4 * alive(after, 6.0))
        * contraction(s, us, ue);
    let score = score.min(1.0);

    let up = |x: usize| s.point(x, r.at(x as f64));
    let lo = |x: usize| s.point(x, q.at(x as f64));
    let (uf, ul) = (tu[0], tu[nu - 1]);
    let (lf, ll) = (tl[0], tl[nl - 1]);
    let anchors: Vec<Point> = if uf <= lf {
        vec![up(uf), lo(lf), up(ul), lo(ll)]
    } else {
        vec![lo(lf), up(uf), lo(ll), up(ul)]
    };
    Some(Found {
        cand: Candidate {
            kind: Kind::Compression,
            label,
            tool: Kind::Compression.tool(),
            anchors,
            lines: vec![[up(us), up(ue)], [lo(us), lo(ue)]],
            score,
            pivots: sorted_union(&tu, &tl, s.from),
            log_scale: s.log,
        },
        geo: Geo::Lines(vec![
            [us as f64, r.at(us as f64), ue as f64, r.at(ue as f64)],
            [us as f64, q.at(us as f64), ue as f64, q.at(ue as f64)],
        ]),
    })
}
