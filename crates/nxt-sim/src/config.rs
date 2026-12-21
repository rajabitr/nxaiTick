//! Account, instrument and cost settings.

use crate::fixed::{Fixed, Money, Price, Qty};
use crate::policy::FillPolicy;
use crate::SimError;

/// The traded instrument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instrument {
    /// Price grid. Prices moved by spread, slippage or the liquidation rule are rounded to
    /// it, away from the trader. Zero means no grid.
    pub tick_size: Price,
    /// Quantity grid. Order quantities are rounded down to it. Zero means no grid.
    pub qty_step: Qty,
}

impl Default for Instrument {
    fn default() -> Instrument {
        Instrument {
            tick_size: Fixed::ZERO,
            qty_step: Fixed::ZERO,
        }
    }
}

/// Slippage on taker fills, always against the trader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slippage {
    /// None.
    None,
    /// A number of ticks of [`Instrument::tick_size`].
    Ticks(u32),
    /// A multiple of the average true range (Wilder's smoothing over `length` bars) as of
    /// the last bar that closed before the fill bar. No slippage until the ATR is defined.
    Atr {
        /// The multiple, such as 0.1.
        mult: Fixed,
        /// The ATR length.
        length: u32,
    },
}

/// Trading costs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Costs {
    /// Fee rate on maker fills, as a fraction of the notional value (0.0002 = 2 bp).
    pub maker_fee_rate: Fixed,
    /// Fee rate on taker fills.
    pub taker_fee_rate: Fixed,
    /// A fixed fee per fill, in quote currency.
    pub fixed_fee: Money,
    /// The full bid–ask spread in price units. Bar prices are taken as mid prices: buys
    /// fill half a spread higher, sells half a spread lower.
    pub spread: Price,
    /// Slippage on taker fills.
    pub slippage: Slippage,
}

impl Costs {
    /// No costs at all.
    pub const NONE: Costs = Costs {
        maker_fee_rate: Fixed::ZERO,
        taker_fee_rate: Fixed::ZERO,
        fixed_fee: Fixed::ZERO,
        spread: Fixed::ZERO,
        slippage: Slippage::None,
    };
}

impl Default for Costs {
    fn default() -> Costs {
        Costs::NONE
    }
}

/// Everything the broker needs to start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimConfig {
    /// Starting balance in quote currency.
    pub initial_balance: Money,
    /// Leverage, at least 1. The initial margin of a position is its entry value divided by
    /// the leverage.
    pub leverage: Fixed,
    /// Maintenance margin rate: the position is liquidated when equity falls to
    /// `|quantity| × price × rate` plus the taker fee of closing it. `rate` plus the taker
    /// fee rate must be below `1 / leverage`.
    pub maintenance_rate: Fixed,
    /// How bars become fills.
    pub policy: FillPolicy,
    /// Fees, spread and slippage.
    pub costs: Costs,
    /// Price and quantity grids.
    pub instrument: Instrument,
}

impl SimConfig {
    /// A cash account (leverage 1, maintenance 0) with no costs and the conservative policy.
    pub fn new(initial_balance: Money) -> SimConfig {
        SimConfig {
            initial_balance,
            leverage: Fixed::ONE,
            maintenance_rate: Fixed::ZERO,
            policy: FillPolicy::CONSERVATIVE,
            costs: Costs::NONE,
            instrument: Instrument::default(),
        }
    }

    /// Checks the settings.
    pub fn validate(&self) -> Result<(), SimError> {
        let bad = |why: &'static str| Err(SimError::BadConfig(why));
        if !self.initial_balance.is_positive() {
            return bad("initial_balance must be positive");
        }
        if self.leverage < Fixed::ONE {
            return bad("leverage must be at least 1");
        }
        if self.maintenance_rate.is_negative() {
            return bad("maintenance_rate must not be negative");
        }
        let initial_rate = Fixed::ONE
            .div(self.leverage, crate::Rounding::Down)
            .ok_or(SimError::Overflow)?;
        let reserve = self
            .maintenance_rate
            .checked_add(self.costs.taker_fee_rate)
            .ok_or(SimError::Overflow)?;
        if reserve >= initial_rate {
            return bad("maintenance_rate + taker_fee_rate must be below 1 / leverage");
        }
        let c = &self.costs;
        if c.maker_fee_rate.is_negative()
            || c.taker_fee_rate.is_negative()
            || c.fixed_fee.is_negative()
            || c.spread.is_negative()
        {
            return bad("costs must not be negative");
        }
        if let Slippage::Atr { mult, length } = c.slippage {
            if mult.is_negative() || length == 0 {
                return bad("ATR slippage needs a non-negative multiple and a length");
            }
        }
        if matches!(c.slippage, Slippage::Ticks(_)) && !self.instrument.tick_size.is_positive() {
            return bad("tick slippage needs a tick size");
        }
        if self.instrument.tick_size.is_negative() || self.instrument.qty_step.is_negative() {
            return bad("tick size and quantity step must not be negative");
        }
        Ok(())
    }
}
