//! Pattern detection for nxaiTick.
//!
//! [`detect`] reads a bar series and proposes drawings: trend lines, price channels,
//! compressions (wedges and triangles), Fibonacci swings and horizontal levels. Each result is
//! a [`Candidate`]: the drawing tool to use, its anchor points in data space (bar time, price),
//! a score in `0..=1` and the bars it was built from, so an application can show why a line
//! was proposed. The detector never draws by itself.
//!
//! ```
//! use nxt_patterns::{detect, Bar, ALL};
//!
//! let bars: Vec<Bar> = (0..300)
//!     .map(|i| {
//!         let p = 100.0 + (i as f64 * 0.21).sin() * 5.0;
//!         Bar { time: i * 60_000, open: p, high: p + 0.5, low: p - 0.5, close: p, volume: 1.0 }
//!     })
//!     .collect();
//! for c in detect(&bars, 0..bars.len(), ALL, 0.5) {
//!     println!("{} {} {:.2} {:?}", c.tool, c.label, c.score, c.anchors);
//! }
//! ```
//!
//! Everything is deterministic: the same bars and parameters give the same candidates, bit for
//! bit, on every target. Float functions come from `libm`.

mod levels;
mod lines;
mod pivots;
mod series;
mod shapes;
mod swing;
mod trend;

use core::ops::Range;

pub use nxt_core::Bar;

use series::Series;

/// Mask bit: trend lines (`trend_line`, support or resistance).
pub const TREND_LINE: u32 = 1;
/// Mask bit: price channels (`parallel_channel`).
pub const CHANNEL: u32 = 1 << 1;
/// Mask bit: compressions, wedges and triangles (`triangle_pattern`).
pub const COMPRESSION: u32 = 1 << 2;
/// Mask bit: the Fibonacci swing (`fib_retracement`).
pub const SWING: u32 = 1 << 3;
/// Mask bit: horizontal levels (`horizontal_line`).
pub const LEVEL: u32 = 1 << 4;
/// Every kind.
pub const ALL: u32 = TREND_LINE | CHANNEL | COMPRESSION | SWING | LEVEL;

/// What a candidate is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// A support or resistance line through pivots.
    TrendLine,
    /// Two parallel lines with most bars between them.
    Channel,
    /// Two converging lines: a wedge or a triangle.
    Compression,
    /// The most significant recent pivot-to-pivot move.
    Swing,
    /// A horizontal price touched by several pivots.
    Level,
}

impl Kind {
    /// Every kind, in mask-bit order.
    pub const ALL: [Kind; 5] = [
        Kind::TrendLine,
        Kind::Channel,
        Kind::Compression,
        Kind::Swing,
        Kind::Level,
    ];

    /// The kind's bit in a kinds mask.
    pub fn bit(self) -> u32 {
        match self {
            Kind::TrendLine => TREND_LINE,
            Kind::Channel => CHANNEL,
            Kind::Compression => COMPRESSION,
            Kind::Swing => SWING,
            Kind::Level => LEVEL,
        }
    }

    /// The drawing tool id the candidate's anchors are meant for.
    pub fn tool(self) -> &'static str {
        match self {
            Kind::TrendLine => "trend_line",
            Kind::Channel => "parallel_channel",
            Kind::Compression => "triangle_pattern",
            Kind::Swing => "fib_retracement",
            Kind::Level => "horizontal_line",
        }
    }

    /// A short name: `trend_line`, `channel`, `compression`, `swing` or `level`.
    pub fn name(self) -> &'static str {
        match self {
            Kind::TrendLine => "trend_line",
            Kind::Channel => "channel",
            Kind::Compression => "compression",
            Kind::Swing => "swing",
            Kind::Level => "level",
        }
    }
}

/// A point in data space: a bar's opening time and a price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// Bar opening time, milliseconds since the Unix epoch.
    pub time: i64,
    /// Price.
    pub price: f64,
}

/// One proposed drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// What was found.
    pub kind: Kind,
    /// A human label: `support`, `resistance`, `ascending channel`, `descending channel`,
    /// `horizontal channel`, `rising wedge`, `falling wedge`, `ascending triangle`,
    /// `descending triangle`, `symmetrical triangle`, `upswing` or `downswing`.
    pub label: &'static str,
    /// The drawing tool id, the same as `kind.tool()`.
    pub tool: &'static str,
    /// The tool's anchors, in the order the tool takes them:
    ///
    /// - `trend_line`: the line at its first and last touch.
    /// - `parallel_channel`: the upper edge at the channel's start and end, then the lower
    ///   edge at the start.
    /// - `triangle_pattern`: A and C on the line that starts first, B and D on the other, at
    ///   the first and last touch of each line.
    /// - `fib_retracement`: the start and the end of the move.
    /// - `horizontal_line`: one point, the level, at its first touch.
    pub anchors: Vec<Point>,
    /// The fitted lines as segments over the pattern's span: one for a trend line, the upper
    /// then the lower edge for a channel or a compression (an application that prefers two
    /// `trend_line`s for a compression uses these), the level from its first touch to the
    /// last bar, none for a swing.
    pub lines: Vec<[Point; 2]>,
    /// How convincing the candidate is, `0..=1`.
    pub score: f64,
    /// Indexes (into the input slice) of the bars the candidate was built from: the pivots
    /// touching its lines, or the two ends of a swing. Sorted.
    pub pivots: Vec<usize>,
    /// Whether the geometry is straight in log price (see [`Params::log_ratio`]). Such lines
    /// are meant for a chart with a logarithmic price scale.
    pub log_scale: bool,
}

/// How prices are fitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    /// Log price when the range's highest high is more than `log_ratio` times its lowest
    /// low, linear price otherwise.
    Auto,
    /// Always linear price.
    Linear,
    /// Always log price (positive prices only; falls back to linear otherwise).
    Log,
}

/// Detector parameters. [`Params::from_sensitivity`] derives them from one number.
///
/// Distances are in *units*: the median true range of the bars of the window a line is
/// searched in (of the whole range for levels and swings). A median ignores the few huge bars
/// of a crash, so a line cannot "touch" a low far below it just because volatility spiked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    /// Shortest window lines are searched in, in bars. The windows are the last
    /// `min_scale × 2^k` bars (while at most three quarters of the range) and the whole range,
    /// so a short recent pattern is found next to a long one.
    pub min_scale: usize,
    /// The move a pivot needs on each side, in units.
    pub prominence: f64,
    /// A pivot touches a line when it is within this many units of it.
    pub touch: f64,
    /// A close is through a line when it is beyond it by more than this many units.
    pub break_margin: f64,
    /// A close beyond a line by more than this many units ends the line there, whatever the
    /// allowance.
    pub decisive: f64,
    /// A high (low) beyond a line by more than this many units ends the line there.
    pub pierce: f64,
    /// Share of bars a line may be broken on between two touches (one more is always
    /// allowed per segment).
    pub violation_share: f64,
    /// Fewest pivots on a trend line.
    pub min_touches: usize,
    /// Fewest pivots on a channel or a compression, both lines together (at least 2 each).
    pub min_shape_touches: usize,
    /// Candidates below this score are dropped.
    pub min_score: f64,
    /// Most candidates returned per kind (after removing overlapping ones).
    pub max_per_kind: usize,
    /// How prices are fitted.
    pub scale: Scale,
    /// With [`Scale::Auto`], fit in log price when the range's high/low ratio exceeds this.
    ///
    /// Default 2: below a doubling, a straight line in price and one in log price part by
    /// less than about 6% of the price at mid-span (a few units on most markets), so either
    /// fits the touches; above it the gap grows fast, a constant-percentage trend bends on a
    /// linear chart, and traders switch to a log scale. All tolerances are in units measured
    /// in the same space, so they stay consistent.
    pub log_ratio: f64,
}

impl Params {
    /// Parameters for a sensitivity in `0..=1` (clamped; `NaN` means 0.5). The sensitivity
    /// only sets the lowest score kept, `0.65 − 0.3 × sensitivity`: pivots, lines and scores
    /// do not depend on it, so a higher sensitivity keeps every candidate a lower one finds
    /// and adds weaker ones.
    pub fn from_sensitivity(sensitivity: f64) -> Params {
        let s = if sensitivity.is_nan() {
            0.5
        } else {
            sensitivity.clamp(0.0, 1.0)
        };
        Params {
            min_scale: 60,
            prominence: 2.0,
            touch: 0.6,
            break_margin: 0.4,
            decisive: 1.5,
            pierce: 3.0,
            violation_share: 0.03,
            min_touches: 3,
            min_shape_touches: 5,
            min_score: 0.65 - 0.3 * s,
            max_per_kind: 4,
            scale: Scale::Auto,
            log_ratio: 2.0,
        }
    }
}

impl Default for Params {
    fn default() -> Params {
        Params::from_sensitivity(0.5)
    }
}

/// The default sensitivity.
pub const DEFAULT_SENSITIVITY: f64 = 0.5;

/// A pivot: a bar whose high (or low) is the extreme of a window of bars on each side, with
/// a move of at least `prominence` units on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pivot {
    /// Index of the bar in the input slice.
    pub index: usize,
    /// A pivot high (true) or low (false).
    pub high: bool,
    /// The bar's high or low.
    pub price: f64,
    /// The smaller of the moves on its two sides, in units of the largest window it is a
    /// pivot in.
    pub prominence: f64,
    /// The largest window it is a pivot in, in bars (the last `window` bars of the range).
    pub window: usize,
}

/// Finds candidates of the kinds in `kinds` among `bars[range]` with the parameters of
/// `sensitivity` (`0..=1`, default [`DEFAULT_SENSITIVITY`]). Sorted by score, best first.
pub fn detect(bars: &[Bar], range: Range<usize>, kinds: u32, sensitivity: f64) -> Vec<Candidate> {
    detect_with(bars, range, kinds, &Params::from_sensitivity(sensitivity))
}

/// [`detect`] with explicit parameters.
pub fn detect_with(
    bars: &[Bar],
    range: Range<usize>,
    kinds: u32,
    params: &Params,
) -> Vec<Candidate> {
    let Some(s) = Series::new(bars, range, params) else {
        return Vec::new();
    };
    let dom = pivots::dominance(&s);
    let wins = s.windows();
    let mut out: Vec<Found> = Vec::new();
    if kinds & (TREND_LINE | CHANNEL | COMPRESSION) != 0 {
        for win in &wins {
            let piv = pivots::find(&s, &dom, win);
            let upper = lines::fits(&s, win, &piv.highs, true);
            let lower = lines::fits(&s, win, &piv.lows, false);
            if kinds & TREND_LINE != 0 {
                out.extend(trend::candidates(&s, win, &piv.highs, &upper, true));
                out.extend(trend::candidates(&s, win, &piv.lows, &lower, false));
            }
            if kinds & (CHANNEL | COMPRESSION) != 0 {
                out.extend(shapes::candidates(&s, win, &piv, &upper, &lower, kinds));
            }
        }
    }
    if kinds & (SWING | LEVEL) != 0 {
        // The whole range, measured in its own unit.
        let whole = series::Win {
            unit: s.unit,
            ..wins[wins.len() - 1]
        };
        let piv = pivots::find(&s, &dom, &whole);
        if kinds & SWING != 0 {
            out.extend(swing::candidates(&s, &piv));
        }
        if kinds & LEVEL != 0 {
            out.extend(levels::candidates(&s, &whole, &piv));
        }
    }
    finish(&s, out)
}

/// The pivots [`detect_with`] works from: those of every window, sorted by bar index.
pub fn find_pivots(bars: &[Bar], range: Range<usize>, params: &Params) -> Vec<Pivot> {
    let Some(s) = Series::new(bars, range, params) else {
        return Vec::new();
    };
    let dom = pivots::dominance(&s);
    let mut all: Vec<Pivot> = Vec::new();
    // Largest window first, so each pivot keeps the largest window it is found in.
    for win in s.windows().iter().rev() {
        let piv = pivots::find(&s, &dom, win);
        let sides = piv.highs.iter().map(|p| (p, true));
        for (p, high) in sides.chain(piv.lows.iter().map(|p| (p, false))) {
            let index = s.from + p.x;
            if all.iter().any(|q| q.index == index && q.high == high) {
                continue;
            }
            all.push(Pivot {
                index,
                high,
                price: s.price(p.y),
                prominence: p.prom,
                window: win.len,
            });
        }
    }
    all.sort_by_key(|p| (p.index, !p.high));
    all
}

/// A candidate plus the geometry used to find overlapping ones, in the detector's own space
/// (relative bar index, fitted price).
pub(crate) struct Found {
    pub cand: Candidate,
    pub geo: Geo,
}

/// Geometry for removing overlaps.
pub(crate) enum Geo {
    /// Lines as `(x0, y0, x1, y1)`, plus which side for a trend line.
    Lines(Vec<[f64; 4]>),
    /// A horizontal level.
    Level(f64),
    /// A swing between two bars.
    Span(usize, usize),
}

/// Drops weak and overlapping candidates, keeps the best `max_per_kind` of each kind and sorts.
fn finish(s: &Series, mut found: Vec<Found>) -> Vec<Candidate> {
    let p = s.params;
    found.retain(|f| f.cand.score >= p.min_score && f.cand.score.is_finite());
    found.sort_by(|a, b| {
        b.cand
            .score
            .total_cmp(&a.cand.score)
            .then(a.cand.kind.cmp(&b.cand.kind))
            .then(a.cand.pivots.cmp(&b.cand.pivots))
    });
    let mut kept: Vec<Found> = Vec::new();
    for f in found {
        let same_kind = kept.iter().filter(|k| k.cand.kind == f.cand.kind);
        let mut count = 0;
        let mut overlaps = false;
        for k in same_kind {
            count += 1;
            if overlap(s, k, &f) {
                overlaps = true;
                break;
            }
        }
        if !overlaps && count < p.max_per_kind {
            kept.push(f);
        }
    }
    kept.into_iter().map(|f| f.cand).collect()
}

/// Whether two candidates of the same kind describe the same thing.
fn overlap(s: &Series, a: &Found, b: &Found) -> bool {
    let shared = a
        .cand
        .pivots
        .iter()
        .filter(|i| b.cand.pivots.binary_search(i).is_ok())
        .count();
    let smaller = a.cand.pivots.len().min(b.cand.pivots.len()).max(1);
    match (&a.geo, &b.geo) {
        (Geo::Lines(la), Geo::Lines(lb)) => {
            if a.cand.label != b.cand.label && a.cand.kind == Kind::TrendLine {
                // A support and a resistance line never replace each other.
                return false;
            }
            if shared * 2 >= smaller {
                return true;
            }
            la.len() == lb.len() && la.iter().zip(lb).all(|(p, q)| close_lines(s, p, q))
        }
        (Geo::Level(ya), Geo::Level(yb)) => (ya - yb).abs() < 3.0 * s.params.touch * s.unit,
        (Geo::Span(a0, a1), Geo::Span(b0, b1)) => {
            let common = (*a1).min(*b1).saturating_sub((*a0).max(*b0));
            let shorter = (a1 - a0).min(b1 - b0).max(1);
            a0 == b0 || a1 == b1 || common * 2 > shorter
        }
        _ => false,
    }
}

/// Two segments are the same line when they overlap in time by half the shorter one and are
/// within one unit of each other at both ends of the overlap.
fn close_lines(s: &Series, p: &[f64; 4], q: &[f64; 4]) -> bool {
    let start = p[0].max(q[0]);
    let end = p[2].min(q[2]);
    let shorter = (p[2] - p[0]).min(q[2] - q[0]).max(1.0);
    if end - start < 0.5 * shorter {
        return false;
    }
    let at = |l: &[f64; 4], x: f64| {
        let dx = l[2] - l[0];
        if dx == 0.0 {
            l[1]
        } else {
            l[1] + (l[3] - l[1]) * (x - l[0]) / dx
        }
    };
    let tol = s.unit;
    (at(p, start) - at(q, start)).abs() < tol && (at(p, end) - at(q, end)).abs() < tol
}
