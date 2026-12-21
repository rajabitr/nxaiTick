//! The pattern detector's candidates as drawing records: what the chart's Detect command and
//! the separate detector module (`nxt-detect-wasm`) both answer with. The `detect` feature.
//!
//! Each candidate becomes a drawing on the main pane with the tool's defaults and no
//! properties; its pivots become the times of the bars they index. The encoder of the
//! Detected event takes the [`CandidateSpec`] of [`Found::spec`].

use nxt_patterns::{Bar, Kind};
use nxt_protocol::{Anchor, CandidateSpec, MAIN_PANE};

use crate::tools::id;

/// Most bars one detection reads: the newest of the range.
pub const MAX_DETECT_BARS: usize = 20_000;

/// One candidate, with what its record needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub score: f64,
    /// The kind's bit of the Detect mask.
    pub kind: u32,
    pub label: &'static str,
    /// The drawing tool's number.
    pub tool: u32,
    pub anchors: Vec<Anchor>,
    /// The times of the bars the pattern was fitted to.
    pub pivots: Vec<i64>,
}

impl Found {
    /// The candidate as the Detected encoder takes it.
    pub fn spec(&self) -> CandidateSpec<'_> {
        CandidateSpec {
            score: self.score,
            kind: self.kind,
            pivots: &self.pivots,
            label: self.label,
            tool: self.tool,
            pane: MAIN_PANE,
            anchors: &self.anchors,
            properties: &[],
        }
    }
}

/// The drawing tool of a kind. A constant table, not a search of the tools: a module that
/// only detects does not link the tools' geometry. Tests check it against [`crate::tools::by_name`].
pub fn tool_of(kind: Kind) -> u32 {
    match kind {
        Kind::TrendLine => id::TREND_LINE,
        Kind::Channel => id::PARALLEL_CHANNEL,
        Kind::Compression => id::TRIANGLE_PATTERN,
        Kind::Swing => id::FIB_RETRACEMENT,
        Kind::Level => id::HORIZONTAL_LINE,
    }
}

/// Runs the detector over `bars` (all of them: the caller picks the range) and returns the
/// candidates, best first.
pub fn detect(bars: &[Bar], kinds: u32, sensitivity: f64) -> Vec<Found> {
    nxt_patterns::detect(bars, 0..bars.len(), kinds, sensitivity)
        .into_iter()
        .map(|c| Found {
            score: c.score,
            kind: c.kind.bit(),
            label: c.label,
            tool: tool_of(c.kind),
            anchors: c
                .anchors
                .iter()
                .map(|p| Anchor {
                    time_ms: p.time,
                    price: p.price,
                })
                .collect(),
            pivots: c
                .pivots
                .iter()
                .filter_map(|&k| bars.get(k).map(|bar| bar.time))
                .collect(),
        })
        .collect()
}

/// The bars of `bars` (times increasing) whose times are from `from_ms` to `to_ms`, at most
/// the newest [`MAX_DETECT_BARS`] of them.
pub fn window(bars: &[Bar], from_ms: i64, to_ms: i64) -> &[Bar] {
    let first = bars.partition_point(|bar| bar.time < from_ms);
    let end = bars.partition_point(|bar| bar.time <= to_ms).max(first);
    &bars[first.max(end.saturating_sub(MAX_DETECT_BARS))..end]
}
