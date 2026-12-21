//! The simulated broker: resting orders, the fill engine, the netted position, margin and
//! the account ledger.

use crate::config::{SimConfig, Slippage};
use crate::fixed::{Fixed, Money, Price, Qty, Rounding};
use crate::order::{
    CancelReason, Fill, Liquidity, Order, OrderChange, OrderId, OrderRequest, OrderStatus,
    OrderType, Role, Side, SimBar,
};
use crate::policy::{FillBarExits, GapPrice, LimitTouch, MarketFill, PathRule};
use crate::trade::TradeBook;
use crate::SimError;

/// The netted position: one signed quantity per broker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    /// Signed quantity: positive long, negative short, zero flat.
    pub qty: Qty,
    /// Signed cost basis, `Σ signed quantity × price` of the open units. A partial close
    /// removes the closed share of it.
    pub basis: Money,
}

impl Position {
    /// Whether there is no position.
    pub fn is_flat(&self) -> bool {
        self.qty.is_zero()
    }

    /// The average entry price, `basis ÷ quantity`, rounded half to even.
    pub fn avg_price(&self) -> Option<Price> {
        self.basis.div(self.qty, Rounding::HalfEven)
    }

    /// The unrealized result at `mark`: `quantity × mark − basis`.
    pub fn unrealized(&self, mark: Price) -> Result<Money, SimError> {
        let value = self
            .qty
            .mul(mark, Rounding::HalfEven)
            .ok_or(SimError::Overflow)?;
        value.checked_sub(self.basis).ok_or(SimError::Overflow)
    }
}

/// Wilder's average true range in fixed point, for ATR slippage.
#[derive(Clone, Copy, Debug)]
struct AtrState {
    length: u32,
    count: u32,
    sum: Money,
    value: Option<Price>,
    prev_close: Option<Price>,
}

impl AtrState {
    fn new(length: u32) -> AtrState {
        AtrState {
            length: length.max(1),
            count: 0,
            sum: Fixed::ZERO,
            value: None,
            prev_close: None,
        }
    }

    fn push(&mut self, bar: &SimBar) -> Result<(), SimError> {
        let o = SimError::Overflow;
        let mut tr = bar.high.checked_sub(bar.low).ok_or(o)?;
        if let Some(pc) = self.prev_close {
            let a = bar
                .high
                .checked_sub(pc)
                .and_then(Fixed::checked_abs)
                .ok_or(o)?;
            let b = bar
                .low
                .checked_sub(pc)
                .and_then(Fixed::checked_abs)
                .ok_or(o)?;
            tr = tr.max(a).max(b);
        }
        self.prev_close = Some(bar.close);
        let n = Fixed::from_int(i64::from(self.length)).ok_or(o)?;
        match self.value {
            None => {
                self.sum = self.sum.checked_add(tr).ok_or(o)?;
                self.count += 1;
                if self.count == self.length {
                    self.value = Some(self.sum.div(n, Rounding::HalfEven).ok_or(o)?);
                }
            }
            Some(v) => {
                let n1 = Fixed::from_int(i64::from(self.length) - 1).ok_or(o)?;
                let num = v
                    .mul(n1, Rounding::HalfEven)
                    .and_then(|x| x.checked_add(tr))
                    .ok_or(o)?;
                self.value = Some(num.div(n, Rounding::HalfEven).ok_or(o)?);
            }
        }
        Ok(())
    }
}

/// A price condition of an order.
#[derive(Clone, Copy, Debug)]
enum Cond {
    /// Always satisfied (market).
    Always,
    /// Satisfied at prices above the level (at it too unless strict).
    Above(Price, bool),
    /// Satisfied at prices below the level (at it too unless strict).
    Below(Price, bool),
}

impl Cond {
    fn holds(self, p: Price) -> bool {
        match self {
            Cond::Always => true,
            Cond::Above(x, strict) => p > x || (!strict && p == x),
            Cond::Below(x, strict) => p < x || (!strict && p == x),
        }
    }

    /// Where the condition first holds as price moves from `cur` to `to`, and whether it
    /// already held at `cur`.
    fn first_hit(self, cur: Price, to: Price) -> Option<(Price, bool)> {
        if self.holds(cur) {
            return Some((cur, true));
        }
        match self {
            Cond::Always => Some((cur, true)),
            Cond::Above(x, strict) => {
                let reached = if strict { to > x } else { to >= x };
                (to > cur && reached).then_some((x, false))
            }
            Cond::Below(x, strict) => {
                let reached = if strict { to < x } else { to <= x };
                (to < cur && reached).then_some((x, false))
            }
        }
    }
}

/// What a candidate event does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Market,
    Stop,
    Trigger,
    Limit,
    Liquidate,
}

impl Action {
    fn priority(self) -> u8 {
        match self {
            Action::Liquidate => 0,
            Action::Market => 1,
            Action::Stop | Action::Trigger => 2,
            Action::Limit => 3,
        }
    }
}

/// One event found on the path.
#[derive(Clone, Copy, Debug)]
struct Event {
    at: Price,
    marketable: bool,
    action: Action,
    order: Option<usize>,
}

/// The simulated broker for one instrument.
///
/// Feed it bars with [`Broker::on_bar`]; between bars, place and cancel orders. Orders placed
/// between bars can fill from the next bar on (a market order under
/// [`MarketFill::DecisionClose`] fills at once, at the last close).
///
/// After an error the broker's state is unspecified; discard it.
#[derive(Clone, Debug)]
pub struct Broker {
    config: SimConfig,
    orders: Vec<Order>,
    working: Vec<usize>,
    position: Position,
    balance: Money,
    realized: Money,
    fees: Money,
    fills: Vec<Fill>,
    trades: TradeBook,
    bars: u64,
    in_bar: bool,
    current: Option<SimBar>,
    last: Option<SimBar>,
    atr: AtrState,
    slip_atr: Option<Price>,
    liquidations: u32,
    next_oco: u64,
    /// Orders created during the bar being processed (they never fill at a gap price).
    born_now: Vec<usize>,
    /// The liquidation condition, computed once per change of position or balance.
    liq: Option<Option<Cond>>,
}

/// What booking a fill did.
#[derive(Clone, Copy, Debug)]
enum Applied {
    /// Booked; the quantity that opened or added to the position.
    Done(Qty),
    /// Not booked: the entry needs more margin than the account has.
    Rejected,
    /// Not booked: the exit would leave equity below zero.
    Bankrupt,
}

/// One-cancels-other keys of the broker's own exit pairs start here; user groups are below.
const INTERNAL_OCO: u64 = 1 << 32;

fn ovf<T>(v: Option<T>) -> Result<T, SimError> {
    v.ok_or(SimError::Overflow)
}

impl Broker {
    /// A broker with an empty account at the configured balance.
    pub fn new(config: SimConfig) -> Result<Broker, SimError> {
        config.validate()?;
        let atr_len = match config.costs.slippage {
            Slippage::Atr { length, .. } => length,
            _ => 14,
        };
        Ok(Broker {
            config,
            orders: Vec::new(),
            working: Vec::new(),
            position: Position::default(),
            balance: config.initial_balance,
            realized: Fixed::ZERO,
            fees: Fixed::ZERO,
            fills: Vec::new(),
            trades: TradeBook::default(),
            bars: 0,
            in_bar: false,
            current: None,
            last: None,
            atr: AtrState::new(atr_len),
            slip_atr: None,
            liquidations: 0,
            next_oco: INTERNAL_OCO,
            born_now: Vec::new(),
            liq: None,
        })
    }

    /// The settings.
    pub fn config(&self) -> &SimConfig {
        &self.config
    }

    /// The position.
    pub fn position(&self) -> Position {
        self.position
    }

    /// Cash balance: initial balance plus realized results minus fees.
    pub fn balance(&self) -> Money {
        self.balance
    }

    /// Sum of realized results.
    pub fn realized(&self) -> Money {
        self.realized
    }

    /// Sum of fees.
    pub fn fees_paid(&self) -> Money {
        self.fees
    }

    /// Every fill so far.
    pub fn fills(&self) -> &[Fill] {
        &self.fills
    }

    /// Trades.
    pub fn trades(&self) -> &TradeBook {
        &self.trades
    }

    /// Every order ever placed, by id.
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// One order.
    pub fn order(&self, id: OrderId) -> Option<&Order> {
        usize::try_from(id.0).ok().and_then(|i| self.orders.get(i))
    }

    /// Orders still working, in id order.
    pub fn working_orders(&self) -> impl Iterator<Item = &Order> + '_ {
        self.working.iter().map(|&i| &self.orders[i])
    }

    /// Bars processed so far.
    pub fn bars_processed(&self) -> u64 {
        self.bars
    }

    /// The last bar processed.
    pub fn last_bar(&self) -> Option<&SimBar> {
        self.last.as_ref()
    }

    /// How many times the position was liquidated.
    pub fn liquidations(&self) -> u32 {
        self.liquidations
    }

    /// Balance plus the unrealized result at `mark`.
    pub fn equity(&self, mark: Price) -> Result<Money, SimError> {
        ovf(self.balance.checked_add(self.position.unrealized(mark)?))
    }

    /// The maintenance requirement at `mark`: `|quantity| × mark × rate`, rounded up, plus
    /// the taker fee of closing the position at `mark`. Zero when flat.
    pub fn maintenance_margin(&self, mark: Price) -> Result<Money, SimError> {
        if self.position.is_flat() {
            return Ok(Fixed::ZERO);
        }
        let qty = ovf(self.position.qty.checked_abs())?;
        let value = ovf(qty.mul(mark, Rounding::HalfEven))?;
        let base = ovf(value.mul(self.config.maintenance_rate, Rounding::Up))?;
        ovf(base.checked_add(self.fee(qty, mark, Liquidity::Taker)?))
    }

    /// The initial requirement: `|basis| ÷ leverage`, rounded up.
    pub fn initial_margin(&self) -> Result<Money, SimError> {
        ovf(ovf(self.position.basis.checked_abs())?.div(self.config.leverage, Rounding::Up))
    }

    /// Equity above the maintenance requirement at `mark`. After every bar it is zero or
    /// more, unless that bar liquidated the position and a gap left the account short.
    pub fn free_margin(&self, mark: Price) -> Result<Money, SimError> {
        ovf(self
            .equity(mark)?
            .checked_sub(self.maintenance_margin(mark)?))
    }

    /// Equity above the initial requirement at `mark`: what new positions can use.
    pub fn available(&self, mark: Price) -> Result<Money, SimError> {
        ovf(self.equity(mark)?.checked_sub(self.initial_margin()?))
    }

    /// Places an order. It may fill from the next bar on; a market order under
    /// [`MarketFill::DecisionClose`] fills at once at the last bar's close.
    pub fn place(&mut self, request: OrderRequest) -> Result<OrderId, SimError> {
        let mut request = request;
        request.qty = ovf(request
            .qty
            .round_to(self.config.instrument.qty_step, Rounding::Down))?;
        if !request.qty.is_positive() {
            return Err(SimError::BadOrder(
                "quantity must be positive after rounding",
            ));
        }
        let prices_ok = match request.kind {
            OrderType::Market => true,
            OrderType::Limit(p) | OrderType::Stop(p) => p.is_positive(),
            OrderType::StopLimit { trigger, limit } => trigger.is_positive() && limit.is_positive(),
        };
        let exits_ok = request.stop_loss.is_none_or(Fixed::is_positive)
            && request.take_profit.is_none_or(Fixed::is_positive);
        if !prices_ok || !exits_ok {
            return Err(SimError::BadOrder("prices must be positive"));
        }
        let id = self.push_order(Order {
            id: OrderId(self.orders.len() as u64),
            request,
            role: Role::Entry,
            status: OrderStatus::Working,
            triggered: false,
            active_from: self.bars,
            deferred: false,
            oco_key: request.oco.map(u64::from),
        });
        if request.kind == OrderType::Market
            && self.config.policy.market == MarketFill::DecisionClose
        {
            if let Some(last) = self.last {
                self.current = Some(last);
                let price = self.taker_price(request.side, last.close)?;
                let idx = self.orders.len() - 1;
                self.execute(Some(idx), price, Liquidity::Taker, last.time)?;
                self.current = None;
            }
        }
        Ok(id)
    }

    fn push_order(&mut self, order: Order) -> OrderId {
        let id = order.id;
        let idx = self.orders.len();
        self.orders.push(order);
        self.working.push(idx);
        if self.in_bar {
            self.born_now.push(idx);
        }
        id
    }

    /// Cancels a working order. Returns whether it was working.
    pub fn cancel(&mut self, id: OrderId) -> bool {
        match usize::try_from(id.0) {
            Ok(idx) if self.working.contains(&idx) => {
                self.finish(idx, OrderStatus::Cancelled(CancelReason::User));
                true
            }
            _ => false,
        }
    }

    /// Changes a working order between bars: its price, a stop-limit's trigger, its
    /// quantity, or the stop-loss and take-profit an entry attaches when it fills. The order
    /// keeps its number, its type and its place in the queue. A change that is refused
    /// leaves the order as it was.
    ///
    /// Moving the stop of an open position is a change of the working stop-loss order (role
    /// [`Role::StopLoss`]).
    pub fn modify(&mut self, id: OrderId, change: OrderChange) -> Result<(), SimError> {
        let bad = |why: &'static str| Err(SimError::BadOrder(why));
        let idx = match usize::try_from(id.0) {
            Ok(idx) if self.working.contains(&idx) => idx,
            _ => return bad("the order is not working"),
        };
        let mut request = self.orders[idx].request;
        let positive = |p: Option<Price>| p.is_none_or(Fixed::is_positive);
        if !positive(change.price)
            || !positive(change.trigger)
            || !change.stop_loss.is_none_or(positive)
            || !change.take_profit.is_none_or(positive)
        {
            return bad("prices must be positive");
        }
        request.kind = match (request.kind, change.price, change.trigger) {
            (kind, None, None) => kind,
            (OrderType::Market, _, _) => return bad("a market order has no price"),
            (_, _, Some(_)) if !matches!(request.kind, OrderType::StopLimit { .. }) => {
                return bad("only a stop-limit order has a trigger")
            }
            (OrderType::Limit(p), price, _) => OrderType::Limit(price.unwrap_or(p)),
            (OrderType::Stop(p), price, _) => OrderType::Stop(price.unwrap_or(p)),
            (OrderType::StopLimit { trigger, limit }, price, new_trigger) => OrderType::StopLimit {
                trigger: new_trigger.unwrap_or(trigger),
                limit: price.unwrap_or(limit),
            },
        };
        if let Some(qty) = change.qty {
            let qty = ovf(qty.round_to(self.config.instrument.qty_step, Rounding::Down))?;
            if !qty.is_positive() {
                return bad("quantity must be positive after rounding");
            }
            request.qty = qty;
        }
        if change.stop_loss.is_some() || change.take_profit.is_some() {
            if self.orders[idx].role != Role::Entry {
                return bad("only an entry order attaches a stop-loss or a take-profit");
            }
            if let Some(sl) = change.stop_loss {
                request.stop_loss = sl;
            }
            if let Some(tp) = change.take_profit {
                request.take_profit = tp;
            }
        }
        self.orders[idx].request = request;
        Ok(())
    }

    /// Cancels every working order.
    pub fn cancel_all(&mut self) {
        for idx in core::mem::take(&mut self.working) {
            self.orders[idx].status = OrderStatus::Cancelled(CancelReason::User);
        }
    }

    /// Places a reduce-only market order for the whole position. `None` when flat.
    pub fn close_position(&mut self) -> Result<Option<OrderId>, SimError> {
        let q = self.position.qty;
        if q.is_zero() {
            return Ok(None);
        }
        let side = if q.is_positive() {
            Side::Sell
        } else {
            Side::Buy
        };
        let qty = ovf(q.checked_abs())?;
        self.place(OrderRequest::market(side, qty).reduce_only())
            .map(Some)
    }

    /// Closes the position at once at the last bar's close as a taker, booked with
    /// [`Role::EndOfData`], and cancels every working order. Used at the end of a backtest.
    pub fn close_at_last_close(&mut self) -> Result<(), SimError> {
        self.cancel_all();
        let (Some(last), false) = (self.last, self.position.is_flat()) else {
            return Ok(());
        };
        let side = if self.position.qty.is_positive() {
            Side::Sell
        } else {
            Side::Buy
        };
        self.current = Some(last);
        let price = self.taker_price(side, last.close)?;
        self.forced_close(price, Role::EndOfData, last.time)?;
        self.current = None;
        Ok(())
    }

    /// Processes one bar: fills market orders at the open, resting orders crossed by a gap,
    /// then walks the bar's path (open, one extreme, the other, close) and fills orders in
    /// the order the path reaches them. Checks the margin along the way.
    pub fn on_bar(&mut self, bar: &SimBar) -> Result<(), SimError> {
        if !bar.is_valid() {
            return Err(SimError::BadBar(
                "prices must be positive with low <= open, close <= high",
            ));
        }
        if let Some(last) = self.last {
            if bar.time <= last.time {
                return Err(SimError::BadBar("bar times must increase"));
            }
        }
        self.in_bar = true;
        self.current = Some(*bar);
        self.born_now.clear();
        self.open_phase(bar)?;
        let q = self.position.qty;
        let nearest_low =
            ovf(bar.open.checked_sub(bar.low))? <= ovf(bar.high.checked_sub(bar.open))?;
        let low_first = match self.config.policy.path {
            PathRule::AdverseFirst if q.is_positive() => true,
            PathRule::AdverseFirst if q.is_negative() => false,
            PathRule::FavorableFirst if q.is_positive() => false,
            PathRule::FavorableFirst if q.is_negative() => true,
            _ => nearest_low,
        };
        let (x1, x2) = if low_first {
            (bar.low, bar.high)
        } else {
            (bar.high, bar.low)
        };
        self.walk(bar.open, x1)?;
        self.walk(x1, x2)?;
        self.walk(x2, bar.close)?;
        // Mark to the close; rounding can leave equity a unit under the requirement.
        if !self.position.is_flat() && self.free_margin(bar.close)?.is_negative() {
            self.liquidate(bar.close)?;
        }
        self.atr.push(bar)?;
        if matches!(self.config.costs.slippage, Slippage::Atr { .. }) {
            self.slip_atr = self.atr.value;
        }
        self.last = Some(*bar);
        self.current = None;
        self.in_bar = false;
        self.bars += 1;
        Ok(())
    }

    fn is_exit(&self, o: &Order) -> bool {
        o.request.reduce_only
    }

    fn touch_strict(&self, o: &Order) -> bool {
        let touch = if self.is_exit(o) {
            self.config.policy.exit_limit_touch
        } else {
            self.config.policy.entry_limit_touch
        };
        touch == LimitTouch::Strict
    }

    /// The condition and the action of a working order.
    fn cond(&self, o: &Order) -> (Cond, Action) {
        let buy = o.request.side == Side::Buy;
        let stop = |t| {
            if buy {
                Cond::Above(t, false)
            } else {
                Cond::Below(t, false)
            }
        };
        let limit = |l| {
            let s = self.touch_strict(o);
            if buy {
                Cond::Below(l, s)
            } else {
                Cond::Above(l, s)
            }
        };
        match o.request.kind {
            OrderType::Market => (Cond::Always, Action::Market),
            OrderType::Limit(l) => (limit(l), Action::Limit),
            OrderType::Stop(t) => (stop(t), Action::Stop),
            OrderType::StopLimit { trigger, limit: l } => {
                if o.triggered {
                    (limit(l), Action::Limit)
                } else {
                    (stop(trigger), Action::Trigger)
                }
            }
        }
    }

    fn eligible(&self, idx: usize) -> bool {
        let o = &self.orders[idx];
        if o.active_from > self.bars {
            return false;
        }
        if !(o.deferred && o.active_from == self.bars) {
            return true;
        }
        matches!(
            (self.config.policy.fill_bar_exits, o.role),
            (FillBarExits::All, _) | (FillBarExits::StopOnly, Role::StopLoss)
        )
    }

    /// The liquidation level of the position: a long is liquidated at or below it, a short
    /// at or above it. `None` when flat or never.
    ///
    /// Solves `equity(P) = maintenance(P)` exactly, then moves the level by a tick (or one
    /// unit) at a time until the rounded free margin at the level is not negative, so a
    /// liquidation at the level never leaves the balance below zero.
    fn liquidation_cond(&self) -> Result<Option<Cond>, SimError> {
        let q = self.position.qty;
        if q.is_zero() {
            return Ok(None);
        }
        let s = i128::from(crate::fixed::SCALE);
        let m = i128::from(self.config.maintenance_rate.units());
        let f = i128::from(self.config.costs.taker_fee_rate.units());
        let ff = i128::from(self.config.costs.fixed_fee.units());
        let tick = self.config.instrument.tick_size;
        let step = if tick.is_positive() {
            tick
        } else {
            Fixed::from_units(1)
        };
        let basis = i128::from(self.position.basis.units());
        let bal = i128::from(self.balance.units());
        let qu = i128::from(q.units());
        // Prices in units: P = N·S·S / (|q|·(S ∓ (m + f))).
        let price = |num: i128, den: i128, up: bool| -> Result<Price, SimError> {
            let n = num.checked_mul(s * s).ok_or(SimError::Overflow)?;
            let mut p = n.div_euclid(den);
            if up && n.rem_euclid(den) != 0 {
                p += 1;
            }
            let p = i64::try_from(p).map_err(|_| SimError::Overflow)?;
            let rule = if up { Rounding::Up } else { Rounding::Down };
            ovf(Fixed::from_units(p).round_to(tick, rule))
        };
        if q.is_positive() {
            let num = basis - bal + ff;
            if num <= 0 {
                return Ok(None);
            }
            let mut p = price(num, qu * (s - m - f), true)?;
            while self.free_margin(p)?.is_negative() {
                p = ovf(p.checked_add(step))?;
            }
            Ok(Some(Cond::Below(p, false)))
        } else {
            let num = bal - basis - ff;
            if num <= 0 {
                return Ok(Some(Cond::Above(Fixed::ZERO, false)));
            }
            let mut p = price(num, -qu * (s + m + f), false)?;
            while p.is_positive() && self.free_margin(p)?.is_negative() {
                p = ovf(p.checked_sub(step))?;
            }
            Ok(Some(Cond::Above(p.max(Fixed::ZERO), false)))
        }
    }

    fn better(a: &Event, b: &Event, cur: Price) -> bool {
        let da = ovf(a.at.checked_sub(cur)).map(|d| d.units().unsigned_abs());
        let db = ovf(b.at.checked_sub(cur)).map(|d| d.units().unsigned_abs());
        let key = |e: &Event, d: Result<u64, SimError>| {
            (
                d.unwrap_or(u64::MAX),
                e.action.priority(),
                e.order.unwrap_or(usize::MAX),
            )
        };
        key(a, da) < key(b, db)
    }

    /// The first event as price moves from `cur` to `to` (`to == cur` for the open).
    fn next_event(&mut self, cur: Price, to: Price) -> Result<Option<Event>, SimError> {
        let mut best: Option<Event> = None;
        for &idx in &self.working {
            if !self.eligible(idx) {
                continue;
            }
            let (cond, action) = self.cond(&self.orders[idx]);
            if let Some((at, marketable)) = cond.first_hit(cur, to) {
                let e = Event {
                    at,
                    marketable,
                    action,
                    order: Some(idx),
                };
                if best.as_ref().is_none_or(|b| Self::better(&e, b, cur)) {
                    best = Some(e);
                }
            }
        }
        let liq = match self.liq {
            Some(c) => c,
            None => {
                let c = self.liquidation_cond()?;
                self.liq = Some(c);
                c
            }
        };
        if let Some(cond) = liq {
            if let Some((at, marketable)) = cond.first_hit(cur, to) {
                let e = Event {
                    at,
                    marketable,
                    action: Action::Liquidate,
                    order: None,
                };
                if best.as_ref().is_none_or(|b| Self::better(&e, b, cur)) {
                    best = Some(e);
                }
            }
        }
        Ok(best)
    }

    fn open_phase(&mut self, bar: &SimBar) -> Result<(), SimError> {
        let open = bar.open;
        while let Some(e) = self.next_event(open, open)? {
            self.handle(e, true, bar.time)?;
        }
        Ok(())
    }

    fn walk(&mut self, from: Price, to: Price) -> Result<(), SimError> {
        let time = self.current.map_or(0, |b| b.time);
        let mut cur = from;
        while let Some(e) = self.next_event(cur, to)? {
            cur = e.at;
            self.handle(e, false, time)?;
        }
        Ok(())
    }

    fn handle(&mut self, e: Event, at_open: bool, time: i64) -> Result<(), SimError> {
        let Some(idx) = e.order else {
            return self.liquidate(e.at);
        };
        let o = self.orders[idx];
        let side = o.request.side;
        // A gap: the order was resting before the bar and the open is already past it.
        let gap = at_open && e.marketable && !self.born_now.contains(&idx);
        match e.action {
            Action::Trigger => {
                self.orders[idx].triggered = true;
                if !self.born_now.contains(&idx) {
                    self.born_now.push(idx);
                }
                Ok(())
            }
            Action::Market => {
                let price = self.taker_price(side, e.at)?;
                self.execute(Some(idx), price, Liquidity::Taker, time)
            }
            Action::Stop => {
                let level = match o.request.kind {
                    OrderType::Stop(t) => t,
                    _ => e.at,
                };
                let base = if gap && self.config.policy.gap_stop == GapPrice::Level {
                    level
                } else {
                    e.at
                };
                let price = self.taker_price(side, base)?;
                self.execute(Some(idx), price, Liquidity::Taker, time)
            }
            Action::Limit => {
                let level = match o.request.kind {
                    OrderType::Limit(l) | OrderType::StopLimit { limit: l, .. } => l,
                    _ => e.at,
                };
                if gap {
                    let rule = if self.is_exit(&o) {
                        self.config.policy.gap_exit_limit
                    } else {
                        self.config.policy.gap_entry_limit
                    };
                    let base = if rule == GapPrice::Level { level } else { e.at };
                    let price = self.maker_price(side, base)?;
                    self.execute(Some(idx), price, Liquidity::Maker, time)
                } else if e.marketable {
                    let price = self.taker_price(side, e.at)?;
                    self.execute(Some(idx), price, Liquidity::Taker, time)
                } else {
                    let price = self.maker_price(side, level)?;
                    self.execute(Some(idx), price, Liquidity::Maker, time)
                }
            }
            Action::Liquidate => self.liquidate(e.at),
        }
    }

    fn round_away(&self, side: Side, p: Price) -> Result<Price, SimError> {
        let rule = match side {
            Side::Buy => Rounding::Up,
            Side::Sell => Rounding::Down,
        };
        let p = ovf(p.round_to(self.config.instrument.tick_size, rule))?;
        Ok(p.max(Fixed::from_units(1)))
    }

    fn shift(&self, side: Side, base: Price, by: Price) -> Result<Price, SimError> {
        if by.is_zero() {
            return Ok(base);
        }
        let p = match side {
            Side::Buy => ovf(base.checked_add(by))?,
            Side::Sell => ovf(base.checked_sub(by))?,
        };
        self.round_away(side, p)
    }

    fn half_spread(&self) -> Result<Price, SimError> {
        ovf(self
            .config
            .costs
            .spread
            .div(Fixed::from_units(2 * crate::fixed::SCALE), Rounding::Up))
    }

    /// Fill price of a maker fill at `base`: half a spread against the trader.
    fn maker_price(&self, side: Side, base: Price) -> Result<Price, SimError> {
        self.shift(side, base, self.half_spread()?)
    }

    /// Fill price of a taker fill at `base`: half a spread plus slippage against the trader.
    fn taker_price(&self, side: Side, base: Price) -> Result<Price, SimError> {
        let slip = match self.config.costs.slippage {
            Slippage::None => Fixed::ZERO,
            Slippage::Ticks(n) => ovf(self
                .config
                .instrument
                .tick_size
                .mul(ovf(Fixed::from_int(i64::from(n)))?, Rounding::Up))?,
            Slippage::Atr { mult, .. } => match self.slip_atr {
                Some(atr) => ovf(atr.mul(mult, Rounding::Up))?,
                None => Fixed::ZERO,
            },
        };
        self.shift(side, base, ovf(self.half_spread()?.checked_add(slip))?)
    }

    fn fee(&self, qty: Qty, price: Price, liquidity: Liquidity) -> Result<Money, SimError> {
        let c = &self.config.costs;
        let rate = match liquidity {
            Liquidity::Maker => c.maker_fee_rate,
            Liquidity::Taker => c.taker_fee_rate,
        };
        let notional = ovf(qty.mul(price, Rounding::HalfEven))?;
        ovf(ovf(notional.mul(rate, Rounding::Up))?.checked_add(c.fixed_fee))
    }

    /// Removes a working order with a final status, and applies one-cancels-other.
    fn finish(&mut self, idx: usize, status: OrderStatus) {
        self.orders[idx].status = status;
        self.working.retain(|&i| i != idx);
        if status == OrderStatus::Filled {
            if let Some(key) = self.orders[idx].oco_key {
                let mates: Vec<usize> = self
                    .working
                    .iter()
                    .copied()
                    .filter(|&i| self.orders[i].oco_key == Some(key))
                    .collect();
                for m in mates {
                    self.orders[m].status = OrderStatus::Cancelled(CancelReason::Oco);
                    self.working.retain(|&i| i != m);
                }
            }
        }
    }

    /// Cancels reduce-only orders that can no longer reduce the position.
    fn prune_reduce_only(&mut self) {
        let q = self.position.qty.signum();
        let stale: Vec<usize> = self
            .working
            .iter()
            .copied()
            .filter(|&i| {
                let o = &self.orders[i];
                o.request.reduce_only && (q == 0 || o.request.side.sign() == q)
            })
            .collect();
        for i in stale {
            self.orders[i].status = OrderStatus::Cancelled(CancelReason::Flat);
            self.working.retain(|&w| w != i);
        }
    }

    /// Closes the whole position at `price` without an order.
    fn forced_close(&mut self, price: Price, role: Role, time: i64) -> Result<(), SimError> {
        let q = self.position.qty;
        if q.is_zero() {
            return Ok(());
        }
        let side = if q.is_positive() {
            Side::Sell
        } else {
            Side::Buy
        };
        let qty = ovf(q.checked_abs())?;
        self.apply(None, side, qty, price, Liquidity::Taker, role, 0, time)?;
        self.prune_reduce_only();
        Ok(())
    }

    fn liquidate(&mut self, at: Price) -> Result<(), SimError> {
        let time = self.current.map_or(0, |b| b.time);
        self.liquidations += 1;
        self.forced_close(at, Role::Liquidation, time)
    }

    /// Fills a working order at `price`.
    fn execute(
        &mut self,
        idx: Option<usize>,
        price: Price,
        liquidity: Liquidity,
        time: i64,
    ) -> Result<(), SimError> {
        let Some(idx) = idx else {
            return Ok(());
        };
        let o = self.orders[idx];
        let mut qty = o.request.qty;
        if o.request.reduce_only {
            let q = self.position.qty;
            if q.is_zero() || q.signum() == o.request.side.sign() {
                self.finish(idx, OrderStatus::Cancelled(CancelReason::Flat));
                return Ok(());
            }
            qty = qty.min(ovf(q.checked_abs())?);
        }
        let opened = self.apply(
            Some(idx),
            o.request.side,
            qty,
            price,
            liquidity,
            o.role,
            o.request.tag,
            time,
        )?;
        let opened = match opened {
            Applied::Done(q) => q,
            Applied::Rejected => {
                self.finish(idx, OrderStatus::Cancelled(CancelReason::Margin));
                return Ok(());
            }
            Applied::Bankrupt => {
                // The fill would leave the account below zero: the liquidation engine takes
                // the position over at the same price instead.
                self.finish(idx, OrderStatus::Cancelled(CancelReason::Margin));
                self.liquidations += 1;
                return self.forced_close(price, Role::Liquidation, time);
            }
        };
        self.finish(idx, OrderStatus::Filled);
        self.prune_reduce_only();
        if opened.is_positive() && o.role == Role::Entry {
            self.attach_exits(&o, opened)?;
        }
        Ok(())
    }

    fn attach_exits(&mut self, parent: &Order, qty: Qty) -> Result<(), SimError> {
        let r = &parent.request;
        if r.stop_loss.is_none() && r.take_profit.is_none() {
            return Ok(());
        }
        let key = self.next_oco;
        self.next_oco += 1;
        let deferred = r.kind != OrderType::Market;
        let side = r.side.opposite();
        let legs = [
            (r.stop_loss, Role::StopLoss),
            (r.take_profit, Role::TakeProfit),
        ];
        for (price, role) in legs {
            let Some(price) = price else { continue };
            let base = if role == Role::StopLoss {
                OrderRequest::stop(side, qty, price)
            } else {
                OrderRequest::limit(side, qty, price)
            };
            let request = base.reduce_only().with_tag(r.tag);
            self.push_order(Order {
                id: OrderId(self.orders.len() as u64),
                request,
                role,
                status: OrderStatus::Working,
                triggered: false,
                active_from: self.bars,
                deferred,
                oco_key: Some(key),
            });
        }
        Ok(())
    }

    /// Books a fill and returns the quantity that opened or added to the position. Nothing
    /// is booked when an entry fails the margin check, or when an ordinary exit would leave
    /// equity below zero.
    #[allow(clippy::too_many_arguments)]
    fn apply(
        &mut self,
        idx: Option<usize>,
        side: Side,
        qty: Qty,
        price: Price,
        liquidity: Liquidity,
        role: Role,
        tag: u32,
        time: i64,
    ) -> Result<Applied, SimError> {
        let q = self.position.qty;
        let basis = self.position.basis;
        let abs_q = ovf(q.checked_abs())?;
        let reducing = !q.is_zero() && q.signum() != side.sign();
        let closed = if reducing {
            qty.min(abs_q)
        } else {
            Fixed::ZERO
        };
        let opened = ovf(qty.checked_sub(closed))?;
        let mut new_q = q;
        let mut new_basis = basis;
        let mut realized = Fixed::ZERO;
        if closed.is_positive() {
            let portion = ovf(basis.mul_div(closed, abs_q, Rounding::HalfEven))?;
            let value = ovf(closed.mul(price, Rounding::HalfEven))?;
            let signed_value = if q.is_positive() {
                value
            } else {
                ovf(value.checked_neg())?
            };
            realized = ovf(signed_value.checked_sub(portion))?;
            new_basis = ovf(new_basis.checked_sub(portion))?;
            new_q = if q.is_positive() {
                ovf(new_q.checked_sub(closed))?
            } else {
                ovf(new_q.checked_add(closed))?
            };
            if new_q.is_zero() {
                // The share rounding leaves nothing behind on a full close.
                new_basis = Fixed::ZERO;
            }
        }
        if opened.is_positive() {
            let value = ovf(opened.mul(price, Rounding::HalfEven))?;
            match side {
                Side::Buy => {
                    new_q = ovf(new_q.checked_add(opened))?;
                    new_basis = ovf(new_basis.checked_add(value))?;
                }
                Side::Sell => {
                    new_q = ovf(new_q.checked_sub(opened))?;
                    new_basis = ovf(new_basis.checked_sub(value))?;
                }
            }
        }
        let fee = self.fee(qty, price, liquidity)?;
        let new_balance = ovf(ovf(self.balance.checked_add(realized))?.checked_sub(fee))?;
        if opened.is_positive() && role == Role::Entry {
            let im = ovf(ovf(new_basis.checked_abs())?.div(self.config.leverage, Rounding::Up))?;
            let value = ovf(new_q.mul(price, Rounding::HalfEven))?;
            let equity = ovf(new_balance.checked_add(ovf(value.checked_sub(new_basis))?))?;
            if equity < im {
                return Ok(Applied::Rejected);
            }
        }
        if closed.is_positive() && matches!(role, Role::Entry | Role::StopLoss | Role::TakeProfit) {
            let value = ovf(new_q.mul(price, Rounding::HalfEven))?;
            let equity = ovf(new_balance.checked_add(ovf(value.checked_sub(new_basis))?))?;
            if equity.is_negative() {
                return Ok(Applied::Bankrupt);
            }
        }
        self.position = Position {
            qty: new_q,
            basis: new_basis,
        };
        self.balance = new_balance;
        self.liq = None;
        self.realized = ovf(self.realized.checked_add(realized))?;
        self.fees = ovf(self.fees.checked_add(fee))?;
        let bar = if self.in_bar {
            self.bars
        } else {
            self.bars.saturating_sub(1)
        };
        let fill = Fill {
            order: idx.map(|i| self.orders[i].id),
            bar,
            time,
            side,
            qty,
            price,
            fee,
            realized,
            role,
            liquidity,
            tag,
        };
        self.fills.push(fill);
        let initial_stop = idx.and_then(|i| self.orders[i].request.stop_loss);
        self.trades.on_fill(
            &fill,
            closed,
            opened,
            closed == abs_q && closed.is_positive(),
            initial_stop,
        )?;
        Ok(Applied::Done(opened))
    }
}
