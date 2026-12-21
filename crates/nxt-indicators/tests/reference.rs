//! Reference vectors: every indicator against a naive recomputation written here from its
//! definition, on the fixed series (gaps, a flat stretch, a spike and prices near 1e-7).
//!
//! Window indicators recompute their whole window at every bar with plain sums. Recursive
//! indicators (EMA, Wilder's averages, SuperTrend, Parabolic SAR) run their textbook
//! recursion in its textbook form, which is the full recomputation of a recursive
//! definition. Nothing here uses the crate's pieces.
//!
//! Agreement: `|a − b| ≤ 1e-9 · max(|a|, |b|, scale)`, where the scale is the bar's close
//! for outputs in price units, 100 for oscillators bounded by ±100, and the running total of
//! volume for OBV. Both `NaN` counts as agreement; one `NaN` does not.

mod common;

use common::{cases, fixed_series, make, run};
use nxt_core::DateTime;
use nxt_indicators::{check, Bar, Registry};

const NAN: f64 = f64::NAN;
const TOLERANCE: f64 = 1e-9;

type Rows = Vec<Vec<f64>>;

fn source(b: &Bar, s: f64) -> f64 {
    match s as u32 {
        0 => b.close,
        1 => b.open,
        2 => b.high,
        3 => b.low,
        4 => (b.high + b.low) / 2.0,
        5 => (b.high + b.low + b.close) / 3.0,
        6 => (b.open + b.high + b.low + b.close) / 4.0,
        7 => (b.high + b.low + 2.0 * b.close) / 4.0,
        _ => unreachable!(),
    }
}

fn series(bars: &[Bar], s: f64) -> Vec<f64> {
    bars.iter().map(|b| source(b, s)).collect()
}

/// The window of `n` values ending at `t`, if there are enough.
fn window<T>(xs: &[T], t: usize, n: usize) -> Option<&[T]> {
    (t + 1 >= n).then(|| &xs[t + 1 - n..=t])
}

fn sma(xs: &[f64], n: usize) -> Vec<f64> {
    (0..xs.len())
        .map(|t| match window(xs, t, n) {
            Some(w) if !w.iter().any(|x| x.is_nan()) => w.iter().sum::<f64>() / n as f64,
            _ => NAN,
        })
        .collect()
}

/// `e = α·x + (1 − α)·e`, seeded with the mean of the first `n` values or the first value.
/// Leading `NaN` values are skipped.
fn ema(xs: &[f64], alpha: f64, n: usize, seed_first: bool) -> Vec<f64> {
    let mut e = NAN;
    let mut seen = 0;
    let mut sum = 0.0;
    xs.iter()
        .map(|&x| {
            if !x.is_nan() {
                seen += 1;
                if !e.is_nan() {
                    e = alpha * x + (1.0 - alpha) * e;
                } else if seed_first {
                    e = x;
                } else {
                    sum += x;
                    if seen == n {
                        e = sum / n as f64;
                    }
                }
            }
            e
        })
        .collect()
}

/// Wilder's smoothing: the mean of the first `n` values, then `(e·(n − 1) + x)/n`.
fn wilder(xs: &[f64], n: usize) -> Vec<f64> {
    let mut e = NAN;
    let mut seen = 0;
    let mut sum = 0.0;
    xs.iter()
        .map(|&x| {
            if !x.is_nan() {
                seen += 1;
                if !e.is_nan() {
                    e = (e * (n as f64 - 1.0) + x) / n as f64;
                } else {
                    sum += x;
                    if seen == n {
                        e = sum / n as f64;
                    }
                }
            }
            e
        })
        .collect()
}

fn smooth(xs: &[f64], n: usize, kind: f64) -> Vec<f64> {
    match kind as u32 {
        0 => wilder(xs, n),
        1 => sma(xs, n),
        _ => ema(xs, 2.0 / (n as f64 + 1.0), n, false),
    }
}

fn true_ranges(bars: &[Bar]) -> Vec<f64> {
    (0..bars.len())
        .map(|t| {
            let b = &bars[t];
            if t == 0 {
                return b.high - b.low;
            }
            let pc = bars[t - 1].close;
            let a = b.high - b.low;
            let c = (b.high - pc).abs();
            let d = (b.low - pc).abs();
            if a >= c && a >= d {
                a
            } else if c >= d {
                c
            } else {
                d
            }
        })
        .collect()
}

fn highest(bars: &[Bar], t: usize, n: usize) -> f64 {
    window(bars, t, n).map_or(NAN, |w| {
        w.iter().map(|b| b.high).fold(f64::NEG_INFINITY, f64::max)
    })
}

fn lowest(bars: &[Bar], t: usize, n: usize) -> f64 {
    window(bars, t, n).map_or(NAN, |w| {
        w.iter().map(|b| b.low).fold(f64::INFINITY, f64::min)
    })
}

fn columns(cols: &[Vec<f64>]) -> Rows {
    (0..cols[0].len())
        .map(|t| cols.iter().map(|c| c[t]).collect())
        .collect()
}

/// The period number of a time, written independently of the crate: days since the epoch,
/// weeks counted from Monday 1970-01-05, months as `year·12 + month`.
fn period(time: i64, anchor: u32) -> i64 {
    let day = time.div_euclid(86_400_000);
    match anchor {
        0 => 0,
        1 => day,
        2 => (day - 4).div_euclid(7),
        _ => {
            let d = DateTime::from_unix_ms(time);
            d.year * 12 + i64::from(d.month)
        }
    }
}

/// The first index of the period that contains bar `t`.
fn period_start(bars: &[Bar], t: usize, anchor: u32) -> usize {
    let p = period(bars[t].time, anchor);
    let mut s = t;
    while s > 0 && period(bars[s - 1].time, anchor) == p {
        s -= 1;
    }
    s
}

fn reference(kind: u32, p: &[f64], bars: &[Bar]) -> Rows {
    let n = |i: usize| p[i] as usize;
    let close: Vec<f64> = bars.iter().map(|b| b.close).collect();
    match kind {
        // SMA
        1 => columns(&[sma(&series(bars, p[1]), n(0))]),
        // EMA
        2 => columns(&[ema(
            &series(bars, p[1]),
            2.0 / (p[0] + 1.0),
            n(0),
            p[2] == 1.0,
        )]),
        // WMA
        3 => {
            let xs = series(bars, p[1]);
            let len = n(0);
            let den = (len * (len + 1) / 2) as f64;
            columns(&[(0..bars.len())
                .map(|t| {
                    window(&xs, t, len).map_or(NAN, |w| {
                        w.iter()
                            .enumerate()
                            .map(|(j, x)| (j + 1) as f64 * x)
                            .sum::<f64>()
                            / den
                    })
                })
                .collect()])
        }
        // VWAP
        4 => columns(&[(0..bars.len())
            .map(|t| {
                let s = period_start(bars, t, p[0] as u32);
                let pv: f64 = bars[s..=t].iter().map(|b| source(b, p[1]) * b.volume).sum();
                let v: f64 = bars[s..=t].iter().map(|b| b.volume).sum();
                if v > 0.0 {
                    pv / v
                } else {
                    NAN
                }
            })
            .collect()]),
        // Bollinger
        5 => {
            let xs = series(bars, p[2]);
            let len = n(0);
            (0..bars.len())
                .map(|t| match window(&xs, t, len) {
                    None => vec![NAN; 3],
                    Some(w) => {
                        let mean = w.iter().sum::<f64>() / len as f64;
                        let ss: f64 = w.iter().map(|x| (x - mean) * (x - mean)).sum();
                        let sd = libm::sqrt(ss / (len as f64 - p[3]));
                        vec![mean, mean + p[1] * sd, mean - p[1] * sd]
                    }
                })
                .collect()
        }
        // Ichimoku
        6 => (0..bars.len())
            .map(|t| {
                let mid = |len: usize| (highest(bars, t, len) + lowest(bars, t, len)) / 2.0;
                let (conv, base) = (mid(n(0)), mid(n(1)));
                vec![conv, base, (conv + base) / 2.0, mid(n(2)), bars[t].close]
            })
            .collect(),
        // SuperTrend
        7 => {
            let atr = smooth(&true_ranges(bars), n(0), p[2]);
            let (mut fu, mut fl, mut up) = (NAN, NAN, false);
            (0..bars.len())
                .map(|t| {
                    if atr[t].is_nan() {
                        return vec![NAN, NAN];
                    }
                    let b = &bars[t];
                    let hl2 = (b.high + b.low) / 2.0;
                    let (bu, bl) = (hl2 + p[1] * atr[t], hl2 - p[1] * atr[t]);
                    if fu.is_nan() {
                        fu = bu;
                        fl = bl;
                        up = false;
                    } else {
                        let pc = bars[t - 1].close;
                        let nfu = if bu < fu || pc > fu { bu } else { fu };
                        let nfl = if bl > fl || pc < fl { bl } else { fl };
                        up = if up { b.close >= nfl } else { b.close > nfu };
                        fu = nfu;
                        fl = nfl;
                    }
                    if up {
                        vec![fl, NAN]
                    } else {
                        vec![NAN, fu]
                    }
                })
                .collect()
        }
        // Parabolic SAR
        8 => {
            let (start, inc, max) = (p[0], p[1], p[2]);
            let (mut up, mut sar, mut ep, mut af) = (false, NAN, NAN, 0.0);
            (0..bars.len())
                .map(|t| {
                    let b = &bars[t];
                    if t == 0 {
                        return vec![NAN];
                    }
                    let a = &bars[t - 1];
                    if t == 1 {
                        up = b.close > a.close;
                        sar = if up {
                            a.low.min(b.low)
                        } else {
                            a.high.max(b.high)
                        };
                        ep = if up {
                            a.high.max(b.high)
                        } else {
                            a.low.min(b.low)
                        };
                        af = start;
                        return vec![sar];
                    }
                    let a2 = &bars[t - 2];
                    let mut next = sar + af * (ep - sar);
                    if up {
                        next = next.min(a.low).min(a2.low);
                        if b.low < next {
                            up = false;
                            next = ep.max(b.high);
                            ep = b.low;
                            af = start;
                        } else if b.high > ep {
                            ep = b.high;
                            af = (af + inc).min(max);
                        }
                    } else {
                        next = next.max(a.high).max(a2.high);
                        if b.high > next {
                            up = true;
                            next = ep.min(b.low);
                            ep = b.high;
                            af = start;
                        } else if b.low < ep {
                            ep = b.low;
                            af = (af + inc).min(max);
                        }
                    }
                    sar = next;
                    vec![sar]
                })
                .collect()
        }
        // Donchian
        9 => (0..bars.len())
            .map(|t| {
                let (h, l) = (highest(bars, t, n(0)), lowest(bars, t, n(0)));
                vec![(h + l) / 2.0, h, l]
            })
            .collect(),
        // Keltner
        10 => {
            let mid = ema(&close, 2.0 / (p[0] + 1.0), n(0), false);
            let atr = smooth(&true_ranges(bars), n(2), p[3]);
            (0..bars.len())
                .map(|t| vec![mid[t], mid[t] + p[1] * atr[t], mid[t] - p[1] * atr[t]])
                .collect()
        }
        // Pivot points
        11 => {
            let anchor = p[1] as u32 + 1;
            (0..bars.len())
                .map(|t| {
                    let s = period_start(bars, t, anchor);
                    if s == 0 {
                        return vec![NAN; 9];
                    }
                    let ps = period_start(bars, s - 1, anchor);
                    let prev = &bars[ps..s];
                    let h = prev
                        .iter()
                        .map(|b| b.high)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let l = prev.iter().map(|b| b.low).fold(f64::INFINITY, f64::min);
                    let c = prev[prev.len() - 1].close;
                    pivot_levels(p[0] as u32, h, l, c)
                })
                .collect()
        }
        // Volume profile
        12 => (0..bars.len())
            .map(|t| {
                let s = period_start(bars, t, p[2] as u32);
                profile(&bars[s..=t], n(0), p[1] / 100.0)
            })
            .collect(),
        // Volume
        13 => {
            let v: Vec<f64> = bars.iter().map(|b| b.volume).collect();
            columns(&[v.clone(), sma(&v, n(0))])
        }
        // RSI
        14 => {
            let xs = series(bars, p[1]);
            let mut gains = vec![NAN; xs.len()];
            let mut losses = vec![NAN; xs.len()];
            for t in 1..xs.len() {
                let d = xs[t] - xs[t - 1];
                gains[t] = if d > 0.0 { d } else { 0.0 };
                losses[t] = if d < 0.0 { -d } else { 0.0 };
            }
            let g = smooth(&gains, n(0), p[2]);
            let l = smooth(&losses, n(0), p[2]);
            let rsi: Vec<f64> = (0..xs.len())
                .map(|t| {
                    if g[t].is_nan() {
                        NAN
                    } else if l[t] == 0.0 {
                        if g[t] == 0.0 {
                            50.0
                        } else {
                            100.0
                        }
                    } else {
                        100.0 - 100.0 / (1.0 + g[t] / l[t])
                    }
                })
                .collect();
            // The optional moving average of the RSI; `NaN` while it is off.
            let ma = match p[3] as u32 {
                0 => vec![NAN; xs.len()],
                1 => sma(&rsi, n(4)),
                2 => ema(&rsi, 2.0 / (p[4] + 1.0), n(4), false),
                _ => wilder(&rsi, n(4)),
            };
            columns(&[rsi, ma])
        }
        // MACD
        15 => {
            let xs = series(bars, p[3]);
            let first = p[4] == 1.0;
            let fast = ema(&xs, 2.0 / (p[0] + 1.0), n(0), first);
            let slow = ema(&xs, 2.0 / (p[1] + 1.0), n(1), first);
            let macd: Vec<f64> = (0..xs.len()).map(|t| fast[t] - slow[t]).collect();
            let signal = ema(&macd, 2.0 / (p[2] + 1.0), n(2), first);
            (0..xs.len())
                .map(|t| vec![macd[t], signal[t], macd[t] - signal[t]])
                .collect()
        }
        // Stochastic
        16 => {
            let raw: Vec<f64> = (0..bars.len())
                .map(|t| {
                    let (h, l) = (highest(bars, t, n(0)), lowest(bars, t, n(0)));
                    if h.is_nan() {
                        NAN
                    } else if h == l {
                        50.0
                    } else {
                        (bars[t].close - l) / (h - l) * 100.0
                    }
                })
                .collect();
            let k = sma(&raw, n(1));
            let d = sma(&k, n(2));
            columns(&[k, d])
        }
        // ATR
        17 => columns(&[smooth(&true_ranges(bars), n(0), p[1])]),
        // ADX, with Wilder's running sums rather than averages
        18 => adx(bars, n(0), n(1)),
        // CCI
        19 => {
            let tp = series(bars, p[2]);
            let len = n(0);
            columns(&[(0..bars.len())
                .map(|t| {
                    window(&tp, t, len).map_or(NAN, |w| {
                        // The mean as the first value plus the mean offset, so a flat window
                        // has its value as the mean exactly and a mean deviation of 0. (A
                        // plain sum can be one rounding off, and CCI divides by the
                        // difference.)
                        let mean = w[0] + w.iter().map(|x| x - w[0]).sum::<f64>() / len as f64;
                        let md = w.iter().map(|x| (x - mean).abs()).sum::<f64>() / len as f64;
                        if md == 0.0 {
                            0.0
                        } else {
                            (tp[t] - mean) / (p[1] * md)
                        }
                    })
                })
                .collect()])
        }
        // OBV
        20 => {
            let mut total = 0.0;
            columns(&[(0..bars.len())
                .map(|t| {
                    if t > 0 {
                        if bars[t].close > bars[t - 1].close {
                            total += bars[t].volume;
                        } else if bars[t].close < bars[t - 1].close {
                            total -= bars[t].volume;
                        }
                    }
                    total
                })
                .collect()])
        }
        // MFI
        21 => {
            let tp = series(bars, 5.0);
            let len = n(0);
            columns(&[(0..bars.len())
                .map(|t| {
                    if t < len {
                        return NAN;
                    }
                    let (mut pos, mut neg) = (0.0, 0.0);
                    for j in t + 1 - len..=t {
                        let flow = tp[j] * bars[j].volume;
                        if tp[j] > tp[j - 1] {
                            pos += flow;
                        } else if tp[j] < tp[j - 1] {
                            neg += flow;
                        }
                    }
                    if neg == 0.0 {
                        if pos == 0.0 {
                            50.0
                        } else {
                            100.0
                        }
                    } else {
                        100.0 - 100.0 / (1.0 + pos / neg)
                    }
                })
                .collect()])
        }
        // Williams %R
        22 => columns(&[(0..bars.len())
            .map(|t| {
                let (h, l) = (highest(bars, t, n(0)), lowest(bars, t, n(0)));
                if h.is_nan() {
                    NAN
                } else if h == l {
                    -50.0
                } else {
                    (h - bars[t].close) / (h - l) * -100.0
                }
            })
            .collect()]),
        // Stochastic RSI: Wilder's RSI, then the stochastic of it.
        23 => {
            let xs = series(bars, p[4]);
            let mut gains = vec![NAN; xs.len()];
            let mut losses = vec![NAN; xs.len()];
            for t in 1..xs.len() {
                let d = xs[t] - xs[t - 1];
                gains[t] = d.max(0.0);
                losses[t] = (-d).max(0.0);
            }
            let (g, l) = (wilder(&gains, n(2)), wilder(&losses, n(2)));
            let rsi: Vec<f64> = (0..xs.len())
                .map(|t| {
                    // 100·g/(g + l), the same number as 100 − 100/(1 + g/l) but without
                    // the cancellation that loses digits when the RSI is near 0.
                    if g[t].is_nan() {
                        NAN
                    } else if g[t] + l[t] == 0.0 {
                        50.0
                    } else {
                        100.0 * g[t] / (g[t] + l[t])
                    }
                })
                .collect();
            // The window is the last `stoch_length` RSI values, all of which must exist.
            let raw: Vec<f64> = (0..rsi.len())
                .map(|t| match window(&rsi, t, n(3)) {
                    Some(w) if !w.iter().any(|x| x.is_nan()) => {
                        let hi = w.iter().copied().fold(f64::MIN, f64::max);
                        let lo = w.iter().copied().fold(f64::MAX, f64::min);
                        if hi - lo <= 1e-9 {
                            50.0
                        } else {
                            (rsi[t] - lo) / (hi - lo) * 100.0
                        }
                    }
                    _ => NAN,
                })
                .collect();
            let k = sma(&raw, n(0));
            let d = sma(&k, n(1));
            columns(&[k, d])
        }
        _ => unreachable!("kind {kind}"),
    }
}

fn pivot_levels(kind: u32, h: f64, l: f64, c: f64) -> Vec<f64> {
    let r = h - l;
    match kind {
        // Classic and Woodie share R1..R3 and S1..S3 around their own pivot.
        0 | 3 => {
            let pp = if kind == 0 {
                (h + l + c) / 3.0
            } else {
                (h + l + c + c) / 4.0
            };
            vec![
                pp,
                pp + (pp - l),
                pp + r,
                h + 2.0 * (pp - l),
                NAN,
                pp - (h - pp),
                pp - r,
                l - 2.0 * (h - pp),
                NAN,
            ]
        }
        1 => {
            let pp = (h + l + c) / 3.0;
            vec![
                pp,
                pp + r * 0.382,
                pp + r * 0.618,
                pp + r,
                NAN,
                pp - r * 0.382,
                pp - r * 0.618,
                pp - r,
                NAN,
            ]
        }
        _ => {
            let pp = (h + l + c) / 3.0;
            let f = [12.0, 6.0, 4.0, 2.0];
            let mut v = vec![pp];
            v.extend(f.iter().map(|d| c + r * 1.1 / d));
            v.extend(f.iter().map(|d| c - r * 1.1 / d));
            v
        }
    }
}

/// Volume profile of `bars` with `rows` rows: `[poc, vah, val, NaN]`.
fn profile(bars: &[Bar], rows: usize, area: f64) -> Vec<f64> {
    let lo = bars.iter().map(|b| b.low).fold(f64::INFINITY, f64::min);
    let hi = bars
        .iter()
        .map(|b| b.high)
        .fold(f64::NEG_INFINITY, f64::max);
    let edge = |r: usize| {
        if r == rows {
            hi
        } else {
            lo + (hi - lo) * r as f64 / rows as f64
        }
    };
    let row_of = |x: f64| (((x - lo) / ((hi - lo) / rows as f64)) as usize).min(rows - 1);
    let mut vol = vec![0.0; rows];
    for b in bars {
        if b.volume == 0.0 {
            continue;
        }
        let (r0, r1) = if hi > lo {
            (row_of(b.low), row_of(b.high))
        } else {
            (0, 0)
        };
        if r0 == r1 || b.high <= b.low {
            vol[r0] += b.volume;
            continue;
        }
        for (r, v) in vol.iter_mut().enumerate().take(r1 + 1).skip(r0) {
            let overlap = b.high.min(edge(r + 1)) - b.low.max(edge(r));
            if overlap > 0.0 {
                *v += b.volume * overlap / (b.high - b.low);
            }
        }
    }
    let total: f64 = vol.iter().sum();
    if total <= 0.0 {
        return vec![NAN; 4];
    }
    let mut poc = 0;
    for r in 0..rows {
        if vol[r] > vol[poc] {
            poc = r;
        }
    }
    let (mut a, mut b, mut held) = (poc, poc, vol[poc]);
    while held < total * area && (a > 0 || b + 1 < rows) {
        let above = if b + 1 < rows { vol[b + 1] } else { -1.0 };
        let below = if a > 0 { vol[a - 1] } else { -1.0 };
        if above >= below {
            b += 1;
            held += above;
        } else {
            a -= 1;
            held += below;
        }
    }
    vec![(edge(poc) + edge(poc + 1)) / 2.0, edge(b + 1), edge(a), NAN]
}

fn adx(bars: &[Bar], n: usize, m: usize) -> Rows {
    let len = bars.len();
    let tr = true_ranges(bars);
    let mut out = vec![vec![NAN; 3]; len];
    let (mut trs, mut pds, mut mds) = (0.0, 0.0, 0.0);
    let mut dxs = Vec::new();
    let mut adx = NAN;
    for t in 1..len {
        let up = bars[t].high - bars[t - 1].high;
        let down = bars[t - 1].low - bars[t].low;
        let pdm = if up > down && up > 0.0 { up } else { 0.0 };
        let mdm = if down > up && down > 0.0 { down } else { 0.0 };
        if t <= n {
            trs += tr[t];
            pds += pdm;
            mds += mdm;
            if t < n {
                continue;
            }
        } else {
            trs = trs - trs / n as f64 + tr[t];
            pds = pds - pds / n as f64 + pdm;
            mds = mds - mds / n as f64 + mdm;
        }
        let (pdi, mdi) = if trs == 0.0 {
            (0.0, 0.0)
        } else {
            (100.0 * pds / trs, 100.0 * mds / trs)
        };
        let dx = if pdi + mdi == 0.0 {
            0.0
        } else {
            100.0 * (pdi - mdi).abs() / (pdi + mdi)
        };
        dxs.push(dx);
        if dxs.len() == m {
            adx = dxs.iter().sum::<f64>() / m as f64;
        } else if dxs.len() > m {
            adx = (adx * (m as f64 - 1.0) + dx) / m as f64;
        }
        out[t] = vec![adx, pdi, mdi];
    }
    out
}

#[derive(Clone, Copy)]
enum Scale {
    Price,
    Hundred,
    Volume,
}

fn scale(kind: u32) -> Scale {
    match kind {
        14 | 16 | 18 | 19 | 21 | 22 | 23 => Scale::Hundred,
        13 | 20 => Scale::Volume,
        _ => Scale::Price,
    }
}

/// Compares two output rows and returns the worst error relative to the allowed scale.
fn worst(kind: u32, bars: &[Bar], got: &Rows, want: &Rows, label: &str) -> f64 {
    let mut cumulative = 0.0;
    let mut worst: f64 = 0.0;
    for t in 0..bars.len() {
        cumulative += bars[t].volume;
        let s = match scale(kind) {
            Scale::Price => bars[t].close.abs(),
            Scale::Hundred => 100.0,
            Scale::Volume => cumulative,
        };
        assert_eq!(got[t].len(), want[t].len(), "{label}: output count");
        for (o, (&a, &b)) in got[t].iter().zip(&want[t]).enumerate() {
            if a.is_nan() || b.is_nan() {
                assert!(
                    a.is_nan() && b.is_nan(),
                    "{label}: bar {t} output {o}: got {a}, want {b}"
                );
                continue;
            }
            let err = (a - b).abs() / a.abs().max(b.abs()).max(s);
            assert!(
                err <= TOLERANCE,
                "{label}: bar {t} output {o}: got {a}, want {b} (relative error {err:e})"
            );
            worst = worst.max(err);
        }
    }
    worst
}

#[test]
fn every_indicator_matches_its_definition() {
    let bars = fixed_series();
    let registry = Registry::new();
    let mut report = Vec::new();
    for (kind, given) in cases() {
        let entry = registry.find(kind).unwrap();
        let full = check(entry.info, &given).unwrap();
        let label = format!("{} {:?}", entry.info.name, full);
        // The stochastic of an RSI is ill-conditioned right after the price falls to a
        // billionth of itself: the RSI then moves by about 1e-10 around 5, below what two
        // correct ways of summing the averages agree on. The series for it leaves out the
        // block of tiny prices (bars 1200 to 1699); scaling is tested on its own below.
        let bars: Vec<Bar> = if kind == 23 {
            bars[..1200].iter().chain(&bars[1700..]).copied().collect()
        } else {
            bars.clone()
        };
        let got = run(make(kind, &given).as_mut(), &bars);
        let want = reference(kind, &full, &bars);
        let err = worst(kind, &bars, &got, &want, &label);
        report.push(format!("{label}: worst {err:.1e}"));
    }
    println!("{}", report.join("\n"));
}

#[test]
fn warmup_is_the_first_fully_defined_bar() {
    let bars = fixed_series();
    for (kind, given) in cases() {
        // Calendar-anchored indicators report 0; SuperTrend has one line at a time.
        if matches!(kind, 4 | 7 | 11 | 12) {
            continue;
        }
        let mut ind = make(kind, &given);
        let w = ind.warmup();
        let rows = run(ind.as_mut(), &bars[..w + 1]);
        if w > 0 {
            assert!(
                rows[w - 1].iter().any(|x| x.is_nan()),
                "kind {kind} {given:?}: bar {} is already defined",
                w - 1
            );
        }
        // An optional output that is off is `NaN` on every bar.
        let info = Registry::new().find(kind).unwrap().info;
        let full = check(info, &given).unwrap();
        for (o, &x) in rows[w].iter().enumerate() {
            assert!(
                x.is_nan() != info.outputs[o].is_on(&full),
                "kind {kind} {given:?}: bar {w} output {o} is {x}"
            );
        }
    }
}

#[test]
fn supertrend_draws_one_line_from_its_warmup() {
    let bars = fixed_series();
    let mut ind = make(7, &[]);
    let w = ind.warmup();
    let rows = run(ind.as_mut(), &bars);
    assert!(rows[w - 1].iter().all(|x| x.is_nan()));
    for row in &rows[w..] {
        assert_eq!(row.iter().filter(|x| x.is_nan()).count(), 1);
    }
}

/// Over the flat stretch of the fixed series (bars 600 to 699) the RSI is constant, so its
/// range is zero and the stochastic RSI is 50, not the rounding error of the RSI scaled to
/// 0 to 100.
#[test]
fn stochastic_rsi_is_fifty_over_a_flat_price() {
    let bars = fixed_series();
    let rows = run(make(23, &[]).as_mut(), &bars);
    // The RSI window (14 values) fills at bar 613, %K (3) at 615, %D (3) at 617.
    for (t, row) in rows.iter().enumerate().take(700).skip(617) {
        assert_eq!(row, &[50.0, 50.0], "bar {t}");
    }
}

/// The RSI does not depend on the scale of the prices, so neither does the stochastic RSI:
/// the same series at a billionth of the price gives the same values.
#[test]
fn stochastic_rsi_does_not_depend_on_the_price_scale() {
    let bars: Vec<Bar> = fixed_series()[..1200].to_vec();
    let small: Vec<Bar> = bars
        .iter()
        .map(|b| Bar {
            open: b.open * 1e-9,
            high: b.high * 1e-9,
            low: b.low * 1e-9,
            close: b.close * 1e-9,
            ..*b
        })
        .collect();
    let a = run(make(23, &[]).as_mut(), &bars);
    let b = run(make(23, &[]).as_mut(), &small);
    worst(23, &bars, &a, &b, "stochrsi at a billionth of the price");
}
