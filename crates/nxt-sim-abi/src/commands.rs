//! Commands: what a host sends the simulator. Decoders check every rule of
//! `docs/reference/sim-protocol.md`; encoders write what the decoders accept.

use nxt_sim::{Fixed, OrderRequest, OrderType, Side, SimBar};

use crate::wire::{
    i64_at, padded_strs_at, put_header, put_i64, put_padded_str, put_u32, put_u64, tag, u32_at,
    u64_at, DecodeError, Messages,
};

/// Size of the fixed part of a SimConfigure payload.
const CONFIGURE_HEAD_LEN: usize = 104;
/// Size of a bar on the wire: time and five fixed-point numbers.
pub const BAR_LEN: usize = 48;
/// Size of an order specification on the wire.
pub const SPEC_LEN: usize = 64;
/// Size of a StrategyReply action on the wire.
pub const ACTION_LEN: usize = 80;
/// Size of the fixed part of a BacktestRun payload.
const BACKTEST_RUN_HEAD_LEN: usize = 40;
/// Size of the fixed part of a StrategyReply payload.
const REPLY_HEAD_LEN: usize = 16;
/// Size of an OrderModify payload.
const MODIFY_LEN: usize = 56;

/// Longest fill-policy name and currency label, in bytes.
pub const MAX_NAME_LEN: u32 = 64;
/// Longest parameters JSON of a BacktestRun, in bytes.
pub const MAX_PARAMS_LEN: u32 = 65_536;
/// The `order_id` of an OrderCancel that cancels every working order.
pub const ALL_ORDERS: u64 = u64::MAX;

/// Bits of an order specification's `flags`.
pub mod spec_flag {
    pub const REDUCE_ONLY: u32 = 1;
    pub const STOP_LOSS: u32 = 2;
    pub const TAKE_PROFIT: u32 = 4;
    pub const OCO: u32 = 8;
    pub const ALL: u32 = 15;
}

/// Bits of an OrderModify's `flags`.
pub mod modify_flag {
    pub const PRICE: u32 = 1;
    pub const TRIGGER: u32 = 2;
    pub const QTY: u32 = 4;
    pub const SET_STOP_LOSS: u32 = 8;
    pub const SET_TAKE_PROFIT: u32 = 16;
    pub const REMOVE_STOP_LOSS: u32 = 32;
    pub const REMOVE_TAKE_PROFIT: u32 = 64;
    pub const ALL: u32 = 127;
}

/// The bit of a BacktestRun's `flags` that closes an open position at the last close.
pub const CLOSE_AT_END: u32 = 1;

/// Account, costs and fill rules, as SimConfigure carries them. Money, rates and prices
/// are fixed point with 8 decimals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Configure<'a> {
    pub balance: i64,
    pub leverage: i64,
    pub maintenance_rate: i64,
    pub maker_fee_rate: i64,
    pub taker_fee_rate: i64,
    pub fixed_fee: i64,
    pub spread: i64,
    pub tick_size: i64,
    pub qty_step: i64,
    /// 0 none, 1 ticks, 2 a multiple of the ATR.
    pub slippage_kind: u32,
    /// Ticks, or the ATR length.
    pub slippage_n: u32,
    /// The ATR multiple.
    pub atr_mult: i64,
    /// 0 netting, 1 hedged.
    pub position_mode: u32,
    /// A fill-policy preset; empty is `conservative`.
    pub policy: &'a str,
    /// A label for the account's currency, echoed in AccountUpdate.
    pub currency: &'a str,
}

/// An order as OrderPlace and StrategyReply carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OrderSpec {
    /// 0 buy, 1 sell.
    pub side: u32,
    /// 0 market, 1 limit, 2 stop, 3 stop-limit.
    pub kind: u32,
    /// Bits of [`spec_flag`].
    pub flags: u32,
    pub oco: u32,
    pub qty: i64,
    /// The limit price of a limit or stop-limit, the trigger of a stop, 0 for a market.
    pub price: i64,
    /// The trigger of a stop-limit, 0 otherwise.
    pub trigger: i64,
    pub stop_loss: i64,
    pub take_profit: i64,
    pub tag: u32,
    /// The host's number for the order, reported back in OrderUpdate.
    pub client_id: u32,
}

impl OrderSpec {
    /// The order as the broker takes it.
    pub fn request(&self) -> OrderRequest {
        let side = if self.side == 0 {
            Side::Buy
        } else {
            Side::Sell
        };
        let fx = Fixed::from_units;
        let qty = fx(self.qty);
        let mut r = match self.kind {
            1 => OrderRequest::limit(side, qty, fx(self.price)),
            2 => OrderRequest::stop(side, qty, fx(self.price)),
            3 => OrderRequest::stop_limit(side, qty, fx(self.trigger), fx(self.price)),
            _ => OrderRequest::market(side, qty),
        };
        if self.flags & spec_flag::STOP_LOSS != 0 {
            r = r.with_stop_loss(fx(self.stop_loss));
        }
        if self.flags & spec_flag::TAKE_PROFIT != 0 {
            r = r.with_take_profit(fx(self.take_profit));
        }
        if self.flags & spec_flag::REDUCE_ONLY != 0 {
            r = r.reduce_only();
        }
        if self.flags & spec_flag::OCO != 0 {
            r = r.with_oco(self.oco);
        }
        r.with_tag(self.tag)
    }

    fn valid(&self) -> bool {
        let unset_zero = |bit: u32, value: i64| self.flags & bit != 0 || value == 0;
        self.side <= 1
            && self.kind <= 3
            && self.flags & !spec_flag::ALL == 0
            && (self.flags & spec_flag::OCO != 0 || self.oco == 0)
            && unset_zero(spec_flag::STOP_LOSS, self.stop_loss)
            && unset_zero(spec_flag::TAKE_PROFIT, self.take_profit)
            && (self.kind != 0 || self.price == 0)
            && (self.kind == 3 || self.trigger == 0)
    }
}

/// The type of an order as the wire numbers it.
pub fn kind_number(kind: OrderType) -> u32 {
    match kind {
        OrderType::Market => 0,
        OrderType::Limit(_) => 1,
        OrderType::Stop(_) => 2,
        OrderType::StopLimit { .. } => 3,
    }
}

fn spec_at(bytes: &[u8]) -> OrderSpec {
    OrderSpec {
        side: u32_at(bytes, 0),
        kind: u32_at(bytes, 4),
        flags: u32_at(bytes, 8),
        oco: u32_at(bytes, 12),
        qty: i64_at(bytes, 16),
        price: i64_at(bytes, 24),
        trigger: i64_at(bytes, 32),
        stop_loss: i64_at(bytes, 40),
        take_profit: i64_at(bytes, 48),
        tag: u32_at(bytes, 56),
        client_id: u32_at(bytes, 60),
    }
}

fn put_spec(out: &mut Vec<u8>, spec: &OrderSpec) {
    put_u32(out, spec.side);
    put_u32(out, spec.kind);
    put_u32(out, spec.flags);
    put_u32(out, spec.oco);
    for value in [
        spec.qty,
        spec.price,
        spec.trigger,
        spec.stop_loss,
        spec.take_profit,
    ] {
        put_i64(out, value);
    }
    put_u32(out, spec.tag);
    put_u32(out, spec.client_id);
}

/// What OrderModify changes. Fields whose bit is clear are 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modify {
    pub order_id: u64,
    /// Bits of [`modify_flag`].
    pub flags: u32,
    pub price: i64,
    pub trigger: i64,
    pub qty: i64,
    pub stop_loss: i64,
    pub take_profit: i64,
}

impl Modify {
    /// The change as the broker takes it.
    pub fn change(&self) -> nxt_sim::OrderChange {
        let fx = Fixed::from_units;
        let on = |bit: u32| self.flags & bit != 0;
        let exit = |set: u32, remove: u32, value: i64| {
            if on(set) {
                Some(Some(fx(value)))
            } else if on(remove) {
                Some(None)
            } else {
                None
            }
        };
        nxt_sim::OrderChange {
            price: on(modify_flag::PRICE).then(|| fx(self.price)),
            trigger: on(modify_flag::TRIGGER).then(|| fx(self.trigger)),
            qty: on(modify_flag::QTY).then(|| fx(self.qty)),
            stop_loss: exit(
                modify_flag::SET_STOP_LOSS,
                modify_flag::REMOVE_STOP_LOSS,
                self.stop_loss,
            ),
            take_profit: exit(
                modify_flag::SET_TAKE_PROFIT,
                modify_flag::REMOVE_TAKE_PROFIT,
                self.take_profit,
            ),
        }
    }

    fn valid(&self) -> bool {
        use modify_flag::*;
        let f = self.flags;
        let zero_unless = |bit: u32, value: i64| f & bit != 0 || value == 0;
        f & !ALL == 0
            && f & (SET_STOP_LOSS | REMOVE_STOP_LOSS) != (SET_STOP_LOSS | REMOVE_STOP_LOSS)
            && f & (SET_TAKE_PROFIT | REMOVE_TAKE_PROFIT) != (SET_TAKE_PROFIT | REMOVE_TAKE_PROFIT)
            && zero_unless(PRICE, self.price)
            && zero_unless(TRIGGER, self.trigger)
            && zero_unless(QTY, self.qty)
            && zero_unless(SET_STOP_LOSS, self.stop_loss)
            && zero_unless(SET_TAKE_PROFIT, self.take_profit)
    }
}

/// Bars on the wire, already checked: times strictly increase and every bar is valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bars<'a>(&'a [u8]);

impl<'a> Bars<'a> {
    /// Number of bars.
    pub fn len(&self) -> usize {
        self.0.len() / BAR_LEN
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Bar `index`.
    pub fn get(&self, index: usize) -> Option<SimBar> {
        let bytes = self.0.get(index * BAR_LEN..(index + 1) * BAR_LEN)?;
        let fx = |at| Fixed::from_units(i64_at(bytes, at));
        Some(SimBar {
            time: i64_at(bytes, 0),
            open: fx(8),
            high: fx(16),
            low: fx(24),
            close: fx(32),
            volume: fx(40),
        })
    }

    /// Every bar, oldest first.
    pub fn iter(&self) -> impl Iterator<Item = SimBar> + 'a {
        let bars = *self;
        (0..bars.len()).filter_map(move |k| bars.get(k))
    }
}

/// One thing a host strategy does on a bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Places an order.
    Place(OrderSpec),
    /// Cancels a working order.
    Cancel(u64),
    /// Cancels every working order.
    CancelAll,
    /// Closes `qty` of the position, or all of it for 0.
    Close(i64),
}

/// The actions of a StrategyReply, already checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actions<'a>(&'a [u8]);

impl<'a> Actions<'a> {
    /// Number of actions.
    pub fn len(&self) -> usize {
        self.0.len() / ACTION_LEN
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Every action, in order.
    pub fn iter(&self) -> impl Iterator<Item = Action> + 'a {
        let bytes = self.0;
        bytes
            .as_chunks::<ACTION_LEN>()
            .0
            .iter()
            .filter_map(|a| action_at(a))
    }
}

/// An action, if its bytes are valid.
fn action_at(bytes: &[u8]) -> Option<Action> {
    let kind = u32_at(bytes, 0);
    let order_id = u64_at(bytes, 8);
    let spec = spec_at(&bytes[16..]);
    let blank = OrderSpec::default();
    if u32_at(bytes, 4) != 0 {
        return None;
    }
    match kind {
        1 if order_id == 0 && spec.valid() => Some(Action::Place(spec)),
        2 if spec == blank => Some(Action::Cancel(order_id)),
        3 if order_id == 0 && spec == blank => Some(Action::CancelAll),
        4 if order_id == 0
            && spec.qty >= 0
            && spec
                == (OrderSpec {
                    qty: spec.qty,
                    ..blank
                }) =>
        {
            Some(Action::Close(spec.qty))
        }
        _ => None,
    }
}

/// A decoded command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command<'a> {
    /// New account, costs and fill rules.
    SimConfigure(Configure<'a>),
    /// Bars: with `trade` each goes through the paper broker and is appended to the
    /// history; without it they replace the history backtests run on.
    SimBars { trade: bool, bars: Bars<'a> },
    /// One trade price for the paper broker.
    SimTick { time_ms: i64, price: i64, size: i64 },
    /// An order for the paper broker.
    OrderPlace(OrderSpec),
    /// A change to a working order of the paper broker.
    OrderModify(Modify),
    /// Cancels an order of the paper broker, or all for [`ALL_ORDERS`].
    OrderCancel { order_id: u64 },
    /// Closes `qty` of the paper position, all of it for 0.
    PositionClose { qty: i64, client_id: u32 },
    /// Starts a backtest.
    BacktestRun {
        request_id: u32,
        close_at_end: bool,
        from_ms: i64,
        to_ms: i64,
        periods_per_year: u64,
        strategy: &'a str,
        params: &'a str,
    },
    /// A host strategy's decision on one bar.
    StrategyReply {
        request_id: u32,
        bar_index: u32,
        actions: Actions<'a>,
    },
}

/// Checks and decodes one command whose framing is valid.
fn command(tag: u16, flags: u16, payload: &[u8]) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if !(tag::CMD_SIM_CONFIGURE..=tag::CMD_STRATEGY_REPLY).contains(&tag) {
        return Err(DecodeError::UnknownTag);
    }
    if flags != 0 {
        return bad;
    }
    let len = payload.len();
    match tag {
        tag::CMD_SIM_CONFIGURE => {
            if len < CONFIGURE_HEAD_LEN {
                return bad;
            }
            let at = |k: usize| i64_at(payload, k * 8);
            let (policy_len, currency_len) = (u32_at(payload, 92), u32_at(payload, 96));
            if policy_len > MAX_NAME_LEN || currency_len > MAX_NAME_LEN {
                return bad;
            }
            let [policy, currency] =
                padded_strs_at(payload, CONFIGURE_HEAD_LEN, [policy_len, currency_len])?;
            let c = Configure {
                balance: at(0),
                leverage: at(1),
                maintenance_rate: at(2),
                maker_fee_rate: at(3),
                taker_fee_rate: at(4),
                fixed_fee: at(5),
                spread: at(6),
                tick_size: at(7),
                qty_step: at(8),
                slippage_kind: u32_at(payload, 72),
                slippage_n: u32_at(payload, 76),
                atr_mult: i64_at(payload, 80),
                position_mode: u32_at(payload, 88),
                policy,
                currency,
            };
            let slippage_ok = match c.slippage_kind {
                0 => c.slippage_n == 0 && c.atr_mult == 0,
                1 => c.atr_mult == 0,
                2 => true,
                _ => false,
            };
            if !slippage_ok || c.position_mode > 1 || u32_at(payload, 100) != 0 {
                return bad;
            }
            Ok(Command::SimConfigure(c))
        }
        tag::CMD_SIM_BARS => {
            if len < 8 {
                return bad;
            }
            let mode = u32_at(payload, 0);
            let count = u64::from(u32_at(payload, 4));
            if mode > 1 || 8 + count * BAR_LEN as u64 != len as u64 {
                return bad;
            }
            let bars = Bars(&payload[8..]);
            let mut last = None;
            for bar in bars.iter() {
                if !bar.is_valid() || last.is_some_and(|t| bar.time <= t) {
                    return bad;
                }
                last = Some(bar.time);
            }
            Ok(Command::SimBars {
                trade: mode == 1,
                bars,
            })
        }
        tag::CMD_SIM_TICK => {
            if len != 24 {
                return bad;
            }
            let (price, size) = (i64_at(payload, 8), i64_at(payload, 16));
            if price <= 0 || size < 0 {
                return bad;
            }
            Ok(Command::SimTick {
                time_ms: i64_at(payload, 0),
                price,
                size,
            })
        }
        tag::CMD_ORDER_PLACE => {
            if len != SPEC_LEN {
                return bad;
            }
            let spec = spec_at(payload);
            if !spec.valid() {
                return bad;
            }
            Ok(Command::OrderPlace(spec))
        }
        tag::CMD_ORDER_MODIFY => {
            if len != MODIFY_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            let m = Modify {
                order_id: u64_at(payload, 0),
                flags: u32_at(payload, 8),
                price: i64_at(payload, 16),
                trigger: i64_at(payload, 24),
                qty: i64_at(payload, 32),
                stop_loss: i64_at(payload, 40),
                take_profit: i64_at(payload, 48),
            };
            if !m.valid() {
                return bad;
            }
            Ok(Command::OrderModify(m))
        }
        tag::CMD_ORDER_CANCEL => {
            if len != 8 {
                return bad;
            }
            Ok(Command::OrderCancel {
                order_id: u64_at(payload, 0),
            })
        }
        tag::CMD_POSITION_CLOSE => {
            if len != 16 || u32_at(payload, 12) != 0 {
                return bad;
            }
            let qty = i64_at(payload, 0);
            if qty < 0 {
                return bad;
            }
            Ok(Command::PositionClose {
                qty,
                client_id: u32_at(payload, 8),
            })
        }
        tag::CMD_BACKTEST_RUN => {
            if len < BACKTEST_RUN_HEAD_LEN {
                return bad;
            }
            let flags = u32_at(payload, 4);
            let (from_ms, to_ms) = (i64_at(payload, 8), i64_at(payload, 16));
            let (name_len, params_len) = (u32_at(payload, 32), u32_at(payload, 36));
            if flags & !CLOSE_AT_END != 0
                || from_ms > to_ms
                || !(1..=MAX_NAME_LEN).contains(&name_len)
                || params_len > MAX_PARAMS_LEN
            {
                return bad;
            }
            let [strategy, params] =
                padded_strs_at(payload, BACKTEST_RUN_HEAD_LEN, [name_len, params_len])?;
            Ok(Command::BacktestRun {
                request_id: u32_at(payload, 0),
                close_at_end: flags & CLOSE_AT_END != 0,
                from_ms,
                to_ms,
                periods_per_year: u64_at(payload, 24),
                strategy,
                params,
            })
        }
        tag::CMD_STRATEGY_REPLY => {
            if len < REPLY_HEAD_LEN || u32_at(payload, 12) != 0 {
                return bad;
            }
            let count = u64::from(u32_at(payload, 4));
            if REPLY_HEAD_LEN as u64 + count * ACTION_LEN as u64 != len as u64 {
                return bad;
            }
            let body = &payload[REPLY_HEAD_LEN..];
            if body
                .as_chunks::<ACTION_LEN>()
                .0
                .iter()
                .any(|a| action_at(a).is_none())
            {
                return bad;
            }
            Ok(Command::StrategyReply {
                request_id: u32_at(payload, 0),
                bar_index: u32_at(payload, 8),
                actions: Actions(body),
            })
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

/// Checks every message of a command buffer and returns the commands, or the first error.
/// Nothing in a buffer that fails is applied.
pub fn decode_commands(buf: &[u8]) -> Result<Vec<Command<'_>>, DecodeError> {
    let mut out = Vec::new();
    let mut messages = Messages::new(buf);
    while let Some(message) = messages.next_message() {
        let (tag, flags, payload) = message?;
        out.push(command(tag, flags, payload)?);
    }
    Ok(out)
}

// --- encoders ---

/// Appends a SimConfigure.
pub fn encode_sim_configure(out: &mut Vec<u8>, c: &Configure<'_>) {
    let strings = crate::wire::pad8(c.policy.len()) + crate::wire::pad8(c.currency.len());
    put_header(out, tag::CMD_SIM_CONFIGURE, CONFIGURE_HEAD_LEN + strings);
    for value in [
        c.balance,
        c.leverage,
        c.maintenance_rate,
        c.maker_fee_rate,
        c.taker_fee_rate,
        c.fixed_fee,
        c.spread,
        c.tick_size,
        c.qty_step,
    ] {
        put_i64(out, value);
    }
    put_u32(out, c.slippage_kind);
    put_u32(out, c.slippage_n);
    put_i64(out, c.atr_mult);
    put_u32(out, c.position_mode);
    put_u32(out, c.policy.len() as u32);
    put_u32(out, c.currency.len() as u32);
    put_u32(out, 0);
    put_padded_str(out, c.policy);
    put_padded_str(out, c.currency);
}

/// Appends a SimBars: `trade` sends the bars through the paper broker.
pub fn encode_sim_bars(out: &mut Vec<u8>, trade: bool, bars: &[SimBar]) {
    put_header(out, tag::CMD_SIM_BARS, 8 + bars.len() * BAR_LEN);
    put_u32(out, u32::from(trade));
    put_u32(out, bars.len() as u32);
    for bar in bars {
        put_i64(out, bar.time);
        for value in [bar.open, bar.high, bar.low, bar.close, bar.volume] {
            put_i64(out, value.units());
        }
    }
}

/// Appends a SimTick.
pub fn encode_sim_tick(out: &mut Vec<u8>, time_ms: i64, price: i64, size: i64) {
    put_header(out, tag::CMD_SIM_TICK, 24);
    put_i64(out, time_ms);
    put_i64(out, price);
    put_i64(out, size);
}

/// Appends an OrderPlace.
pub fn encode_order_place(out: &mut Vec<u8>, spec: &OrderSpec) {
    put_header(out, tag::CMD_ORDER_PLACE, SPEC_LEN);
    put_spec(out, spec);
}

/// Appends an OrderModify.
pub fn encode_order_modify(out: &mut Vec<u8>, m: &Modify) {
    put_header(out, tag::CMD_ORDER_MODIFY, MODIFY_LEN);
    put_u64(out, m.order_id);
    put_u32(out, m.flags);
    put_u32(out, 0);
    for value in [m.price, m.trigger, m.qty, m.stop_loss, m.take_profit] {
        put_i64(out, value);
    }
}

/// Appends an OrderCancel; [`ALL_ORDERS`] cancels every working order.
pub fn encode_order_cancel(out: &mut Vec<u8>, order_id: u64) {
    put_header(out, tag::CMD_ORDER_CANCEL, 8);
    put_u64(out, order_id);
}

/// Appends a PositionClose; `qty` 0 closes all.
pub fn encode_position_close(out: &mut Vec<u8>, qty: i64, client_id: u32) {
    put_header(out, tag::CMD_POSITION_CLOSE, 16);
    put_i64(out, qty);
    put_u32(out, client_id);
    put_u32(out, 0);
}

/// Appends a BacktestRun.
#[allow(clippy::too_many_arguments)]
pub fn encode_backtest_run(
    out: &mut Vec<u8>,
    request_id: u32,
    close_at_end: bool,
    from_ms: i64,
    to_ms: i64,
    periods_per_year: u64,
    strategy: &str,
    params: &str,
) {
    let strings = crate::wire::pad8(strategy.len()) + crate::wire::pad8(params.len());
    put_header(out, tag::CMD_BACKTEST_RUN, BACKTEST_RUN_HEAD_LEN + strings);
    put_u32(out, request_id);
    put_u32(out, if close_at_end { CLOSE_AT_END } else { 0 });
    put_i64(out, from_ms);
    put_i64(out, to_ms);
    put_u64(out, periods_per_year);
    put_u32(out, strategy.len() as u32);
    put_u32(out, params.len() as u32);
    put_padded_str(out, strategy);
    put_padded_str(out, params);
}

/// Appends a StrategyReply.
pub fn encode_strategy_reply(
    out: &mut Vec<u8>,
    request_id: u32,
    bar_index: u32,
    actions: &[Action],
) {
    put_header(
        out,
        tag::CMD_STRATEGY_REPLY,
        REPLY_HEAD_LEN + actions.len() * ACTION_LEN,
    );
    put_u32(out, request_id);
    put_u32(out, actions.len() as u32);
    put_u32(out, bar_index);
    put_u32(out, 0);
    for action in actions {
        let blank = OrderSpec::default();
        let (kind, order_id, spec) = match *action {
            Action::Place(spec) => (1, 0, spec),
            Action::Cancel(id) => (2, id, blank),
            Action::CancelAll => (3, 0, blank),
            Action::Close(qty) => (4, 0, OrderSpec { qty, ..blank }),
        };
        put_u32(out, kind);
        put_u32(out, 0);
        put_u64(out, order_id);
        put_spec(out, &spec);
    }
}
