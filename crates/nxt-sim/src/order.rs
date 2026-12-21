//! Orders, fills and the bar type the broker consumes.

use crate::fixed::{Fixed, Money, Price, Qty};

/// Buy or sell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    /// Buy: adds to a long or reduces a short.
    Buy,
    /// Sell: adds to a short or reduces a long.
    Sell,
}

impl Side {
    /// `1` for a buy, `-1` for a sell.
    pub const fn sign(self) -> i64 {
        match self {
            Side::Buy => 1,
            Side::Sell => -1,
        }
    }

    /// The other side.
    pub const fn opposite(self) -> Side {
        match self {
            Side::Buy => Side::Sell,
            Side::Sell => Side::Buy,
        }
    }

    /// `"buy"` or `"sell"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Side::Buy => "buy",
            Side::Sell => "sell",
        }
    }
}

/// How an order is priced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderType {
    /// Fill at the next available price (see [`crate::MarketFill`]).
    Market,
    /// Buy at or below, or sell at or above, the price.
    Limit(Price),
    /// Becomes a market order when price reaches the trigger: at or above it for a buy, at
    /// or below it for a sell.
    Stop(Price),
    /// Becomes a limit order at `limit` when price reaches `trigger`.
    StopLimit {
        /// The trigger price.
        trigger: Price,
        /// The limit price once triggered.
        limit: Price,
    },
}

/// What an order is for. Exits created by the broker carry their own role, and trades
/// record the role of the fill that closed them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    /// An order placed by the strategy.
    Entry,
    /// A stop-loss attached to an entry.
    StopLoss,
    /// A take-profit attached to an entry.
    TakeProfit,
    /// The forced close of the margin check.
    Liquidation,
    /// The close at the end of the data.
    EndOfData,
}

impl Role {
    /// A short lowercase name for reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            Role::Entry => "signal",
            Role::StopLoss => "stop_loss",
            Role::TakeProfit => "take_profit",
            Role::Liquidation => "liquidation",
            Role::EndOfData => "end_of_data",
        }
    }
}

/// An order as the strategy asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderRequest {
    /// Buy or sell.
    pub side: Side,
    /// Quantity, positive. Rounded down to the instrument's quantity step.
    pub qty: Qty,
    /// Market, limit, stop or stop-limit.
    pub kind: OrderType,
    /// A stop-loss price. When the order fills, the broker places a reduce-only stop for
    /// the filled quantity.
    pub stop_loss: Option<Price>,
    /// A take-profit price. When the order fills, the broker places a reduce-only limit for
    /// the filled quantity, one-cancels-other with the stop-loss.
    pub take_profit: Option<Price>,
    /// The order may only reduce the position: its quantity is cut to the position, and it
    /// is cancelled when the position is flat or on the same side.
    pub reduce_only: bool,
    /// One-cancels-other group: when an order of the group fills, the others are cancelled.
    pub oco: Option<u32>,
    /// A number for the strategy's own use, copied to fills.
    pub tag: u32,
}

impl OrderRequest {
    fn new(side: Side, qty: Qty, kind: OrderType) -> OrderRequest {
        OrderRequest {
            side,
            qty,
            kind,
            stop_loss: None,
            take_profit: None,
            reduce_only: false,
            oco: None,
            tag: 0,
        }
    }

    /// A market order.
    pub fn market(side: Side, qty: Qty) -> OrderRequest {
        OrderRequest::new(side, qty, OrderType::Market)
    }

    /// A limit order.
    pub fn limit(side: Side, qty: Qty, price: Price) -> OrderRequest {
        OrderRequest::new(side, qty, OrderType::Limit(price))
    }

    /// A stop order.
    pub fn stop(side: Side, qty: Qty, trigger: Price) -> OrderRequest {
        OrderRequest::new(side, qty, OrderType::Stop(trigger))
    }

    /// A stop-limit order.
    pub fn stop_limit(side: Side, qty: Qty, trigger: Price, limit: Price) -> OrderRequest {
        OrderRequest::new(side, qty, OrderType::StopLimit { trigger, limit })
    }

    /// Attaches a stop-loss.
    pub fn with_stop_loss(mut self, price: Price) -> OrderRequest {
        self.stop_loss = Some(price);
        self
    }

    /// Attaches a take-profit.
    pub fn with_take_profit(mut self, price: Price) -> OrderRequest {
        self.take_profit = Some(price);
        self
    }

    /// Marks the order reduce-only.
    pub fn reduce_only(mut self) -> OrderRequest {
        self.reduce_only = true;
        self
    }

    /// Puts the order in a one-cancels-other group.
    pub fn with_oco(mut self, group: u32) -> OrderRequest {
        self.oco = Some(group);
        self
    }

    /// Sets the strategy's tag.
    pub fn with_tag(mut self, tag: u32) -> OrderRequest {
        self.tag = tag;
        self
    }
}

/// Changes to a working order, for [`crate::Broker::modify`]. `None` leaves a field as it
/// is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OrderChange {
    /// The limit price of a limit or stop-limit, or the trigger of a stop.
    pub price: Option<Price>,
    /// The trigger of a stop-limit.
    pub trigger: Option<Price>,
    /// The quantity, rounded down to the instrument's quantity step.
    pub qty: Option<Qty>,
    /// The stop-loss an entry attaches when it fills: `Some(None)` removes it.
    pub stop_loss: Option<Option<Price>>,
    /// The take-profit an entry attaches when it fills: `Some(None)` removes it.
    pub take_profit: Option<Option<Price>>,
}

/// An order's number, unique within one broker, in placement order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OrderId(pub u64);

/// Why an order stopped working without filling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CancelReason {
    /// The strategy cancelled it.
    User,
    /// Another order of its one-cancels-other group filled.
    Oco,
    /// It was reduce-only and the position became flat or turned to its side.
    Flat,
    /// Filling it would have needed more margin than the account had.
    Margin,
}

/// Where an order is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderStatus {
    /// Waiting to fill.
    Working,
    /// Filled completely.
    Filled,
    /// Cancelled.
    Cancelled(CancelReason),
}

/// An order held by the broker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// Its number.
    pub id: OrderId,
    /// The request, with the quantity rounded to the step.
    pub request: OrderRequest,
    /// What it is for.
    pub role: Role,
    /// Its state.
    pub status: OrderStatus,
    /// A stop-limit whose trigger was reached: it now works as a limit.
    pub triggered: bool,
    /// The bar index from which it may fill.
    pub active_from: u64,
    /// It was created by a fill of a resting entry, so on its first bar the policy's
    /// [`crate::FillBarExits`] rule decides whether it may fill.
    pub(crate) deferred: bool,
    /// Internal one-cancels-other key.
    pub(crate) oco_key: Option<u64>,
}

/// Maker or taker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liquidity {
    /// A resting limit filled at its own price: maker fee.
    Maker,
    /// Market, stop and marketable fills: taker fee.
    Taker,
}

/// One execution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fill {
    /// The order, or `None` for a liquidation.
    pub order: Option<OrderId>,
    /// The index of the bar during which it happened.
    pub bar: u64,
    /// That bar's open time.
    pub time: i64,
    /// Buy or sell.
    pub side: Side,
    /// Quantity filled.
    pub qty: Qty,
    /// Price, after spread and slippage.
    pub price: Price,
    /// Fee charged.
    pub fee: Money,
    /// Result realized by the part of the fill that reduced the position, before fees.
    pub realized: Money,
    /// The role of the order.
    pub role: Role,
    /// Maker or taker.
    pub liquidity: Liquidity,
    /// The order's tag.
    pub tag: u32,
}

/// A bar in fixed point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimBar {
    /// Open time, milliseconds since the Unix epoch.
    pub time: i64,
    /// First price.
    pub open: Price,
    /// Highest price.
    pub high: Price,
    /// Lowest price.
    pub low: Price,
    /// Last price.
    pub close: Price,
    /// Volume.
    pub volume: Qty,
}

impl SimBar {
    /// Converts a chart bar, rounding each value to the nearest `10⁻⁸`. `None` if a value
    /// is not finite or out of range.
    pub fn from_bar(bar: &nxt_core::Bar) -> Option<SimBar> {
        Some(SimBar {
            time: bar.time,
            open: Fixed::from_f64(bar.open)?,
            high: Fixed::from_f64(bar.high)?,
            low: Fixed::from_f64(bar.low)?,
            close: Fixed::from_f64(bar.close)?,
            volume: Fixed::from_f64(bar.volume)?,
        })
    }

    /// The bar as a chart bar, for indicators.
    pub fn to_bar(&self) -> nxt_core::Bar {
        nxt_core::Bar {
            time: self.time,
            open: self.open.to_f64(),
            high: self.high.to_f64(),
            low: self.low.to_f64(),
            close: self.close.to_f64(),
            volume: self.volume.to_f64(),
        }
    }

    /// Whether the prices are positive and consistent: the low is the lowest and the high
    /// the highest of the four.
    pub fn is_valid(&self) -> bool {
        self.low.is_positive()
            && self.low <= self.open
            && self.low <= self.close
            && self.high >= self.open
            && self.high >= self.close
            && !self.volume.is_negative()
    }
}
