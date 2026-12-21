//! Parameter sweeps over a grid.
//!
//! A [`Grid`] numbers its points `0..len()`; the last axis changes fastest. A sweep runs any
//! range of point numbers, so the work can be split across threads, processes or web
//! workers by index ranges ([`split`]) and the rows joined in index order. Each point is an
//! independent deterministic run, so the joined result does not depend on the split.

use core::ops::Range;

use nxt_sim::SimBar;

use crate::engine::{run, RunConfig};
use crate::metrics::Metrics;
use crate::report::{write_metrics, Json};
use crate::strategy::Strategy;
use crate::BacktestError;

/// Named axes of parameter values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    axes: Vec<(String, Vec<f64>)>,
}

impl Grid {
    /// An empty grid (one point with no parameters).
    pub fn new() -> Grid {
        Grid::default()
    }

    /// Adds an axis.
    pub fn axis(mut self, name: &str, values: &[f64]) -> Grid {
        self.axes.push((name.to_string(), values.to_vec()));
        self
    }

    /// The axis names in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.axes.iter().map(|(n, _)| n.as_str())
    }

    /// Number of points: the product of the axis lengths.
    pub fn len(&self) -> usize {
        self.axes.iter().map(|(_, v)| v.len()).product()
    }

    /// Whether the grid has no point (an axis without values).
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The parameter values of point `index`, in axis order; the last axis changes fastest.
    pub fn point(&self, index: usize) -> Option<Vec<f64>> {
        if index >= self.len() {
            return None;
        }
        let mut rest = index;
        let mut out = vec![0.0; self.axes.len()];
        for (slot, (_, values)) in out.iter_mut().zip(&self.axes).rev() {
            *slot = values[rest % values.len()];
            rest /= values.len();
        }
        Some(out)
    }
}

/// Part `part` of `0..len` cut into `parts` contiguous ranges of nearly equal size (the
/// first `len % parts` ranges are one longer).
pub fn split(len: usize, parts: usize, part: usize) -> Range<usize> {
    let parts = parts.max(1);
    let base = len / parts;
    let extra = len % parts;
    let start = part * base + part.min(extra);
    let size = base + usize::from(part < extra);
    start.min(len)..(start + size).min(len)
}

/// One point of a sweep.
#[derive(Clone, Debug, PartialEq)]
pub struct SweepRow {
    /// The point number.
    pub index: usize,
    /// Its parameter values.
    pub params: Vec<f64>,
    /// The metrics of its run.
    pub metrics: Metrics,
}

/// Runs the points in `range` (clipped to the grid), in index order. `make` builds the
/// strategy for a point's parameter values.
pub fn run_range<F>(
    bars: &[SimBar],
    grid: &Grid,
    range: Range<usize>,
    config: &RunConfig,
    make: F,
) -> Result<Vec<SweepRow>, BacktestError>
where
    F: Fn(&[f64]) -> Result<Box<dyn Strategy>, BacktestError>,
{
    let end = range.end.min(grid.len());
    let mut rows = Vec::with_capacity(end.saturating_sub(range.start));
    for index in range.start..end {
        let params = grid
            .point(index)
            .ok_or_else(|| BacktestError::Param(format!("no point {index}")))?;
        let mut strategy = make(&params)?;
        let result = run(bars, strategy.as_mut(), config)?;
        rows.push(SweepRow {
            index,
            params,
            metrics: result.metrics,
        });
    }
    Ok(rows)
}

/// Runs the whole grid on `workers` threads, each on one [`split`] range, and joins the rows
/// in index order. The result equals [`run_range`] over the whole grid.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_parallel<F>(
    bars: &[SimBar],
    grid: &Grid,
    config: &RunConfig,
    workers: usize,
    make: F,
) -> Result<Vec<SweepRow>, BacktestError>
where
    F: Fn(&[f64]) -> Result<Box<dyn Strategy>, BacktestError> + Sync,
{
    let workers = workers.max(1);
    let len = grid.len();
    let make = &make;
    let parts: Vec<Result<Vec<SweepRow>, BacktestError>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|w| {
                let range = split(len, workers, w);
                scope.spawn(move || run_range(bars, grid, range, config, make))
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| Err(BacktestError::Param("a sweep worker panicked".into())))
            })
            .collect()
    });
    let mut rows = Vec::with_capacity(len);
    for part in parts {
        rows.extend(part?);
    }
    Ok(rows)
}

/// The sweep table as JSON: axis names, then one row per point with its parameters and
/// metrics, in index order.
pub fn sweep_json(grid: &Grid, rows: &[SweepRow]) -> String {
    let mut j = Json::new();
    j.begin_object();
    j.key("format");
    j.str("nxaitick-sweep/1");
    j.key("axes");
    j.begin_array();
    for n in grid.names() {
        j.str(n);
    }
    j.end_array();
    j.key("rows");
    j.begin_array();
    for r in rows {
        j.begin_object();
        j.key("index");
        j.int(r.index as i128);
        j.key("params");
        j.begin_array();
        for &p in &r.params {
            j.float(p);
        }
        j.end_array();
        j.key("metrics");
        write_metrics(&mut j, &r.metrics);
        j.end_object();
    }
    j.end_array();
    j.end_object();
    let mut s = j.finish();
    s.push('\n');
    s
}
