//! Renders a bar CSV and the detector's candidates to SVG files, one per kind, to look at.
//!
//! Run: `cargo run --release -p nxt-patterns --example render -- <bars.csv> <out-prefix>
//! [sensitivity] [last-n-bars]`
//!
//! The CSV has a header and the columns `time_ms,open,high,low,close,volume`. Writes
//! `<out-prefix>-<kind>.svg` for each kind and `<out-prefix>-top.svg` with the best candidate
//! of each kind.

use std::fmt::Write as _;
use std::fs;

use nxt_patterns::{detect_with, find_pivots, Bar, Candidate, Kind, Params, ALL};

const W: f64 = 1600.0;
const H: f64 = 1600.0;
const PAD: f64 = 40.0;

fn load(path: &str) -> Vec<Bar> {
    fs::read_to_string(path)
        .expect("read csv")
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

struct View<'a> {
    bars: &'a [Bar],
    log: bool,
    lo: f64,
    hi: f64,
}

impl View<'_> {
    fn x(&self, i: f64) -> f64 {
        PAD + (i + 0.5) * (W - 2.0 * PAD) / self.bars.len() as f64
    }
    fn tr(&self, p: f64) -> f64 {
        if self.log {
            libm::log(p)
        } else {
            p
        }
    }
    fn y(&self, p: f64) -> f64 {
        let (a, b) = (self.tr(self.lo), self.tr(self.hi));
        H - PAD - (self.tr(p) - a) / (b - a) * (H - 2.0 * PAD)
    }
    fn index(&self, time: i64) -> f64 {
        self.bars.partition_point(|b| b.time < time) as f64
    }
    /// The point at bar `i` on the line through `(i0, p0)` and `(i1, p1)`, straight in the
    /// chart's price space.
    fn along(&self, i0: f64, p0: f64, i1: f64, p1: f64, i: f64) -> f64 {
        let (a, b) = (self.tr(p0), self.tr(p1));
        let v = a + (b - a) * (i - i0) / (i1 - i0);
        if self.log {
            libm::exp(v)
        } else {
            v
        }
    }
}

fn color(kind: Kind) -> &'static str {
    match kind {
        Kind::TrendLine => "#2563eb",
        Kind::Channel => "#9333ea",
        Kind::Compression => "#ea580c",
        Kind::Swing => "#0d9488",
        Kind::Level => "#ca8a04",
    }
}

fn draw(svg: &mut String, v: &View, c: &Candidate, rank: usize) {
    let col = color(c.kind);
    let width = if rank == 0 { 2.6 } else { 1.3 };
    let opacity = if rank == 0 { 1.0 } else { 0.55 };
    let end = (v.bars.len() - 1) as f64;
    let seg = |svg: &mut String, i0: f64, p0: f64, i1: f64, p1: f64, dash: bool| {
        let _ = writeln!(
            svg,
            r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{col}" stroke-width="{width}" opacity="{opacity}" {}/>"#,
            v.x(i0),
            v.y(p0),
            v.x(i1),
            v.y(p1),
            if dash {
                r#"stroke-dasharray="6 4""#
            } else {
                ""
            }
        );
    };
    let a = &c.anchors;
    let label_at = |svg: &mut String, i: f64, p: f64| {
        let _ = writeln!(
            svg,
            r#"<text x="{:.1}" y="{:.1}" fill="{col}" font-size="13" font-family="sans-serif" opacity="{opacity}">#{} {} {:.2}</text>"#,
            v.x(i) + 4.0,
            v.y(p) - 6.0,
            rank + 1,
            c.label,
            c.score
        );
    };
    match c.kind {
        Kind::TrendLine => {
            let (i0, i1) = (v.index(a[0].time), v.index(a[1].time));
            seg(svg, i0, a[0].price, i1, a[1].price, false);
            let pe = v.along(i0, a[0].price, i1, a[1].price, end);
            seg(svg, i1, a[1].price, end, pe, true);
            label_at(svg, i1, a[1].price);
        }
        Kind::Channel => {
            let (i0, i1) = (v.index(a[0].time), v.index(a[1].time));
            let off = v.tr(a[2].price) - v.tr(a[0].price);
            let low = |p: f64| {
                if v.log {
                    libm::exp(libm::log(p) + off)
                } else {
                    p + off
                }
            };
            seg(svg, i0, a[0].price, i1, a[1].price, false);
            seg(svg, i0, a[2].price, i1, low(a[1].price), false);
            let pe = v.along(i0, a[0].price, i1, a[1].price, end);
            seg(svg, i1, a[1].price, end, pe, true);
            seg(svg, i1, low(a[1].price), end, low(pe), true);
            label_at(svg, i1, a[1].price);
        }
        Kind::Compression => {
            for l in &c.lines {
                let (i0, i1) = (v.index(l[0].time), v.index(l[1].time));
                seg(svg, i0, l[0].price, i1, l[1].price, false);
                // Extend toward the apex, a third of the pattern.
                let ie = (i1 + (i1 - i0) / 3.0).min(end);
                let pe = v.along(i0, l[0].price, i1, l[1].price, ie);
                seg(svg, i1, l[1].price, ie, pe, true);
            }
            let mut zig = String::new();
            for p in a {
                let _ = write!(zig, "{:.1},{:.1} ", v.x(v.index(p.time)), v.y(p.price));
            }
            let _ = writeln!(
                svg,
                r#"<polyline points="{zig}" fill="none" stroke="{col}" stroke-width="1" opacity="{}"/>"#,
                opacity * 0.6
            );
            label_at(svg, v.index(c.lines[0][1].time), c.lines[0][1].price);
        }
        Kind::Swing => {
            let (i0, i1) = (v.index(a[0].time), v.index(a[1].time));
            seg(svg, i0, a[0].price, i1, a[1].price, true);
            for r in [0.0, 0.236, 0.382, 0.5, 0.618, 0.786, 1.0] {
                let p = a[1].price - (a[1].price - a[0].price) * r;
                seg(svg, i0, p, end, p, r != 0.0 && r != 1.0);
                let _ = writeln!(
                    svg,
                    r#"<text x="{:.1}" y="{:.1}" fill="{col}" font-size="11" font-family="sans-serif" opacity="{opacity}">{r}</text>"#,
                    v.x(end) - 30.0,
                    v.y(p) - 2.0
                );
            }
            label_at(svg, i1, a[1].price);
        }
        Kind::Level => {
            let i0 = v.index(a[0].time);
            seg(svg, i0, a[0].price, end, a[0].price, false);
            label_at(svg, i0, a[0].price);
        }
    }
    // Pivots used.
    for &i in &c.pivots {
        let b = &v.bars[i];
        // The candidate's price at this bar: on its nearest line, or its anchor.
        let mut refs: Vec<f64> = c.anchors.iter().map(|a| a.price).collect();
        for l in &c.lines {
            let (i0, i1) = (v.index(l[0].time), v.index(l[1].time));
            if i1 > i0 {
                refs.push(v.along(i0, l[0].price, i1, l[1].price, i as f64));
            }
        }
        let dist = |q: f64| refs.iter().map(|r| (r - q).abs()).fold(f64::MAX, f64::min);
        let p = if dist(b.high) < dist(b.low) {
            b.high
        } else {
            b.low
        };
        let near = p;
        let _ = writeln!(
            svg,
            r#"<circle cx="{:.1}" cy="{:.1}" r="{}" fill="none" stroke="{col}" opacity="{opacity}"/>"#,
            v.x(i as f64),
            v.y(near),
            if rank == 0 { 4 } else { 3 }
        );
    }
}

fn render(path: &str, bars: &[Bar], cands: &[&Candidate], title: &str, pivots: bool) {
    let lo = bars.iter().map(|b| b.low).fold(f64::MAX, f64::min);
    let hi = bars.iter().map(|b| b.high).fold(f64::MIN, f64::max);
    let log = hi > 2.0 * lo;
    let v = View { bars, log, lo, hi };
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}"><rect width="100%" height="100%" fill="#ffffff"/>"##
    );
    let _ = writeln!(
        svg,
        r##"<text x="{PAD}" y="24" font-size="15" font-family="sans-serif" fill="#111">{title}{}</text>"##,
        if log { " (log scale)" } else { "" }
    );
    // Price grid.
    for k in 0..=8 {
        let p = if log {
            libm::exp(libm::log(lo) + (libm::log(hi) - libm::log(lo)) * k as f64 / 8.0)
        } else {
            lo + (hi - lo) * k as f64 / 8.0
        };
        let y = v.y(p);
        let _ = writeln!(
            svg,
            r##"<line x1="{PAD}" y1="{y:.1}" x2="{:.1}" y2="{y:.1}" stroke="#eee"/><text x="2" y="{:.1}" font-size="10" fill="#888">{p:.0}</text>"##,
            W - PAD,
            y - 2.0
        );
    }
    let bw = ((W - 2.0 * PAD) / bars.len() as f64 * 0.7).max(0.6);
    for (i, b) in bars.iter().enumerate() {
        let x = v.x(i as f64);
        let up = b.close >= b.open;
        let col = if up { "#16a34a" } else { "#dc2626" };
        let (top, bot) = (v.y(b.open.max(b.close)), v.y(b.open.min(b.close)));
        let _ = writeln!(
            svg,
            r#"<line x1="{x:.1}" y1="{:.1}" x2="{x:.1}" y2="{:.1}" stroke="{col}" stroke-width="0.6"/><rect x="{:.1}" y="{top:.1}" width="{bw:.2}" height="{:.2}" fill="{col}"/>"#,
            v.y(b.high),
            v.y(b.low),
            x - bw / 2.0,
            (bot - top).max(0.5)
        );
    }
    if pivots {
        for p in find_pivots(bars, 0..bars.len(), &Params::default()) {
            let y = v.y(p.price) + if p.high { -5.0 } else { 5.0 };
            let _ = writeln!(
                svg,
                r##"<circle cx="{:.1}" cy="{y:.1}" r="1.8" fill="#555"/>"##,
                v.x(p.index as f64)
            );
        }
    }
    for (rank, c) in cands.iter().enumerate() {
        draw(&mut svg, &v, c, rank);
    }
    svg.push_str("</svg>\n");
    fs::write(path, svg).expect("write svg");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut bars = load(&args[1]);
    let prefix = &args[2];
    let sens: f64 = args.get(3).map_or(0.5, |s| s.parse().expect("sensitivity"));
    if let Some(n) = args.get(4) {
        let n: usize = n.parse().expect("bar count");
        bars = bars[bars.len().saturating_sub(n)..].to_vec();
    }
    let mut params = Params::from_sensitivity(sens);
    if let Ok(v) = std::env::var("MIN_SCORE") {
        params.min_score = v.parse().expect("MIN_SCORE");
    }
    let found = detect_with(&bars, 0..bars.len(), ALL, &params);
    let name = args[1].rsplit('/').next().unwrap_or("");
    for c in &found {
        println!(
            "{:<12} {:<22} {:.3} anchors {:?} pivots {:?}",
            c.kind.name(),
            c.label,
            c.score,
            c.anchors
                .iter()
                .map(|a| (a.time, (a.price * 100.0).round() / 100.0))
                .collect::<Vec<_>>(),
            c.pivots
        );
    }
    for kind in Kind::ALL {
        let of: Vec<&Candidate> = found.iter().filter(|c| c.kind == kind).collect();
        render(
            &format!("{prefix}-{}.svg", kind.name()),
            &bars,
            &of,
            &format!(
                "{name} {} sensitivity {sens}: {} found",
                kind.name(),
                of.len()
            ),
            true,
        );
    }
    let mut top: Vec<&Candidate> = Vec::new();
    for kind in Kind::ALL {
        if let Some(c) = found.iter().find(|c| c.kind == kind) {
            top.push(c);
        }
    }
    render(
        &format!("{prefix}-top.svg"),
        &bars,
        &top,
        &format!("{name} best of each kind, sensitivity {sens}"),
        false,
    );
}
