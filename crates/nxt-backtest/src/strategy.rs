//! The strategy contract and the context a strategy sees on each bar.

use nxt_indicators::{Indicator, Registry, UpdateKind};
use nxt_sim::{Broker, Money, Order, OrderId, OrderRequest, Position, SimBar};

use crate::BacktestError;

/// A trading strategy.
///
/// [`Strategy::init`] runs once, before the first bar, and registers indicators.
/// [`Strategy::on_bar`] runs after each bar closes: the broker has already filled what
/// that bar filled, the indicators include the bar, and the context shows no later bar.
/// Orders placed there can fill from the next bar on (or at once at this bar's close,
/// for market orders under the `signal-close` policy).
pub trait Strategy {
    /// A short name for reports.
    fn name(&self) -> &str;

    /// Parameters for reports, in a fixed order.
    fn params(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Registers indicators.
    fn init(&mut self, setup: &mut Setup) -> Result<(), BacktestError> {
        let _ = setup;
        Ok(())
    }

    /// Decides on the bar that just closed.
    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError>;

    /// The recorded signals this strategy did not act on, by reason, after a run. Only
    /// the signals replay has any; the default is none.
    fn skipped_signals(&self) -> SkippedSignals {
        SkippedSignals::default()
    }
}

/// How many recorded signals a replay did not act on, by reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkippedSignals {
    /// Signals in the replay.
    pub total: u32,
    /// Signals whose time is not the open time of a bar (or is before the first bar).
    pub no_bar: u32,
    /// Signals that came while a position was open or an entry order was working.
    pub busy: u32,
    /// Signals later than the last bar, never reached.
    pub after_last_bar: u32,
}

impl SkippedSignals {
    /// All skipped signals.
    pub fn count(&self) -> u32 {
        self.no_bar + self.busy + self.after_last_bar
    }
}

/// A handle to an indicator registered in [`Setup`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndicatorId(usize);

pub(crate) struct Slot {
    indicator: Box<dyn Indicator>,
    current: Vec<f64>,
    previous: Vec<f64>,
}

/// Indicator registration, before the first bar.
pub struct Setup {
    registry: Registry,
    pub(crate) slots: Vec<Slot>,
}

impl Setup {
    pub(crate) fn new() -> Setup {
        Setup {
            registry: Registry::new(),
            slots: Vec::new(),
        }
    }

    /// Adds an indicator by its registry name (`sma`, `rsi`, `donchian`, …) and parameters.
    /// The engine updates it with every bar before the strategy runs.
    pub fn indicator(&mut self, name: &str, params: &[f64]) -> Result<IndicatorId, BacktestError> {
        let indicator = self
            .registry
            .create_named(name, params)
            .map_err(|e| BacktestError::Param(format!("{name}: {e:?}")))?;
        let n = indicator.outputs().len();
        self.slots.push(Slot {
            indicator,
            current: vec![f64::NAN; n],
            previous: vec![f64::NAN; n],
        });
        Ok(IndicatorId(self.slots.len() - 1))
    }
}

pub(crate) fn update_slots(slots: &mut [Slot], bar: &nxt_core::Bar) {
    for s in slots {
        let out = s.indicator.update(bar, UpdateKind::New);
        core::mem::swap(&mut s.current, &mut s.previous);
        s.current.copy_from_slice(out);
    }
}

/// What a strategy sees and can do on one bar.
pub struct Context<'a> {
    pub(crate) bars: &'a [SimBar],
    pub(crate) broker: &'a mut Broker,
    pub(crate) slots: &'a [Slot],
}

impl Context<'_> {
    /// The index of the bar that just closed.
    pub fn index(&self) -> usize {
        self.bars.len() - 1
    }

    /// The bar that just closed.
    pub fn bar(&self) -> &SimBar {
        &self.bars[self.bars.len() - 1]
    }

    /// All bars up to and including the one that just closed.
    pub fn bars(&self) -> &[SimBar] {
        self.bars
    }

    /// An indicator output on this bar (`NaN` during warm-up).
    pub fn value(&self, id: IndicatorId, output: usize) -> f64 {
        self.slots[id.0]
            .current
            .get(output)
            .copied()
            .unwrap_or(f64::NAN)
    }

    /// An indicator output on the previous bar.
    pub fn previous(&self, id: IndicatorId, output: usize) -> f64 {
        self.slots[id.0]
            .previous
            .get(output)
            .copied()
            .unwrap_or(f64::NAN)
    }

    /// The position.
    pub fn position(&self) -> Position {
        self.broker.position()
    }

    /// The cash balance.
    pub fn balance(&self) -> Money {
        self.broker.balance()
    }

    /// Equity at this bar's close.
    pub fn equity(&self) -> Result<Money, BacktestError> {
        Ok(self.broker.equity(self.bar().close)?)
    }

    /// Places an order.
    pub fn place(&mut self, request: OrderRequest) -> Result<OrderId, BacktestError> {
        Ok(self.broker.place(request)?)
    }

    /// Cancels a working order; returns whether it was working.
    pub fn cancel(&mut self, id: OrderId) -> bool {
        self.broker.cancel(id)
    }

    /// Cancels every working order.
    pub fn cancel_all(&mut self) {
        self.broker.cancel_all();
    }

    /// Closes the whole position with a reduce-only market order.
    pub fn close_position(&mut self) -> Result<Option<OrderId>, BacktestError> {
        Ok(self.broker.close_position()?)
    }

    /// Orders still working.
    pub fn working_orders(&self) -> impl Iterator<Item = &Order> + '_ {
        self.broker.working_orders()
    }

    /// Read access to the broker: fills, trades, margin.
    pub fn broker(&self) -> &Broker {
        self.broker
    }
}
