//! Performance metrics.
//!
//! Money metrics are fixed point and exact. Ratios are `f64`, computed from the fixed-point
//! values in one fixed order of operations with `libm::sqrt`, so they are bit-identical on
//! every target.
//!
//! Definitions (a trade *wins* when its net result, after fees, is above zero and *loses*
//! when it is below zero; trades at exactly zero are break-even):
//!
//! | Metric | Definition |
//! |---|---|
//! | `net_profit` | sum of the net results of closed trades |
//! | `gross_profit` | sum of the net results of winning trades |
//! | `gross_loss` | minus the sum of the net results of losing trades (a positive number) |
//! | `profit_factor` | `gross_profit ÷ gross_loss`; none when there is no loss |
//! | `win_rate` | winning trades ÷ closed trades |
//! | `avg_win`, `avg_loss` | `gross_profit ÷ wins`, `gross_loss ÷ losses` (half to even) |
//! | `expectancy` | `net_profit ÷ trades` (half to even) |
//! | `max_drawdown` | largest fall of equity from its running peak, over the curve that starts at the initial balance and has one point per bar close |
//! | `max_drawdown_pct` | largest `(peak − equity) ÷ peak × 100` over the same curve |
//! | `max_drawdown_bars` | most bars spent below a previous peak |
//! | `sharpe` | `mean(r) ÷ sd(r) × √periods_per_year`, with `r` the per-bar simple returns of that curve, `sd` the sample deviation (divide by n − 1), risk-free rate 0 |
//! | `sortino` | `mean(r) ÷ dd × √periods_per_year`, `dd = √(Σ min(r, 0)² ÷ n)` |
//! | `exposure` | bars that ended with a position ÷ bars |
//! | `longest_losing_streak` | most losing trades in a row, in closing order (break-even trades end a streak) |

use nxt_sim::{Fixed, Money, Rounding, Trade};

use crate::BacktestError;

/// The metrics of one run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// Starting balance.
    pub initial_balance: Money,
    /// Equity at the last close.
    pub final_equity: Money,
    /// `(final_equity − initial_balance) ÷ initial_balance × 100`.
    pub return_pct: f64,
    /// Closed trades.
    pub trades: u32,
    /// Trades with a net result above zero.
    pub wins: u32,
    /// Trades with a net result below zero.
    pub losses: u32,
    /// Trades at exactly zero.
    pub breakeven: u32,
    /// Sum of net results of closed trades.
    pub net_profit: Money,
    /// Sum of net results of winning trades.
    pub gross_profit: Money,
    /// Minus the sum of net results of losing trades.
    pub gross_loss: Money,
    /// All fees paid, including those of an open trade.
    pub fees: Money,
    /// `gross_profit ÷ gross_loss`.
    pub profit_factor: Option<f64>,
    /// `wins ÷ trades`.
    pub win_rate: Option<f64>,
    /// `gross_profit ÷ wins`.
    pub avg_win: Option<Money>,
    /// `gross_loss ÷ losses`.
    pub avg_loss: Option<Money>,
    /// `net_profit ÷ trades`.
    pub expectancy: Option<Money>,
    /// Largest fall from a peak.
    pub max_drawdown: Money,
    /// Largest fall from a peak, in percent of the peak.
    pub max_drawdown_pct: f64,
    /// Most bars below a previous peak.
    pub max_drawdown_bars: u64,
    /// Annualized Sharpe ratio of per-bar returns.
    pub sharpe: Option<f64>,
    /// Annualized Sortino ratio of per-bar returns.
    pub sortino: Option<f64>,
    /// Fraction of bars that ended with a position.
    pub exposure: Option<f64>,
    /// Most losing trades in a row.
    pub longest_losing_streak: u32,
    /// Most winning trades in a row.
    pub longest_winning_streak: u32,
    /// Number of liquidations.
    pub liquidations: u32,
}

fn ovf<T>(v: Option<T>) -> Result<T, BacktestError> {
    v.ok_or(BacktestError::Sim(nxt_sim::SimError::Overflow))
}

fn ratio(a: Money, b: Money) -> f64 {
    a.to_f64() / b.to_f64()
}

/// Computes the metrics. `equity` has one point per bar close.
pub fn compute(
    initial: Money,
    equity: &[Money],
    trades: &[Trade],
    exposure_bars: u64,
    periods_per_year: u64,
    fees: Money,
    liquidations: u32,
) -> Result<Metrics, BacktestError> {
    let (mut wins, mut losses, mut breakeven) = (0_u32, 0_u32, 0_u32);
    let (mut net, mut gp, mut gl) = (Fixed::ZERO, Fixed::ZERO, Fixed::ZERO);
    let (mut lose_run, mut win_run, mut longest_lose, mut longest_win) = (0, 0, 0, 0);
    for t in trades {
        net = ovf(net.checked_add(t.net))?;
        if t.net.is_positive() {
            wins += 1;
            gp = ovf(gp.checked_add(t.net))?;
            win_run += 1;
            lose_run = 0;
        } else if t.net.is_negative() {
            losses += 1;
            gl = ovf(gl.checked_sub(t.net))?;
            lose_run += 1;
            win_run = 0;
        } else {
            breakeven += 1;
            lose_run = 0;
            win_run = 0;
        }
        longest_lose = longest_lose.max(lose_run);
        longest_win = longest_win.max(win_run);
    }
    let n_trades = trades.len() as u32;
    let count = |n: u32| Fixed::from_int(i64::from(n));
    let avg = |sum: Money, n: u32| -> Result<Option<Money>, BacktestError> {
        if n == 0 {
            return Ok(None);
        }
        Ok(Some(ovf(sum.div(ovf(count(n))?, Rounding::HalfEven))?))
    };

    // Drawdown over [initial, e0, e1, …].
    let mut peak = initial;
    let mut peak_at = 0_u64;
    let mut dd = Fixed::ZERO;
    let mut dd_pct = 0.0_f64;
    let mut dd_bars = 0_u64;
    for (k, &e) in equity.iter().enumerate() {
        let k = k as u64 + 1;
        if e >= peak {
            peak = e;
            peak_at = k;
            continue;
        }
        let fall = ovf(peak.checked_sub(e))?;
        dd = dd.max(fall);
        if peak.is_positive() {
            dd_pct = dd_pct.max(ratio(fall, peak) * 100.0);
        }
        dd_bars = dd_bars.max(k - peak_at);
    }

    // Per-bar returns.
    let (sharpe, sortino) = ratios(initial, equity, periods_per_year);

    let final_equity = equity.last().copied().unwrap_or(initial);
    let change = ovf(final_equity.checked_sub(initial))?;
    Ok(Metrics {
        initial_balance: initial,
        final_equity,
        return_pct: ratio(change, initial) * 100.0,
        trades: n_trades,
        wins,
        losses,
        breakeven,
        net_profit: net,
        gross_profit: gp,
        gross_loss: gl,
        fees,
        profit_factor: (gl.is_positive()).then(|| ratio(gp, gl)),
        win_rate: (n_trades > 0).then(|| f64::from(wins) / f64::from(n_trades)),
        avg_win: avg(gp, wins)?,
        avg_loss: avg(gl, losses)?,
        expectancy: avg(net, n_trades)?,
        max_drawdown: dd,
        max_drawdown_pct: dd_pct,
        max_drawdown_bars: dd_bars,
        sharpe,
        sortino,
        exposure: (!equity.is_empty()).then(|| exposure_bars as f64 / equity.len() as f64),
        longest_losing_streak: longest_lose,
        longest_winning_streak: longest_win,
        liquidations,
    })
}

/// Annualized Sharpe and Sortino of the per-bar simple returns. `None` with fewer than two
/// returns, a zero deviation, or a curve that touches zero.
fn ratios(initial: Money, equity: &[Money], periods_per_year: u64) -> (Option<f64>, Option<f64>) {
    let n = equity.len();
    if n < 2 {
        return (None, None);
    }
    let mut prev = initial;
    let mut sum = 0.0;
    for &e in equity {
        if !prev.is_positive() {
            return (None, None);
        }
        sum += e.to_f64() / prev.to_f64() - 1.0;
        prev = e;
    }
    let nf = n as f64;
    let mean = sum / nf;
    let (mut sq, mut down) = (0.0, 0.0);
    let mut prev = initial;
    for &e in equity {
        let r = e.to_f64() / prev.to_f64() - 1.0;
        sq += (r - mean) * (r - mean);
        if r < 0.0 {
            down += r * r;
        }
        prev = e;
    }
    let scale = libm::sqrt(periods_per_year as f64);
    let sd = libm::sqrt(sq / (nf - 1.0));
    let dd = libm::sqrt(down / nf);
    let sharpe = (sd > 0.0).then(|| mean / sd * scale);
    let sortino = (dd > 0.0).then(|| mean / dd * scale);
    (sharpe, sortino)
}
