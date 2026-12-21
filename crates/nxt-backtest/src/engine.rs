//! The backtest loop.

use nxt_sim::{Broker, Money, OpenTrade, SimBar, SimConfig, Trade};

use crate::metrics::{compute, Metrics};
use crate::strategy::{update_slots, Context, Setup, Slot, Strategy};
use crate::BacktestError;

/// Milliseconds in a 365-day year, the default for annualizing per-bar ratios (markets that
/// trade every day, such as crypto).
pub const YEAR_MS: i64 = 365 * 24 * 60 * 60 * 1000;

/// How to run a backtest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunConfig {
    /// Broker settings.
    pub sim: SimConfig,
    /// Close an open position at the last bar's close (booked as `end_of_data`). Without
    /// it, the open trade is reported apart and left out of the trade metrics.
    pub close_at_end: bool,
    /// Bars per year for annualizing Sharpe and Sortino. `None`: a 365-day year divided by
    /// the spacing of the first two bars.
    pub periods_per_year: Option<u64>,
}

impl RunConfig {
    /// Defaults: the given broker settings, keep an open position open, derive periods per
    /// year from the bars.
    pub fn new(sim: SimConfig) -> RunConfig {
        RunConfig {
            sim,
            close_at_end: false,
            periods_per_year: None,
        }
    }
}

/// Everything a run produced.
#[derive(Clone, Debug)]
pub struct RunResult {
    /// Strategy name.
    pub strategy: String,
    /// Strategy parameters.
    pub params: Vec<(String, String)>,
    /// The run settings.
    pub config: RunConfig,
    /// Number of bars.
    pub bars: usize,
    /// Open time of the first bar (0 without bars).
    pub first_time: i64,
    /// Open time of the last bar.
    pub last_time: i64,
    /// Spacing of the first two bars in milliseconds (0 with fewer than two bars).
    pub interval_ms: i64,
    /// Bars per year used for the ratios.
    pub periods_per_year: u64,
    /// Closed trades in closing order.
    pub trades: Vec<Trade>,
    /// The trade still open at the end.
    pub open_trade: Option<OpenTrade>,
    /// Equity at each bar's close, after the strategy acted on that bar.
    pub equity: Vec<Money>,
    /// Bars that ended with a position.
    pub exposure_bars: u64,
    /// Number of fills.
    pub fills: usize,
    /// Number of liquidations.
    pub liquidations: u32,
    /// Final cash balance.
    pub balance: Money,
    /// The metrics.
    pub metrics: Metrics,
}

/// Runs `strategy` over `bars`.
pub fn run(
    bars: &[SimBar],
    strategy: &mut dyn Strategy,
    config: &RunConfig,
) -> Result<RunResult, BacktestError> {
    let mut runner = Runner::new(bars, strategy, config)?;
    runner.step(strategy, usize::MAX)?;
    runner.finish(strategy)
}

/// A backtest that runs one bar at a time, so a host can drive it: decide each bar in its
/// own language, report progress, or stop it.
///
/// Each bar is [`Runner::begin_bar`] (the broker fills what the bar fills, the indicators
/// take it), then the decision through [`Runner::context`], then [`Runner::end_bar`] (the
/// equity at the close). [`run`] is [`Runner::step`] over every bar, then
/// [`Runner::finish`].
pub struct Runner<B: AsRef<[SimBar]>> {
    bars: B,
    config: RunConfig,
    broker: Broker,
    slots: Vec<Slot>,
    equity: Vec<Money>,
    exposure_bars: u64,
    /// The next bar to begin.
    next: usize,
    /// A bar has begun and has not ended.
    open: bool,
}

impl<B: AsRef<[SimBar]>> Runner<B> {
    /// A runner over `bars` that has run `strategy.init` and no bar yet.
    pub fn new(
        bars: B,
        strategy: &mut dyn Strategy,
        config: &RunConfig,
    ) -> Result<Runner<B>, BacktestError> {
        let broker = Broker::new(config.sim)?;
        let mut setup = Setup::new();
        strategy.init(&mut setup)?;
        let equity = Vec::with_capacity(bars.as_ref().len());
        Ok(Runner {
            bars,
            config: *config,
            broker,
            slots: setup.slots,
            equity,
            exposure_bars: 0,
            next: 0,
            open: false,
        })
    }

    /// Number of bars in the run.
    pub fn len(&self) -> usize {
        self.bars.as_ref().len()
    }

    /// Whether the run has no bars.
    pub fn is_empty(&self) -> bool {
        self.bars.as_ref().is_empty()
    }

    /// Bars that have ended.
    pub fn done(&self) -> usize {
        self.next - usize::from(self.open)
    }

    /// Whether every bar has ended.
    pub fn is_finished(&self) -> bool {
        self.next == self.len() && !self.open
    }

    /// The broker of the run.
    pub fn broker(&self) -> &Broker {
        &self.broker
    }

    /// Feeds the next bar to the broker and the indicators and returns its index, or
    /// `None` when every bar has been fed. A bar that has begun must end before the next.
    pub fn begin_bar(&mut self) -> Result<Option<usize>, BacktestError> {
        if self.open {
            return Err(BacktestError::Param("the bar before has not ended".into()));
        }
        let i = self.next;
        let Some(bar) = self.bars.as_ref().get(i) else {
            return Ok(None);
        };
        self.broker.on_bar(bar)?;
        update_slots(&mut self.slots, &bar.to_bar());
        self.next += 1;
        self.open = true;
        Ok(Some(i))
    }

    /// What the strategy sees on the bar that has begun.
    pub fn context(&mut self) -> Context<'_> {
        let end = self.next.max(1).min(self.len());
        Context {
            bars: &self.bars.as_ref()[..end],
            broker: &mut self.broker,
            slots: &self.slots,
        }
    }

    /// Ends the bar that has begun: records the equity at its close.
    pub fn end_bar(&mut self) -> Result<(), BacktestError> {
        if !self.open {
            return Ok(());
        }
        let close = self.bars.as_ref()[self.next - 1].close;
        self.equity.push(self.broker.equity(close)?);
        if !self.broker.position().is_flat() {
            self.exposure_bars += 1;
        }
        self.open = false;
        Ok(())
    }

    /// Runs up to `max` bars with `strategy` deciding each one. Returns whether every bar
    /// has ended.
    pub fn step(&mut self, strategy: &mut dyn Strategy, max: usize) -> Result<bool, BacktestError> {
        for _ in 0..max {
            if self.begin_bar()?.is_none() {
                break;
            }
            strategy.on_bar(&mut self.context())?;
            self.end_bar()?;
        }
        Ok(self.is_finished())
    }

    /// The result, with `strategy`'s name and parameters. Bars that were not run are left
    /// out, as if the data ended at the last bar that ended.
    pub fn finish(mut self, strategy: &dyn Strategy) -> Result<RunResult, BacktestError> {
        self.end_bar()?;
        let done = self.done();
        let config = self.config;
        let bars = &self.bars.as_ref()[..done];
        let mut broker = self.broker;
        let mut equity = self.equity;
        if config.close_at_end {
            broker.close_at_last_close()?;
            if let (Some(last), Some(bar)) = (equity.last_mut(), bars.last()) {
                *last = broker.equity(bar.close)?;
            }
        }
        let interval_ms = match bars {
            [a, b, ..] => b.time - a.time,
            _ => 0,
        };
        let periods_per_year = config.periods_per_year.unwrap_or(if interval_ms > 0 {
            (YEAR_MS / interval_ms).max(1) as u64
        } else {
            1
        });
        let trades = broker.trades().closed().to_vec();
        let metrics = compute(
            config.sim.initial_balance,
            &equity,
            &trades,
            self.exposure_bars,
            periods_per_year,
            broker.fees_paid(),
            broker.liquidations(),
        )?;
        Ok(RunResult {
            strategy: strategy.name().to_string(),
            params: strategy.params(),
            config,
            bars: bars.len(),
            first_time: bars.first().map_or(0, |b| b.time),
            last_time: bars.last().map_or(0, |b| b.time),
            interval_ms,
            periods_per_year,
            trades,
            open_trade: broker.trades().open().copied(),
            equity,
            exposure_bars: self.exposure_bars,
            fills: broker.fills().len(),
            liquidations: broker.liquidations(),
            balance: broker.balance(),
            metrics,
        })
    }
}
