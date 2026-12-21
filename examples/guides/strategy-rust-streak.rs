//! Buy after a run of falling closes, with a stop-loss and a take-profit, and give up on
//! a trade that is still open after a number of bars.

use nxt_backtest::{BacktestError, Context, Strategy};
use nxt_sim::{Fixed, OrderRequest, Qty, Rounding, Side};

/// Long only. After `streak` closes in a row below the close before, buy `qty` at the
/// market, with a stop `stop_pct` percent below the close and a target `target_pct`
/// percent above it. A trade open for `max_bars` bars is closed.
#[derive(Clone, Debug)]
pub struct Streak {
    streak: usize,
    stop_pct: f64,
    target_pct: f64,
    max_bars: u64,
    qty: Qty,
}

impl Streak {
    pub fn new(streak: usize, stop_pct: f64, target_pct: f64, max_bars: u64, qty: Qty) -> Streak {
        Streak {
            streak,
            stop_pct,
            target_pct,
            max_bars,
            qty,
        }
    }
}

impl Strategy for Streak {
    fn name(&self) -> &str {
        "streak"
    }

    // The parameters the report shows, in a fixed order.
    fn params(&self) -> Vec<(String, String)> {
        vec![
            ("streak".into(), self.streak.to_string()),
            ("stop_pct".into(), self.stop_pct.to_string()),
            ("target_pct".into(), self.target_pct.to_string()),
            ("max_bars".into(), self.max_bars.to_string()),
            ("qty".into(), self.qty.to_string()),
        ]
    }

    fn on_bar(&mut self, ctx: &mut Context<'_>) -> Result<(), BacktestError> {
        let i = ctx.index();

        // A trade that has been open too long is closed.
        if let Some(open) = ctx.broker().trades().open() {
            if i as u64 - open.entry_bar >= self.max_bars {
                ctx.close_position()?;
            }
            return Ok(());
        }
        // One trade at a time: wait for an order that is still working.
        if ctx.working_orders().next().is_some() {
            return Ok(());
        }
        if i < self.streak {
            return Ok(());
        }
        let bars = ctx.bars();
        let falling = (i - self.streak + 1..=i).all(|k| bars[k].close < bars[k - 1].close);
        if !falling {
            return Ok(());
        }

        let close = ctx.bar().close;
        let price = |pct: f64| {
            Fixed::from_f64(1.0 + pct / 100.0)
                .and_then(|factor| close.mul(factor, Rounding::HalfEven))
                .ok_or(BacktestError::Param("a price is out of range".into()))
        };
        let order = OrderRequest::market(Side::Buy, self.qty)
            .with_stop_loss(price(-self.stop_pct)?)
            .with_take_profit(price(self.target_pct)?);
        ctx.place(order)?;
        Ok(())
    }
}
