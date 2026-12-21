//! The Detect command: the pattern detector over the displayed series.
//!
//! The detector is the `detect` feature (on by default). A build without it answers every
//! Detect with no candidates, so a chart that never detects can leave it out; the web host
//! runs the detector in its own module, `nxt-detect-wasm`, which answers with the same bytes.

#[cfg(feature = "detect")]
use nxt_drawings::detect::{Found, MAX_DETECT_BARS};

use crate::Engine;

impl Engine {
    /// Runs the detector over the bars of the displayed series whose times are from
    /// `from_ms` to `to_ms` and answers with a Detected event. Each candidate becomes a
    /// drawing record on the main pane with id 0, the tool's defaults and no properties.
    #[cfg(feature = "detect")]
    pub(crate) fn detect(
        &mut self,
        request_id: u32,
        kinds: u32,
        from_ms: i64,
        to_ms: i64,
        sensitivity: f64,
    ) {
        let series = self.displayed();
        let first = series.lower_bound(from_ms);
        let mut end = first;
        while series.bar(end).is_some_and(|bar| bar.time <= to_ms) {
            end += 1;
        }
        let start = first.max(end.saturating_sub(MAX_DETECT_BARS));
        let bars: Vec<nxt_core::Bar> = (start..end).filter_map(|k| series.bar(k)).collect();
        let found = nxt_drawings::detect::detect(&bars, kinds, sensitivity);
        let specs: Vec<_> = found.iter().map(Found::spec).collect();
        self.pending.detected(request_id, &specs);
    }

    /// Without the detector: no candidates.
    #[cfg(not(feature = "detect"))]
    pub(crate) fn detect(
        &mut self,
        request_id: u32,
        _kinds: u32,
        _from_ms: i64,
        _to_ms: i64,
        _sensitivity: f64,
    ) {
        self.pending.detected(request_id, &[]);
    }
}
