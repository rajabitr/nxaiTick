//! Text formats: bars, recorded signals and expected trades, all CSV with a header line.
//!
//! | File | Columns |
//! |---|---|
//! | Bars | `time_ms,open,high,low,close,volume` |
//! | Signals | `time_ms,side,entry,entry_price,stop,target,qty,max_bars,expiry_bars` |
//! | Expected trades | `entry_time_ms,side,entry_price,exit_time_ms,exit_price,exit_reason` |
//!
//! Numbers are plain decimals with at most 8 decimal places and are read exactly into
//! fixed point. `side` is `buy` or `sell`; `entry` is `market`, `limit` or `stop`. Empty
//! fields mean "none". The signal's `time_ms` is the open time of the bar on whose close the
//! signal was decided.

use nxt_sim::{Fixed, Price, Qty, Side, SimBar, Trade};

use crate::BacktestError;

fn err(line: usize, message: impl Into<String>) -> BacktestError {
    BacktestError::Data {
        line,
        message: message.into(),
    }
}

fn rows(text: &str) -> impl Iterator<Item = (usize, Vec<&str>)> {
    text.lines()
        .enumerate()
        .skip(1)
        .map(|(i, l)| (i + 1, l.trim_end_matches('\r')))
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(n, l)| (n, l.split(',').map(str::trim).collect()))
}

fn num(line: usize, field: &str, name: &str) -> Result<Fixed, BacktestError> {
    Fixed::parse(field).ok_or_else(|| err(line, format!("{name}: not a decimal: {field:?}")))
}

fn opt_num(line: usize, field: &str, name: &str) -> Result<Option<Fixed>, BacktestError> {
    if field.is_empty() {
        Ok(None)
    } else {
        num(line, field, name).map(Some)
    }
}

fn int(line: usize, field: &str, name: &str) -> Result<i64, BacktestError> {
    field
        .parse::<i64>()
        .map_err(|_| err(line, format!("{name}: not an integer: {field:?}")))
}

fn opt_u32(line: usize, field: &str, name: &str) -> Result<Option<u32>, BacktestError> {
    if field.is_empty() {
        return Ok(None);
    }
    field
        .parse::<u32>()
        .map(Some)
        .map_err(|_| err(line, format!("{name}: not a count: {field:?}")))
}

fn side(line: usize, field: &str) -> Result<Side, BacktestError> {
    match field {
        "buy" => Ok(Side::Buy),
        "sell" => Ok(Side::Sell),
        _ => Err(err(line, format!("side must be buy or sell: {field:?}"))),
    }
}

fn want(line: usize, cols: &[&str], n: usize) -> Result<(), BacktestError> {
    if cols.len() == n {
        Ok(())
    } else {
        Err(err(
            line,
            format!("expected {n} fields, found {}", cols.len()),
        ))
    }
}

/// Reads bars. Times must increase and each bar must be consistent ([`SimBar::is_valid`]).
pub fn parse_bars(text: &str) -> Result<Vec<SimBar>, BacktestError> {
    let mut out: Vec<SimBar> = Vec::new();
    for (line, c) in rows(text) {
        want(line, &c, 6)?;
        let bar = SimBar {
            time: int(line, c[0], "time_ms")?,
            open: num(line, c[1], "open")?,
            high: num(line, c[2], "high")?,
            low: num(line, c[3], "low")?,
            close: num(line, c[4], "close")?,
            volume: num(line, c[5], "volume")?,
        };
        if !bar.is_valid() {
            return Err(err(
                line,
                "inconsistent bar: need 0 < low <= open, close <= high",
            ));
        }
        if out.last().is_some_and(|p| p.time >= bar.time) {
            return Err(err(line, "times must increase"));
        }
        out.push(bar);
    }
    Ok(out)
}

/// How a recorded signal enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalEntry {
    /// A market order.
    Market,
    /// A limit order at the price.
    Limit(Price),
    /// A stop order at the price.
    Stop(Price),
}

/// One recorded signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signal {
    /// Open time of the bar on whose close the signal was decided.
    pub time: i64,
    /// Buy (long) or sell (short).
    pub side: Side,
    /// How it enters.
    pub entry: SignalEntry,
    /// Stop-loss price.
    pub stop: Option<Price>,
    /// Take-profit price.
    pub target: Option<Price>,
    /// Quantity.
    pub qty: Qty,
    /// Close the position at the close of the bar this many bars after the entry fill.
    pub max_bars: Option<u32>,
    /// Cancel an unfilled entry after this many bars.
    pub expiry_bars: Option<u32>,
}

/// Reads signals, sorted by time (stable for equal times).
pub fn parse_signals(text: &str) -> Result<Vec<Signal>, BacktestError> {
    let mut out = Vec::new();
    for (line, c) in rows(text) {
        want(line, &c, 9)?;
        let price = opt_num(line, c[3], "entry_price")?;
        let entry = match (c[2], price) {
            ("market", _) => SignalEntry::Market,
            ("limit", Some(p)) => SignalEntry::Limit(p),
            ("stop", Some(p)) => SignalEntry::Stop(p),
            ("limit" | "stop", None) => return Err(err(line, "limit and stop need entry_price")),
            (other, _) => return Err(err(line, format!("unknown entry {other:?}"))),
        };
        out.push(Signal {
            time: int(line, c[0], "time_ms")?,
            side: side(line, c[1])?,
            entry,
            stop: opt_num(line, c[4], "stop")?,
            target: opt_num(line, c[5], "target")?,
            qty: num(line, c[6], "qty")?,
            max_bars: opt_u32(line, c[7], "max_bars")?,
            expiry_bars: opt_u32(line, c[8], "expiry_bars")?,
        });
    }
    out.sort_by_key(|s| s.time);
    Ok(out)
}

/// A trade another engine produced on the same bars and signals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpectedTrade {
    /// Open time of the entry bar.
    pub entry_time: i64,
    /// Long (`Buy`) or short (`Sell`).
    pub side: Side,
    /// Entry price.
    pub entry_price: Price,
    /// Open time of the exit bar.
    pub exit_time: i64,
    /// Exit price.
    pub exit_price: Price,
    /// `stop_loss`, `take_profit`, `signal`, `liquidation` or `end_of_data`.
    pub exit_reason: String,
}

/// Reads expected trades.
pub fn parse_expected_trades(text: &str) -> Result<Vec<ExpectedTrade>, BacktestError> {
    let mut out = Vec::new();
    for (line, c) in rows(text) {
        want(line, &c, 6)?;
        out.push(ExpectedTrade {
            entry_time: int(line, c[0], "entry_time_ms")?,
            side: side(line, c[1])?,
            entry_price: num(line, c[2], "entry_price")?,
            exit_time: int(line, c[3], "exit_time_ms")?,
            exit_price: num(line, c[4], "exit_price")?,
            exit_reason: c[5].to_string(),
        });
    }
    Ok(out)
}

/// One difference between actual and expected trades.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TradeMismatch {
    /// Position in the lists, from 0.
    pub index: usize,
    /// What differs, such as `exit_price: 101 != 102`.
    pub detail: String,
}

/// Compares trade lists in order, field by field (prices exactly). An empty result means the
/// lists agree trade for trade.
pub fn compare_trades(actual: &[Trade], expected: &[ExpectedTrade]) -> Vec<TradeMismatch> {
    let mut out = Vec::new();
    for (index, (a, e)) in actual.iter().zip(expected).enumerate() {
        let mut diff = |name: &str, x: String, y: String| {
            if x != y {
                out.push(TradeMismatch {
                    index,
                    detail: format!("{name}: {x} != {y}"),
                });
            }
        };
        diff(
            "entry_time",
            a.entry_time.to_string(),
            e.entry_time.to_string(),
        );
        diff("side", a.side.as_str().into(), e.side.as_str().into());
        diff(
            "entry_price",
            a.entry_price.to_string(),
            e.entry_price.to_string(),
        );
        diff(
            "exit_time",
            a.exit_time.to_string(),
            e.exit_time.to_string(),
        );
        diff(
            "exit_price",
            a.exit_price.to_string(),
            e.exit_price.to_string(),
        );
        diff(
            "exit_reason",
            a.exit_reason.as_str().into(),
            e.exit_reason.clone(),
        );
    }
    if actual.len() != expected.len() {
        out.push(TradeMismatch {
            index: actual.len().min(expected.len()),
            detail: format!("count: {} != {}", actual.len(), expected.len()),
        });
    }
    out
}
