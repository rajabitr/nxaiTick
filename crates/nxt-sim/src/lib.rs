//! The nxaiTick simulated broker.
//!
//! One [`Broker`] trades one instrument with one netted position. It is fed bars one at a
//! time; between bars the strategy places and cancels orders. Everything that touches money
//! is fixed point ([`Fixed`], 8 decimals, checked arithmetic), so a run gives the same fills,
//! fees and balances, unit for unit, on every target.
//!
//! - Orders: market, limit, stop, stop-limit; attached stop-loss and take-profit (placed as
//!   a reduce-only one-cancels-other pair when the entry fills); reduce-only; user
//!   one-cancels-other groups.
//! - Fills: a [`FillPolicy`] decides when market orders fill, how a limit must be touched,
//!   which extreme of a bar comes first, what a gap gives and whether exits may fill on
//!   their entry's bar. See `docs/reference/fill-policies.md`.
//! - Costs: maker and taker fee rates, a fixed fee per fill, a spread around the bar prices,
//!   slippage in ticks or in multiples of the ATR.
//! - Margin: leverage, maintenance rate, liquidation along the bar's path.
//! - Ledger: the balance is always the initial balance plus realized results minus fees.
//!
//! ```
//! use nxt_sim::{Broker, Fixed, OrderRequest, Side, SimBar, SimConfig};
//!
//! let fx = |s: &str| Fixed::parse(s).unwrap();
//! let bar = |t, o, h, l, c| SimBar {
//!     time: t, open: fx(o), high: fx(h), low: fx(l), close: fx(c), volume: Fixed::ZERO,
//! };
//! let mut broker = Broker::new(SimConfig::new(fx("1000"))).unwrap();
//! broker.on_bar(&bar(0, "100", "101", "99", "100")).unwrap();
//! // Decided on the closed bar; fills at the next open under the conservative policy.
//! broker
//!     .place(OrderRequest::market(Side::Buy, fx("2")).with_stop_loss(fx("95")).with_take_profit(fx("110")))
//!     .unwrap();
//! broker.on_bar(&bar(1, "101", "111", "100", "109")).unwrap();
//! let trade = broker.trades().closed()[0];
//! assert_eq!(trade.entry_price, fx("101"));
//! assert_eq!(trade.exit_price, fx("110"));
//! assert_eq!(broker.balance(), fx("1018"));
//! ```

mod broker;
mod config;
mod fixed;
mod order;
mod policy;
mod trade;

pub use broker::{Broker, Position};
pub use config::{Costs, Instrument, SimConfig, Slippage};
pub use fixed::{Fixed, Money, Price, Qty, Rounding, SCALE};
pub use order::{
    CancelReason, Fill, Liquidity, Order, OrderChange, OrderId, OrderRequest, OrderStatus,
    OrderType, Role, Side, SimBar,
};
pub use policy::{
    FillBarExits, FillPolicy, GapPrice, LimitTouch, MarketFill, PathRule, PRESET_NAMES,
};
pub use trade::{OpenTrade, Trade, TradeBook};

use core::fmt;

/// Why the broker refused something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimError {
    /// A fixed-point result did not fit in 64 bits.
    Overflow,
    /// The settings are inconsistent.
    BadConfig(&'static str),
    /// The order is malformed.
    BadOrder(&'static str),
    /// The bar is malformed or out of order.
    BadBar(&'static str),
}

impl fmt::Display for SimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SimError::Overflow => f.write_str("fixed-point overflow"),
            SimError::BadConfig(why) => write!(f, "bad configuration: {why}"),
            SimError::BadOrder(why) => write!(f, "bad order: {why}"),
            SimError::BadBar(why) => write!(f, "bad bar: {why}"),
        }
    }
}

impl std::error::Error for SimError {}
