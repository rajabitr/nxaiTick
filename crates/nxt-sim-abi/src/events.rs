//! Events: what the simulator tells a host. Encoders write them; [`decode_events`] reads
//! them back, for hosts written in Rust and for tests.

use crate::wire::{
    i64_at, pad8, padded_strs_at, put_header, put_i64, put_padded_str, put_u32, put_u64, tag,
    u32_at, u64_at, DecodeError, Messages,
};

/// The order number of a fill or a position field that has no order: a liquidation, or no
/// stop-loss or take-profit order.
pub const NO_ORDER: u64 = u64::MAX;

/// Size of a working order in a StrategyCall.
pub const CALL_ORDER_LEN: usize = 40;
const CALL_HEAD_LEN: usize = 96;
const ORDER_UPDATE_LEN: usize = 80;
const FILL_LEN: usize = 64;
const POSITION_LEN: usize = 64;
const ACCOUNT_HEAD_LEN: usize = 64;

/// Status of an order in OrderUpdate.
pub mod order_status {
    pub const WORKING: u32 = 0;
    pub const FILLED: u32 = 1;
    pub const CANCELLED: u32 = 2;
    pub const REJECTED: u32 = 3;
}

/// Status of a BacktestResult.
pub mod result_status {
    pub const OK: u32 = 0;
    pub const ERROR: u32 = 1;
    pub const CANCELLED: u32 = 2;
}

/// Codes of SimRejected.
pub mod reject {
    pub const BAD_CONFIG: u32 = 1;
    pub const BAD_ORDER: u32 = 2;
    pub const BAD_BAR: u32 = 3;
    pub const UNKNOWN_ORDER: u32 = 4;
    pub const OVERFLOW: u32 = 5;
    pub const UNEXPECTED_REPLY: u32 = 6;
    pub const UNKNOWN_STRATEGY: u32 = 7;
    pub const BAD_PARAMS: u32 = 8;
    pub const NOT_SUPPORTED: u32 = 9;
}

/// An order appeared or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OrderUpdate {
    /// [`NO_ORDER`] for an order the broker refused to place.
    pub order_id: u64,
    pub client_id: u32,
    /// [`order_status`].
    pub status: u32,
    /// 0 none, 1 user, 2 oco, 3 flat, 4 margin.
    pub cancel_reason: u32,
    /// 0 entry, 1 stop-loss, 2 take-profit, 3 liquidation, 4 end of data.
    pub role: u32,
    pub side: u32,
    pub kind: u32,
    pub qty: i64,
    pub price: i64,
    pub trigger: i64,
    pub stop_loss: i64,
    pub take_profit: i64,
    /// Bit 0 reduce-only, bit 1 triggered (a stop-limit whose trigger was reached).
    pub flags: u32,
    pub tag: u32,
}

/// One execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FillEvent {
    /// [`NO_ORDER`] for a liquidation.
    pub order_id: u64,
    pub time_ms: i64,
    pub side: u32,
    pub role: u32,
    /// 0 maker, 1 taker.
    pub liquidity: u32,
    pub tag: u32,
    pub qty: i64,
    pub price: i64,
    pub fee: i64,
    pub realized: i64,
}

/// The position and its exits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PositionUpdate {
    /// Signed: negative is short.
    pub qty: i64,
    /// 0 when flat.
    pub avg_price: i64,
    pub unrealized: i64,
    /// The price the position is valued at: the last close or tick.
    pub mark: i64,
    pub stop_loss_order: u64,
    pub stop_loss: i64,
    pub take_profit_order: u64,
    pub take_profit: i64,
}

/// The account's numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AccountUpdate<'a> {
    pub balance: i64,
    pub equity: i64,
    pub realized: i64,
    pub fees: i64,
    pub initial_margin: i64,
    pub free_margin: i64,
    pub available: i64,
    pub currency: &'a str,
}

/// A bar and the state a host strategy decides on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CallHead {
    pub request_id: u32,
    pub bar_index: u32,
    pub time_ms: i64,
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: i64,
    pub position_qty: i64,
    pub avg_price: i64,
    pub balance: i64,
    pub equity: i64,
}

/// A working order in a StrategyCall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CallOrder {
    pub order_id: u64,
    pub client_id: u32,
    pub side: u32,
    pub kind: u32,
    pub role: u32,
    pub qty: i64,
    /// The limit price, or the trigger of a stop.
    pub price: i64,
}

/// A decoded event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event<'a> {
    OrderUpdate(OrderUpdate),
    Fill(FillEvent),
    PositionUpdate(PositionUpdate),
    AccountUpdate(AccountUpdate<'a>),
    BacktestProgress {
        request_id: u32,
        bars_done: u64,
        bars_total: u64,
    },
    BacktestResult {
        request_id: u32,
        status: u32,
        text: &'a str,
    },
    StrategyCall {
        head: CallHead,
        orders: Vec<CallOrder>,
    },
    SimRejected {
        tag: u16,
        code: u32,
        reference: u32,
        message: &'a str,
    },
}

// --- encoders ---

pub fn encode_order_update(out: &mut Vec<u8>, u: &OrderUpdate) {
    put_header(out, tag::EVENT_ORDER_UPDATE, ORDER_UPDATE_LEN);
    put_u64(out, u.order_id);
    for value in [
        u.client_id,
        u.status,
        u.cancel_reason,
        u.role,
        u.side,
        u.kind,
    ] {
        put_u32(out, value);
    }
    for value in [u.qty, u.price, u.trigger, u.stop_loss, u.take_profit] {
        put_i64(out, value);
    }
    put_u32(out, u.flags);
    put_u32(out, u.tag);
}

pub fn encode_fill(out: &mut Vec<u8>, f: &FillEvent) {
    put_header(out, tag::EVENT_FILL, FILL_LEN);
    put_u64(out, f.order_id);
    put_i64(out, f.time_ms);
    for value in [f.side, f.role, f.liquidity, f.tag] {
        put_u32(out, value);
    }
    for value in [f.qty, f.price, f.fee, f.realized] {
        put_i64(out, value);
    }
}

pub fn encode_position_update(out: &mut Vec<u8>, p: &PositionUpdate) {
    put_header(out, tag::EVENT_POSITION_UPDATE, POSITION_LEN);
    for value in [p.qty, p.avg_price, p.unrealized, p.mark] {
        put_i64(out, value);
    }
    put_u64(out, p.stop_loss_order);
    put_i64(out, p.stop_loss);
    put_u64(out, p.take_profit_order);
    put_i64(out, p.take_profit);
}

pub fn encode_account_update(out: &mut Vec<u8>, a: &AccountUpdate<'_>) {
    put_header(
        out,
        tag::EVENT_ACCOUNT_UPDATE,
        ACCOUNT_HEAD_LEN + pad8(a.currency.len()),
    );
    for value in [
        a.balance,
        a.equity,
        a.realized,
        a.fees,
        a.initial_margin,
        a.free_margin,
        a.available,
    ] {
        put_i64(out, value);
    }
    put_u32(out, a.currency.len() as u32);
    put_u32(out, 0);
    put_padded_str(out, a.currency);
}

pub fn encode_backtest_progress(out: &mut Vec<u8>, request_id: u32, done: u64, total: u64) {
    put_header(out, tag::EVENT_BACKTEST_PROGRESS, 24);
    put_u32(out, request_id);
    put_u32(out, 0);
    put_u64(out, done);
    put_u64(out, total);
}

pub fn encode_backtest_result(out: &mut Vec<u8>, request_id: u32, status: u32, text: &str) {
    put_header(out, tag::EVENT_BACKTEST_RESULT, 16 + pad8(text.len()));
    put_u32(out, request_id);
    put_u32(out, status);
    put_u32(out, text.len() as u32);
    put_u32(out, 0);
    put_padded_str(out, text);
}

pub fn encode_strategy_call(out: &mut Vec<u8>, head: &CallHead, orders: &[CallOrder]) {
    encode_strategy_call_head(out, head, orders.len());
    for o in orders {
        encode_call_order(out, o);
    }
}

/// Appends the head of a StrategyCall with room for `count` working orders, which the
/// caller appends next with [`encode_call_order`].
pub(crate) fn encode_strategy_call_head(out: &mut Vec<u8>, head: &CallHead, count: usize) {
    put_header(
        out,
        tag::EVENT_STRATEGY_CALL,
        CALL_HEAD_LEN + count * CALL_ORDER_LEN,
    );
    put_u32(out, head.request_id);
    put_u32(out, head.bar_index);
    for value in [
        head.time_ms,
        head.open,
        head.high,
        head.low,
        head.close,
        head.volume,
        head.position_qty,
        head.avg_price,
        head.balance,
        head.equity,
    ] {
        put_i64(out, value);
    }
    put_u32(out, count as u32);
    put_u32(out, 0);
}

/// Appends one working order of a StrategyCall; the caller has written a head whose count
/// includes it.
pub(crate) fn encode_call_order(out: &mut Vec<u8>, o: &CallOrder) {
    put_u64(out, o.order_id);
    for value in [o.client_id, o.side, o.kind, o.role] {
        put_u32(out, value);
    }
    put_i64(out, o.qty);
    put_i64(out, o.price);
}

pub fn encode_sim_rejected(
    out: &mut Vec<u8>,
    command: u16,
    code: u32,
    reference: u32,
    message: &str,
) {
    put_header(out, tag::EVENT_SIM_REJECTED, 16 + pad8(message.len()));
    put_u32(out, u32::from(command));
    put_u32(out, code);
    put_u32(out, reference);
    put_u32(out, message.len() as u32);
    put_padded_str(out, message);
}

// --- decoder ---

fn event(tag: u16, flags: u16, p: &[u8]) -> Result<Event<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if flags != 0 {
        return bad;
    }
    let len = p.len();
    Ok(match tag {
        tag::EVENT_ORDER_UPDATE if len == ORDER_UPDATE_LEN => Event::OrderUpdate(OrderUpdate {
            order_id: u64_at(p, 0),
            client_id: u32_at(p, 8),
            status: u32_at(p, 12),
            cancel_reason: u32_at(p, 16),
            role: u32_at(p, 20),
            side: u32_at(p, 24),
            kind: u32_at(p, 28),
            qty: i64_at(p, 32),
            price: i64_at(p, 40),
            trigger: i64_at(p, 48),
            stop_loss: i64_at(p, 56),
            take_profit: i64_at(p, 64),
            flags: u32_at(p, 72),
            tag: u32_at(p, 76),
        }),
        tag::EVENT_FILL if len == FILL_LEN => Event::Fill(FillEvent {
            order_id: u64_at(p, 0),
            time_ms: i64_at(p, 8),
            side: u32_at(p, 16),
            role: u32_at(p, 20),
            liquidity: u32_at(p, 24),
            tag: u32_at(p, 28),
            qty: i64_at(p, 32),
            price: i64_at(p, 40),
            fee: i64_at(p, 48),
            realized: i64_at(p, 56),
        }),
        tag::EVENT_POSITION_UPDATE if len == POSITION_LEN => {
            Event::PositionUpdate(PositionUpdate {
                qty: i64_at(p, 0),
                avg_price: i64_at(p, 8),
                unrealized: i64_at(p, 16),
                mark: i64_at(p, 24),
                stop_loss_order: u64_at(p, 32),
                stop_loss: i64_at(p, 40),
                take_profit_order: u64_at(p, 48),
                take_profit: i64_at(p, 56),
            })
        }
        tag::EVENT_ACCOUNT_UPDATE if len >= ACCOUNT_HEAD_LEN && u32_at(p, 60) == 0 => {
            let [currency] = padded_strs_at(p, ACCOUNT_HEAD_LEN, [u32_at(p, 56)])?;
            let at = |k: usize| i64_at(p, k * 8);
            Event::AccountUpdate(AccountUpdate {
                balance: at(0),
                equity: at(1),
                realized: at(2),
                fees: at(3),
                initial_margin: at(4),
                free_margin: at(5),
                available: at(6),
                currency,
            })
        }
        tag::EVENT_BACKTEST_PROGRESS if len == 24 && u32_at(p, 4) == 0 => Event::BacktestProgress {
            request_id: u32_at(p, 0),
            bars_done: u64_at(p, 8),
            bars_total: u64_at(p, 16),
        },
        tag::EVENT_BACKTEST_RESULT if len >= 16 && u32_at(p, 12) == 0 => {
            let [text] = padded_strs_at(p, 16, [u32_at(p, 8)])?;
            Event::BacktestResult {
                request_id: u32_at(p, 0),
                status: u32_at(p, 4),
                text,
            }
        }
        tag::EVENT_STRATEGY_CALL if len >= CALL_HEAD_LEN && u32_at(p, 92) == 0 => {
            let count = u32_at(p, 88) as u64;
            if CALL_HEAD_LEN as u64 + count * CALL_ORDER_LEN as u64 != len as u64 {
                return bad;
            }
            let at = |k: usize| i64_at(p, 8 + k * 8);
            let head = CallHead {
                request_id: u32_at(p, 0),
                bar_index: u32_at(p, 4),
                time_ms: at(0),
                open: at(1),
                high: at(2),
                low: at(3),
                close: at(4),
                volume: at(5),
                position_qty: at(6),
                avg_price: at(7),
                balance: at(8),
                equity: at(9),
            };
            let orders = p[CALL_HEAD_LEN..]
                .as_chunks::<CALL_ORDER_LEN>()
                .0
                .iter()
                .map(|o| CallOrder {
                    order_id: u64_at(o, 0),
                    client_id: u32_at(o, 8),
                    side: u32_at(o, 12),
                    kind: u32_at(o, 16),
                    role: u32_at(o, 20),
                    qty: i64_at(o, 24),
                    price: i64_at(o, 32),
                })
                .collect();
            Event::StrategyCall { head, orders }
        }
        tag::EVENT_SIM_REJECTED if len >= 16 && u32_at(p, 0) <= u32::from(u16::MAX) => {
            let [message] = padded_strs_at(p, 16, [u32_at(p, 12)])?;
            Event::SimRejected {
                tag: u32_at(p, 0) as u16,
                code: u32_at(p, 4),
                reference: u32_at(p, 8),
                message,
            }
        }
        tag::EVENT_ORDER_UPDATE..=tag::EVENT_SIM_REJECTED => return bad,
        _ => return Err(DecodeError::UnknownTag),
    })
}

/// Reads an events buffer, or returns the first error.
pub fn decode_events(buf: &[u8]) -> Result<Vec<Event<'_>>, DecodeError> {
    let mut out = Vec::new();
    let mut messages = Messages::new(buf);
    while let Some(message) = messages.next_message() {
        let (tag, flags, payload) = message?;
        out.push(event(tag, flags, payload)?);
    }
    Ok(out)
}
