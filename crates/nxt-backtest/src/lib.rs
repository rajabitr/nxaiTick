//! nxaiTick backtests.
//!
//! - [`Strategy`]: `init` registers indicators (the same engine as the chart), `on_bar`
//!   decides on each closed bar through a [`Context`] that shows bars up to that one, the
//!   indicator values, the position and the account, and places and cancels orders.
//! - [`run`] feeds bars to an [`nxt_sim::Broker`] and the strategy and returns a
//!   [`RunResult`] with trades, the equity curve and [`Metrics`].
//! - [`SignalList`] replays recorded signals; [`SmaCross`], [`RsiReversion`] and
//!   [`DonchianBreakout`] are examples.
//! - [`to_json`] writes the canonical JSON report (byte-identical on every target);
//!   [`to_html`] a self-contained HTML page.
//! - [`Runner`] runs a backtest one bar at a time, for strategies a host decides;
//!   [`StrategyKind`] builds the built-in strategies by name.
//! - [`Grid`], [`run_range`] and [`split`] run parameter sweeps in index ranges.
//! - [`parse_bars`], [`parse_signals`] and [`parse_expected_trades`] read CSV;
//!   [`compare_trades`] checks a run against trades from another engine.
//!
//! ```
//! use nxt_backtest::{parse_bars, run, to_json, RunConfig, SmaCross};
//! use nxt_sim::{Fixed, SimConfig};
//!
//! let csv = "time_ms,open,high,low,close,volume\n\
//!            0,10,11,9,10,1\n1,10,12,10,12,1\n2,12,13,11,13,1\n3,13,13,10,10,1\n4,10,10,8,8,1\n";
//! let bars = parse_bars(csv).unwrap();
//! let config = RunConfig::new(SimConfig::new(Fixed::from_int(1_000).unwrap()));
//! let result = run(&bars, &mut SmaCross::new(1, 2, Fixed::ONE), &config).unwrap();
//! assert!(to_json(&result).starts_with("{\"format\":\"nxaitick-backtest/1\""));
//! ```

mod builtin;
mod data;
mod engine;
mod metrics;
mod report;
mod strategies;
mod strategy;
mod sweep;

pub use builtin::StrategyKind;
pub use data::{
    compare_trades, parse_bars, parse_expected_trades, parse_signals, ExpectedTrade, Signal,
    SignalEntry, TradeMismatch,
};
pub use engine::{run, RunConfig, RunResult, Runner, YEAR_MS};
pub use metrics::{compute, Metrics};
pub use report::{fnv1a64, r_multiple, to_html, to_json, FORMAT};
pub use strategies::{DonchianBreakout, RsiReversion, SignalList, SmaCross};
pub use strategy::{Context, IndicatorId, Setup, SkippedSignals, Strategy};
#[cfg(not(target_arch = "wasm32"))]
pub use sweep::run_parallel;
pub use sweep::{run_range, split, sweep_json, Grid, SweepRow};

use core::fmt;

/// Why a backtest failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BacktestError {
    /// The broker refused something.
    Sim(nxt_sim::SimError),
    /// A line of input could not be read.
    Data {
        /// Line number, from 1.
        line: usize,
        /// What is wrong.
        message: String,
    },
    /// A parameter or indicator is invalid.
    Param(String),
}

impl From<nxt_sim::SimError> for BacktestError {
    fn from(e: nxt_sim::SimError) -> BacktestError {
        BacktestError::Sim(e)
    }
}

impl fmt::Display for BacktestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BacktestError::Sim(e) => write!(f, "{e}"),
            BacktestError::Data { line, message } => write!(f, "line {line}: {message}"),
            BacktestError::Param(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for BacktestError {}
