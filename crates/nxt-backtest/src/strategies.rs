//! Built-in strategies: a replay of recorded signals and three examples.

use nxt_sim::{Fixed, OrderId, OrderRequest, OrderStatus, Qty, Side};

use crate::data::{Signal, SignalEntry};
use crate::strategy::{Context, IndicatorId, Setup, SkippedSignals, Strategy};
use crate::BacktestError;

/// Replays recorded signals: on the close of the signal's bar it places the entry with its
/// stop-loss and take-profit. One trade at a time: a signal that arrives while a position
/// or an entry order is open is skipped and counted.
///
/// `max_bars` closes the position with a market order on the close of the bar that many
/// bars after the entry fill (filled at that close under `signal-close`, at the next open
/// otherwise). `expiry_bars` cancels an entry that has not filled after that many bars.
#[derive(Clone, Debug)]
pub struct SignalList {
    signals: Vec<Signal>,
    next: usize,
    pending: Option<(OrderId, usize, Signal)>,
    max_bars: Option<u32>,
    no_bar: u32,
    busy: u32,
}

impl SignalList {
    /// A replay of `signals` (sorted by time here).
    pub fn new(mut signals: Vec<Signal>) -> SignalList {
        signals.sort_by_key(|s| s.time);
        SignalList {
            signals,
            next: 0,
            pending: None,
            max_bars: None,
            no_bar: 0,
            busy: 0,
        }
    }

    /// Signals skipped so far because a trade was open or their bar was not in the data.
    /// Signals after the last bar are not counted here; see
    /// [`Strategy::skipped_signals`], which includes them once the run is over.
    pub fn skipped(&self) -> u32 {
        self.no_bar + self.busy
    }
}

impl Strategy for SignalList {
    fn name(&self) -> &str {
        "signals"
    }

    fn params(&self) -> Vec<(String, String)> {
        vec![("signals".into(), self.signals.len().to_string())]
    }

    fn skipped_signals(&self) -> SkippedSignals {
        SkippedSignals {
            total: self.signals.len() as u32,
            no_bar: self.no_bar,
            busy: self.busy,
            after_last_bar: (self.signals.len() - self.next) as u32,
        }
    }

    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError> {
        let i = ctx.index();
        let time = ctx.bar().time;
        if let Some((id, placed, signal)) = self.pending {
            match ctx.broker().order(id).map(|o| o.status) {
                Some(OrderStatus::Working) => {
                    if signal.expiry_bars.is_some_and(|n| i - placed >= n as usize) {
                        ctx.cancel(id);
                        self.pending = None;
                    }
                }
                Some(OrderStatus::Filled) => {
                    self.max_bars = signal.max_bars;
                    self.pending = None;
                }
                _ => self.pending = None,
            }
        }
        if let (Some(m), Some(open)) = (self.max_bars, ctx.broker().trades().open()) {
            if i as u64 - open.entry_bar >= u64::from(m) {
                ctx.close_position()?;
                self.max_bars = None;
            }
        }
        if ctx.position().is_flat() && self.pending.is_none() {
            self.max_bars = None;
        }
        while let Some(&s) = self.signals.get(self.next) {
            if s.time > time {
                break;
            }
            self.next += 1;
            let busy = !ctx.position().is_flat() || self.pending.is_some();
            if s.time < time {
                self.no_bar += 1;
                continue;
            }
            if busy {
                self.busy += 1;
                continue;
            }
            let mut r = match s.entry {
                SignalEntry::Market => OrderRequest::market(s.side, s.qty),
                SignalEntry::Limit(p) => OrderRequest::limit(s.side, s.qty, p),
                SignalEntry::Stop(p) => OrderRequest::stop(s.side, s.qty, p),
            };
            r.stop_loss = s.stop;
            r.take_profit = s.target;
            let id = ctx.place(r)?;
            match ctx.broker().order(id).map(|o| o.status) {
                Some(OrderStatus::Working) => self.pending = Some((id, i, s)),
                Some(OrderStatus::Filled) => self.max_bars = s.max_bars,
                _ => {}
            }
        }
        Ok(())
    }
}

fn pos_qty(ctx: &Context<'_>) -> Result<Qty, BacktestError> {
    ctx.position()
        .qty
        .checked_abs()
        .ok_or(BacktestError::Sim(nxt_sim::SimError::Overflow))
}

fn plus(a: Qty, b: Qty) -> Result<Qty, BacktestError> {
    a.checked_add(b)
        .ok_or(BacktestError::Sim(nxt_sim::SimError::Overflow))
}

/// Moving-average crossover, always in the market once started: long when the fast SMA
/// crosses above the slow one, short when it crosses below. Market orders.
#[derive(Clone, Debug)]
pub struct SmaCross {
    fast: usize,
    slow: usize,
    qty: Qty,
    ids: Option<(IndicatorId, IndicatorId)>,
}

impl SmaCross {
    /// Fast and slow lengths and the quantity of each position.
    pub fn new(fast: usize, slow: usize, qty: Qty) -> SmaCross {
        SmaCross {
            fast,
            slow,
            qty,
            ids: None,
        }
    }
}

impl Strategy for SmaCross {
    fn name(&self) -> &str {
        "sma_cross"
    }

    fn params(&self) -> Vec<(String, String)> {
        vec![
            ("fast".into(), self.fast.to_string()),
            ("slow".into(), self.slow.to_string()),
            ("qty".into(), self.qty.to_string()),
        ]
    }

    fn init(&mut self, setup: &mut Setup) -> Result<(), BacktestError> {
        let f = setup.indicator("sma", &[self.fast as f64])?;
        let s = setup.indicator("sma", &[self.slow as f64])?;
        self.ids = Some((f, s));
        Ok(())
    }

    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError> {
        let Some((f, s)) = self.ids else {
            return Ok(());
        };
        let (cf, cs, pf, ps) = (
            ctx.value(f, 0),
            ctx.value(s, 0),
            ctx.previous(f, 0),
            ctx.previous(s, 0),
        );
        if cf.is_nan() || cs.is_nan() || pf.is_nan() || ps.is_nan() {
            return Ok(());
        }
        let q = ctx.position().qty;
        if pf <= ps && cf > cs && !q.is_positive() {
            let qty = plus(self.qty, pos_qty(ctx)?)?;
            ctx.place(OrderRequest::market(Side::Buy, qty))?;
        } else if pf >= ps && cf < cs && !q.is_negative() {
            let qty = plus(self.qty, pos_qty(ctx)?)?;
            ctx.place(OrderRequest::market(Side::Sell, qty))?;
        }
        Ok(())
    }
}

/// RSI mean reversion, long only: buy when the RSI closes below `lower`, sell when it
/// closes above `exit`.
#[derive(Clone, Debug)]
pub struct RsiReversion {
    length: usize,
    lower: f64,
    exit: f64,
    qty: Qty,
    id: Option<IndicatorId>,
}

impl RsiReversion {
    /// RSI length, entry and exit levels, quantity.
    pub fn new(length: usize, lower: f64, exit: f64, qty: Qty) -> RsiReversion {
        RsiReversion {
            length,
            lower,
            exit,
            qty,
            id: None,
        }
    }
}

impl Strategy for RsiReversion {
    fn name(&self) -> &str {
        "rsi_reversion"
    }

    fn params(&self) -> Vec<(String, String)> {
        vec![
            ("length".into(), self.length.to_string()),
            ("lower".into(), self.lower.to_string()),
            ("exit".into(), self.exit.to_string()),
            ("qty".into(), self.qty.to_string()),
        ]
    }

    fn init(&mut self, setup: &mut Setup) -> Result<(), BacktestError> {
        self.id = Some(setup.indicator("rsi", &[self.length as f64])?);
        Ok(())
    }

    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError> {
        let Some(id) = self.id else {
            return Ok(());
        };
        let rsi = ctx.value(id, 0);
        if rsi.is_nan() {
            return Ok(());
        }
        let flat = ctx.position().is_flat();
        let idle = ctx.working_orders().next().is_none();
        if flat && idle && rsi < self.lower {
            ctx.place(OrderRequest::market(Side::Buy, self.qty))?;
        } else if !flat && idle && rsi > self.exit {
            ctx.close_position()?;
        }
        Ok(())
    }
}

/// Donchian channel breakout with stop orders: when flat, a buy stop at the highest high
/// and a sell stop at the lowest low of the last `entry` bars (one cancels the other); in a
/// position, a reduce-only stop at the opposite side of the `exit`-bar channel. Orders are
/// replaced on every bar.
#[derive(Clone, Debug)]
pub struct DonchianBreakout {
    entry: usize,
    exit: usize,
    qty: Qty,
    ids: Option<(IndicatorId, IndicatorId)>,
}

impl DonchianBreakout {
    /// Entry and exit channel lengths, quantity.
    pub fn new(entry: usize, exit: usize, qty: Qty) -> DonchianBreakout {
        DonchianBreakout {
            entry,
            exit,
            qty,
            ids: None,
        }
    }
}

impl Strategy for DonchianBreakout {
    fn name(&self) -> &str {
        "donchian_breakout"
    }

    fn params(&self) -> Vec<(String, String)> {
        vec![
            ("entry".into(), self.entry.to_string()),
            ("exit".into(), self.exit.to_string()),
            ("qty".into(), self.qty.to_string()),
        ]
    }

    fn init(&mut self, setup: &mut Setup) -> Result<(), BacktestError> {
        let e = setup.indicator("donchian", &[self.entry as f64])?;
        let x = setup.indicator("donchian", &[self.exit as f64])?;
        self.ids = Some((e, x));
        Ok(())
    }

    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError> {
        let Some((e, x)) = self.ids else {
            return Ok(());
        };
        let price = |v: f64| Fixed::from_f64(v).filter(|p| p.is_positive());
        let (Some(upper), Some(lower), Some(exit_upper), Some(exit_lower)) = (
            price(ctx.value(e, 1)),
            price(ctx.value(e, 2)),
            price(ctx.value(x, 1)),
            price(ctx.value(x, 2)),
        ) else {
            return Ok(());
        };
        ctx.cancel_all();
        let q = ctx.position().qty;
        if q.is_zero() {
            ctx.place(OrderRequest::stop(Side::Buy, self.qty, upper).with_oco(1))?;
            ctx.place(OrderRequest::stop(Side::Sell, self.qty, lower).with_oco(1))?;
        } else if q.is_positive() {
            ctx.place(OrderRequest::stop(Side::Sell, pos_qty(ctx)?, exit_lower).reduce_only())?;
        } else {
            ctx.place(OrderRequest::stop(Side::Buy, pos_qty(ctx)?, exit_upper).reduce_only())?;
        }
        Ok(())
    }
}
