//! Seeded synthetic series for the tests, and the CSV fixtures loader.
#![allow(dead_code)]

use nxt_patterns::Bar;

/// xorshift64*: deterministic, good enough for test noise.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Roughly normal: the sum of four uniforms, centred and scaled to unit variance.
    pub fn gauss(&mut self) -> f64 {
        (self.unit() + self.unit() + self.unit() + self.unit() - 2.0) * 1.732
    }
}

pub const T0: i64 = 1_767_225_600_000;
pub const STEP: i64 = 3_600_000;

/// Bars whose closes follow `path` plus noise of `noise` (one standard deviation, in price);
/// each bar opens at the previous close and its wicks reach a little beyond the body.
pub fn bars_from(path: &[f64], noise: f64, seed: u64) -> Vec<Bar> {
    let mut rng = Rng::new(seed);
    let mut prev = path[0];
    path.iter()
        .enumerate()
        .map(|(i, &p)| {
            let close = p + noise * rng.gauss() * 0.5;
            let open = prev;
            prev = close;
            let wick = noise * 0.6;
            Bar {
                time: T0 + i as i64 * STEP,
                open,
                high: open.max(close) + wick * rng.unit(),
                low: open.min(close) - wick * rng.unit(),
                close,
                volume: 1.0,
            }
        })
        .collect()
}

/// A straight line `y = a + b·(x − x0)`.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub x0: usize,
    pub a: f64,
    pub b: f64,
}

impl Line {
    pub fn at(&self, x: f64) -> f64 {
        self.a + self.b * (x - self.x0 as f64)
    }
}

/// A random walk of `n` steps from `start`, with steps of `step` standard deviation, pulled
/// toward `end` so it arrives there.
pub fn bridge(rng: &mut Rng, n: usize, start: f64, end: f64, step: f64) -> Vec<f64> {
    let mut raw = vec![0.0; n];
    let mut v = 0.0;
    for r in raw.iter_mut() {
        v += step * rng.gauss();
        *r = v;
    }
    let last = raw[n - 1];
    (0..n)
        .map(|i| {
            let t = (i + 1) as f64 / n as f64;
            start + (end - start) * t + raw[i] - last * t
        })
        .collect()
}

/// A path bouncing between `lower` and `upper` with a triangle wave of `period` bars,
/// starting at the lower line, for bars `x0..x0+n`.
pub fn bounce(upper: Line, lower: Line, x0: usize, n: usize, period: usize) -> Vec<f64> {
    (0..n)
        .map(|k| {
            let x = (x0 + k) as f64;
            let phase = (k % period) as f64 / period as f64;
            let frac = if phase < 0.5 {
                phase * 2.0
            } else {
                2.0 - phase * 2.0
            };
            lower.at(x) + frac * (upper.at(x) - lower.at(x))
        })
        .collect()
}

/// A pattern of `n` bars between two lines, after a lead-in random walk of `lead` bars that
/// ends where the pattern starts. Returns the bars and the index where the pattern begins.
pub fn pattern(
    upper: Line,
    lower: Line,
    lead: usize,
    n: usize,
    period: usize,
    seed: u64,
) -> Vec<Bar> {
    let mut rng = Rng::new(seed ^ 0xABCD);
    let start = lower.at(lead as f64);
    let from = start + 8.0 * (rng.unit() - 0.5);
    let mut path = bridge(&mut rng, lead, from, start, 0.6);
    path.extend(bounce(upper, lower, lead, n, period));
    bars_from(&path, 0.35, seed)
}

/// A geometric random walk: `n` bars, 1% close-to-close standard deviation.
pub fn random_walk(n: usize, seed: u64) -> Vec<Bar> {
    let mut rng = Rng::new(seed);
    let mut price = 100.0;
    let mut prev = price;
    (0..n)
        .map(|i| {
            price *= 1.0 + 0.01 * rng.gauss();
            let open = prev;
            let close = price;
            prev = close;
            Bar {
                time: T0 + i as i64 * STEP,
                open,
                high: open.max(close) * (1.0 + 0.004 * rng.unit()),
                low: open.min(close) * (1.0 - 0.004 * rng.unit()),
                close,
                volume: 1.0,
            }
        })
        .collect()
}

/// Mean high − low, a stand-in for the ATR in tolerances.
pub fn mean_range(bars: &[Bar]) -> f64 {
    bars.iter().map(|b| b.high - b.low).sum::<f64>() / bars.len() as f64
}

/// Bar index of a time.
pub fn index_of(bars: &[Bar], time: i64) -> usize {
    bars.partition_point(|b| b.time < time)
}

/// Loads a fixture CSV (`time_ms,open,high,low,close,volume` with a header).
pub fn load_csv(name: &str) -> Vec<Bar> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path)
        .expect("fixture")
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let f: Vec<f64> = l
                .split(',')
                .map(|v| v.trim().parse().expect("number"))
                .collect();
            Bar {
                time: f[0] as i64,
                open: f[1],
                high: f[2],
                low: f[3],
                close: f[4],
                volume: f[5],
            }
        })
        .collect()
}

/// Loads a recording of the BTCUSDT example page, `examples/btcusdt/data/btcusdt-<interval>.json`
/// (`[time, open, high, low, close, volume]` per bar).
pub fn load_recording(interval: &str) -> Vec<Bar> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/btcusdt/data")
        .join(format!("btcusdt-{interval}.json"));
    let text = std::fs::read_to_string(path).expect("recording");
    text.split('[')
        .skip(2)
        .map(|row| {
            let f: Vec<f64> = row
                .split(']')
                .next()
                .unwrap()
                .split(',')
                .map(|v| v.trim().parse().expect("number"))
                .collect();
            Bar {
                time: f[0] as i64,
                open: f[1],
                high: f[2],
                low: f[3],
                close: f[4],
                volume: f[5],
            }
        })
        .collect()
}

/// A synthetic series with one known pattern.
pub struct Case {
    pub name: &'static str,
    pub bars: Vec<Bar>,
    pub kind: nxt_patterns::Kind,
    pub label: &'static str,
    /// The true upper and lower lines (a trend line or level uses one of them).
    pub upper: Option<Line>,
    pub lower: Option<Line>,
    /// Where the pattern starts and ends (bar indexes).
    pub start: usize,
    pub end: usize,
}

fn line(a: f64, b: f64) -> Line {
    Line { x0: LEAD, a, b }
}

pub const LEAD: usize = 120;
pub const LEN: usize = 280;

/// Bounces off `support` up to a random height and back, with random half-periods.
fn random_bounces(
    rng: &mut Rng,
    support: Line,
    x0: usize,
    n: usize,
    low: f64,
    high: f64,
) -> Vec<f64> {
    let mut path = Vec::with_capacity(n);
    while path.len() < n {
        let up = 12 + (rng.unit() * 14.0) as usize;
        let down = 12 + (rng.unit() * 14.0) as usize;
        let h = low + (high - low) * rng.unit();
        for k in 0..up {
            let x = (x0 + path.len()) as f64;
            path.push(support.at(x) + h * k as f64 / up as f64);
        }
        for k in 0..down {
            let x = (x0 + path.len()) as f64;
            path.push(support.at(x) + h * (1.0 - k as f64 / down as f64));
        }
    }
    path.truncate(n);
    path
}

/// The synthetic cases of the recovery test, built from `seed`.
pub fn cases(seed: u64) -> Vec<Case> {
    use nxt_patterns::Kind;
    let shape = |name, kind, label, upper: Line, lower: Line| Case {
        name,
        bars: pattern(upper, lower, LEAD, LEN, 40, seed),
        kind,
        label,
        upper: Some(upper),
        lower: Some(lower),
        start: LEAD,
        end: LEAD + LEN - 1,
    };
    let mut out = vec![
        shape(
            "channel",
            Kind::Channel,
            "ascending channel",
            line(107.0, 0.04),
            line(100.0, 0.04),
        ),
        shape(
            "rising wedge",
            Kind::Compression,
            "rising wedge",
            line(112.0, 0.025),
            line(100.0, 0.06),
        ),
        shape(
            "falling wedge",
            Kind::Compression,
            "falling wedge",
            line(112.0, -0.06),
            line(100.0, -0.025),
        ),
        shape(
            "ascending triangle",
            Kind::Compression,
            "ascending triangle",
            line(112.0, 0.0),
            line(100.0, 0.034),
        ),
        shape(
            "descending triangle",
            Kind::Compression,
            "descending triangle",
            line(112.0, -0.034),
            line(100.0, 0.0),
        ),
        shape(
            "symmetrical triangle",
            Kind::Compression,
            "symmetrical triangle",
            line(112.0, -0.017),
            line(100.0, 0.017),
        ),
    ];
    let mut rng = Rng::new(seed ^ 0x5157);
    // A clean swing: a drift down to 100, a move up to 150, a partial retracement, a pause.
    let mut path = bridge(&mut rng, 150, 112.0, 100.0, 0.25);
    path.extend((1..=80).map(|k| 100.0 + 50.0 * k as f64 / 80.0));
    path.extend((1..=50).map(|k| 150.0 - 18.0 * k as f64 / 50.0));
    path.extend(bridge(&mut rng, 120, 132.0, 134.0, 0.25));
    out.push(Case {
        name: "swing",
        bars: bars_from(&path, 0.35, seed),
        kind: Kind::Swing,
        label: "upswing",
        upper: Some(Line {
            x0: 230,
            a: 150.0,
            b: 0.0,
        }),
        lower: Some(Line {
            x0: 150,
            a: 100.0,
            b: 0.0,
        }),
        start: 150,
        end: 230,
    });
    // A horizontal support at 100, bounced off with random heights.
    let flat = line(100.0, 0.0);
    let mut path = bridge(&mut rng, LEAD, 108.0, 100.0, 0.4);
    path.extend(random_bounces(&mut rng, flat, LEAD, LEN, 5.0, 12.0));
    out.push(Case {
        name: "level",
        bars: bars_from(&path, 0.35, seed),
        kind: Kind::Level,
        label: "support",
        upper: None,
        lower: Some(flat),
        start: LEAD,
        end: LEAD + LEN - 1,
    });
    // A rising support line, bounced off with random heights.
    let rising = line(100.0, 0.05);
    let mut path = bridge(&mut rng, LEAD, 96.0, 100.0, 0.4);
    path.extend(random_bounces(&mut rng, rising, LEAD, LEN, 5.0, 12.0));
    out.push(Case {
        name: "trend line",
        bars: bars_from(&path, 0.35, seed),
        kind: Kind::TrendLine,
        label: "support",
        upper: None,
        lower: Some(rising),
        start: LEAD,
        end: LEAD + LEN - 1,
    });
    out
}

/// Whether two candidates of one kind describe the same drawing: they share at least half of
/// the smaller pivot set, or every anchor is within `tol` in price and 10 bars in time.
pub fn same(
    a: &nxt_patterns::Candidate,
    b: &nxt_patterns::Candidate,
    bars: &[Bar],
    tol: f64,
) -> bool {
    let shared = a.pivots.iter().filter(|p| b.pivots.contains(p)).count();
    if shared * 2 >= a.pivots.len().min(b.pivots.len()) && shared > 0 {
        return true;
    }
    a.anchors.len() == b.anchors.len()
        && a.anchors.iter().zip(&b.anchors).all(|(p, q)| {
            let (i, j) = (index_of(bars, p.time), index_of(bars, q.time));
            (p.price - q.price).abs() <= tol && i.abs_diff(j) <= 10
        })
}

/// Stability of the top candidate of `kind` while bars are appended one at a time from
/// `start` to the end, with candidates down to `min_score`. Returns `(steps compared,
/// changes, toggles)`: a step is compared when a top candidate exists before and after the
/// new bar, and changes when the two are not [`same`]; a toggle is a step where a top
/// candidate appears or disappears.
pub fn stability(
    bars: &[Bar],
    start: usize,
    kind: nxt_patterns::Kind,
    min_score: f64,
) -> (usize, usize, usize) {
    let tol = mean_range(bars);
    let params = nxt_patterns::Params {
        min_score,
        ..nxt_patterns::Params::default()
    };
    let mut prev: Option<nxt_patterns::Candidate> = None;
    let (mut steps, mut changes, mut toggles) = (0, 0, 0);
    for n in start..=bars.len() {
        let top = nxt_patterns::detect_with(&bars[..n], 0..n, kind.bit(), &params)
            .into_iter()
            .next();
        match (&prev, &top) {
            (Some(p), Some(t)) => {
                steps += 1;
                if !same(p, t, bars, tol) {
                    changes += 1;
                }
            }
            (None, None) => {}
            _ if n > start => toggles += 1,
            _ => {}
        }
        prev = top;
    }
    (steps, changes, toggles)
}

/// How far a candidate is from its case's truth, in mean bar ranges: the largest distance of
/// a line end (or anchor, for a swing or level) from the true line at that bar. `None` when the
/// candidate's geometry does not match the case's shape.
pub fn error(case: &Case, c: &nxt_patterns::Candidate) -> Option<f64> {
    use nxt_patterns::Kind;
    let atr = mean_range(&case.bars);
    let off = |p: &nxt_patterns::Point, l: &Line| {
        let x = index_of(&case.bars, p.time) as f64;
        (p.price - l.at(x)).abs() / atr
    };
    match case.kind {
        Kind::Channel | Kind::Compression => {
            let (u, l) = (case.upper?, case.lower?);
            let up = c.lines.first()?;
            let lo = c.lines.get(1)?;
            Some(
                off(&up[0], &u)
                    .max(off(&up[1], &u))
                    .max(off(&lo[0], &l))
                    .max(off(&lo[1], &l)),
            )
        }
        Kind::TrendLine => {
            let l = case.lower.or(case.upper)?;
            Some(c.anchors.iter().map(|a| off(a, &l)).fold(0.0, f64::max))
        }
        Kind::Level => Some(off(&c.anchors[0], &case.lower?)),
        Kind::Swing => {
            // The move runs from the lowest low of bars start−30..=start+8 to the highest high
            // of bars end−8..=end+8 (the drift before the move may dip lower by chance).
            let (a, b) = (&c.anchors[0], &c.anchors[1]);
            let lows = &case.bars[case.start - 30..=case.start + 8];
            let highs = &case.bars[case.end - 8..=case.end + 8];
            let low = lows.iter().map(|b| b.low).fold(f64::MAX, f64::min);
            let high = highs.iter().map(|b| b.high).fold(f64::MIN, f64::max);
            let (ia, ib) = (index_of(&case.bars, a.time), index_of(&case.bars, b.time));
            if ia + 30 < case.start || ia > case.start + 8 || ib.abs_diff(case.end) > 8 {
                return Some(f64::INFINITY);
            }
            Some(((a.price - low).abs() / atr).max((b.price - high).abs() / atr))
        }
    }
}
