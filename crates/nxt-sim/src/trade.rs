//! Round-trip trades built from fills.
//!
//! With one netted position, a trade starts when the position leaves zero and ends when it
//! returns to zero or changes side. A fill that turns a long into a short closes one trade
//! and opens the next; its fee is split between them in proportion to quantity.

use crate::fixed::{Fixed, Money, Price, Qty, Rounding};
use crate::order::{Fill, Role, Side};
use crate::SimError;

/// A closed round trip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trade {
    /// Number of the trade, from 1, in the order trades opened.
    pub id: u32,
    /// `Buy` for a long trade, `Sell` for a short one.
    pub side: Side,
    /// Total quantity entered (the sum of all fills that opened or added).
    pub qty: Qty,
    /// Index of the bar of the first entry fill.
    pub entry_bar: u64,
    /// Open time of that bar.
    pub entry_time: i64,
    /// Quantity-weighted average entry price, rounded half to even.
    pub entry_price: Price,
    /// Index of the bar of the last exit fill.
    pub exit_bar: u64,
    /// Open time of that bar.
    pub exit_time: i64,
    /// Quantity-weighted average exit price, rounded half to even.
    pub exit_price: Price,
    /// Sum of realized results of the exit fills, before fees.
    pub gross: Money,
    /// Fees of the entry and exit fills.
    pub fees: Money,
    /// `gross − fees`.
    pub net: Money,
    /// The role of the fill that closed the trade.
    pub exit_reason: Role,
    /// The stop-loss attached to the first entry, if any.
    pub initial_stop: Option<Price>,
    /// The tag of the first entry order.
    pub entry_tag: u32,
}

impl Trade {
    /// Bars between entry and exit fills.
    pub fn bars_held(&self) -> u64 {
        self.exit_bar.saturating_sub(self.entry_bar)
    }
}

/// The trade that is still open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenTrade {
    /// Number of the trade.
    pub id: u32,
    /// Long or short.
    pub side: Side,
    /// Quantity entered so far.
    pub entry_qty: Qty,
    /// Value of the entries, `Σ quantity × price`.
    pub entry_value: Money,
    /// Quantity exited so far.
    pub exit_qty: Qty,
    /// Value of the exits.
    pub exit_value: Money,
    /// Realized so far.
    pub gross: Money,
    /// Fees so far.
    pub fees: Money,
    /// Index of the first entry bar.
    pub entry_bar: u64,
    /// Its time.
    pub entry_time: i64,
    /// Stop-loss of the first entry.
    pub initial_stop: Option<Price>,
    /// Tag of the first entry.
    pub entry_tag: u32,
}

impl OpenTrade {
    /// The average entry price.
    pub fn entry_price(&self) -> Option<Price> {
        self.entry_value.div(self.entry_qty, Rounding::HalfEven)
    }
}

/// Closed trades and the open one.
#[derive(Clone, Debug, Default)]
pub struct TradeBook {
    closed: Vec<Trade>,
    open: Option<OpenTrade>,
    next_id: u32,
}

fn add(a: Fixed, b: Fixed) -> Result<Fixed, SimError> {
    a.checked_add(b).ok_or(SimError::Overflow)
}

impl TradeBook {
    /// Closed trades, in the order they closed.
    pub fn closed(&self) -> &[Trade] {
        &self.closed
    }

    /// The open trade.
    pub fn open(&self) -> Option<&OpenTrade> {
        self.open.as_ref()
    }

    /// Books a fill that closed `closed` units and then opened `opened` units.
    pub(crate) fn on_fill(
        &mut self,
        fill: &Fill,
        closed: Qty,
        opened: Qty,
        flat_after_close: bool,
        initial_stop: Option<Price>,
    ) -> Result<(), SimError> {
        let total = add(closed, opened)?;
        let fee_close = if total.is_zero() {
            Fixed::ZERO
        } else {
            fill.fee
                .mul_div(closed, total, Rounding::HalfEven)
                .ok_or(SimError::Overflow)?
        };
        let fee_open = fill.fee.checked_sub(fee_close).ok_or(SimError::Overflow)?;
        if closed.is_positive() {
            if let Some(mut t) = self.open.take() {
                let value = closed
                    .mul(fill.price, Rounding::HalfEven)
                    .ok_or(SimError::Overflow)?;
                t.exit_qty = add(t.exit_qty, closed)?;
                t.exit_value = add(t.exit_value, value)?;
                t.gross = add(t.gross, fill.realized)?;
                t.fees = add(t.fees, fee_close)?;
                if flat_after_close {
                    let entry_price = t.entry_price().ok_or(SimError::Overflow)?;
                    let exit_price = t
                        .exit_value
                        .div(t.exit_qty, Rounding::HalfEven)
                        .ok_or(SimError::Overflow)?;
                    self.closed.push(Trade {
                        id: t.id,
                        side: t.side,
                        qty: t.entry_qty,
                        entry_bar: t.entry_bar,
                        entry_time: t.entry_time,
                        entry_price,
                        exit_bar: fill.bar,
                        exit_time: fill.time,
                        exit_price,
                        gross: t.gross,
                        fees: t.fees,
                        net: t.gross.checked_sub(t.fees).ok_or(SimError::Overflow)?,
                        exit_reason: fill.role,
                        initial_stop: t.initial_stop,
                        entry_tag: t.entry_tag,
                    });
                } else {
                    self.open = Some(t);
                }
            }
        }
        if opened.is_positive() {
            let value = opened
                .mul(fill.price, Rounding::HalfEven)
                .ok_or(SimError::Overflow)?;
            match self.open.as_mut() {
                Some(t) => {
                    t.entry_qty = add(t.entry_qty, opened)?;
                    t.entry_value = add(t.entry_value, value)?;
                    t.fees = add(t.fees, fee_open)?;
                }
                None => {
                    self.next_id += 1;
                    self.open = Some(OpenTrade {
                        id: self.next_id,
                        side: fill.side,
                        entry_qty: opened,
                        entry_value: value,
                        exit_qty: Fixed::ZERO,
                        exit_value: Fixed::ZERO,
                        gross: Fixed::ZERO,
                        fees: fee_open,
                        entry_bar: fill.bar,
                        entry_time: fill.time,
                        initial_stop,
                        entry_tag: fill.tag,
                    });
                }
            }
        }
        Ok(())
    }
}
