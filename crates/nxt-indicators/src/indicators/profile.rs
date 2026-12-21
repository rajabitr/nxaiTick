//! Volume profile.

use super::averages::{anchor, ANCHOR_CHOICES};
use super::count;
use crate::pieces::Anchor;
use crate::{
    Bar, Indicator, Info, OutputSpec, ParamError, ParamSpec, Placement, PlotKind, Profile,
    UpdateKind,
};

/// Volume profile: volume by price over each period (a session volume profile), with the
/// point of control and the value area.
///
/// # The range
///
/// A profile covers the bars of one period, chosen by `anchor`: a UTC day (default), a week
/// from Monday, a UTC month, or `none` for the whole series. Each update adds the bar to the
/// current period's profile. A profile over another range, such as the visible bars, is the
/// same indicator fed those bars after a [`Indicator::reset`].
///
/// # The profile
///
/// The period's price range, from its lowest low to its highest high, is split into `rows`
/// rows of equal height. Each bar spreads its volume over the rows its high–low range
/// covers, in proportion to the overlap; a bar with no range puts it all in one row. The
/// point of control is the row with the most volume (the lowest such row on a tie). The
/// value area starts there and grows one row at a time toward the neighbor with more volume
/// (up on a tie) until it holds `value_area` percent of the volume.
///
/// # Cost
///
/// While the period's range stays the same, a bar costs `O(rows)`. When a bar widens the
/// range, every row moves, and the profile is rebuilt from the period's bars:
/// `O(bars in the period × rows)`. A range widens rarely after the start of a period, so the
/// average stays low, but this indicator is not constant-time like the others. The bars of
/// the current period are kept in a list whose capacity grows to the longest period seen;
/// after that, updates do not allocate. With `anchor = none` the list grows with the series.
///
/// # Outputs
///
/// `poc`, `vah` and `val` (the middle of the point-of-control row and the top and bottom of
/// the value area) for the period so far, and `profile`, whose column is `NaN`: the rows are
/// read with [`Indicator::profile`].
#[derive(Clone, Debug)]
pub struct VolumeProfile {
    rows: usize,
    value_area: f64,
    anchor: Anchor,
    store: Vec<StoredBar>,
    volume: Box<[f64]>,
    up: Box<[f64]>,
    saved_volume: Box<[f64]>,
    saved_up: Box<[f64]>,
    st: State,
    saved: State,
    bars: u64,
    out: [f64; 4],
}

#[derive(Clone, Copy, Debug)]
struct StoredBar {
    high: f64,
    low: f64,
    volume: f64,
    up: bool,
}

#[derive(Clone, Copy, Debug)]
struct State {
    started: bool,
    period: i64,
    /// Where the current period starts in `store`.
    start: usize,
    /// The series index of the period's first bar.
    first: u64,
    low: f64,
    high: f64,
    poc: usize,
    value_low: usize,
    value_high: usize,
}

const START: State = State {
    started: false,
    period: 0,
    start: 0,
    first: 0,
    low: f64::NAN,
    high: f64::NAN,
    poc: 0,
    value_low: 0,
    value_high: 0,
};

impl VolumeProfile {
    /// Registry entry: kind 12, `vp`, parameters `rows` (24), `value_area` (70 percent),
    /// `anchor` (day).
    pub const INFO: Info = Info {
        kind: 12,
        name: "vp",
        title: "Volume Profile",
        params: &[
            ParamSpec::int("rows", 24.0, 1.0, 1_000.0),
            ParamSpec::real("value_area", 70.0, 1.0, 100.0),
            ParamSpec::choice("anchor", 1.0, ANCHOR_CHOICES),
        ],
        outputs: &[
            OutputSpec {
                name: "poc",
                plot: PlotKind::StepLine,
                when: None,
            },
            OutputSpec {
                name: "vah",
                plot: PlotKind::StepLine,
                when: None,
            },
            OutputSpec {
                name: "val",
                plot: PlotKind::StepLine,
                when: None,
            },
            OutputSpec {
                name: "profile",
                plot: PlotKind::Profile,
                when: None,
            },
        ],
        fills: &[],
        levels: &[],
        placement: Placement::Overlay,
    };

    /// A profile with `rows` rows and a value area of `value_area` percent, restarting each
    /// `anchor` period.
    pub fn new(rows: usize, value_area: f64, anchor: Anchor) -> VolumeProfile {
        let zeros = || vec![0.0; rows].into_boxed_slice();
        VolumeProfile {
            rows,
            value_area: value_area / 100.0,
            anchor,
            store: Vec::new(),
            volume: zeros(),
            up: zeros(),
            saved_volume: zeros(),
            saved_up: zeros(),
            st: START,
            saved: START,
            bars: 0,
            out: [f64::NAN; 4],
        }
    }

    pub(crate) fn make(p: &[f64]) -> Result<Box<dyn Indicator>, ParamError> {
        Ok(Box::new(VolumeProfile::new(
            count(p[0]),
            p[1],
            anchor(p[2]),
        )))
    }

    /// The bottom of row `r` (`r == rows` gives the top of the range).
    fn edge(&self, r: usize) -> f64 {
        if r == self.rows {
            self.st.high
        } else {
            self.st.low + (self.st.high - self.st.low) * r as f64 / self.rows as f64
        }
    }

    fn row_of(&self, price: f64) -> usize {
        let height = (self.st.high - self.st.low) / self.rows as f64;
        (((price - self.st.low) / height) as usize).min(self.rows - 1)
    }

    fn spread(&mut self, b: StoredBar) {
        if b.volume == 0.0 {
            return;
        }
        let rows = if self.st.high <= self.st.low {
            (0, 0)
        } else {
            (self.row_of(b.low), self.row_of(b.high))
        };
        if rows.0 == rows.1 || b.high <= b.low {
            let r = rows.0;
            self.volume[r] += b.volume;
            if b.up {
                self.up[r] += b.volume;
            }
            return;
        }
        let span = b.high - b.low;
        for r in rows.0..=rows.1 {
            let overlap = b.high.min(self.edge(r + 1)) - b.low.max(self.edge(r));
            if overlap > 0.0 {
                let share = b.volume * overlap / span;
                self.volume[r] += share;
                if b.up {
                    self.up[r] += share;
                }
            }
        }
    }

    fn rebuild(&mut self) {
        self.volume.fill(0.0);
        self.up.fill(0.0);
        for i in self.st.start..self.store.len() {
            self.spread(self.store[i]);
        }
    }

    fn step(&mut self, bar: &Bar) {
        self.saved = self.st;
        self.saved_volume.copy_from_slice(&self.volume);
        self.saved_up.copy_from_slice(&self.up);

        let period = self.anchor.period(bar.time);
        let stored = StoredBar {
            high: bar.high,
            low: bar.low,
            volume: bar.volume,
            up: bar.close >= bar.open,
        };
        self.store.push(stored);
        if !self.st.started || period != self.st.period {
            self.st.started = true;
            self.st.period = period;
            self.st.start = self.store.len() - 1;
            self.st.first = self.bars - 1;
            self.st.low = bar.low;
            self.st.high = bar.high;
            self.rebuild();
        } else if bar.high > self.st.high || bar.low < self.st.low {
            self.st.high = self.st.high.max(bar.high);
            self.st.low = self.st.low.min(bar.low);
            self.rebuild();
        } else {
            self.spread(stored);
        }
        self.value_area();
    }

    fn value_area(&mut self) {
        let total: f64 = self.volume.iter().sum();
        if total.is_nan() || total <= 0.0 {
            self.st.poc = 0;
            self.st.value_low = 0;
            self.st.value_high = 0;
            self.out = [f64::NAN; 4];
            return;
        }
        let mut poc = 0;
        for r in 1..self.rows {
            if self.volume[r] > self.volume[poc] {
                poc = r;
            }
        }
        let target = total * self.value_area;
        let (mut lo, mut hi) = (poc, poc);
        let mut held = self.volume[poc];
        while held < target && (lo > 0 || hi + 1 < self.rows) {
            let above = if hi + 1 < self.rows {
                self.volume[hi + 1]
            } else {
                -1.0
            };
            let below = if lo > 0 { self.volume[lo - 1] } else { -1.0 };
            if above >= below {
                hi += 1;
                held += above;
            } else {
                lo -= 1;
                held += below;
            }
        }
        self.st.poc = poc;
        self.st.value_low = lo;
        self.st.value_high = hi;
        self.out = [
            (self.edge(poc) + self.edge(poc + 1)) / 2.0,
            self.edge(hi + 1),
            self.edge(lo),
            f64::NAN,
        ];
    }

    fn undo(&mut self) {
        self.store.pop();
        self.st = self.saved;
        self.volume.copy_from_slice(&self.saved_volume);
        self.up.copy_from_slice(&self.saved_up);
    }
}

impl Indicator for VolumeProfile {
    #[cfg(feature = "snapshot")]
    fn snapshot(&self) -> Option<Box<dyn Indicator>> {
        Some(Box::new(self.clone()))
    }

    fn update(&mut self, bar: &Bar, kind: UpdateKind) -> &[f64] {
        if kind == UpdateKind::ReplaceLast && self.bars > 0 {
            self.undo();
        } else {
            self.bars += 1;
            // The previous bar is final now, so the bars of earlier periods are no longer
            // needed to undo it.
            if self.st.start > 0 {
                self.store.drain(..self.st.start);
                self.st.start = 0;
            }
        }
        self.step(bar);
        &self.out
    }

    fn reset(&mut self) {
        self.store.clear();
        self.volume.fill(0.0);
        self.up.fill(0.0);
        self.st = START;
        self.saved = START;
        self.bars = 0;
        self.out = [f64::NAN; 4];
    }

    fn warmup(&self) -> usize {
        0
    }

    fn outputs(&self) -> &'static [OutputSpec] {
        VolumeProfile::INFO.outputs
    }

    fn placement(&self) -> Placement {
        VolumeProfile::INFO.placement
    }

    fn profile(&self) -> Option<Profile<'_>> {
        if !self.st.started {
            return None;
        }
        Some(Profile {
            start: self.st.first,
            low: self.st.low,
            high: self.st.high,
            volume: &self.volume,
            up_volume: &self.up,
            poc: self.st.poc,
            value_low: self.st.value_low,
            value_high: self.st.value_high,
        })
    }
}
