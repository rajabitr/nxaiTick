//! `nxt detect`.

use crate::args::{opt, parse, CliError, Spec};
use crate::common::{f2, float, iso, load_bars, write_file};
use nxt_patterns::{detect, Candidate, Kind, Point, ALL};

pub fn spec() -> Spec {
    Spec {
        name: "detect",
        summary: "find trend lines, channels, compressions, swings and levels",
        opts: vec![
            opt(
                "bars",
                "CSV",
                "Bars file: time_ms,open,high,low,close,volume",
            ),
            opt(
                "kinds",
                "LIST",
                "Comma list of trend,channel,compression,swing,level (default all)",
            ),
            opt(
                "sensitivity",
                "X",
                "0 to 1; higher finds more (default 0.5)",
            ),
            opt("json", "FILE", "Write the candidates as JSON"),
        ],
        examples: &[
            "nxt detect --bars btc.csv",
            "nxt detect --bars btc.csv --kinds trend,level --sensitivity 0.7 --json found.json",
        ],
    }
}

fn kinds(text: &str) -> Result<u32, CliError> {
    let mut mask = 0;
    for name in text.split(',') {
        mask |= match name.trim() {
            "trend" | "trend_line" => Kind::TrendLine.bit(),
            "channel" => Kind::Channel.bit(),
            "compression" => Kind::Compression.bit(),
            "swing" => Kind::Swing.bit(),
            "level" => Kind::Level.bit(),
            other => {
                return Err(CliError::usage(format!(
                "--kinds: unknown kind {other:?}; use trend, channel, compression, swing or level"
            )))
            }
        };
    }
    Ok(mask)
}

pub fn detect_cmd(args: &[String]) -> Result<u8, CliError> {
    let spec = spec();
    let p = parse(&spec, args)?;
    if p.help {
        out!("{}", spec.help());
        return Ok(0);
    }
    let mask = match p.get("kinds") {
        Some(t) => kinds(t)?,
        None => ALL,
    };
    let sensitivity = match p.get("sensitivity") {
        Some(t) => {
            let s = float("--sensitivity", t)?;
            if !(0.0..=1.0).contains(&s) {
                return Err(CliError::usage(format!(
                    "--sensitivity: need a number from 0 to 1, got {t:?}"
                )));
            }
            s
        }
        None => nxt_patterns::DEFAULT_SENSITIVITY,
    };
    let bars: Vec<_> = load_bars(p.need("bars")?)?
        .iter()
        .map(|b| b.to_bar())
        .collect();
    let found = detect(&bars, 0..bars.len(), mask, sensitivity);
    outln!("{} candidates in {} bars:", found.len(), bars.len());
    if !found.is_empty() {
        outln!(
            "{:>3} {:<12} {:<20} {:>5} {:>7}  {:<16} {:<16}",
            "#",
            "kind",
            "label",
            "score",
            "pivots",
            "from (UTC)",
            "to (UTC)"
        );
    }
    for (i, c) in found.iter().enumerate() {
        let (from, to) = span(c);
        outln!(
            "{:>3} {:<12} {:<20} {:>5} {:>7}  {:<16} {:<16}",
            i + 1,
            c.kind.name(),
            c.label,
            f2(Some(c.score)),
            c.pivots.len(),
            iso(from),
            iso(to)
        );
    }
    if let Some(path) = p.get("json") {
        write_file(path, &to_json(&found))?;
        outln!("wrote {path}");
    }
    Ok(0)
}

fn span(c: &Candidate) -> (i64, i64) {
    let times = c
        .anchors
        .iter()
        .chain(c.lines.iter().flatten())
        .map(|p| p.time);
    let from = times.clone().min().unwrap_or(0);
    let to = times.max().unwrap_or(0);
    (from, to)
}

fn point(p: &Point) -> String {
    format!("{{\"time\":{},\"price\":{}}}", p.time, p.price)
}

fn to_json(found: &[Candidate]) -> String {
    let mut out = String::from("{\"format\":\"nxaitick-detect/1\",\"candidates\":[");
    for (i, c) in found.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let anchors: Vec<String> = c.anchors.iter().map(point).collect();
        let lines: Vec<String> = c
            .lines
            .iter()
            .map(|l| format!("[{},{}]", point(&l[0]), point(&l[1])))
            .collect();
        let pivots: Vec<String> = c.pivots.iter().map(ToString::to_string).collect();
        out.push_str(&format!(
            "{{\"kind\":\"{}\",\"label\":\"{}\",\"tool\":\"{}\",\"score\":{},\"log_scale\":{},\"anchors\":[{}],\"lines\":[{}],\"pivots\":[{}]}}",
            c.kind.name(),
            c.label,
            c.tool,
            c.score,
            c.log_scale,
            anchors.join(","),
            lines.join(","),
            pivots.join(",")
        ));
    }
    out.push_str("]}\n");
    out
}
