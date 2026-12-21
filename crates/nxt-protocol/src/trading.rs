//! The trading overlay: order lines, position lines and trade markers that a host asks the
//! chart to draw, and the events of the user's hand on them (a drag, a click on a button).
//!
//! The chart does not trade. It draws what the host sends and reports what the user did;
//! the host's broker (the simulator or a real one) decides what happens.

use crate::commands::Command;
use crate::events::{Event, EventList};
use crate::wire::{f64_at, i64_at, pad8, put_header, put_padded_str, put_u32, u32_at, wire_enum};
use crate::{tag, DecodeError};

/// Size of the fixed part of a `SetOrderLine` payload in bytes.
const ORDER_LINE_HEAD_LEN: usize = 48;
/// Size of the fixed part of a `SetPositionLine` payload in bytes.
const POSITION_LINE_HEAD_LEN: usize = 56;
/// Size of the fixed part of a `SetTrades` payload in bytes.
const SET_TRADES_HEAD_LEN: usize = 8;
/// Size of the fixed part of one trade of `SetTrades` in bytes.
const TRADE_HEAD_LEN: usize = 48;
/// Size of the style block that ends a `SetOrderLine` with [`order_flag::STYLED`].
const ORDER_STYLE_LEN: usize = 32;
/// Size of an `OrderLineDragged` or a `PositionLevelDragged` payload in bytes.
const DRAGGED_LEN: usize = 24;

/// Longest quantity, label or result text of a line or a trade, in bytes.
pub const MAX_TRADING_TEXT: u32 = 64;
/// Most trades one `SetTrades` carries, and most the engine holds.
pub const MAX_TRADES: u32 = 100_000;
/// Most order lines, and most position lines, the engine holds.
pub const MAX_TRADING_LINES: usize = 1024;

/// Bits of the `flags` of a `SetOrderLine`.
pub mod order_flag {
    /// The user may drag the line to a new price.
    pub const DRAGGABLE: u32 = 1;
    /// The line's label has a cancel button.
    pub const CANCELLABLE: u32 = 2;
    /// The order has a second price: the trigger of a stop-limit.
    pub const SECOND_PRICE: u32 = 4;
    /// A style block ends the payload: see [`OrderStyle`](crate::OrderStyle).
    pub const STYLED: u32 = 8;
    /// Every bit that is defined.
    pub const ALL: u32 = DRAGGABLE | CANCELLABLE | SECOND_PRICE | STYLED;
}

/// Bit 0 of the `flags` of an order line's style: the line starts at the bar of its
/// `since_ms`, not at the plot's left edge.
pub const ORDER_FROM_SINCE: u32 = 1;

/// A `dash` of an order line's style that leaves the dash to the kind of the order.
pub const ORDER_DASH_BY_KIND: u32 = 3;

/// How one order line looks, when the host chooses. A color of 0 keeps the default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrderStyle {
    /// The line, the label box's border and the price tag. 0: the side's color.
    pub line_rgba: u32,
    /// The label box's fill. 0: the background.
    pub body_rgba: u32,
    /// The label's texts. 0: the line's color.
    pub text_rgba: u32,
    /// 0 solid, 1 dashed, 2 dotted, [`ORDER_DASH_BY_KIND`] by the kind of the order.
    pub dash: u32,
    /// Width of the line in CSS pixels, above 0 and at most 16; 0 for the default.
    pub line_width: f32,
    /// Bits: [`ORDER_FROM_SINCE`].
    pub flags: u32,
}

impl OrderStyle {
    /// The style that changes nothing.
    pub const DEFAULT: OrderStyle = OrderStyle {
        line_rgba: 0,
        body_rgba: 0,
        text_rgba: 0,
        dash: ORDER_DASH_BY_KIND,
        line_width: 0.0,
        flags: 0,
    };
}

/// Bits of the `flags` of a `SetPositionLine`.
pub mod position_flag {
    /// The position has a stop-loss level.
    pub const HAS_STOP: u32 = 1;
    /// The position has a take-profit level.
    pub const HAS_TARGET: u32 = 2;
    /// The user may drag the stop-loss line.
    pub const STOP_DRAGGABLE: u32 = 4;
    /// The user may drag the take-profit line.
    pub const TARGET_DRAGGABLE: u32 = 8;
    /// The label has a close button.
    pub const CLOSABLE: u32 = 16;
    /// Every bit that is defined.
    pub const ALL: u32 = HAS_STOP | HAS_TARGET | STOP_DRAGGABLE | TARGET_DRAGGABLE | CLOSABLE;
}

/// Bits of the `scope` of a `ClearTrading`.
pub mod trading_scope {
    pub const ORDERS: u32 = 1;
    pub const POSITIONS: u32 = 2;
    pub const TRADES: u32 = 4;
    pub const ALL: u32 = ORDERS | POSITIONS | TRADES;
}

/// The `flags` bit of a trade that has an exit.
pub const TRADE_CLOSED: u32 = 1;

wire_enum! {
    /// Buy or sell: the side of an order, a position or a trade.
    TradeSide {
        /// An order that buys, a long position, a long trade.
        Buy = 0 => "buy",
        /// An order that sells, a short position, a short trade.
        Sell = 1 => "sell",
    }
}

wire_enum! {
    /// How an order line is drawn: what kind of order it stands for.
    OrderKind {
        Limit = 0 => "limit",
        Stop = 1 => "stop",
        /// A stop-limit: `price` is the limit, the second price the trigger.
        StopLimit = 2 => "stop-limit",
        /// A market order that has not filled yet.
        MarketPending = 3 => "market-pending",
        /// A take-profit order.
        TakeProfit = 4 => "take-profit",
    }
}

wire_enum! {
    /// Where a drag of a line is.
    DragPhase {
        /// The pointer moved; the price is where the line is now.
        Moving = 0 => "moving",
        /// The pointer was released; the price is the line's new price.
        Done = 1 => "done",
        /// The drag was cancelled; the price is the one the line had before it.
        Cancelled = 2 => "cancelled",
    }
}

/// An order line as `SetOrderLine` carries it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrderLine<'a> {
    pub id: u32,
    pub side: TradeSide,
    pub kind: OrderKind,
    /// Bits of [`order_flag`].
    pub flags: u32,
    pub price: f64,
    /// The trigger of a stop-limit, when [`order_flag::SECOND_PRICE`] is set.
    pub price2: Option<f64>,
    /// When the order was placed; a replay whose cursor is before it hides the line.
    pub since_ms: i64,
    pub qty: &'a str,
    pub label: &'a str,
    /// How the line looks; `None` for the default of its side and kind.
    pub style: Option<OrderStyle>,
}

/// A position line as `SetPositionLine` carries it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionLine<'a> {
    pub id: u32,
    pub side: TradeSide,
    /// Bits of [`position_flag`].
    pub flags: u32,
    /// The sign of the result: −1 a loss, 0 none, 1 a profit. Colors the result text.
    pub pnl_sign: i32,
    /// The average entry price.
    pub price: f64,
    pub stop: Option<f64>,
    pub target: Option<f64>,
    /// When the position was opened; a replay whose cursor is before it hides the line.
    pub since_ms: i64,
    pub qty: &'a str,
    pub pnl: &'a str,
}

/// One trade of `SetTrades`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TradeMark<'a> {
    pub entry_ms: i64,
    pub entry_price: f64,
    /// The exit's time and price; `None` while the trade is open.
    pub exit: Option<(i64, f64)>,
    pub side: TradeSide,
    /// −1 a loss, 0 even, 1 a profit.
    pub result: i32,
    pub label: &'a str,
}

/// The trades of a `SetTrades`, read from its payload one at a time.
#[derive(Clone, Copy, PartialEq)]
pub struct TradeMarks<'a> {
    bytes: &'a [u8],
    count: u32,
}

impl<'a> TradeMarks<'a> {
    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = TradeMark<'a>> + 'a {
        let mut rest = self.bytes;
        (0..self.count).map_while(move |_| {
            let (trade, len) = trade_at(rest).ok()?;
            rest = &rest[len..];
            Some(trade)
        })
    }
}

impl std::fmt::Debug for TradeMarks<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// A text of at most [`MAX_TRADING_TEXT`] bytes at `at`, then zero padding to a multiple
/// of 8: the text and the padded length.
fn string_at(bytes: &[u8], at: usize, len: u32) -> Result<(&str, usize), DecodeError> {
    if len > MAX_TRADING_TEXT {
        return Err(DecodeError::BadPayload);
    }
    crate::signals::string_at(bytes, at, len)
}

/// An optional price: finite when `present`, all zero bits when not.
fn optional_price(bytes: &[u8], at: usize, present: bool) -> Result<Option<f64>, DecodeError> {
    let value = f64_at(bytes, at);
    match (present, value.is_finite()) {
        (true, true) => Ok(Some(value)),
        (false, _) if value.to_bits() == 0 => Ok(None),
        _ => Err(DecodeError::BadPayload),
    }
}

/// An id a line may have: not 0 and not `0xFFFF_FFFF`.
fn line_id(id: u32) -> Result<u32, DecodeError> {
    if id == 0 || id == u32::MAX {
        Err(DecodeError::BadPayload)
    } else {
        Ok(id)
    }
}

/// −1, 0 or 1.
fn sign_at(bytes: &[u8], at: usize) -> Result<i32, DecodeError> {
    let sign = u32_at(bytes, at) as i32;
    if (-1..=1).contains(&sign) {
        Ok(sign)
    } else {
        Err(DecodeError::BadPayload)
    }
}

/// One trade at the start of `bytes`, and its length.
fn trade_at(bytes: &[u8]) -> Result<(TradeMark<'_>, usize), DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    if bytes.len() < TRADE_HEAD_LEN {
        return bad;
    }
    let entry_ms = i64_at(bytes, 0);
    let entry_price = f64_at(bytes, 8);
    let exit_ms = i64_at(bytes, 16);
    let flags = u32_at(bytes, 36);
    let Some(side) = TradeSide::from_wire(u32_at(bytes, 32)) else {
        return bad;
    };
    if !entry_price.is_finite() || flags & !TRADE_CLOSED != 0 {
        return bad;
    }
    let closed = flags & TRADE_CLOSED != 0;
    let exit = match optional_price(bytes, 24, closed)? {
        Some(price) if exit_ms >= entry_ms => Some((exit_ms, price)),
        None if exit_ms == 0 => None,
        _ => return bad,
    };
    let result = sign_at(bytes, 40)?;
    let (label, padded) = string_at(bytes, TRADE_HEAD_LEN, u32_at(bytes, 44))?;
    Ok((
        TradeMark {
            entry_ms,
            entry_price,
            exit,
            side,
            result,
            label,
        },
        TRADE_HEAD_LEN + padded,
    ))
}

/// The style block of an order line at `at`.
fn order_style_at(bytes: &[u8], at: usize) -> Result<OrderStyle, DecodeError> {
    let style = OrderStyle {
        line_rgba: u32_at(bytes, at),
        body_rgba: u32_at(bytes, at + 4),
        text_rgba: u32_at(bytes, at + 8),
        dash: u32_at(bytes, at + 12),
        line_width: crate::wire::f32_at(bytes, at + 16),
        flags: u32_at(bytes, at + 20),
    };
    let valid = style.dash <= ORDER_DASH_BY_KIND
        && (style.line_width == 0.0
            || (style.line_width > 0.0 && style.line_width <= crate::MAX_PLOT_WIDTH))
        && style.flags & !ORDER_FROM_SINCE == 0
        && crate::wire::u64_at(bytes, at + 24) == 0;
    if valid {
        Ok(style)
    } else {
        Err(DecodeError::BadPayload)
    }
}

/// Checks and decodes one trading command. `tag` is known to be one of them.
pub(crate) fn trading_command(tag: u16, payload: &[u8]) -> Result<Command<'_>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let len = payload.len();
    match tag {
        tag::CMD_SET_ORDER_LINE => {
            if len < ORDER_LINE_HEAD_LEN {
                return bad;
            }
            let id = line_id(u32_at(payload, 0))?;
            let (Some(side), Some(kind)) = (
                TradeSide::from_wire(u32_at(payload, 4)),
                OrderKind::from_wire(u32_at(payload, 8)),
            ) else {
                return bad;
            };
            let flags = u32_at(payload, 12);
            let price = f64_at(payload, 16);
            if flags & !order_flag::ALL != 0 || !price.is_finite() {
                return bad;
            }
            let price2 = optional_price(payload, 24, flags & order_flag::SECOND_PRICE != 0)?;
            let (qty, qty_padded) = string_at(payload, ORDER_LINE_HEAD_LEN, u32_at(payload, 40))?;
            let label_at = ORDER_LINE_HEAD_LEN + qty_padded;
            let (label, label_padded) = string_at(payload, label_at, u32_at(payload, 44))?;
            let style_at = label_at + label_padded;
            let style = if flags & order_flag::STYLED != 0 {
                if style_at + ORDER_STYLE_LEN != len {
                    return bad;
                }
                Some(order_style_at(payload, style_at)?)
            } else {
                if style_at != len {
                    return bad;
                }
                None
            };
            Ok(Command::SetOrderLine(OrderLine {
                id,
                side,
                kind,
                // `style` says whether the line has a style.
                flags: flags & !order_flag::STYLED,
                price,
                price2,
                since_ms: i64_at(payload, 32),
                qty,
                label,
                style,
            }))
        }
        tag::CMD_REMOVE_ORDER_LINE | tag::CMD_REMOVE_POSITION_LINE => {
            if len != 8 || u32_at(payload, 4) != 0 {
                return bad;
            }
            let id = line_id(u32_at(payload, 0))?;
            Ok(if tag == tag::CMD_REMOVE_ORDER_LINE {
                Command::RemoveOrderLine { id }
            } else {
                Command::RemovePositionLine { id }
            })
        }
        tag::CMD_SET_POSITION_LINE => {
            if len < POSITION_LINE_HEAD_LEN {
                return bad;
            }
            let id = line_id(u32_at(payload, 0))?;
            let Some(side) = TradeSide::from_wire(u32_at(payload, 4)) else {
                return bad;
            };
            let flags = u32_at(payload, 8);
            let pnl_sign = sign_at(payload, 12)?;
            let price = f64_at(payload, 16);
            let has_stop = flags & position_flag::HAS_STOP != 0;
            let has_target = flags & position_flag::HAS_TARGET != 0;
            let valid = flags & !position_flag::ALL == 0
                && price.is_finite()
                && (has_stop || flags & position_flag::STOP_DRAGGABLE == 0)
                && (has_target || flags & position_flag::TARGET_DRAGGABLE == 0);
            if !valid {
                return bad;
            }
            let stop = optional_price(payload, 24, has_stop)?;
            let target = optional_price(payload, 32, has_target)?;
            let (qty, qty_padded) =
                string_at(payload, POSITION_LINE_HEAD_LEN, u32_at(payload, 48))?;
            let pnl_at = POSITION_LINE_HEAD_LEN + qty_padded;
            let (pnl, pnl_padded) = string_at(payload, pnl_at, u32_at(payload, 52))?;
            if pnl_at + pnl_padded != len {
                return bad;
            }
            Ok(Command::SetPositionLine(PositionLine {
                id,
                side,
                flags,
                pnl_sign,
                price,
                stop,
                target,
                since_ms: i64_at(payload, 40),
                qty,
                pnl,
            }))
        }
        tag::CMD_SET_TRADES => {
            if len < SET_TRADES_HEAD_LEN {
                return bad;
            }
            let mode = u32_at(payload, 0);
            let count = u32_at(payload, 4);
            if mode > 1 || count > MAX_TRADES {
                return bad;
            }
            let bytes = &payload[SET_TRADES_HEAD_LEN..];
            let mut rest = bytes;
            for _ in 0..count {
                let (_, used) = trade_at(rest)?;
                rest = &rest[used..];
            }
            if !rest.is_empty() {
                return bad;
            }
            Ok(Command::SetTrades {
                append: mode == 1,
                trades: TradeMarks { bytes, count },
            })
        }
        tag::CMD_CLEAR_TRADING => {
            if len != 8 {
                return bad;
            }
            let scope = u32_at(payload, 0);
            if u32_at(payload, 4) != 0 || scope == 0 || scope & !trading_scope::ALL != 0 {
                return bad;
            }
            Ok(Command::ClearTrading { scope })
        }
        _ => Err(DecodeError::UnknownTag),
    }
}

// --- encoders of the commands ---

/// Appends a `SetOrderLine` command to `out`.
pub fn encode_set_order_line(out: &mut Vec<u8>, line: &OrderLine<'_>) {
    debug_assert!(line.qty.len() <= MAX_TRADING_TEXT as usize);
    debug_assert!(line.label.len() <= MAX_TRADING_TEXT as usize);
    let style_len = if line.style.is_some() {
        ORDER_STYLE_LEN
    } else {
        0
    };
    let len = ORDER_LINE_HEAD_LEN + pad8(line.qty.len()) + pad8(line.label.len()) + style_len;
    put_header(out, tag::CMD_SET_ORDER_LINE, len);
    put_u32(out, line.id);
    put_u32(out, line.side as u32);
    put_u32(out, line.kind as u32);
    let mut flags = match line.price2 {
        Some(_) => line.flags | order_flag::SECOND_PRICE,
        None => line.flags & !order_flag::SECOND_PRICE,
    };
    flags = match line.style {
        Some(_) => flags | order_flag::STYLED,
        None => flags & !order_flag::STYLED,
    };
    put_u32(out, flags);
    out.extend_from_slice(&line.price.to_le_bytes());
    out.extend_from_slice(&line.price2.unwrap_or(0.0).to_le_bytes());
    out.extend_from_slice(&line.since_ms.to_le_bytes());
    put_u32(out, line.qty.len() as u32);
    put_u32(out, line.label.len() as u32);
    put_padded_str(out, line.qty);
    put_padded_str(out, line.label);
    if let Some(style) = line.style {
        put_u32(out, style.line_rgba);
        put_u32(out, style.body_rgba);
        put_u32(out, style.text_rgba);
        put_u32(out, style.dash);
        crate::wire::put_f32(out, style.line_width);
        put_u32(out, style.flags);
        out.extend_from_slice(&0u64.to_le_bytes());
    }
}

/// Appends a `RemoveOrderLine` command to `out`: 16 bytes.
pub fn encode_remove_order_line(out: &mut Vec<u8>, id: u32) {
    put_header(out, tag::CMD_REMOVE_ORDER_LINE, 8);
    put_u32(out, id);
    put_u32(out, 0);
}

/// Appends a `SetPositionLine` command to `out`.
pub fn encode_set_position_line(out: &mut Vec<u8>, line: &PositionLine<'_>) {
    debug_assert!(line.qty.len() <= MAX_TRADING_TEXT as usize);
    debug_assert!(line.pnl.len() <= MAX_TRADING_TEXT as usize);
    let len = POSITION_LINE_HEAD_LEN + pad8(line.qty.len()) + pad8(line.pnl.len());
    put_header(out, tag::CMD_SET_POSITION_LINE, len);
    put_u32(out, line.id);
    put_u32(out, line.side as u32);
    let mut flags = line.flags & !(position_flag::HAS_STOP | position_flag::HAS_TARGET);
    if line.stop.is_some() {
        flags |= position_flag::HAS_STOP;
    }
    if line.target.is_some() {
        flags |= position_flag::HAS_TARGET;
    }
    put_u32(out, flags);
    put_u32(out, line.pnl_sign as u32);
    out.extend_from_slice(&line.price.to_le_bytes());
    out.extend_from_slice(&line.stop.unwrap_or(0.0).to_le_bytes());
    out.extend_from_slice(&line.target.unwrap_or(0.0).to_le_bytes());
    out.extend_from_slice(&line.since_ms.to_le_bytes());
    put_u32(out, line.qty.len() as u32);
    put_u32(out, line.pnl.len() as u32);
    put_padded_str(out, line.qty);
    put_padded_str(out, line.pnl);
}

/// Appends a `RemovePositionLine` command to `out`: 16 bytes.
pub fn encode_remove_position_line(out: &mut Vec<u8>, id: u32) {
    put_header(out, tag::CMD_REMOVE_POSITION_LINE, 8);
    put_u32(out, id);
    put_u32(out, 0);
}

/// Appends a `SetTrades` command to `out`. With `append` the trades are added after those
/// held; without it they replace them.
pub fn encode_set_trades(out: &mut Vec<u8>, append: bool, trades: &[TradeMark<'_>]) {
    debug_assert!(trades.len() <= MAX_TRADES as usize);
    let len = SET_TRADES_HEAD_LEN
        + trades
            .iter()
            .map(|t| TRADE_HEAD_LEN + pad8(t.label.len()))
            .sum::<usize>();
    put_header(out, tag::CMD_SET_TRADES, len);
    put_u32(out, u32::from(append));
    put_u32(out, trades.len() as u32);
    for trade in trades {
        let (exit_ms, exit_price) = trade.exit.unwrap_or((0, 0.0));
        out.extend_from_slice(&trade.entry_ms.to_le_bytes());
        out.extend_from_slice(&trade.entry_price.to_le_bytes());
        out.extend_from_slice(&exit_ms.to_le_bytes());
        out.extend_from_slice(&exit_price.to_le_bytes());
        put_u32(out, trade.side as u32);
        put_u32(out, u32::from(trade.exit.is_some()));
        put_u32(out, trade.result as u32);
        put_u32(out, trade.label.len() as u32);
        put_padded_str(out, trade.label);
    }
}

/// Appends a `ClearTrading` command to `out`: 16 bytes. `scope` is bits of
/// [`trading_scope`].
pub fn encode_clear_trading(out: &mut Vec<u8>, scope: u32) {
    put_header(out, tag::CMD_CLEAR_TRADING, 8);
    put_u32(out, scope);
    put_u32(out, 0);
}

// --- events ---

impl EventList {
    fn dragged(&mut self, tag: u16, id: u32, which: u32, price: f64, phase: DragPhase) {
        let bytes = self.bytes_mut();
        put_header(bytes, tag, DRAGGED_LEN);
        put_u32(bytes, id);
        put_u32(bytes, which);
        bytes.extend_from_slice(&price.to_le_bytes());
        put_u32(bytes, phase as u32);
        put_u32(bytes, 0);
    }

    fn id_event(&mut self, tag: u16, id: u32) {
        let bytes = self.bytes_mut();
        put_header(bytes, tag, 8);
        put_u32(bytes, id);
        put_u32(bytes, 0);
    }

    /// Appends one `OrderLineDragged`: 32 bytes. `which` is 0 for the price, 1 for the
    /// second price.
    pub fn order_line_dragged(&mut self, id: u32, which: u32, price: f64, phase: DragPhase) {
        self.dragged(tag::EVENT_ORDER_LINE_DRAGGED, id, which, price, phase);
    }

    /// Appends one `OrderCancelClicked`: 16 bytes.
    pub fn order_cancel_clicked(&mut self, id: u32) {
        self.id_event(tag::EVENT_ORDER_CANCEL_CLICKED, id);
    }

    /// Appends one `PositionCloseClicked`: 16 bytes.
    pub fn position_close_clicked(&mut self, id: u32) {
        self.id_event(tag::EVENT_POSITION_CLOSE_CLICKED, id);
    }

    /// Appends one `PositionLevelDragged`: 32 bytes. `which` is 0 for the stop-loss, 1 for
    /// the take-profit.
    pub fn position_level_dragged(&mut self, id: u32, which: u32, price: f64, phase: DragPhase) {
        self.dragged(tag::EVENT_POSITION_LEVEL_DRAGGED, id, which, price, phase);
    }

    /// Appends one `TradeClicked`: 16 bytes.
    pub fn trade_clicked(&mut self, index: u32) {
        self.id_event(tag::EVENT_TRADE_CLICKED, index);
    }
}

/// Checks and decodes one event of this module. `None` when `tag` is not one of them.
pub(crate) fn trading_event(tag: u16, payload: &[u8]) -> Result<Option<Event>, DecodeError> {
    let bad = Err(DecodeError::BadPayload);
    let len = payload.len();
    let event = match tag {
        tag::EVENT_ORDER_LINE_DRAGGED | tag::EVENT_POSITION_LEVEL_DRAGGED => {
            if len != DRAGGED_LEN || u32_at(payload, 20) != 0 {
                return bad;
            }
            let id = u32_at(payload, 0);
            let which = u32_at(payload, 4);
            let price = f64_at(payload, 8);
            let Some(phase) = DragPhase::from_wire(u32_at(payload, 16)) else {
                return bad;
            };
            if id == 0 || which > 1 || !price.is_finite() {
                return bad;
            }
            if tag == tag::EVENT_ORDER_LINE_DRAGGED {
                Event::OrderLineDragged {
                    id,
                    which,
                    price,
                    phase,
                }
            } else {
                Event::PositionLevelDragged {
                    id,
                    which,
                    price,
                    phase,
                }
            }
        }
        tag::EVENT_ORDER_CANCEL_CLICKED
        | tag::EVENT_POSITION_CLOSE_CLICKED
        | tag::EVENT_TRADE_CLICKED => {
            if len != 8 || u32_at(payload, 4) != 0 {
                return bad;
            }
            let value = u32_at(payload, 0);
            match tag {
                tag::EVENT_TRADE_CLICKED => Event::TradeClicked { index: value },
                _ if value == 0 => return bad,
                tag::EVENT_ORDER_CANCEL_CLICKED => Event::OrderCancelClicked { id: value },
                _ => Event::PositionCloseClicked { id: value },
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(event))
}
