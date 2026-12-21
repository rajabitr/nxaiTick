//! The trading overlay scenes: order lines, a position with its levels and trades over the
//! sixty bars, still and in the middle of a drag.

use nxt_protocol::{
    encode_set_order_line, encode_set_position_line, encode_set_trades, order_flag, position_flag,
    Bar, OrderKind, OrderLine, PointerKind, PointerType, PositionLine, TradeMark, TradeSide,
};

use super::super::pointer_of;
use super::{mouse, sixty_bars, Host, HOUR};

/// Two order lines (a buy limit that can be dragged and cancelled, a sell stop-limit), a
/// long position with a stop-loss and a take-profit, and three trades: a win, a loss and
/// one still open.
pub fn overlay(bars: &[Bar]) -> Vec<u8> {
    let last = bars[bars.len() - 1].close;
    let mut out = Vec::new();
    encode_set_order_line(
        &mut out,
        &OrderLine {
            id: 1,
            side: TradeSide::Buy,
            kind: OrderKind::Limit,
            flags: order_flag::DRAGGABLE | order_flag::CANCELLABLE,
            price: last - 1.5,
            price2: None,
            since_ms: i64::MIN,
            qty: "0.50",
            label: "Buy limit",
            style: None,
        },
    );
    encode_set_order_line(
        &mut out,
        &OrderLine {
            id: 2,
            side: TradeSide::Sell,
            kind: OrderKind::StopLimit,
            flags: order_flag::DRAGGABLE,
            price: last + 1.0,
            price2: Some(last + 1.25),
            since_ms: i64::MIN,
            qty: "0.25",
            label: "Sell stop-limit",
            style: None,
        },
    );
    encode_set_position_line(
        &mut out,
        &PositionLine {
            id: 1,
            side: TradeSide::Buy,
            flags: position_flag::STOP_DRAGGABLE
                | position_flag::TARGET_DRAGGABLE
                | position_flag::CLOSABLE,
            pnl_sign: 1,
            price: last - 0.5,
            stop: Some(last - 2.5),
            target: Some(last + 2.0),
            since_ms: bars[40].time_ms,
            qty: "1.00",
            pnl: "+0.42",
        },
    );
    encode_set_trades(
        &mut out,
        false,
        &[
            TradeMark {
                entry_ms: bars[10].time_ms,
                entry_price: bars[10].close,
                exit: Some((bars[18].time_ms, bars[18].close)),
                side: TradeSide::Buy,
                result: 1,
                label: "#1",
            },
            TradeMark {
                entry_ms: bars[25].time_ms,
                entry_price: bars[25].close,
                exit: Some((bars[33].time_ms, bars[33].close)),
                side: TradeSide::Sell,
                result: -1,
                label: "#2",
            },
            TradeMark {
                entry_ms: bars[40].time_ms,
                entry_price: bars[40].close,
                exit: None,
                side: TradeSide::Buy,
                result: 0,
                label: "#3",
            },
        ],
    );
    out
}

/// The overlay still, the pointer away from it.
pub fn trading_overlay() -> String {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&overlay(&bars));
    host.transcript.clone()
}

/// The buy limit pressed on its line and moved 30 pixels up: the line is in the overlay
/// layer, the drawings layer is not repainted.
pub fn trading_line_dragged() -> String {
    let bars = sixty_bars();
    let mut host = Host::with(800.0, 400.0, 1.0, &bars, HOUR);
    host.run(&overlay(&bars));
    let y = host.layers[1]
        .iter()
        .find_map(|op| match op {
            nxt_protocol::DrawOp::Lines {
                rgba, dash, lines, ..
            } if *rgba == host.palette.buy && *dash == nxt_protocol::Dash::Dashed => {
                Some(lines[0][1])
            }
            _ => None,
        })
        .expect("the buy limit's line");
    host.run(&mouse(PointerKind::Down, 200.0, y));
    host.run(&pointer_of(
        PointerKind::Move,
        PointerType::Mouse,
        1,
        200.0,
        y - 30.0,
        1,
    ));
    host.transcript.clone()
}
