//! Technical indicators for nxaiTick.
//!
//! An indicator is a state machine. [`Indicator::update`] takes one bar and returns the
//! indicator's outputs for that bar. A bar is either new ([`UpdateKind::New`]) or a new
//! version of the most recent bar ([`UpdateKind::ReplaceLast`]), as when a live candle
//! changes. Both cost `O(1)` amortized, and replacing a bar any number of times ends in the
//! same state, bit for bit, as feeding only its final version.
//!
//! Outputs are `f64`, `NaN` while the indicator warms up. Each indicator declares how its
//! outputs are drawn ([`OutputSpec`]) and where ([`Placement`]).
//!
//! The [`Registry`] makes indicators from a kind number or a name and a list of parameters.
//!
//! All arithmetic is plain IEEE `f64` plus the pure-Rust `libm` crate, so the results are
//! identical natively and in WebAssembly.
//!
//! ```
//! use nxt_indicators::{Bar, Registry, UpdateKind};
//!
//! let registry = Registry::new();
//! let mut rsi = registry.create_named("rsi", &[14.0]).unwrap();
//! let bar = Bar { time: 0, open: 1.0, high: 2.0, low: 0.5, close: 1.5, volume: 10.0 };
//! let out = rsi.update(&bar, UpdateKind::New);
//! assert!(out[0].is_nan()); // RSI 14 needs 15 bars
//! ```

pub mod indicators;
pub mod pieces;
mod registry;
mod spec;

pub use nxt_core::Bar;
pub use registry::{
    check, Entry, Make, ParamError, ParamErrorCode, RegisterError, Registry, BUILTINS,
    FIRST_CUSTOM_KIND,
};
pub use spec::{Fill, FillKind, Info, Level, OutputSpec, ParamSpec, Placement, PlotKind, When};

/// Whether a bar is new or replaces the most recent one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateKind {
    /// The bar follows the bars already seen.
    New,
    /// The bar is a new version of the most recent bar. On an indicator that has seen no
    /// bar yet it acts as [`UpdateKind::New`].
    ReplaceLast,
}

/// A streaming technical indicator.
///
/// `Send`, so that an engine holding indicators can be kept behind a lock and used from
/// any thread.
pub trait Indicator: Send {
    /// Takes one bar and returns the outputs for it, one value per [`Indicator::outputs`]
    /// entry. The slice is valid until the next call.
    fn update(&mut self, bar: &Bar, kind: UpdateKind) -> &[f64];

    /// Forgets every bar, as if the indicator were new.
    fn reset(&mut self);

    /// How many bars, from the start of a series without gaps, return `NaN` before every
    /// output is defined. Indicators anchored to calendar periods (VWAP, pivot points,
    /// volume profile) return 0; their warm-up depends on the bars' times.
    fn warmup(&self) -> usize;

    /// The output columns and how to draw them.
    fn outputs(&self) -> &'static [OutputSpec];

    /// Where the indicator draws by default.
    fn placement(&self) -> Placement;

    /// Filled areas between outputs.
    fn fills(&self) -> &'static [Fill] {
        &[]
    }

    /// Fixed horizontal lines, such as 30 and 70 for RSI.
    fn levels(&self) -> &'static [Level] {
        &[]
    }

    /// How many bars to shift an output when drawing it: positive draws the value of bar
    /// `i` at bar `i + offset`, into the future. The data are never shifted.
    fn offset(&self, output: usize) -> i32 {
        let _ = output;
        0
    }

    /// The horizontal profile, for indicators with a [`PlotKind::Profile`] output.
    fn profile(&self) -> Option<Profile<'_>> {
        None
    }

    /// A copy of the indicator as it is now: fed the same bars from here on, the copy
    /// returns the same outputs, bit for bit, as the original. Replay keeps such copies as
    /// checkpoints so that it can go back without computing from the first bar. `None`, the
    /// default, when the indicator cannot be copied: replay then computes it again from the
    /// first bar. Every built-in indicator gives a copy.
    fn snapshot(&self) -> Option<Box<dyn Indicator>> {
        None
    }
}

/// A volume profile: volume by price over a range of bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile<'a> {
    /// The series index of the first bar in the range.
    pub start: u64,
    /// The bottom of the lowest row.
    pub low: f64,
    /// The top of the highest row.
    pub high: f64,
    /// Volume in each row, lowest price first. All rows have the same height.
    pub volume: &'a [f64],
    /// The part of each row's volume from bars that closed at or above their open.
    pub up_volume: &'a [f64],
    /// The row with the most volume: the point of control.
    pub poc: usize,
    /// The lowest row of the value area.
    pub value_low: usize,
    /// The highest row of the value area.
    pub value_high: usize,
}
